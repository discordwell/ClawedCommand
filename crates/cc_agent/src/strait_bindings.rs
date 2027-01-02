//! Lua bindings for the Strait dream sequence (DEFCON-style drone warfare).
//!
//! Provides the `ctx.strait:` table with drone patrol, satellite scan,
//! compute allocation, zero-day, and tanker status queries.
//!
//! These bindings are registered conditionally when the current mission
//! is a Strait dream sequence.

use bevy::prelude::*;
use cc_core::strait::{ComputeAllocation, DroneMode, MissileState, PatriotMode, ShaheedTarget, ZeroDayState, ZeroDayType};
use serde::{Deserialize, Serialize};
use cc_sim::strait_sim::{
    AlliedDrone, StraitAaDrone, StraitConfigRes, StraitDrone, StraitLauncher, StraitMissile, StraitPos,
    StraitShaheed, StraitSoldier, StraitState, StraitTanker, StraitVision,
};

/// Strait-specific state snapshot passed into Lua closures.
/// Captures the current state at the time of script execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StraitSnapshot {
    // -- Map --
    pub map_width: u32,
    pub map_height: u32,

    // -- Compute flow --
    pub allocation: ComputeAllocation,
    pub satellite_focal: Option<(i32, i32)>,

    // -- Logistics charges --
    pub airstrike_charges: u32,
    pub airstrike_max_charges: u32,
    pub drone_rebuild_charges: u32,
    pub drone_rebuild_max_charges: u32,

    // -- Patriots + base --
    pub patriot_count: u32,
    pub patriot_mode: PatriotMode,
    pub base_hp: u32,

    // -- Convoy --
    pub convoy_hold: bool,
    pub tankers_arrived: u32,
    pub tankers_destroyed: u32,
    pub tankers_spawned: u32,
    pub total_tankers: u32,
    pub min_tankers_win: u32,
    pub max_tankers_lost: u32,

    // -- Drones --
    pub drones_alive: u32,
    pub drone_positions: Vec<DroneInfo>,

    // -- Zero-day --
    pub zero_day_slot: ZeroDayState,

    // -- Mission --
    pub mission_tick: u64,
    pub mission_complete: bool,

    // -- Enemies --
    pub tanker_positions: Vec<TankerInfo>,
    pub visible_enemies: Vec<EnemyInfo>,
    pub incoming_shaheeds: Vec<ShaheedInfo>,
    pub incoming_missiles: Vec<MissileInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DroneInfo {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub alive: bool,
    pub mode: String,
    pub flare_cooldown: u32,
    pub bomb_ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TankerInfo {
    pub index: u32,
    pub x: f32,
    pub y: f32,
    pub hp: u32,
    pub arrived: bool,
    pub destroyed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyInfo {
    pub kind: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaheedInfo {
    pub entity_id: u32,
    pub x: f32,
    pub y: f32,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissileInfo {
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub progress: f32,
}

/// Orders from Lua; the same type every other input source uses.
pub use cc_core::strait::StraitCommand;

/// Snapshot the running strait sim for a script. Ground enemies appear only
/// where the player has vision, the same rule the client draws by; hidden
/// launchers show only under the satellite. Missiles and flying shaheeds are
/// radar tracks and always appear. `None` when no strait sim is running.
pub fn snapshot_from_world(world: &mut World) -> Option<StraitSnapshot> {
    let config = world.get_resource::<StraitConfigRes>()?.0.clone();

    let drone_positions = world
        .query_filtered::<(&StraitDrone, &StraitPos), Without<AlliedDrone>>()
        .iter(world)
        .map(|(d, p)| DroneInfo {
            id: d.drone_id,
            x: p.x,
            y: p.y,
            alive: d.alive,
            mode: drone_mode_string(&d.mode).to_string(),
            flare_cooldown: d.flare_cooldown,
            bomb_ready: d.bomb_ready,
        })
        .collect();

    let tanker_positions = world
        .query::<(&StraitTanker, &StraitPos)>()
        .iter(world)
        .map(|(t, p)| TankerInfo {
            index: t.tanker_index,
            x: p.x,
            y: p.y,
            hp: t.hp,
            arrived: t.arrived,
            destroyed: t.destroyed,
        })
        .collect();

    let vision = world.resource::<StraitVision>().clone();
    let mut visible_enemies = Vec::new();
    for (l, p) in world.query::<(&StraitLauncher, &StraitPos)>().iter(world) {
        let hidden = l.phase == cc_core::strait::LauncherPhase::Hidden;
        if vision.sees(p, hidden) {
            let kind = if hidden { "launcher_hidden" } else { "launcher" };
            visible_enemies.push(EnemyInfo { kind: kind.into(), x: p.x, y: p.y });
        }
    }
    for (aa, p) in world.query::<(&StraitAaDrone, &StraitPos)>().iter(world) {
        if aa.alive && vision.sees(p, false) {
            visible_enemies.push(EnemyInfo { kind: "aa".into(), x: p.x, y: p.y });
        }
    }
    for (_, p) in world.query::<(&StraitSoldier, &StraitPos)>().iter(world) {
        if vision.sees(p, false) {
            visible_enemies.push(EnemyInfo { kind: "soldier".into(), x: p.x, y: p.y });
        }
    }

    let incoming_shaheeds = world
        .query::<(&StraitShaheed, &StraitPos)>()
        .iter(world)
        .filter(|(s, p)| s.alive && (s.launch_delay == 0 || vision.sees(p, false)))
        .map(|(s, p)| ShaheedInfo {
            entity_id: s.entity_id,
            x: p.x,
            y: p.y,
            target: match s.target {
                ShaheedTarget::Base => "base".to_string(),
                ShaheedTarget::Ship(idx) => format!("ship_{idx}"),
            },
        })
        .collect();

    let incoming_missiles = world
        .query::<(&StraitMissile, &StraitPos)>()
        .iter(world)
        .filter_map(|(m, p)| match m.state {
            MissileState::InFlight { target_x, target_y, progress, .. } => {
                Some(MissileInfo { x: p.x, y: p.y, target_x, target_y, progress })
            }
            _ => None,
        })
        .collect();

    let s = world.resource::<StraitState>();
    Some(StraitSnapshot {
        map_width: config.map_width,
        map_height: config.map_height,
        allocation: s.allocation,
        satellite_focal: s.satellite_focal,
        airstrike_charges: s.airstrike_charges,
        airstrike_max_charges: config.airstrike_max_charges,
        drone_rebuild_charges: s.drone_rebuild_charges,
        drone_rebuild_max_charges: config.drone_rebuild_max_charges,
        patriot_count: s.patriot_count,
        patriot_mode: s.patriot_mode,
        base_hp: s.base_hp,
        convoy_hold: s.convoy_hold,
        tankers_arrived: s.tankers_arrived,
        tankers_destroyed: s.tankers_destroyed,
        tankers_spawned: s.tankers_spawned,
        total_tankers: config.total_tankers,
        min_tankers_win: config.min_tankers_win,
        max_tankers_lost: config.max_tankers_lost(),
        drones_alive: s.drones_alive,
        drone_positions,
        zero_day_slot: s.zero_day_slot,
        mission_tick: s.mission_tick,
        mission_complete: s.mission_complete,
        tanker_positions,
        visible_enemies,
        incoming_shaheeds,
        incoming_missiles,
    })
}

/// Parse a zero-day type from a string.
pub fn parse_zero_day_type(s: &str) -> Option<ZeroDayType> {
    match s.to_lowercase().as_str() {
        "spoof" => Some(ZeroDayType::Spoof),
        "blind" => Some(ZeroDayType::Blind),
        "hijack" => Some(ZeroDayType::Hijack),
        "brick" => Some(ZeroDayType::Brick),
        _ => None,
    }
}

/// Format a zero-day state for Lua.
pub fn zero_day_state_string(state: &ZeroDayState) -> &'static str {
    match state {
        ZeroDayState::Idle => "idle",
        ZeroDayState::Building { .. } => "building",
        ZeroDayState::Ready(_) => "ready",
    }
}

/// Format a drone mode for Lua.
pub fn drone_mode_string(mode: &DroneMode) -> &'static str {
    match mode {
        DroneMode::Patrol => "patrol",
        DroneMode::MoveTo { .. } => "move_to",
        DroneMode::BombTarget { .. } => "bomb_target",
        DroneMode::GuardBase => "guard_base",
    }
}

/// Format a patriot mode for Lua.
pub fn patriot_mode_string(mode: &PatriotMode) -> &'static str {
    match mode {
        PatriotMode::Auto => "auto",
        PatriotMode::MissilesOnly => "missiles_only",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_zero_day_types() {
        assert_eq!(parse_zero_day_type("spoof"), Some(ZeroDayType::Spoof));
        assert_eq!(parse_zero_day_type("BLIND"), Some(ZeroDayType::Blind));
        assert_eq!(parse_zero_day_type("Hijack"), Some(ZeroDayType::Hijack));
        assert_eq!(parse_zero_day_type("brick"), Some(ZeroDayType::Brick));
        assert_eq!(parse_zero_day_type("unknown"), None);
    }

    #[test]
    fn zero_day_state_strings() {
        assert_eq!(zero_day_state_string(&ZeroDayState::Idle), "idle");
        assert_eq!(
            zero_day_state_string(&ZeroDayState::Building {
                exploit_type: ZeroDayType::Spoof,
                progress: 50.0,
                required: 80.0,
            }),
            "building"
        );
        assert_eq!(
            zero_day_state_string(&ZeroDayState::Ready(ZeroDayType::Brick)),
            "ready"
        );
    }

    #[test]
    fn drone_mode_strings() {
        assert_eq!(drone_mode_string(&DroneMode::Patrol), "patrol");
        assert_eq!(drone_mode_string(&DroneMode::GuardBase), "guard_base");
        assert_eq!(drone_mode_string(&DroneMode::BombTarget { x: 1.0, y: 2.0 }), "bomb_target");
    }

    #[test]
    fn strait_snapshot_captures_v2_state() {
        let snapshot = StraitSnapshot {
            map_width: 300,
            map_height: 60,
            allocation: ComputeAllocation::default(),
            satellite_focal: None,
            airstrike_charges: 2,
            airstrike_max_charges: 3,
            drone_rebuild_charges: 1,
            drone_rebuild_max_charges: 2,
            patriot_count: 18,
            patriot_mode: PatriotMode::Auto,
            base_hp: 10,
            convoy_hold: true,
            tankers_arrived: 0,
            tankers_destroyed: 0,
            tankers_spawned: 0,
            total_tankers: 12,
            min_tankers_win: 8,
            max_tankers_lost: 5,
            drones_alive: 16,
            drone_positions: vec![DroneInfo {
                id: 0, x: 10.0, y: 8.0, alive: true,
                mode: "patrol".into(), flare_cooldown: 0, bomb_ready: true,
            }],
            zero_day_slot: ZeroDayState::Idle,
            mission_tick: 500,
            mission_complete: false,
            tanker_positions: vec![],
            visible_enemies: vec![],
            incoming_shaheeds: vec![],
            incoming_missiles: vec![],
        };

        assert_eq!(snapshot.drone_positions.len(), 1);
        assert_eq!(snapshot.patriot_count, 18);
        assert!(snapshot.convoy_hold);
    }
}
