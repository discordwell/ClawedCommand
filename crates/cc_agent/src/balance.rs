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
/// most seeds replayed the same game. So the seed also picks the map
/// layout and offsets each player's script timing.
pub fn league_config(seed: u64) -> ArenaConfig {
    let templates = [MapTemplate::Valley, MapTemplate::Crossroads];
    ArenaConfig {
        seed,
        map_template: templates[(seed % templates.len() as u64) as usize],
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

/// Play one league match between two strategies on `seed`'s map.
pub fn play_league_match(p0: &Strategy, p1: &Strategy, seed: u64, max_ticks: u64) -> ArenaResult {
    run_arena_match(&ArenaConfig {
        max_ticks,
        bots: [
            bot(0, p0.faction, p0.profile.clone()),
            bot(1, p1.faction, p1.profile.clone()),
        ],
        scripts: [p0.scripts.clone(), p1.scripts.clone()],
        ..league_config(seed)
    })
}
