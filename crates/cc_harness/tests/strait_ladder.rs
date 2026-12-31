//! The hint ladder at 30 seeds per level, as docs/design/strait_hints.md
//! records it. Slow in a debug build, so it is ignored by default:
//!
//!     cargo test -p cc_harness --test strait_ladder -- --ignored
//!
//! Run it after any change to the Strait's config, sim or policy. It fails if
//! a hint stops raising the win rate, or the table drifts from the doc.

use cc_agent::strait_policy::{HumanPolicy, LADDER, Trick};
use cc_core::strait::StraitConfig;
use cc_harness::strait_headless::play;
use cc_sim::strait_sim::StraitOutcome;

/// Wins out of 30 at levels 0..=5 (docs/design/strait_hints.md).
const DOCUMENTED: [usize; 6] = [0, 7, 8, 11, 13, 29];

#[test]
#[ignore = "plays 180 Strait games; run with --ignored"]
fn every_hint_raises_the_win_rate_at_thirty_seeds() {
    let wins: Vec<usize> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..=LADDER.len())
            .map(|level| {
                scope.spawn(move || {
                    let tricks: Vec<Trick> = LADDER[..level].concat();
                    (1..=30u64)
                        .filter(|&seed| {
                            let config = StraitConfig { seed, ..StraitConfig::default() };
                            matches!(play(config, HumanPolicy::with_tricks(&tricks), 20_000).0, Some(StraitOutcome::Win { .. }))
                        })
                        .count()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("level thread")).collect()
    });
    assert!(wins.windows(2).all(|w| w[1] > w[0]), "each hint must raise the wins: {wins:?}");
    assert_eq!(wins, DOCUMENTED, "the ladder drifted from docs/design/strait_hints.md");
}
