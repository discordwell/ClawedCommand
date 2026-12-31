//! Win rate per hint-ladder level over many seeds.
//!
//! Usage: strait_ladder [seeds=20] [ladder=A+B,C,...] [field=value ...]
//! `field=value` overrides a `StraitConfig` field (JSON value) for tuning.
//! `ladder=` tries another hint order: hints separated by commas, the tricks
//! of one hint joined by `+` (names as in `strait_policy::Trick`).
//! Level 0 is the naive player; level N adds the first N hints of the ladder
//! (`strait_policy::LADDER` unless `ladder=` is given).

use std::collections::BTreeMap;

use cc_core::strait::StraitConfig;
use cc_agent::strait_policy::{HumanPolicy, LADDER, Trick};

use cc_harness::strait_headless::play;
use cc_sim::strait_sim::{LossCauses, StraitLoss, StraitOutcome};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeds: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut base = serde_json::to_value(StraitConfig::default()).expect("config serializes");
    let mut ladder: Vec<Vec<Trick>> = LADDER.iter().map(|h| h.to_vec()).collect();
    for kv in args.iter().skip(2) {
        let (k, v) = kv.split_once('=').expect("override is field=value");
        if k == "ladder" {
            ladder = v
                .split(',')
                .map(|hint| hint.split('+').map(|n| Trick::parse(n).unwrap_or_else(|| panic!("unknown trick {n}"))).collect())
                .collect();
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(v).expect("override value is JSON");
        assert!(base.get(k).is_some(), "unknown config field {k}");
        base[k] = v;
    }
    let base: StraitConfig = serde_json::from_value(base).expect("overrides fit the config");
    println!("| Level | Adds | Wins | Win rate | Avg through (wins) | Avg through (all games) | Losses | Tankers sunk by missiles / shore fire / shaheeds |");
    println!("|---|---|---|---|---|---|---|---|");
    let results: Vec<Vec<(Option<StraitOutcome>, LossCauses, u32)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..=ladder.len())
            .map(|level| {
                let base = base.clone();
                let tricks: Vec<Trick> = ladder[..level].concat();
                scope.spawn(move || {
                    (1..=seeds)
                        .map(|seed| {
                            let config = StraitConfig { seed, ..base.clone() };
                            play(config, HumanPolicy::with_tricks(&tricks), 20_000)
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
        let adds = if level == 0 {
            "naive".to_string()
        } else {
            ladder[level - 1].iter().map(|t| format!("{t:?}")).collect::<Vec<_>>().join(" + ")
        };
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

    if std::env::var_os("LADDER_SINGLES").is_none() {
        return;
    }
    // Each hint on its own, to check the ladder order.
    println!();
    println!("| Naive player plus only | Wins | Avg tankers through (all games) |");
    println!("|---|---|---|");
    for hint in &ladder {
        let games: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = (1..=seeds)
                .map(|seed| {
                    let config = StraitConfig { seed, ..base.clone() };
                    scope.spawn(move || play(config, HumanPolicy::with_tricks(hint), 20_000))
                })
                .collect();
            handles.into_iter().map(|h| h.join().expect("seed thread")).collect()
        });
        let wins = games.iter().filter(|(o, _, _)| matches!(o, Some(StraitOutcome::Win { .. }))).count();
        let through: u32 = games.iter().map(|(_, _, arrived)| arrived).sum();
        println!("| {hint:?} | {wins}/{seeds} | {:.1} |", through as f32 / seeds as f32);
    }
}
