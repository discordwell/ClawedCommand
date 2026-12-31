//! The frontier profile: about a dozen broad tools for a strong model.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use serde_json::{Value, json};

use cc_core::commands::{AbilityTarget, CommandSource, EntityId, GameCommand};
use cc_core::components::{BuildingKind, HeroIdentity, UnitKind, UpgradeType};
use cc_core::coords::GridPos;
use cc_core::terrain::{FactionId, TerrainType};
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::{CommandQueue, MapResource, SimClock};

use super::events::CommanderEvents;
use super::host::{GameHost, with_world};
use super::session::{
    CommanderInbox, CommanderSession, CommanderView, ExploreAction, StoryAction, TimeMode,
    ensure_resources,
};
use super::{ToolOutput, ToolSpec, require};
use crate::events::{ActivationMode, ScriptRegistration};
use crate::lua_runtime;
use crate::runner::{ManualScriptTriggers, PlayerScriptState};
use crate::script_context::{ComputeBudget, ScriptContext};
use crate::script_registry::ScriptRegistry;
use crate::snapshot::{GameStateSnapshot, UnitSnapshot, visible_snapshot};
use crate::tool_tier::ToolTier;

/// Query budget for one `query` call (a lieutenant gets 500 per run).
pub const QUERY_BUDGET: u32 = 5_000;
/// Query budget per run of a commander-installed lieutenant.
pub const LIEUTENANT_BUDGET: u32 = 2_000;
/// Lua instructions for one `query` or `command` Lua chunk.
pub const QUERY_INSTRUCTIONS: u32 = 500_000;
/// Lua instructions per run of a commander-installed lieutenant.
pub const LIEUTENANT_INSTRUCTIONS: u32 = 100_000;

pub const INSTRUCTIONS: &str = "You command one side of ClawedCommand, a real-time strategy game of cats. \
You are the commander; Lua scripts you install are your lieutenants and run inside the game every few ticks. \
Loop: observe -> decide -> command (direct orders) or install_script (standing orders) -> time(advance) or events(wait_ms) -> observe. \
The sim runs at 10 ticks per second. Positions are grid tiles (x, y). Unit, building and deposit ids come from observe. \
observe shows only what your units can see. Read cc://lua-api before writing Lua and cc://units for stats and costs. \
Outside battles, story advances dialogue and picks choices, and explore walks the hero and interacts.";

/// Where a session's `events` continues from when the caller gives no cursor.
pub type EventCursor = Mutex<Option<u64>>;

pub fn tools() -> Vec<ToolSpec> {
    vec![
        ToolSpec::new(
            "observe",
            "What you can see now: time, scene, objectives, resources, your units and buildings, visible enemies, \
             deposits, open dialogue or choice, the explore scene. Unit rows are [id, kind, x, y, hp%, state, hero]. \
             Sight: 8 tiles around each of your units and 6 around buildings (square; the same as ctx:is_visible), \
             less in a mission's dense fog. That is wider than the fog drawn on the player's screen. \
             States: idle, moving, attack_moving, fighting, gathering. The hero column names heroes and \
             says which must survive. lieutenants lists the scripts running for you. \
             map=true adds a terrain map (one char per tile or block; legend included).",
            json!({"type": "object", "properties": {
                "map": {"type": "boolean", "description": "Add an ASCII terrain map."}
            }}),
        ),
        ToolSpec::new(
            "query",
            "Run read-only Lua against the game's ctx API and get back what the chunk returns, as JSON. \
             Budget 5000 query points per call. Orders issued here are dropped (use command). \
             Example: return ctx:enemies_in_range(30, 20, 8)",
            json!({"type": "object", "properties": {
                "lua": {"type": "string", "description": "A Lua chunk; its return value is the result."}
            }, "required": ["lua"]}),
        ),
        ToolSpec::new(
            "command",
            "Give orders now. orders is a list; each has 'do' plus fields: \
             move|attack_move {units, x, y}; attack {units, target: a visible enemy}; stop|hold {units}; gather {units, deposit}; \
             build {unit, building, x, y}; train {building, unit, count?}; ability {unit, slot, x?, y?, target?}; \
             research {building, upgrade}; rally {building, x, y}; cancel {building}; \
             run_script {script} (run a lieutenant once now). \
             units is a list of ids or a selector: \"all\", \"army\" (non-workers), \"workers\", \"idle\", or a kind (\"Hisser\"). \
             Optional lua: a one-shot Lua chunk whose ctx orders are applied (budget 2000). \
             Returns issued (orders from the list) and lua_orders (orders the chunk gave). \
             Example: {\"orders\":[{\"do\":\"attack_move\",\"units\":\"army\",\"x\":40,\"y\":12}]}",
            json!({"type": "object", "properties": {
                "orders": {"type": "array", "items": {"type": "object"}},
                "lua": {"type": "string"}
            }}),
        ),
        ToolSpec::new(
            "install_script",
            "Install (or replace) a Lua lieutenant that runs inside the game: every `every` ticks (default 5) \
             and/or on events (on_enemy_spotted, on_unit_attacked, on_unit_idle, on_unit_died). \
             It sees the same ctx API and the same fog as query (only enemies you can see), at Advanced tier, budget 2000 per run. \
             intents are phrases the human player may say aloud (voice) that run it at once; you can run it \
             yourself with command run_script. units limits it to some kinds. \
             Lieutenants, command lua and query share one blackboard (ctx:blackboard_get/set): set a flag \
             from command to steer a lieutenant. The script is checked once against the current state before it is installed.",
            json!({"type": "object", "properties": {
                "name": {"type": "string"},
                "lua": {"type": "string"},
                "every": {"type": "integer", "description": "Run every N ticks (10 = 1 s). 0 = events only."},
                "on": {"type": "array", "items": {"type": "string"}},
                "intents": {"type": "array", "items": {"type": "string"}},
                "units": {"type": "array", "items": {"type": "string"}}
            }, "required": ["name", "lua"]}),
        ),
        ToolSpec::new(
            "remove_script",
            "Remove an installed lieutenant by name.",
            json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]}),
        ),
        ToolSpec::new(
            "list_scripts",
            "The lieutenants installed for your side: name, schedule (every N ticks), events, intents, enabled. \
             manual:true means it runs only when triggered: command run_script, or the player saying one of its intents. \
             Give name to also get that script's Lua source.",
            json!({"type": "object", "properties": {"name": {"type": "string"}}}),
        ),
        ToolSpec::new(
            "events",
            "What happened since a cursor: under_attack, units_lost, units_ready, enemy_spotted, enemies_killed, \
             building_done, building_lost, objective_done, mission_over, dialogue, choice, scene, \
             player_said (the human said something aloud that was not a unit order: it is meant for you), \
             hero_under_attack (a hero who must survive was hit), voice_order, script_triggered, script_error, said (a line over someone's head), interacted, \
             interact_failed. Without since, continues from your last call (the first call starts at the beginning of the log). wait_ms (max 30000) waits \
             for the first new event.",
            json!({"type": "object", "properties": {
                "since": {"type": "integer"},
                "wait_ms": {"type": "integer"},
                "max": {"type": "integer"}
            }}),
        ),
        ToolSpec::new(
            "screenshot",
            "A picture of the game screen as the player sees it.",
            json!({"type": "object", "properties": {}}),
        ),
        ToolSpec::new(
            "story",
            "Move the story on. action: advance (next dialogue line; on a briefing, start the mission; \
             on a debrief, go on; on the last line, close it), skip (close the dialogue at once and return every \
             line it skipped: the fast way through a long conversation), choose {option: 0-based index}, \
             start {mission: id}, retry (restart this mission).",
            json!({"type": "object", "properties": {
                "action": {"type": "string", "enum": ["advance", "skip", "choose", "start", "retry"]},
                "option": {"type": "integer"},
                "mission": {"type": "string"}
            }, "required": ["action"]}),
        ),
        ToolSpec::new(
            "explore",
            "In an explore scene: walk {x, y} the hero to a tile, interact {id} (walk up to a thing or NPC, press F, \
             wait for a timed action to finish, and return what was said), or look (the scene with every thing \
             and NPC you can use now; other actions leave that list out). Read hud: it names what the hero needs.",
            json!({"type": "object", "properties": {
                "action": {"type": "string", "enum": ["walk", "interact", "look"]},
                "x": {"type": "integer"}, "y": {"type": "integer"},
                "id": {"type": "string"}
            }, "required": ["action"]}),
        ),
        ToolSpec::new(
            "time",
            "Control time. action: status; realtime (the game runs on its own clock, fair against a human); \
             pause (commander's pause: the sim waits for you); advance {ticks, default 50, max 600, until} \
             (in pause mode the sim runs that far and stops; in realtime you wait that long). It stops early on \
             any event kind listed in until (default: hero_under_attack, under_attack, enemy_spotted, units_lost, \
             building_lost, choice, objective_done, mission_over, player_said). A list you give replaces the default \
             but always keeps hero_under_attack; [] never stops early. It returns new_events (logged during this advance) \
             and unread (logged since your last events call: what events without since returns). \
             speed {speed: 0.25-8} for realtime; an advance in pause mode runs at 1x (10 ticks a second).",
            json!({"type": "object", "properties": {
                "action": {"type": "string", "enum": ["status", "realtime", "pause", "advance", "speed"]},
                "ticks": {"type": "integer"},
                "until": {"type": "array", "items": {"type": "string"}},
                "speed": {"type": "number"}
            }, "required": ["action"]}),
        ),
    ]
}

