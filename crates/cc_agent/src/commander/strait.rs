//! The Strait for a commander: what the board shows, the orders a player's keys
//! give, and lieutenants through `ctx.strait`. It is another game than the
//! rest: drones, a shore that shoots and twelve tankers, no houses, no food.

use bevy::prelude::*;
use serde_json::{Value, json};

use cc_core::map::GameMap;
use cc_core::strait::{StraitCommand, ZeroDayState, group_bomb, group_guard, group_move, group_patrol};
use cc_core::terrain::FactionId;
use cc_sim::resources::SimClock;
use cc_sim::strait_sim::{StraitCommands, StraitConfigRes, StraitState};

use super::events::CommanderEvents;
use super::session::CommanderSession;
use crate::events::ActivationMode;
use crate::lua_runtime;
use crate::runner::{ManualScriptTriggers, PlayerScriptState};
use crate::script_context::{ComputeBudget, ScriptContext};
use crate::script_registry::ScriptRegistry;
use crate::snapshot::GameStateSnapshot;
use crate::strait_bindings::{StraitSnapshot, parse_zero_day_type, patriot_mode_string, snapshot_from_world};
use crate::tool_tier::ToolTier;

pub fn running(world: &World) -> bool {
    world.contains_resource::<StraitState>()
}

/// What an order does, as the keys on the board say it. Told with the first
/// look and not again.
const ORDERS: &str = "orders for command: launch (the tankers sail, one after the other; hold_boats keeps back those still in port), \
drone_move {drones, x, y}, drone_patrol {drones, x, y, x2, y2}, drone_bomb {drones, x, y} (a drone with bomb_ready flies there and bombs; best one drone to a target), \
drone_guard {drones} (stay over the base and take down shaheeds), airstrike {x, y} (hits after a moment, needs no drone; charges come back slowly), \
satellite {x, y} (sees there, also launchers that hide), rebuild_drone, patriots {missiles_only: true|false} (they do not come back), \
compute {drones, satellite, zero_day} (shares that add up to 1), zero_day {type: spoof|blind|hijack|brick, x?, y?} (build it, and with x, y use it). \
drones is a list of ids or \"all\". Lua: ctx.strait:drone_bomb(id, x, y) and so on, see cc://lua-api; lieutenants work here too.";

pub fn see(world: &mut World, first: bool) -> Option<Value> {
    let snap = snapshot_from_world(world)?;
    let config = world.resource::<StraitConfigRes>().0.clone();
    let state = world.resource::<StraitState>();
    let allies = state.allies_lost;
    let over = state.outcome().map(|o| o.describe(&config));
    let round = |v: f32| v.round() as i32;
    let mut out = json!({
        "map": {"width": snap.map_width, "height": snap.map_height},
        "clock": super::frontier::clock(snap.mission_tick),
        "base": {"at": [config.base_x, config.base_y], "hp": snap.base_hp},
        "convoy": {
            "in_port": snap.total_tankers - snap.tankers_spawned, "held": snap.convoy_hold, "arrived": snap.tankers_arrived,
            "sunk": snap.tankers_destroyed, "must_arrive": snap.min_tankers_win,
            "sailing": {"cols": ["x", "y", "hp"], "rows": snap.tanker_positions.iter().filter(|t| !t.arrived && !t.destroyed)
                .map(|t| json!([round(t.x), round(t.y), t.hp])).collect::<Vec<_>>()},
        },
        "drones": {"cols": ["id", "x", "y", "does", "bomb_ready"], "rows": snap.drone_positions.iter().filter(|d| d.alive)
            .map(|d| json!([d.id, round(d.x), round(d.y), d.mode, d.bomb_ready])).collect::<Vec<_>>()},
        "enemies_seen": snap.visible_enemies.iter().map(|e| json!([e.kind, round(e.x), round(e.y)])).collect::<Vec<_>>(),
        "shaheeds_flying": snap.incoming_shaheeds.iter().map(|s| json!([round(s.x), round(s.y), s.target])).collect::<Vec<_>>(),
        "missiles_flying": {"cols": ["from x", "from y", "to x", "to y"], "rows": snap.incoming_missiles.iter()
            .map(|m| json!([round(m.x), round(m.y), round(m.target_x), round(m.target_y)])).collect::<Vec<_>>()},
        "patriots": {"left": snap.patriot_count, "mode": patriot_mode_string(&snap.patriot_mode)},
        "airstrikes": snap.airstrike_charges, "drones_to_rebuild": snap.drone_rebuild_charges,
        "satellite_at": snap.satellite_focal,
        "zero_day": match snap.zero_day_slot {
            ZeroDayState::Idle => json!("none"),
            ZeroDayState::Building { exploit_type, progress, required } => json!(format!("{exploit_type:?}, {:.0}%", progress / required * 100.0)),
            ZeroDayState::Ready(kind) => json!(format!("{kind:?} is ready")),
        },
    });
    if allies > 0 {
        out["allies_lost"] = json!(allies);
    }
    if first {
        out["orders"] = json!(ORDERS);
    }
    if let Some(over) = over {
        out["over"] = json!(over);
    }
    Some(out)
}

