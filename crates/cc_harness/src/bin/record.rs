//! Battles to watch, from battles that were played.
//!
//!   record RUNFOLDER OUT [WORDS]  makes the file of one (`assets/battles/NAME.json`) from the host's
//!                               `diary.jsonl` and, where it is there, Claude's `claude.jsonl`,
//!                               and plays it once to see whether it ends as it did. In a folder
//!                               `battles` it puts it into the list as well, with the line of
//!                               Claude's that has these WORDS, or else its last plan
//!   record --check [FILE...]    plays these, or all in `assets/battles`, and says which still come
//!                               out by themselves

use std::path::{Path, PathBuf};

use serde_json::Value;

use cc_harness::battle::open_skirmish;
use cc_harness::words;
use cc_sim::record::{End, Given, Record, Replay, Setup};
use cc_sim::resources::GameState;

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// One JSON value a line. The last may be cut off.
fn lines(text: &str) -> Vec<Value> {
    text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect()
}

fn make(folder: &Path, part_of_line: Option<&str>) -> Result<Record, String> {
    let diary = lines(&read(&folder.join("diary.jsonl"))?);
    let said = lines(&read(&folder.join("claude.jsonl")).unwrap_or_default());
    let all = |what: &'static str| diary.iter().filter(move |line| line["what"] == what);
    let part = |line: &Value, key: &str| line[key].clone();
    let read = |e: serde_json::Error| e.to_string();
    let battle = all("battle").next().ok_or("the diary does not say which battle it was: its host is too old")?;
    let over = all("over").next().ok_or("this battle has no end")?;
    let lines = words::lines(&diary, &said);
    let mut orders: Vec<Given> = all("order")
        .map(|o| serde_json::from_value(serde_json::json!([o["tick"], o["by"], o["order"]])))
        .collect::<Result<_, _>>()
        .map_err(read)?;
    words::name_lieutenants(&mut orders, &lines);
    Ok(Record {
        setup: serde_json::from_value(part(battle, "setup")).map_err(read)?,
        who: words::who(&said),
        end: End {
            tick: over["tick"].as_u64().ok_or("when did it end?")?,
            won: over["won"] == true,
        },
        words: words::line_with(&lines, part_of_line).ok_or("Claude has no such line")?,
        orders,
        lines,
        frames: all("frame").map(|f| serde_json::from_value(part(f, "frame"))).collect::<Result<_, _>>().map_err(read)?,
    })
}

/// What the game tells of each before it is fetched.
#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    name: String,
    setup: Setup,
    who: String,
    end: End,
    words: String,
}

fn battles(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let all = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut files: Vec<PathBuf> = all.filter_map(|f| Some(f.ok()?.path())).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "json"));
    files.sort();
    Ok(files)
}

fn open(file: &Path) -> Result<(String, Record), String> {
    let record = serde_json::from_str(&read(file)?).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok((file.file_stem().unwrap_or_default().to_string_lossy().to_string(), record))
}

/// Everybody in the folder. Who is in the list already keeps their place.
fn list(folder: &Path) -> Result<(), String> {
    let file = folder.join("list.ron");
    let before: Vec<Entry> = read(&file).ok().and_then(|text| ron::from_str(&text).ok()).unwrap_or_default();
    let mut all = Vec::new();
    for file in battles(folder)? {
        let (name, Record { setup, who, end, words, .. }) = open(&file)?;
        all.push(Entry { name, setup, who, end, words });
    }
    all.sort_by_key(|entry| before.iter().position(|b| b.name == entry.name).unwrap_or(usize::MAX));
    let text = ron::ser::to_string_pretty(&all, ron::ser::PrettyConfig::new().depth_limit(2)).map_err(|e| e.to_string())?;
    let text = format!("// The battles to watch, in this order. The tool `record` adds to it.\n{text}\n");
    std::fs::write(file, text).map_err(|e| e.to_string())
}

/// How a record comes out when it is played now.
fn play(record: Record) -> Result<(Replay, Option<End>), String> {
    let mut sim = open_skirmish(&record.setup)?;
    let last = record.end.tick + 20;
    let mut replay = Replay::new(record);
    while sim.tick() < last {
        replay.give(sim.world_mut());
        sim.advance(1);
        replay.look(sim.world_mut());
        if let GameState::Victory { winner } = sim.game_state() {
            let tick = sim.tick();
            return Ok((replay, Some(End { tick, won: winner == 0 })));
        }
    }
    Ok((replay, None))
}

fn clock(tick: u64) -> String {
    format!("{}:{:02}", tick / 600, tick / 10 % 60)
}

/// Says how it came out. `true`: as it was, and by itself.
fn check(name: &str, record: Record) -> Result<bool, String> {
    let (setup, then) = (record.setup.clone(), record.end);
    let (replay, now) = play(record)?;
    let looks = replay.agreed + replay.off;
    let tell = |end: End| format!("{} at {}", if end.won { "won" } else { "lost" }, clock(end.tick));
    println!(
        "{name}: {:?} v {:?} {:?} on {}, {} then, {} now, off in {} of {looks} looks",
        setup.mine, setup.enemy, setup.level, setup.map, tell(then), now.map_or("no end".into(), tell), replay.off,
    );
    Ok(replay.off == 0 && now == Some(then))
}

fn run(args: &[String]) -> Result<bool, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["--check", ref files @ ..] => {
            let mut files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
            if files.is_empty() {
                files = battles(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/battles")))?;
            }
            let mut good = true;
            for file in files {
                let (name, record) = open(&file)?;
                good &= check(&name, record)?;
            }
            Ok(good)
        }
        [folder, out, ref part_of_line @ ..] if part_of_line.len() < 2 => {
            let record = make(Path::new(folder), part_of_line.first().copied())?;
            let text = serde_json::to_string(&record).map_err(|e| e.to_string())?;
            std::fs::write(out, &text).map_err(|e| format!("{out}: {e}"))?;
            println!("{out}: {} KB, {} orders, {} lines", text.len() / 1000, record.orders.len(), record.lines.len());
            let good = check(out, record)?;
            if let Some(folder) = Path::new(out).parent().filter(|folder| folder.ends_with("battles")) {
                list(folder)?;
            }
            Ok(good)
        }
        _ => Err("record RUNFOLDER OUT [WORDS], or record --check [FILE...]".into()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(true) => {}
        Ok(false) => {
            println!("Not all of them come out by themselves any more. They still end as they did.");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
}
