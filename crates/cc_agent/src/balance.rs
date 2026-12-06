//! Strong-strategy balance measurement: strategies (the FSM lieutenant plus
//! the shared plan and micro scripts in training/arena/strong/) and the match
//! setup the `balance` binary and the balance guard test share.

use std::path::{Path, PathBuf};

use cc_core::components::{Faction, UnitKind};
use cc_core::map_gen::MapTemplate;
use cc_sim::ai::fsm::{AiDifficulty, AiPersonalityProfile, faction_personality};

use crate::arena::{ArenaConfig, ArenaResult, BotConfig, ScriptSource, run_arena_match};

pub fn faction(name: &str) -> Faction {
    Faction::from_faction_str(name).unwrap_or_else(|| panic!("unknown faction '{name}'"))
}

/// The shared plan and micro scripts every strong strategy runs under.
pub fn strong_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/arena/strong")
}

/// A strategy: the FSM lieutenant (economy, building, production by the
/// profile's unit mix) plus, unless bare, a strategy script that sets the
/// shared plan's knobs, the plan, and the micro.
#[derive(Clone)]
pub struct Strategy {
    pub name: String,
    pub faction: Faction,
    pub profile: AiPersonalityProfile,
    pub scripts: Option<Vec<ScriptSource>>,
}

impl Strategy {
    /// `path/to/strategy.lua`, or `fsm:<faction>` for the bare FSM.
    pub fn load(spec: &str) -> Self {
        if let Some(f) = spec.strip_prefix("fsm:") {
            let faction = faction(f);
            return Self {
                name: format!("fsm/{}", faction.as_str()),
                faction,
                profile: faction_personality(faction),
                scripts: None,
            };
        }
        let path = PathBuf::from(spec);
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let tag = |key: &str| {
            source.lines().find_map(|l| {
                l.trim()
                    .strip_prefix("--")
                    .map(str::trim)
                    .and_then(|l| l.strip_prefix(&format!("@{key}:")))
                    .map(|v| v.trim().to_string())
            })
        };
        let faction = faction(&tag("faction").expect("strategy needs -- @faction:"));
        let mut profile = faction_personality(faction);
        // The FSM leaves BuildUp at half this army size and only builds
        // tech in MidGame, so the threshold paces its tech. The plan
        // script overrides its attack orders for every free unit.
        profile.attack_threshold = tag("attack_at").map_or(16, |v| v.parse().expect("attack_at"));
        profile.chaos_factor = 0;
        if let Some(mix) = tag("mix") {
            profile.unit_preferences = mix
                .split(',')
                .map(|part| {
                    let (kind, weight) = part.trim().split_once(':').expect("Kind:weight");
                    let kind: UnitKind = kind.trim().parse().expect("unit kind");
                    (kind, weight.trim().parse().expect("weight"))
                })
                .collect();
        }
        if let Some(w) = tag("workers") {
            profile.target_workers = w.parse().expect("workers");
        }
        let stem = path.file_stem().unwrap().to_string_lossy();
        let dir = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|d| d.to_string_lossy().to_string())
            .unwrap_or_default();
        Self {
            name: format!("{dir}/{stem}"),
            faction,
            profile,
            scripts: Some(vec![
                ScriptSource::File(path),
                ScriptSource::File(strong_dir().join("plan.lua")),
                ScriptSource::File(strong_dir().join("micro.lua")),
            ]),
        }
    }
}

/// The sim is deterministic, so a seed only matters through what it
/// changes. Map noise alone rarely reaches the bases or the lanes, and
/// most seeds replayed the same game. So the seed also offsets each
/// player's script timing, which makes nearly every game distinct.
///
/// Leagues play Valley, the layout skirmish uses. Crossroads is a check
/// only: it gives player 0 about two thirds of decided games, and the
/// client never generates it.
pub fn league_config(seed: u64, map: MapTemplate) -> ArenaConfig {
    ArenaConfig {
        seed,
        map_template: map,
        script_phase: script_phase(seed),
        ..Default::default()
    }
}

/// Each player's head start on its script tick counters, from the seed.
pub fn script_phase(seed: u64) -> [u32; 2] {
    // splitmix64
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    [(z % 10) as u32, ((z >> 16) % 10) as u32]
}

