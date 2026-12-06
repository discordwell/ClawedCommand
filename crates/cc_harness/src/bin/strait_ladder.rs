//! Win rate per hint-ladder level over many seeds.
//!
//! Usage: strait_ladder [seeds=20] [field=value ...]
//! `field=value` overrides a `StraitConfig` field (JSON value) for tuning.
//! Level 0 is the naive player; level N adds the first N tricks of
//! `strait_policy::LADDER`.

use std::collections::BTreeMap;

use cc_core::strait::StraitConfig;
use cc_agent::strait_policy::{HumanPolicy, LADDER};

use cc_harness::strait_headless::play;
use cc_sim::strait_sim::{LossCauses, StraitLoss, StraitOutcome};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeds: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut base = serde_json::to_value(StraitConfig::default()).expect("config serializes");
    for kv in args.iter().skip(2) {
        let (k, v) = kv.split_once('=').expect("override is field=value");
        let v: serde_json::Value = serde_json::from_str(v).expect("override value is JSON");
        assert!(base.get(k).is_some(), "unknown config field {k}");
        base[k] = v;
    }
    let base: StraitConfig = serde_json::from_value(base).expect("overrides fit the config");
    println!("| Level | Adds | Wins | Win rate | Avg through (wins) | Avg through (all games) | Losses | Tankers sunk by missiles / shore fire / shaheeds |");
    println!("|---|---|---|---|---|---|---|---|");
    let results: Vec<Vec<(Option<StraitOutcome>, LossCauses, u32)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..=LADDER.len())
            .map(|level| {
                let base = base.clone();
                scope.spawn(move || {
                    (1..=seeds)
                        .map(|seed| {
                            let config = StraitConfig { seed, ..base.clone() };
                            play(config, HumanPolicy::at_level(level), 20_000)
                        })
                        .collect()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("level thread")).collect()
    });
    for (level, outcomes) in results.into_iter().enumerate() {
        let mut wins = 0;
        let mut arrived_sum = 0u32;
        let mut through_all = 0u32;
        let mut losses: BTreeMap<&str, u32> = BTreeMap::new();
        let mut sunk = LossCauses::default();
        for (outcome, causes, through) in outcomes {
            through_all += through;
            sunk.missiles += causes.missiles;
            sunk.soldiers += causes.soldiers;
            sunk.shaheeds += causes.shaheeds;
            match outcome {
                Some(StraitOutcome::Win { tankers_arrived, .. }) => {
                    wins += 1;
                    arrived_sum += tankers_arrived;
                }
                Some(StraitOutcome::Lose(StraitLoss::TankersLost { .. })) => *losses.entry("tankers").or_default() += 1,
                Some(StraitOutcome::Lose(StraitLoss::BaseDestroyed)) => *losses.entry("base").or_default() += 1,
                _ => *losses.entry("unfinished").or_default() += 1,
            }
        }
        let adds = if level == 0 { "naive".to_string() } else { format!("{:?}", LADDER[level - 1]) };
        let avg = if wins > 0 { format!("{:.1}", arrived_sum as f32 / wins as f32) } else { "-".into() };
        let loss_str: Vec<String> = losses.iter().map(|(k, v)| format!("{k} {v}")).collect();
        println!(
            "| {level} | {adds} | {wins}/{seeds} | {:.0}% | {avg} | {:.1} | {} | {} / {} / {} |",
            100.0 * wins as f32 / seeds as f32,
            through_all as f32 / seeds as f32,
            loss_str.join(", "),
            sunk.missiles,
            sunk.soldiers,
            sunk.shaheeds
        );
    }

    // Each trick on its own, to check the ladder order.
    println!();
    println!("| Naive player plus only | Wins | Avg tankers through (all games) |");
    println!("|---|---|---|");
    for trick in LADDER {
        let games: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = (1..=seeds)
                .map(|seed| {
                    let config = StraitConfig { seed, ..base.clone() };
                    scope.spawn(move || play(config, HumanPolicy::with_tricks(&[trick]), 20_000))
                })
                .collect();
            handles.into_iter().map(|h| h.join().expect("seed thread")).collect()
        });
        let wins = games.iter().filter(|(o, _, _)| matches!(o, Some(StraitOutcome::Win { .. }))).count();
        let through: u32 = games.iter().map(|(_, _, arrived)| arrived).sum();
        println!("| {trick:?} | {wins}/{seeds} | {:.1} |", through as f32 / seeds as f32);
    }
}