fn ids(snap: &StraitSnapshot, order: &Value) -> Result<Vec<u32>, String> {
    let alive: Vec<u32> = snap.drone_positions.iter().filter(|d| d.alive).map(|d| d.id).collect();
    let picked: Vec<u32> = match order.get("drones").or(order.get("units")) {
        Some(Value::String(all)) if all == "all" => alive,
        Some(Value::Array(list)) => {
            list.iter().filter_map(Value::as_u64).map(|id| id as u32).filter(|id| alive.contains(id)).collect()
        }
        Some(Value::Number(one)) => one.as_u64().map(|id| id as u32).filter(|id| alive.contains(id)).into_iter().collect(),
        _ => return Err("needs 'drones': a list of ids, or \"all\"".into()),
    };
    if picked.is_empty() { Err("none of these drones fly any more".into()) } else { Ok(picked) }
}

fn place(order: &Value, x: &str, y: &str) -> Result<(i32, i32), String> {
    let n = |key: &str| order.get(key).and_then(Value::as_f64).map(|v| v.round() as i32).ok_or(format!("needs '{key}'"));
    Ok((n(x)?, n(y)?))
}

fn read(snap: &StraitSnapshot, order: &Value) -> Result<Vec<StraitCommand>, String> {
    let at = || place(order, "x", "y");
    Ok(match order.get("do").and_then(Value::as_str).unwrap_or("") {
        "launch" => vec![StraitCommand::LaunchAllBoats],
        "hold_boats" => vec![StraitCommand::HoldBoats],
        "drone_move" | "move" => group_move(&ids(snap, order)?, at()?),
        "drone_patrol" => group_patrol(&ids(snap, order)?, at()?, place(order, "x2", "y2")?),
        "drone_bomb" => group_bomb(&ids(snap, order)?, at()?),
        "drone_guard" => group_guard(&ids(snap, order)?),
        "airstrike" if snap.airstrike_charges == 0 => return Err("no airstrike is left now".into()),
        "airstrike" => at().map(|(x, y)| vec![StraitCommand::CallAirstrike { x, y }])?,
        "satellite" => at().map(|(x, y)| vec![StraitCommand::SetSatelliteFocal { x, y }])?,
        "rebuild_drone" if snap.drone_rebuild_charges == 0 => return Err("no drone can be rebuilt now".into()),
        "rebuild_drone" => vec![StraitCommand::RebuildDrone],
        "patriots" => {
            vec![StraitCommand::SetPatriotMode { missiles_only: order.get("missiles_only").and_then(Value::as_bool).unwrap_or(true) }]
        }
        "compute" => {
            let share = |key: &str| order.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            vec![StraitCommand::AllocateCompute(cc_core::strait::ComputeAllocation {
                drone_vision: share("drones"),
                satellite: share("satellite"),
                zero_day: share("zero_day"),
            })]
        }
        "zero_day" => {
            let kind = order.get("type").and_then(Value::as_str).and_then(parse_zero_day_type).ok_or("type: spoof, blind, hijack or brick")?;
            match at() {
                Ok((target_x, target_y)) => vec![StraitCommand::DeployZeroDay { exploit_type: kind, target_x, target_y }],
                Err(_) => vec![StraitCommand::BuildZeroDay(kind)],
            }
        }
        other => return Err(format!("'{other}' is no order here. {ORDERS}")),
    })
}

/// The orders of one `command`, and what was wrong with the others.
pub fn take_orders(world: &mut World, orders: &[Value]) -> (usize, Vec<Value>) {
    let Some(snap) = snapshot_from_world(world) else { return (0, Vec::new()) };
    let (mut go, mut errors) = (Vec::new(), Vec::new());
    for (i, order) in orders.iter().enumerate() {
        match read(&snap, order) {
            Ok(commands) => go.extend(commands),
            Err(why) => errors.push(json!({"order": i, "error": why})),
        }
    }
    let n = go.len();
    world.resource_mut::<StraitCommands>().0.extend(go);
    (n, errors)
}