pub fn bot(player_id: u8, faction: Faction, profile: AiPersonalityProfile) -> BotConfig {
    BotConfig {
        player_id,
        difficulty: AiDifficulty::Medium,
        profile,
        faction,
    }
}

/// Play one league match between two strategies on `seed`'s `map`.
pub fn play_league_match(
    p0: &Strategy,
    p1: &Strategy,
    seed: u64,
    map: MapTemplate,
    max_ticks: u64,
) -> ArenaResult {
    run_arena_match(&ArenaConfig {
        max_ticks,
        bots: [
            bot(0, p0.faction, p0.profile.clone()),
            bot(1, p1.faction, p1.profile.clone()),
        ],
        scripts: [p0.scripts.clone(), p1.scripts.clone()],
        ..league_config(seed, map)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_sim::harness::MatchOutcome;

    /// Mean score of each entrant against each other entrant over `seeds`,
    /// both sides: `scores[a][b]`.
    fn mini_league(entrants: &[Strategy], seeds: &[u64], max_ticks: u64) -> Vec<Vec<f64>> {
        let mut jobs = Vec::new();
        for a in 0..entrants.len() {
            for b in (a + 1)..entrants.len() {
                for &seed in seeds {
                    jobs.push((a, b, seed, true));
                    jobs.push((a, b, seed, false));
                }
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(a, b, seed, a_is_p0)) = jobs.get(i) else {
                            break;
                        };
                        let (p0, p1) = if a_is_p0 { (a, b) } else { (b, a) };
                        let result = play_league_match(
                            &entrants[p0],
                            &entrants[p1],
                            seed,
                            MapTemplate::Valley,
                            max_ticks,
                        );
                        let a_player = if a_is_p0 { 0 } else { 1 };
                        let a_score = match result.outcome {
                            MatchOutcome::Victory { winner, .. } if winner == a_player => 1.0,
                            MatchOutcome::Victory { .. } => 0.0,
                            _ => 0.5,
                        };
                        results.lock().unwrap().push((a, b, a_score));
                    }
                });
            }
        });
        let n = entrants.len();
        let mut sum = vec![vec![0.0; n]; n];
        let mut games = vec![vec![0u32; n]; n];
        for (a, b, s) in results.into_inner().unwrap() {
            sum[a][b] += s;
            sum[b][a] += 1.0 - s;
            games[a][b] += 1;
            games[b][a] += 1;
        }
        (0..n)
            .map(|a| {
                (0..n)
                    .map(|b| sum[a][b] / games[a][b].max(1) as f64)
                    .collect()
            })
            .collect()
    }

    /// Before the December 2026 pass the Clawed won about 0.95 of their
    /// games against every other faction on the skirmish map, and
    /// clawed/ranged had a winning record against every other strategy.
    /// Either coming back is a balance bug.
    #[test]
    fn no_faction_or_strategy_dominates() {
        let strategies = [
            "clawed/ranged.lua",
            "clawed/swarm.lua",
            "catgpt/hold.lua",
            "seekers/hold.lua",
            "murder/hold.lua",
            "llama/timing.lua",
        ];
        let entrants: Vec<Strategy> = strategies
            .iter()
            .map(|s| Strategy::load(strong_dir().join(s).to_str().unwrap()))
            .collect();
        let scores = mini_league(&entrants, &[1, 2], 6000);
        for (e, row) in entrants.iter().zip(&scores) {
            let row: Vec<String> = row.iter().map(|s| format!("{s:.2}")).collect();
            println!("{:<16} {row:?}", e.name);
        }

        let mut faction: std::collections::BTreeMap<&str, (f64, u32)> = Default::default();
        for (a, row) in scores.iter().enumerate() {
            for (b, &s) in row.iter().enumerate() {
                if entrants[a].faction != entrants[b].faction {
                    let f = faction.entry(entrants[a].faction.as_str()).or_default();
                    f.0 += s;
                    f.1 += 1;
                }
            }
        }
        for (f, (sum, n)) in faction {
            let mean = sum / n as f64;
            println!("{f} {mean:.2}");
            assert!(
                mean <= 0.8,
                "{f} scores {mean:.2} against the other factions"
            );
        }

        for (a, row) in scores.iter().enumerate() {
            let beats_all = row.iter().enumerate().all(|(b, &s)| b == a || s > 0.5);
            assert!(
                !beats_all,
                "{} has a winning record against every other entrant",
                entrants[a].name
            );
        }
    }
}
