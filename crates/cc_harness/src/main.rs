//! ClawedCommand without a window, for a commander over MCP.
//!
//!   cc_harness [--profile frontier|local]                 an empty field, and `sandbox` to set up fights
//!   cc_harness --skirmish [MAP] [--as cats] [--against mice] [--level easy|normal|hard]
//!   cc_harness --mission ID
//!   cc_harness --strait [SEED]
//!
//! MAP is ford, terraces or woods. A skirmish or a mission is the game's own and runs in real time
//! from the first call on, without waiting for the commander. `--log FILE` keeps a diary of it.
//! In the empty field the sim waits for the commander (`time(advance)`) until it asks for real time.
//!
//! It speaks on stdio, or with `--port N` over HTTP at 127.0.0.1 (token: `CC_MCP_TOKEN`). Then it ends
//! a little after the battle does. Once a file named like the diary with `.left` exists, nobody commands
//! any more, and what still stands fights it out at full speed.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use cc_agent::commander::Profile;
use cc_agent::commander::serve::{new_token, serve_http, serve_stdio};
use cc_harness::battle::{Diary, Written, faction, level, open_mission, open_skirmish};
use cc_harness::headless::HeadlessSim;
use cc_harness::host::HeadlessHost;
use cc_sim::record::Setup;

/// So long a commander has after the end, to see it.
const AFTER_THE_END: Duration = Duration::from_secs(40);
/// A battle nobody commands any more may go on for so many ticks.
const LONGEST: u64 = 18_000;

fn run(args: &[String]) -> Result<(), String> {
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str);
    let profile = value("--profile").map_or(Ok(Profile::Frontier), str::parse)?;
    let diary = value("--log").map(Diary::new).transpose().map_err(|e| e.to_string())?;
    let host = if args.iter().any(|a| a == "--skirmish") {
        let map = value("--skirmish").filter(|m| !m.starts_with("--")).unwrap_or("ford");
        let setup = Setup {
            map: map.into(),
            mine: faction(value("--as").unwrap_or("cats"))?,
            enemy: faction(value("--against").unwrap_or("mice"))?,
            level: level(value("--level").unwrap_or("easy"))?,
        };
        if let Some(diary) = &diary {
            diary.line("battle", serde_json::json!({"setup": setup}));
        }
        HeadlessHost::battle(open_skirmish(&setup)?, diary)
    } else if args.iter().any(|a| a == "--strait") {
        let seed = value("--strait").and_then(|n| n.parse().ok()).unwrap_or(1);
        HeadlessHost::battle(HeadlessSim::of_the_strait(seed), diary)
    } else if let Some(id) = value("--mission") {
        HeadlessHost::battle(open_mission(id)?, diary)
    } else {
        HeadlessHost::new(HeadlessSim::new(64, 64))
    };
    let commander = host.commander(profile);
    // Lieutenants that stand ready, and nobody above them: how good are they alone?
    if let Some(names) = value("--alone") {
        for name in names.split(',') {
            commander.call("install_script", &serde_json::json!({"name": name, "ready": name}));
            // `--from FOLDER`: the texts as they are there, to try a change without building anew.
            let Some(folder) = value("--from") else { continue };
            let now = commander.call("list_scripts", &serde_json::json!({"name": name})).first_json().unwrap_or_default();
            let head: Vec<&str> = now["source"].as_str().unwrap_or("").lines().take(4).collect();
            let body = std::fs::read_to_string(format!("{folder}/{name}.lua")).map_err(|e| e.to_string())?;
            let lua = format!("{}\n{body}", head.join("\n"));
            let out = commander.call("install_script", &serde_json::json!({"name": name, "lua": lua, "every": now["every"]}));
            if out.is_error {
                return Err(format!("{out:?}"));
            }
        }
        let flags = value("--flags").unwrap_or("").replace(';', " ");
        commander.call("command", &serde_json::json!({"lua": flags}));
        let size = |flag: &str, default: usize| value(flag).and_then(|n| n.parse().ok()).unwrap_or(default);
        return fight_alone(&host, &commander, size("--goes-with", 22), size("--comes-home-with", 9));
    }
    host.start_clock();
    let Some(port) = value("--port") else {
        return serve_stdio(&commander).map_err(|e| format!("stdio: {e}"));
    };
    let port = port.parse().map_err(|_| format!("--port {port}: not a port"))?;
    let token = std::env::var("CC_MCP_TOKEN").unwrap_or_else(|_| new_token());
    let at = serve_http(commander, port, token).map_err(|e| e.to_string())?;
    println!("{}  token {}", at.url, at.token);
    let left = value("--log").map(|log| PathBuf::from(format!("{log}.left")));
    let mut ended: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let gone = left.as_ref().is_some_and(|file| file.exists());
        if gone {
            host.hurry();
        }
        if host.is_over() && ended.get_or_insert_with(Instant::now).elapsed() > AFTER_THE_END
            || gone && (host.is_over() || host.with_sim(|s| s.tick()) > LONGEST)
        {
            return Ok(());
        }
    }
}

/// The captain goes at the enemy whenever it has so many, and comes home to gather again.
/// `--flags "ctx:blackboard_set('towers', 2)"` sets what they follow.
fn fight_alone(
    host: &HeadlessHost,
    commander: &cc_agent::commander::Commander,
    many: usize,
    few: usize,
) -> Result<(), String> {
    let mut mode = "";
    let mut written = Written::default();
    while host.with_sim(|s| s.tick()) < LONGEST {
        host.with_sim(|s| (0..20).for_each(|_| host.tick(s, &mut written)));
        let seen = commander.call("observe", &serde_json::json!({})).first_json().unwrap_or_default();
        if let Some(over) = seen["over"].as_str() {
            println!("{over} at {}", seen["time"]["clock"]);
            return Ok(());
        }
        let army = seen["units"]["rows"].as_array().map_or(0, |rows| rows.iter().filter(|r| r[5] != "gathering").count());
        let next = if army >= many { "attack" } else if army <= few { "defend" } else { mode };
        if next != mode && !next.is_empty() {
            mode = next;
            let lua = format!("ctx:blackboard_set('mode', '{mode}')");
            commander.call("command", &serde_json::json!({"lua": lua}));
        }
    }
    println!("nobody won");
    Ok(())
}

fn main() {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(2);
    }
}
