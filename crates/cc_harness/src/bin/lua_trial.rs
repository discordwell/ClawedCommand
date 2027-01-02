//! Scripts on recorded battles, for holding one script machine against
//! another (see `cc_agent::trial`).
//!
//!   lua_trial record DIR        battles.json and scripts.json, every script of the repository
//!   lua_trial run DIR OUT       run them all here, results to OUT
//!   lua_trial hostile DIR OUT   what each script does that was written to break out
//!   lua_trial time DIR          microseconds a run, for the scripts that take longest

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use cc_agent::strait_policy::{DECISION_TICKS, HumanPolicy};
use cc_agent::trial::{Allowance, EVERY_FUNCTION, Moment, Recording, Run, hostile, run, run_quietly};
use cc_core::components::{Faction, UnitKind};
use cc_core::coords::GridPos;
use cc_core::strait::StraitConfig;
use cc_harness::battle::open_skirmish;
use cc_harness::strait_headless::StraitHeadlessSim;
use cc_sim::ai::fsm::AiDifficulty;
use cc_sim::record::Setup;

/// A player's own script, a commander's lieutenant, and enough for calling
/// every function.
const ALLOWANCES: [(&str, Allowance); 3] = [
    ("player", Allowance { budget: 500, instructions: 10_000 }),
    ("commander", Allowance { budget: 2_000, instructions: 100_000 }),
    ("open", Allowance { budget: 1_000_000, instructions: 1_000_000 }),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["record", dir] => record(Path::new(dir)),
        ["run", dir, out] => run_all(Path::new(dir), Path::new(out)),
        ["hostile", dir, out] => hostile_all(Path::new(dir), Path::new(out)),
        ["time", dir] => time(Path::new(dir)),
        _ => eprintln!("lua_trial record DIR | run DIR OUT | hostile DIR OUT | time DIR"),
    }
}

fn record(dir: &Path) {
    let mut battles = Vec::new();
    for (map, mine, enemy) in [
        ("ford", Faction::CatGpt, Faction::TheClawed),
        ("woods", Faction::SeekersOfTheDeep, Faction::TheMurder),
        ("terraces", Faction::Llama, Faction::Croak),
    ] {
        let mut sim = open_skirmish(&Setup { map: map.into(), mine, enemy, level: AiDifficulty::Hard }).unwrap();
        let mut views = [0u8, 1].map(|player_id| Recording {
            name: format!("{map}, player {player_id}"),
            player_id,
            map: sim.map().clone(),
            moments: Vec::new(),
        });
        for tick in [50, 600, 1500, 2400, 2420, 2440] {
            sim.advance(tick - sim.tick() as u32);
            if tick == 1500 {
                // The first player has nobody at the keyboard. An army in the middle of the map, for a fight.
                let (w, h) = sim.map_size();
                for (i, kind) in [
                    UnitKind::Hisser, UnitKind::Chonk, UnitKind::Nuisance, UnitKind::Hisser, UnitKind::FlyingFox,
                    UnitKind::Mouser, UnitKind::Yowler, UnitKind::Catnapper, UnitKind::MechCommander, UnitKind::Hisser,
                ]
                .into_iter()
                .enumerate()
                {
                    let middle = GridPos::new(w as i32 / 2 + i as i32 % 4, h as i32 / 2 + i as i32 / 4);
                    sim.spawn_unit(kind, middle, 0);
                    sim.spawn_unit(kind, GridPos::new(middle.x + 6, middle.y + 3), 1);
                }
            }
            for view in &mut views {
                let state = sim.snapshot(view.player_id);
                view.moments.push(Moment { state, strait: None });
            }
        }
        battles.extend(views);
    }
    let state = battles[0].moments[0].state.clone();
    battles.push(record_strait(state));

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut scripts = BTreeMap::new();
    for folder in ["assets", "training"] {
        collect(&root.join(folder), &root, &mut scripts);
    }
    eprintln!("{} battles, {} scripts", battles.len(), scripts.len());
    scripts.insert("every function".into(), EVERY_FUNCTION.into());
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("battles.json"), serde_json::to_string(&battles).unwrap()).unwrap();
    std::fs::write(dir.join("scripts.json"), serde_json::to_string(&scripts).unwrap()).unwrap();
}

