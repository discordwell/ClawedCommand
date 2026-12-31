//! ClawedCommand headless MCP server: a sim with no window, served over stdio.
//!
//!   cc_harness [--profile frontier|local] [--skirmish]
//!
//! The sim waits for the commander (`time(advance)`) until it asks for
//! real time with `time(realtime)`.

use cc_agent::commander::Profile;
use cc_agent::commander::mcp::serve_stdio;
use cc_harness::headless::HeadlessSim;
use cc_harness::host::{HeadlessHost, skirmish};

fn main() {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let profile = args
        .iter()
        .position(|a| a == "--profile")
        .and_then(|i| args.get(i + 1))
        .map(|p| p.parse::<Profile>())
        .unwrap_or(Ok(Profile::Frontier))
        .unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(2);
        });

    let host = HeadlessHost::new(HeadlessSim::new(64, 64));
    if args.iter().any(|a| a == "--skirmish") {
        host.with_sim(skirmish);
    }
    host.start_clock();
    if let Err(e) = serve_stdio(&host.commander(profile)) {
        eprintln!("stdio: {e}");
    }
}