pub fn call(
    host: &dyn GameHost,
    cursor: &EventCursor,
    campaign_tiers: bool,
    name: &str,
    args: &Value,
) -> ToolOutput {
    let result = match name {
        "observe" => {
            let map = args.get("map").and_then(Value::as_bool).unwrap_or(false);
            with_world(host, move |w| Ok(observe(w, map)))
        }
        "query" => match require(args, "lua", "{\"lua\": \"return ctx:my_units()\"}") {
            Ok(lua) => {
                let lua = lua.as_str().unwrap_or_default().to_string();
                with_world(host, move |w| query(w, &lua))
            }
            Err(e) => return ToolOutput::error(e),
        },
        "command" => {
            let args = args.clone();
            with_world(host, move |w| command(w, &args))
        }
        "install_script" => {
            let args = args.clone();
            with_world(host, move |w| install_script(w, &args, campaign_tiers))
        }
        "remove_script" => match require(args, "name", "{\"name\": \"focus_fire\"}") {
            Ok(n) => {
                let n = n.as_str().unwrap_or_default().to_string();
                with_world(host, move |w| remove_script(w, &n))
            }
            Err(e) => return ToolOutput::error(e),
        },
        "list_scripts" => {
            let name = args.get("name").and_then(Value::as_str).map(String::from);
            with_world(host, move |w| list_scripts(w, name.as_deref()))
        }
        "events" => return events(host, cursor, args),
        "screenshot" => {
            return match host.screenshot() {
                Ok(png) => ToolOutput::png(png),
                Err(e) => ToolOutput::error(e),
            };
        }
        "story" => return story(host, args),
        "explore" => return explore(host, args),
        "time" => return time(host, cursor, args),
        other => {
            return ToolOutput::error(format!(
                "unknown tool '{other}'. Tools: observe, query, command, install_script, remove_script, \
                 list_scripts, events, screenshot, story, explore, time"
            ));
        }
    };
    match result {
        Ok(Ok(v)) => ToolOutput::json(v),
        Ok(Err(e)) | Err(e) => ToolOutput::error(e),
    }
}

// ---------------------------------------------------------------------------
// observe
// ---------------------------------------------------------------------------

fn player(world: &mut World) -> u8 {
    ensure_resources(world);
    world.resource::<CommanderSession>().player_id
}

fn hp_pct(u: &UnitSnapshot) -> i64 {
    let max = u.health_max.to_num::<f64>().max(1.0);
    (u.health_current.to_num::<f64>() / max * 100.0).round() as i64
}

fn state_of(u: &UnitSnapshot) -> &'static str {
    if u.is_gathering {
        "gathering"
    } else if u.in_combat {
        "fighting"
    } else if u.is_attacking {
        "attack_moving"
    } else if u.is_moving {
        "moving"
    } else {
        "idle"
    }
}

fn clock(tick: u64) -> String {
    let s = tick / 10;
    format!("{}:{:02}", s / 60, s % 60)
}