/// The convoy of the strait, as somebody plays it who is no machine.
fn record_strait(mut state: cc_agent::snapshot::GameStateSnapshot) -> Recording {
    let config = StraitConfig::default();
    state.my_units.clear();
    state.enemy_units.clear();
    (state.map_width, state.map_height) = (config.map_width, config.map_height);
    let map = cc_core::map::GameMap::new(config.map_width, config.map_height);
    let mut sim = StraitHeadlessSim::new(config);
    let mut policy = HumanPolicy::at_level(2);
    let mut moments = Vec::new();
    for tick in 0..3000u64 {
        if tick % DECISION_TICKS == 0 {
            let seen = sim.snapshot();
            for order in policy.act(&seen) {
                sim.order(order);
            }
        }
        sim.advance(1);
        if tick % 500 == 499 {
            state.tick = tick;
            moments.push(Moment { state: state.clone(), strait: Some(sim.snapshot()) });
        }
    }
    Recording { name: "strait".into(), player_id: 0, map, moments }
}

fn collect(folder: &Path, root: &Path, scripts: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, root, scripts);
        } else if path.extension().is_some_and(|e| e == "lua") {
            let name = path.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            scripts.insert(name, std::fs::read_to_string(&path).unwrap());
        }
    }
}

fn load(dir: &Path) -> (Vec<Recording>, BTreeMap<String, String>) {
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect("lua_trial record DIR comes first");
    (serde_json::from_str(&read("battles.json")).unwrap(), serde_json::from_str(&read("scripts.json")).unwrap())
}

fn run_all(dir: &Path, out: &Path) {
    let (battles, scripts) = load(dir);
    let mut results: BTreeMap<String, Vec<Run>> = BTreeMap::new();
    for (name, source) in &scripts {
        for (i, battle) in battles.iter().enumerate() {
            for (who, allowance) in ALLOWANCES {
                if who == "open" && source != EVERY_FUNCTION {
                    continue;
                }
                results.insert(format!("{name}|{i}|{who}"), run(name, source, battle, allowance));
            }
        }
    }
    let runs = results.values().flatten();
    let (all, failed) = (runs.clone().count(), runs.clone().filter(|r| r.error.is_some()).count());
    let orders: usize = runs.map(|r| r.orders.len() + r.strait_orders.len()).sum();
    eprintln!("{all} runs, {failed} with an error, {orders} orders");
    std::fs::write(out, serde_json::to_string(&results).unwrap()).unwrap();
}

fn hostile_all(dir: &Path, out: &Path) {
    let (battles, _) = load(dir);
    let mut results = BTreeMap::new();
    for (name, source) in hostile() {
        let begun = Instant::now();
        let runs = run(&name, &source, &battles[0], ALLOWANCES[1].1);
        let ms = begun.elapsed().as_millis() / runs.len() as u128;
        let said = match &runs[0].error {
            Some(e) => e.lines().next().unwrap_or_default().chars().take(110).collect(),
            None => format!("returns {}", runs[0].returned.to_string().chars().take(90).collect::<String>()),
        };
        println!("{ms:6} ms  {name}: {said}");
        results.insert(name, runs);
    }
    std::fs::write(out, serde_json::to_string(&results).unwrap()).unwrap();
}

fn time(dir: &Path) {
    let (battles, scripts) = load(dir);
    let mut times: Vec<(f64, &str)> = scripts
        .iter()
        .map(|(name, source)| {
            let begun = Instant::now();
            let mut runs = 0;
            while runs < 200 {
                runs += run_quietly(name, source, &battles[0], ALLOWANCES[1].1);
            }
            (begun.elapsed().as_secs_f64() * 1e6 / runs as f64, name.as_str())
        })
        .collect();
    times.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("middle: {:.0} us", times[times.len() / 2].0);
    for (us, name) in times.iter().take(12) {
        println!("{us:8.0} us  {name}");
    }
}