/// Run a chunk with `ctx.strait`; what it ordered, and what it returned.
pub fn run_lua(
    world: &mut World,
    name: &str,
    lua: &str,
    budget: u32,
    instructions: u32,
) -> Result<(Vec<StraitCommand>, Value), String> {
    let snap = snapshot_from_world(world).ok_or("the Strait is over")?;
    let player = world.resource::<CommanderSession>().player_id;
    let field = GameStateSnapshot {
        tick: snap.mission_tick,
        map_width: snap.map_width,
        map_height: snap.map_height,
        player_id: player,
        my_units: Vec::new(),
        enemy_units: Vec::new(),
        my_buildings: Vec::new(),
        enemy_buildings: Vec::new(),
        resource_deposits: Vec::new(),
        my_resources: Default::default(),
    };
    let map = GameMap::new(snap.map_width, snap.map_height);
    let blackboard = world
        .get_resource::<PlayerScriptState>()
        .and_then(|s| s.blackboards.get(&player).cloned())
        .unwrap_or_default();
    let mut ctx = ScriptContext::new_with_blackboard(&field, &map, player, FactionId::for_player(player), blackboard)
        .with_strait_snapshot(snap);
    ctx.budget = ComputeBudget::new(budget);
    let (_, value) = lua_runtime::run_script(name, lua, &mut ctx, ToolTier::Advanced, instructions)
        .map_err(|e| format!("{e}. The ctx.strait API is in resource cc://lua-api."))?;
    let orders = std::mem::take(&mut ctx.strait_commands);
    let blackboard = ctx.take_blackboard();
    if let Some(mut state) = world.get_resource_mut::<PlayerScriptState>() {
        state.blackboards.insert(player, blackboard);
    }
    Ok((orders, value))
}

/// The lieutenants in the Strait, where there are none of the units and houses
/// that the other runner looks at.
pub fn strait_lieutenants_system(world: &mut World) {
    if !running(world) || world.resource::<StraitState>().mission_complete {
        return;
    }
    let player = world.resource::<CommanderSession>().player_id;
    let wanted = world.get_resource_mut::<ManualScriptTriggers>().map(|mut t| std::mem::take(&mut t.triggered)).unwrap_or_default();
    let mut due = Vec::new();
    for script in world.resource_mut::<ScriptRegistry>().scripts.iter_mut().filter(|s| s.player_id == player && s.enabled) {
        script.ticks_since_last_run += 1;
        let its_turn = script.activation_mode != ActivationMode::Manual
            && script.listens_for("on_tick")
            && script.ticks_since_last_run >= script.tick_interval;
        if its_turn || wanted.contains(&script.name) {
            script.ticks_since_last_run = 0;
            let (budget, instructions) = (script.budget.unwrap_or(500), script.instruction_limit.unwrap_or(lua_runtime::INSTRUCTION_LIMIT));
            due.push((script.name.clone(), script.source.clone(), budget, instructions));
        }
    }
    for (name, source, budget, instructions) in due {
        match run_lua(world, &name, &source, budget, instructions) {
            Ok((orders, _)) => world.resource_mut::<StraitCommands>().0.extend(orders),
            Err(why) => {
                let tick = world.get_resource::<SimClock>().map_or(0, |c| c.tick);
                world.resource_mut::<CommanderEvents>().push(tick, "script_error", json!({"script": name, "error": why}));
            }
        }
    }
}

/// What happened on the board since the last look, as events.
#[derive(Resource, Default)]
struct Watched {
    sunk: u32,
    arrived: u32,
    drones: u32,
    base_hp: u32,
    missiles: bool,
    over: bool,
    begun: bool,
}

pub fn strait_watch_system(world: &mut World) {
    let Some(state) = world.get_resource::<StraitState>() else {
        world.remove_resource::<Watched>();
        return;
    };
    let now = Watched {
        sunk: state.tankers_destroyed,
        arrived: state.tankers_arrived,
        drones: state.drones_alive,
        base_hp: state.base_hp,
        missiles: false,
        over: state.mission_complete,
        begun: true,
    };
    let outcome = state.outcome();
    let text = outcome.as_ref().map(|o| o.describe(&world.resource::<StraitConfigRes>().0));
    let won = matches!(outcome, Some(cc_sim::strait_sim::StraitOutcome::Win { .. }));
    let flying = world.query::<&cc_sim::strait_sim::StraitMissile>().iter(world).next().is_some();
    let now = Watched { missiles: flying, ..now };
    let tick = world.get_resource::<SimClock>().map_or(0, |c| c.tick);
    let before = world.remove_resource::<Watched>().unwrap_or_default();
    if before.begun {
        let mut log = world.resource_mut::<CommanderEvents>();
        let mut tell = |happened: bool, kind: &str, data: Value| {
            if happened {
                log.push(tick, kind, data);
            }
        };
        tell(now.sunk > before.sunk, "tanker_sunk", json!({"sunk": now.sunk}));
        tell(now.arrived > before.arrived, "tanker_arrived", json!({"arrived": now.arrived}));
        tell(now.drones < before.drones, "drone_lost", json!({"left": now.drones}));
        tell(now.base_hp < before.base_hp, "base_hit", json!({"hp": now.base_hp}));
        tell(now.missiles && !before.missiles, "missile_launched", json!({}));
        tell(now.over && !before.over, "mission_over", json!({"result": if won { "victory" } else { "defeat" }, "reason": text}));
    }
    world.insert_resource(now);
}