/// What the commander's player can see, compact.
pub fn observe(world: &mut World, with_map: bool) -> Value {
    let player = player(world);
    let snap = visible_snapshot(world, player);
    let heroes = hero_tags(world);
    let tag = |id: u64| heroes.iter().find(|(h, _)| *h == id).map(|(_, t)| t.clone());
    let session = world.resource::<CommanderSession>().clone();
    let view = world.resource::<CommanderView>().clone();
    let cursor = world.resource::<CommanderEvents>().cursor();

    let units: Vec<Value> = snap
        .my_units
        .iter()
        .filter(|u| !u.is_dead)
        .map(|u| json!([u.id.0, u.kind.to_string(), u.pos.x, u.pos.y, hp_pct(u), state_of(u), tag(u.id.0)]))
        .collect();
    let buildings: Vec<Value> = snap
        .my_buildings
        .iter()
        .map(|b| {
            let state = if b.under_construction {
                format!("building {}%", (b.construction_progress * 100.0).round())
            } else if !b.production_queue.is_empty() {
                format!(
                    "training {}",
                    b.production_queue
                        .iter()
                        .map(|k| k.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            } else if !b.research_queue.is_empty() {
                format!("researching {}", b.research_queue.join(","))
            } else {
                "ready".into()
            };
            let hp = (b.health_current.to_num::<f64>() / b.health_max.to_num::<f64>().max(1.0)
                * 100.0)
                .round() as i64;
            json!([b.id.0, b.kind.to_string(), b.pos.x, b.pos.y, hp, state])
        })
        .collect();
    let enemies: Vec<Value> = snap
        .enemy_units
        .iter()
        .filter(|u| !u.is_dead)
        .map(|u| json!([u.id.0, u.kind.to_string(), u.pos.x, u.pos.y, hp_pct(u), u.owner, tag(u.id.0)]))
        .collect();
    let enemy_buildings: Vec<Value> = snap
        .enemy_buildings
        .iter()
        .map(|b| json!([b.id.0, b.kind.to_string(), b.pos.x, b.pos.y, b.owner]))
        .collect();
    let deposits: Vec<Value> = snap
        .resource_deposits
        .iter()
        .filter(|d| d.remaining > 0)
        .map(|d| json!([d.id.0, d.resource_type.to_string(), d.pos.x, d.pos.y, d.remaining]))
        .collect();

    let mut out = json!({
        "time": {"tick": snap.tick, "clock": clock(snap.tick), "mode": session.mode, "speed": session.speed},
        "you": {"player": player, "faction": format!("{:?}", FactionId::for_player(player))},
        "map": {"width": snap.map_width, "height": snap.map_height},
        "resources": {
            "food": snap.my_resources.food,
            "gpu_cores": snap.my_resources.gpu_cores,
            "nfts": snap.my_resources.nfts,
            "supply": format!("{}/{}", snap.my_resources.supply, snap.my_resources.supply_cap),
        },
        "units": {"cols": ["id", "kind", "x", "y", "hp%", "state", "hero"], "rows": units},
        "buildings": {"cols": ["id", "kind", "x", "y", "hp%", "state"], "rows": buildings},
        "enemies": {"cols": ["id", "kind", "x", "y", "hp%", "player", "hero"], "rows": enemies},
        "enemy_buildings": {"cols": ["id", "kind", "x", "y", "player"], "rows": enemy_buildings},
        "deposits": {"cols": ["id", "type", "x", "y", "left"], "rows": deposits},
        "events_cursor": cursor,
    });

    let scene = if view.scene.is_empty() { "rts".to_string() } else { view.scene.clone() };
    out["scene"] = json!(scene);
    if let Some(m) = &view.mission {
        out["mission"] = json!(m);
    }
    let lieutenants: Vec<String> = world
        .resource::<ScriptRegistry>()
        .scripts_for_player(player)
        .iter()
        .map(|s| s.name.clone())
        .collect();
    out["lieutenants"] = json!(lieutenants);
    if let Some(campaign) = world.get_resource::<CampaignState>()
        && let Some(mission) = &campaign.current_mission
    {
        out["mission"] = json!(mission.id);
        if let Some(result) = campaign.last_mission_result {
            out["result"] = json!({
                "result": format!("{result:?}").to_lowercase(),
                "reason": campaign.last_failure_reason,
            });
        }
        out["objectives"] = mission
            .objectives
            .iter()
            .map(|o| {
                let done = campaign
                    .objective_status
                    .iter()
                    .any(|s| s.id == o.id && s.completed);
                json!({"id": o.id, "text": o.description, "primary": o.primary, "done": done})
            })
            .collect();
    }
    if scene == "briefing"
        && let Some(b) = &view.briefing
    {
        out["briefing"] = json!(b);
    }
    if let Some(d) = &view.dialogue {
        out["dialogue"] = json!(d);
    }
    if let Some(c) = &view.choice {
        out["choice"] = json!(c);
    }
    if let Some(e) = &view.explore {
        out["explore"] = json!(e);
    }
    if with_map {
        out["terrain"] = ascii_map(world, &snap);
    }
    out
}

/// Named heroes by unit id: "Kelpie, must survive, 24/120 HP". A hero's
/// stats differ from its base kind's row in cc://units.
fn hero_tags(world: &mut World) -> Vec<(u64, String)> {
    let mut q = world.query::<(Entity, &HeroIdentity, &cc_core::components::Health)>();
    q.iter(world)
        .map(|(e, h, hp)| {
            let mut tag = format!("{:?}", h.hero_id);
            if h.mission_critical {
                tag.push_str(", must survive");
            }
            tag.push_str(&format!(
                ", {}/{} HP",
                hp.current.to_num::<f64>().round(),
                hp.max.to_num::<f64>().round()
            ));
            (EntityId::from_entity(e).0, tag)
        })
        .collect()
}

fn terrain_char(t: TerrainType) -> char {
    match t {
        TerrainType::Water => '~',
        TerrainType::Shallows => ',',
        TerrainType::Rock => '#',
        TerrainType::Forest => 'f',
        TerrainType::Ramp => '/',
        TerrainType::Road => '=',
        TerrainType::TechRuins => 't',
        _ => '.',
    }
}

/// The map as rows of characters, at most 64 wide; units and buildings drawn
/// over terrain.
fn ascii_map(world: &World, snap: &GameStateSnapshot) -> Value {
    let map = &world.resource::<MapResource>().map;
    let step = (map.width.max(map.height) as i32 + 63) / 64;
    let step = step.max(1);
    let cols = (map.width as i32 + step - 1) / step;
    let rows = (map.height as i32 + step - 1) / step;
    let mut grid: Vec<Vec<char>> = (0..rows)
        .map(|ry| {
            (0..cols)
                .map(|rx| {
                    let pos = GridPos::new(rx * step, ry * step);
                    match map.get(pos) {
                        Some(tile) if !map.is_passable(pos) && tile.effective_terrain() != TerrainType::Water => '#',
                        Some(tile) => terrain_char(tile.effective_terrain()),
                        None => ' ',
                    }
                })
                .collect()
        })
        .collect();
    let mut put = |pos: GridPos, c: char| {
        let (cx, cy) = (pos.x / step, pos.y / step);
        if cy >= 0 && cy < rows && cx >= 0 && cx < cols {
            grid[cy as usize][cx as usize] = c;
        }
    };
    for d in &snap.resource_deposits {
        put(d.pos, '$');
    }
    for b in &snap.my_buildings {
        put(b.pos, 'B');
    }
    for b in &snap.enemy_buildings {
        put(b.pos, 'E');
    }
    for u in snap.my_units.iter().filter(|u| !u.is_dead) {
        put(u.pos, 'o');
    }
    for u in snap.enemy_units.iter().filter(|u| !u.is_dead) {
        put(u.pos, 'x');
    }
    json!({
        "tiles_per_char": step,
        "legend": ". open  f forest  ~ water  , shallows  # blocked  / ramp  = road  t tech ruins  $ deposit  o your unit  B your building  x enemy  E enemy building",
        "rows": grid.into_iter().map(|r| r.into_iter().collect::<String>()).collect::<Vec<_>>(),
    })
}

// ---------------------------------------------------------------------------
// query and command
// ---------------------------------------------------------------------------

/// Run a Lua chunk with ctx over the fog-honest view, sharing the player's
/// blackboard and squads with its lieutenants. `keep` writes what the chunk
/// changed in them back (command does; query is read-only).
fn run_lua(
    world: &mut World,
    chunk: &str,
    lua: &str,
    budget: u32,
    keep: bool,
) -> Result<(Vec<GameCommand>, Value, u32), String> {
    let player = player(world);
    let snap = visible_snapshot(world, player);
    let sight_loss = crate::snapshot::sight_loss(world);
    let mut state = world.remove_resource::<PlayerScriptState>();
    let blackboard = state
        .as_ref()
        .and_then(|s| s.blackboards.get(&player).cloned())
        .unwrap_or_default();
    let mut squads = state
        .as_ref()
        .and_then(|s| s.squads.get(&player).cloned())
        .unwrap_or_default();
    let run = {
        let map = &world.resource::<MapResource>().map;
        let mut ctx = ScriptContext::new_with_blackboard(
            &snap,
            map,
            player,
            FactionId::for_player(player),
            blackboard,
        )
        .with_squads(&mut squads);
        ctx.budget = ComputeBudget::new(budget);
        ctx.sight_loss = sight_loss;
        lua_runtime::run_script(chunk, lua, &mut ctx, ToolTier::Advanced, QUERY_INSTRUCTIONS)
            .map(|(cmds, value)| (cmds, value, ctx.budget.remaining(), ctx.take_blackboard()))
    };
    let result = run.map(|(cmds, value, left, blackboard)| {
        if keep && let Some(state) = state.as_mut() {
            state.blackboards.insert(player, blackboard);
            state.squads.insert(player, squads);
        }
        (cmds, value, left)
    });
    if let Some(state) = state {
        world.insert_resource(state);
    }
    result.map_err(|e| format!("{e}. The ctx API is in resource cc://lua-api."))
}

fn query(world: &mut World, lua: &str) -> Result<Value, String> {
    let (cmds, value, left) = run_lua(world, "query", lua, QUERY_BUDGET, false)?;
    let mut out = json!({"result": value, "budget_left": left});
    if !cmds.is_empty() {
        out["note"] = json!(format!(
            "{} orders dropped: query is read-only. Use command (orders or lua) to act.",
            cmds.len()
        ));
    }
    Ok(out)
}

/// Which own, living units a selector names.
fn select_units(snap: &GameStateSnapshot, sel: &Value) -> Result<Vec<EntityId>, String> {
    let alive = || snap.my_units.iter().filter(|u| !u.is_dead);
    match sel {
        Value::Array(ids) => {
            let mut out = Vec::new();
            for id in ids {
                let Some(id) = id.as_u64() else {
                    return Err(format!("unit id {id} is not a number"));
                };
                if !alive().any(|u| u.id.0 == id) {
                    return Err(format!(
                        "unit {id} is not one of your living units (ids come from observe)"
                    ));
                }
                out.push(EntityId(id));
            }
            Ok(out)
        }
        Value::Number(n) => select_units(snap, &json!([n])),
        Value::String(s) => {
            let picked: Vec<EntityId> = match s.as_str() {
                "all" => alive().map(|u| u.id).collect(),
                "army" => alive().filter(|u| !u.kind.is_worker()).map(|u| u.id).collect(),
                "workers" => alive().filter(|u| u.kind.is_worker()).map(|u| u.id).collect(),
                "idle" => alive().filter(|u| u.is_idle).map(|u| u.id).collect(),
                kind => {
                    let kind: UnitKind = kind.parse().map_err(|_| {
                        format!(
                            "'{kind}' is not a selector: use a list of ids, \"all\", \"army\", \"workers\", \"idle\" or a unit kind"
                        )
                    })?;
                    alive().filter(|u| u.kind == kind).map(|u| u.id).collect()
                }
            };
            if picked.is_empty() {
                Err(format!("selector \"{s}\" matches none of your units"))
            } else {
                Ok(picked)
            }
        }
        _ => Err("units must be a list of ids or a selector string".into()),
    }
}

fn int(order: &Value, key: &str) -> Result<i32, String> {
    order
        .get(key)
        .and_then(Value::as_i64)
        .map(|v| v as i32)
        .ok_or_else(|| format!("'{key}' must be a whole number"))
}

fn id(order: &Value, key: &str) -> Result<EntityId, String> {
    order
        .get(key)
        .and_then(Value::as_u64)
        .map(EntityId)
        .ok_or_else(|| format!("'{key}' must be an id from observe"))
}

fn own_building(snap: &GameStateSnapshot, id: EntityId) -> Result<EntityId, String> {
    if snap.my_buildings.iter().any(|b| b.id == id) {
        Ok(id)
    } else {
        Err(format!("building {} is not yours", id.0))
    }
}

fn parse_order(snap: &GameStateSnapshot, order: &Value) -> Result<Vec<GameCommand>, String> {
    let what = order
        .get("do")
        .and_then(Value::as_str)
        .ok_or("each order needs 'do' (move, attack_move, attack, stop, hold, gather, build, train, ability, research, rally, cancel)")?;
    let units = || {
        select_units(
            snap,
            order.get("units").ok_or("this order needs 'units'")?,
        )
    };
    let pos = || Ok::<_, String>(GridPos::new(int(order, "x")?, int(order, "y")?));
    Ok(match what {
        "move" => vec![GameCommand::Move { unit_ids: units()?, target: pos()? }],
        "attack_move" => vec![GameCommand::AttackMove { unit_ids: units()?, target: pos()? }],
        "attack" => {
            let target = id(order, "target")?;
            let seen = snap.enemy_units.iter().filter(|u| !u.is_dead).map(|u| u.id)
                .chain(snap.enemy_buildings.iter().map(|b| b.id))
                .any(|e| e == target);
            if !seen {
                return Err(format!("target {} is not an enemy you can see now (see observe); attack_move toward it instead", target.0));
            }
            vec![GameCommand::Attack { unit_ids: units()?, target }]
        }
        "stop" => vec![GameCommand::Stop { unit_ids: units()? }],
        "hold" => vec![GameCommand::HoldPosition { unit_ids: units()? }],
        "gather" => vec![GameCommand::GatherResource { unit_ids: units()?, deposit: id(order, "deposit")? }],
        "build" => {
            let builder = select_units(snap, order.get("unit").ok_or("build needs 'unit' (a worker id)")?)?;
            let kind: BuildingKind = order
                .get("building")
                .and_then(Value::as_str)
                .ok_or("build needs 'building' (a kind such as CatTree)")?
                .parse()
                .map_err(|_| "unknown building kind; see cc://units".to_string())?;
            vec![GameCommand::Build { builder: builder[0], building_kind: kind, position: pos()? }]
        }
        "train" => {
            let building = own_building(snap, id(order, "building")?)?;
            let kind: UnitKind = order
                .get("unit")
                .and_then(Value::as_str)
                .ok_or("train needs 'unit' (a kind such as Hisser)")?
                .parse()
                .map_err(|_| "unknown unit kind; see cc://units".to_string())?;
            let count = order.get("count").and_then(Value::as_u64).unwrap_or(1).clamp(1, 10);
            (0..count)
                .map(|_| GameCommand::TrainUnit { building, unit_kind: kind })
                .collect()
        }
        "ability" => {
            let unit = select_units(snap, order.get("unit").ok_or("ability needs 'unit'")?)?[0];
            let slot = int(order, "slot")? as u8;
            let target = if let Some(t) = order.get("target").and_then(Value::as_u64) {
                AbilityTarget::Entity(EntityId(t))
            } else if order.get("x").is_some() {
                AbilityTarget::Position(pos()?)
            } else {
                AbilityTarget::SelfCast
            };
            vec![GameCommand::ActivateAbility { unit_id: unit, slot, target }]
        }
        "research" => {
            let building = own_building(snap, id(order, "building")?)?;
            let upgrade: UpgradeType = order
                .get("upgrade")
                .and_then(Value::as_str)
                .ok_or("research needs 'upgrade' (such as SharperClaws)")?
                .parse()
                .map_err(|_| "unknown upgrade".to_string())?;
            vec![GameCommand::Research { building, upgrade }]
        }
        "rally" => vec![GameCommand::SetRallyPoint { building: own_building(snap, id(order, "building")?)?, target: pos()? }],
        "cancel" => vec![GameCommand::CancelQueue { building: own_building(snap, id(order, "building")?)? }],
        "run_script" => return Err("run_script is handled before parsing".into()),
        other => return Err(format!("unknown order '{other}'")),
    })
}

fn push_orders(world: &mut World, player: u8, cmds: Vec<GameCommand>) {
    let mut queue = world.resource_mut::<CommandQueue>();
    for cmd in cmds {
        queue.push_sourced(Some(player), CommandSource::AiAgent, cmd);
    }
}

fn command(world: &mut World, args: &Value) -> Result<Value, String> {
    let player = player(world);
    // Fog honest: an attack can name only an enemy you can see.
    let snap = visible_snapshot(world, player);
    let mut issued = 0usize;
    let mut errors = Vec::new();
    let mut cmds = Vec::new();
    let mut run_now = Vec::new();
    if let Some(orders) = args.get("orders").and_then(Value::as_array) {
        for (i, order) in orders.iter().enumerate() {
            if order.get("do").and_then(Value::as_str) == Some("run_script") {
                match order.get("script").and_then(Value::as_str) {
                    Some(name) if world.resource::<ScriptRegistry>().find_for(player, name).is_some() => {
                        run_now.push(name.to_string());
                        issued += 1;
                    }
                    Some(name) => errors.push(json!({"order": i, "error": format!("no script '{name}' (see list_scripts)")})),
                    None => errors.push(json!({"order": i, "error": "run_script needs 'script', a lieutenant's name"})),
                }
                continue;
            }
            match parse_order(&snap, order) {
                Ok(c) => {
                    issued += c.len();
                    cmds.extend(c);
                }
                Err(e) => errors.push(json!({"order": i, "error": e})),
            }
        }
    }
    let mut out = json!({"issued": issued});
    // The Lua chunk runs first: if it fails, nothing in the call is issued.
    if let Some(lua) = args.get("lua").and_then(Value::as_str) {
        let (mut lua_cmds, value, left) = run_lua(world, "command", lua, LIEUTENANT_BUDGET, true)
            .map_err(|e| format!("{e} Nothing was issued, orders included."))?;
        // The same ownership rule as the orders list: the sim would drop
        // these silently, so say which ids were not yours.
        let skipped = super::keep_own_units(&snap, &mut lua_cmds);
        out["lua_orders"] = json!(lua_cmds.len());
        if !skipped.is_empty() {
            out["lua_skipped_units"] = json!(skipped);
            out["lua_note"] = json!("those ids are not your living units (ids come from observe); orders naming only them were dropped");
        }
        out["lua_result"] = value;
        out["budget_left"] = json!(left);
        cmds.extend(lua_cmds);
    } else if args.get("orders").is_none() {
        return Err("give 'orders' (a list) or 'lua'. Example: {\"orders\":[{\"do\":\"attack_move\",\"units\":\"army\",\"x\":40,\"y\":12}]}".into());
    }
    push_orders(world, player, cmds);
    if !run_now.is_empty() {
        world
            .get_resource_or_insert_with(ManualScriptTriggers::default)
            .triggered
            .extend(run_now);
    }
    if !errors.is_empty() {
        out["errors"] = json!(errors);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Lieutenants
// ---------------------------------------------------------------------------

fn install_script(world: &mut World, args: &Value, campaign_tiers: bool) -> Result<Value, String> {
    let name = require(args, "name", "{\"name\":\"micro\",\"lua\":\"...\",\"every\":3}")?
        .as_str()
        .ok_or("name must be a string")?
        .to_string();
    let lua = require(args, "lua", "{\"name\":\"micro\",\"lua\":\"...\",\"every\":3}")?
        .as_str()
        .ok_or("lua must be a string")?
        .to_string();
    let player = player(world);

    // Check it once against the world as it is; its orders are dropped.
    run_lua(world, &name, &lua, LIEUTENANT_BUDGET, false)
        .map_err(|e| format!("not installed: {e}"))?;

    let mut reg = ScriptRegistration::from_source(&lua, &name, player);
    reg.name = name.clone();
    reg.honest_fog = true;
    if let Some(on) = args.get("on").and_then(Value::as_array) {
        reg.events = on
            .iter()
            .filter_map(Value::as_str)
            .map(script_event)
            .collect::<Result<_, _>>()?;
    }
    match args.get("every").and_then(Value::as_u64) {
        Some(0) => reg.events.retain(|e| e != "on_tick"),
        Some(n) => {
            reg.tick_interval = n as u32;
            if !reg.events.iter().any(|e| e == "on_tick") {
                reg.events.push("on_tick".into());
            }
        }
        None => {}
    }
    if let Some(units) = args.get("units").and_then(Value::as_array) {
        let kinds: Result<Vec<UnitKind>, String> = units
            .iter()
            .filter_map(Value::as_str)
            .map(|k| k.parse().map_err(|_| format!("unknown unit kind '{k}'")))
            .collect();
        reg.unit_filter = Some(kinds?);
    }
    if let Some(intents) = args.get("intents").and_then(Value::as_array) {
        reg.intents = intents
            .iter()
            .filter_map(Value::as_str)
            .map(crate::events::normalize_intent)
            .collect();
    }
    if !campaign_tiers {
        reg.tier = Some(ToolTier::Advanced);
        reg.budget = Some(LIEUTENANT_BUDGET);
        reg.instruction_limit = Some(LIEUTENANT_INSTRUCTIONS);
    }
    let summary = script_summary(&reg);
    let mut registry = world.resource_mut::<ScriptRegistry>();
    let replaced = registry.find_for(player, &name).is_some();
    registry.scripts.retain(|s| !(s.player_id == player && s.name == name));
    registry.register(reg);
    Ok(json!({"installed": summary, "replaced": replaced}))
}

/// The script event a name means: `on_enemy_spotted`, or `enemy_spotted`.
fn script_event(name: &str) -> Result<String, String> {
    let full = if name.starts_with("on_") { name.to_string() } else { format!("on_{name}") };
    if crate::events::EVENT_NAMES.contains(&full.as_str()) {
        Ok(full)
    } else {
        Err(format!(
            "not installed: no event '{name}'. on takes {:?} (on_tick: use every)",
            crate::events::EVENT_NAMES
        ))
    }
}

fn script_summary(s: &ScriptRegistration) -> Value {
    // A manual script runs only when triggered, whatever events it lists.
    let manual = s.activation_mode == ActivationMode::Manual;
    json!({
        "name": s.name,
        "manual": manual,
        "every": if !manual && s.listens_for("on_tick") { Some(s.tick_interval) } else { None },
        "on": if manual { vec![] } else { s.events.iter().filter(|e| *e != "on_tick").collect::<Vec<_>>() },
        "intents": s.intents,
        "units": s.unit_filter.as_ref().map(|k| k.iter().map(|k| k.to_string()).collect::<Vec<_>>()),
        "enabled": s.enabled,
        "lines": s.source.lines().count(),
    })
}

fn remove_script(world: &mut World, name: &str) -> Result<Value, String> {
    let player = player(world);
    let mut registry = world.resource_mut::<ScriptRegistry>();
    if registry.find_for(player, name).is_none() {
        let names: Vec<String> = registry
            .scripts_for_player(player)
            .iter()
            .map(|s| s.name.clone())
            .collect();
        return Err(format!("no script '{name}'. Installed: {names:?}"));
    }
    registry.scripts.retain(|s| !(s.player_id == player && s.name == name));
    Ok(json!({"removed": name}))
}

fn list_scripts(world: &mut World, name: Option<&str>) -> Result<Value, String> {
    let player = player(world);
    let registry = world.resource::<ScriptRegistry>();
    if let Some(name) = name {
        let script = registry
            .find_for(player, name)
            .ok_or_else(|| format!("no script '{name}' (list_scripts with no name lists them)"))?;
        let mut out = script_summary(script);
        out["source"] = json!(script.source);
        return Ok(out);
    }
    Ok(json!({"scripts": registry.scripts_for_player(player).iter().map(|s| script_summary(s)).collect::<Vec<_>>()}))
}

// ---------------------------------------------------------------------------
// events, story, explore, time
// ---------------------------------------------------------------------------

fn events(host: &dyn GameHost, cursor: &EventCursor, args: &Value) -> ToolOutput {
    let max = args.get("max").and_then(Value::as_u64).unwrap_or(50).clamp(1, 200) as usize;
    let wait = Duration::from_millis(args.get("wait_ms").and_then(Value::as_u64).unwrap_or(0).min(30_000));
    let since = match args.get("since").and_then(Value::as_u64) {
        Some(s) => Some(s),
        None => *cursor.lock().unwrap(),
    };
    let deadline = Instant::now() + wait;
    loop {
        let read = with_world(host, move |w| {
            ensure_resources(w);
            let log = w.resource::<CommanderEvents>();
            // A session's first call starts at the top of the log, as
            // time(advance)'s unread counts.
            let since = since.unwrap_or(0);
            let (events, dropped) = log.since(since, max);
            let next = events.last().map_or(since, |e| e.seq + 1);
            (events, dropped, next)
        });
        let (events, dropped, next) = match read {
            Ok(r) => r,
            Err(e) => return ToolOutput::error(e),
        };
        if !events.is_empty() || Instant::now() >= deadline {
            *cursor.lock().unwrap() = Some(next);
            let rows: Vec<Value> = events
                .into_iter()
                .map(|e| {
                    let mut row = json!({"seq": e.seq, "tick": e.tick, "kind": e.kind});
                    if let Value::Object(data) = e.data {
                        for (k, v) in data {
                            row[k] = v;
                        }
                    }
                    row
                })
                .collect();
            let mut out = json!({"events": rows, "next": next});
            if dropped {
                out["dropped"] = json!(true);
            }
            return ToolOutput::json(out);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Wait until the presentation layer has taken every queued request.
fn wait_for_inbox(host: &dyn GameHost) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let empty = with_world(host, |w| {
            let inbox = w.resource::<CommanderInbox>();
            inbox.story.is_empty() && inbox.explore.is_empty()
        })
        .unwrap_or(true);
        if empty {
            // One more frame for the effect to show.
            std::thread::sleep(Duration::from_millis(150));
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn has_presentation(host: &dyn GameHost) -> bool {
    with_world(host, |w| {
        ensure_resources(w);
        !w.resource::<CommanderView>().scene.is_empty()
    })
    .unwrap_or(false)
}

fn story(host: &dyn GameHost, args: &Value) -> ToolOutput {
    let action = match args.get("action").and_then(Value::as_str) {
        Some("advance") => StoryAction::Advance,
        Some("skip") => StoryAction::Skip,
        Some("choose") => match args.get("option").and_then(Value::as_u64) {
            Some(n) => StoryAction::Choose(n as usize),
            None => return ToolOutput::error("choose needs 'option', the 0-based index of a choice from observe"),
        },
        Some("start") => match args.get("mission").and_then(Value::as_str) {
            Some(m) => StoryAction::Start(m.to_string()),
            None => return ToolOutput::error("start needs 'mission', a mission id such as \"prologue\""),
        },
        Some("retry") => StoryAction::Retry,
        _ => return ToolOutput::error("action must be advance, skip, choose, start or retry"),
    };
    if !has_presentation(host) {
        return ToolOutput::error("this is a bare sim with no story; story works in the live game");
    }
    let skipping = action == StoryAction::Skip;
    let skipped = match with_world(host, move |w| {
        let view = w.resource::<CommanderView>().clone();
        w.resource_mut::<CommanderInbox>().story.push(action);
        view.dialogue
            .map(|d| {
                std::iter::once(format!("{}: {}", d.speaker, d.text))
                    .chain(d.upcoming)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    }) {
        Ok(lines) => lines,
        Err(e) => return ToolOutput::error(e),
    };
    wait_for_inbox(host);
    let out = scene_view(host);
    match (skipping, out.first_json()) {
        (true, Some(mut v)) => {
            v["skipped"] = json!(skipped);
            ToolOutput::json(v)
        }
        _ => out,
    }
}

/// The scene after an action: dialogue, choice, and the explore scene
/// without its list of things (`explore look` and `observe` carry that).
fn scene_view(host: &dyn GameHost) -> ToolOutput {
    scene_view_with(host, false)
}

fn scene_view_with(host: &dyn GameHost, things: bool) -> ToolOutput {
    match with_world(host, move |w| {
        let view = w.resource::<CommanderView>().clone();
        let mut explore = json!(view.explore);
        if !things && let Some(e) = explore.as_object_mut() {
            e.remove("things");
        }
        json!({
            "scene": view.scene, "mission": view.mission, "dialogue": view.dialogue,
            "choice": view.choice, "explore": explore,
        })
    }) {
        Ok(v) => ToolOutput::json(v),
        Err(e) => ToolOutput::error(e),
    }
}

fn explore(host: &dyn GameHost, args: &Value) -> ToolOutput {
    let action = match args.get("action").and_then(Value::as_str) {
        Some("look") => None,
        Some("walk") => match (args.get("x").and_then(Value::as_i64), args.get("y").and_then(Value::as_i64)) {
            (Some(x), Some(y)) => Some(ExploreAction::Walk(GridPos::new(x as i32, y as i32))),
            _ => return ToolOutput::error("walk needs x and y, a tile from explore look"),
        },
        Some("interact") => match args.get("id").and_then(Value::as_str) {
            Some(id) => Some(ExploreAction::Interact(id.to_string())),
            None => return ToolOutput::error("interact needs 'id', a thing or NPC id from explore look"),
        },
        _ => return ToolOutput::error("action must be walk, interact or look"),
    };
    let in_scene = with_world(host, |w| {
        ensure_resources(w);
        w.resource::<CommanderView>().explore.is_some()
    })
    .unwrap_or(false);
    if !in_scene {
        return ToolOutput::error("not in an explore scene right now (see observe.scene)");
    }
    let Some(action) = action else {
        return scene_view_with(host, true);
    };
    let interact = matches!(action, ExploreAction::Interact(_));
    let cursor = with_world(host, move |w| {
        w.resource_mut::<CommanderInbox>().explore.push(action);
        w.resource::<CommanderEvents>().cursor()
    });
    let Ok(cursor) = cursor else {
        return ToolOutput::error("the game did not answer");
    };
    if interact {
        // Walking up takes a while: wait for the press (or a refusal).
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            let done = with_world(host, move |w| {
                w.resource::<CommanderEvents>()
                    .since(cursor, 50)
                    .0
                    .into_iter()
                    .find(|e| e.kind == "interacted" || e.kind == "interact_failed")
            })
            .ok()
            .flatten();
            if let Some(e) = done {
                if e.kind == "interact_failed" {
                    return ToolOutput::error(e.data["reason"].as_str().unwrap_or("could not interact").to_string());
                }
                // A timed action (working, a workout) keeps the scene busy:
                // wait for it to end, up to 30 s, and report what it said.
                let until = Instant::now() + Duration::from_secs(30);
                std::thread::sleep(Duration::from_millis(300));
                while Instant::now() < until {
                    let busy = with_world(host, |w| {
                        w.resource::<CommanderView>().explore.as_ref().is_some_and(|e| e.busy)
                            && w.resource::<CommanderView>().dialogue.is_none()
                    })
                    .unwrap_or(false);
                    if !busy {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let said: Vec<String> = with_world(host, move |w| {
                    w.resource::<CommanderEvents>()
                        .since(cursor, 100)
                        .0
                        .into_iter()
                        .filter(|e| e.kind == "said" || e.kind == "dialogue")
                        .map(|e| match e.data.get("line") {
                            Some(l) => l.as_str().unwrap_or_default().to_string(),
                            None => format!(
                                "{}: {}",
                                e.data["speaker"].as_str().unwrap_or_default(),
                                e.data["text"].as_str().unwrap_or_default()
                            ),
                        })
                        .collect()
                })
                .unwrap_or_default();
                let out = scene_view(host);
                return match out.first_json() {
                    Some(mut v) => {
                        v["said"] = json!(said);
                        ToolOutput::json(v)
                    }
                    None => out,
                };
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        return ToolOutput::error("the hero did not get there within 20 s; walk closer or check explore look");
    }
    wait_for_inbox(host);
    scene_view(host)
}

fn time(host: &dyn GameHost, cursor: &EventCursor, args: &Value) -> ToolOutput {
    let action = args.get("action").and_then(Value::as_str).unwrap_or("status");
    let status = |w: &mut World| {
        ensure_resources(w);
        let s = w.resource::<CommanderSession>().clone();
        let tick = w.get_resource::<SimClock>().map_or(0, |c| c.tick);
        json!({"tick": tick, "clock": clock(tick), "mode": s.mode, "speed": s.speed})
    };
    let result = match action {
        "status" => with_world(host, status),
        "realtime" | "pause" => {
            let mode = if action == "pause" { TimeMode::Paused } else { TimeMode::Realtime };
            with_world(host, move |w| {
                ensure_resources(w);
                let mut s = w.resource_mut::<CommanderSession>();
                s.mode = mode;
                s.run_until = None;
                status(w)
            })
        }
        "speed" => {
            let Some(speed) = args.get("speed").and_then(Value::as_f64) else {
                return ToolOutput::error("speed needs 'speed', for example 2.0");
            };
            with_world(host, move |w| {
                ensure_resources(w);
                w.resource_mut::<CommanderSession>().speed = speed.clamp(0.25, 8.0) as f32;
                status(w)
            })
        }
        "advance" => {
            let ticks = args.get("ticks").and_then(Value::as_u64).unwrap_or(50).clamp(1, 600);
            let until: Vec<String> = match args.get("until").and_then(Value::as_array) {
                Some(kinds) => kinds.iter().filter_map(Value::as_str).map(String::from).collect(),
                None => DEFAULT_STOPS.iter().map(|s| s.to_string()).collect(),
            };
            return advance(host, cursor, ticks, &until);
        }
        other => return ToolOutput::error(format!("unknown time action '{other}': status, realtime, pause, advance, speed")),
    };
    match result {
        Ok(v) => ToolOutput::json(v),
        Err(e) => ToolOutput::error(e),
    }
}

/// Event kinds that stop `time(advance)` early unless the caller says otherwise.
pub const DEFAULT_STOPS: [&str; 9] = [
    "hero_under_attack",
    "under_attack",
    "enemy_spotted",
    "units_lost",
    "building_lost",
    "choice",
    "objective_done",
    "mission_over",
    "player_said",
];

fn advance(host: &dyn GameHost, cursor: &EventCursor, ticks: u64, until: &[String]) -> ToolOutput {
    let read = |w: &mut World| {
        ensure_resources(w);
        let tick = w.get_resource::<SimClock>().map_or(0, |c| c.tick);
        let cursor = w.resource::<CommanderEvents>().cursor();
        (tick, cursor)
    };
    let Ok((start, start_cursor)) = with_world(host, read) else {
        return ToolOutput::error("the game did not answer");
    };
    let target = start + ticks;
    let mut until: Vec<String> = until.to_vec();
    // A hero the mission needs alive being hit always stops time, unless
    // the caller asked never to stop (`until: []`).
    if !until.is_empty() && !until.iter().any(|k| k == "hero_under_attack") {
        until.push("hero_under_attack".into());
    }
    // The first event since the start that stops the advance.
    let stopper = move |w: &mut World| {
        w.resource::<CommanderEvents>()
            .since(start_cursor, 512)
            .0
            .into_iter()
            .find(|e| until.contains(&e.kind))
            .map(|e| e.kind)
    };
    let mut note = None;
    let mut stopped_by = None;
    if host.step(0).is_some() {
        // A host that owns its clock: step a look at a time.
        let mut tick = start;
        while tick < target {
            let n = (target - tick).min(super::events::WATCH_INTERVAL) as u32;
            if let Some(Err(e)) = host.step(n) {
                return ToolOutput::error(e);
            }
            tick += n as u64;
            stopped_by = with_world(host, stopper.clone()).ok().flatten();
            if stopped_by.is_some() {
                break;
            }
        }
    } else {
        let speed = with_world(host, move |w| {
            let mut s = w.resource_mut::<CommanderSession>();
            if s.mode == TimeMode::Paused {
                s.run_until = Some(target);
            }
            s.sim_speed()
        })
        .unwrap_or(1.0);
        let deadline = Instant::now()
            + Duration::from_secs_f64(ticks as f64 / 10.0 / speed as f64 * 2.0 + 5.0);
        loop {
            let Ok(((tick, _), stop)) = with_world(host, {
                let stopper = stopper.clone();
                move |w| (read(w), stopper(w))
            }) else {
                return ToolOutput::error("the game did not answer");
            };
            if stop.is_some() {
                stopped_by = stop;
                let _ = with_world(host, |w| w.resource_mut::<CommanderSession>().run_until = None);
                break;
            }
            if tick >= target {
                break;
            }
            if Instant::now() >= deadline {
                note = Some("time stopped short: the game is not simulating (a menu, briefing, dialogue pause or the end screen)");
                let _ = with_world(host, |w| w.resource_mut::<CommanderSession>().run_until = None);
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let since = (*cursor.lock().unwrap()).unwrap_or(0);
    match with_world(host, move |w| {
        let (tick, next) = read(w);
        let s = w.resource::<CommanderSession>().clone();
        // new_events: what this advance logged. unread: what an events call
        // without since returns (everything since your last events call).
        json!({
            "tick": tick,
            "clock": clock(tick),
            "mode": s.mode,
            "new_events": next.saturating_sub(start_cursor),
            "unread": next.saturating_sub(since),
        })
    }) {
        Ok(mut v) => {
            if let Some(kind) = stopped_by {
                v["stopped_by"] = json!(kind);
            }
            if let Some(n) = note {
                v["note"] = json!(n);
            }
            ToolOutput::json(v)
        }
        Err(e) => ToolOutput::error(e),
    }
}
