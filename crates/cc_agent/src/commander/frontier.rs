//! The frontier profile: about a dozen broad tools for a strong model.

use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use serde_json::{Value, json};

use cc_core::commands::GameCommand;
use cc_core::components::{Faction, UnitKind};
use cc_core::coords::GridPos;
use cc_core::terrain::FactionId;
use cc_sim::ai::fsm::AiDifficulty;
use cc_sim::resources::{MapResource, SimClock};
use cc_sim::strait_sim::StraitCommands;

use super::call::Call;
use super::events::CommanderEvents;
use super::look::observe;
use super::orders::{held_by_the_person, note_plan, push_orders, take_orders};
use super::ready::{self, READY};
use super::strait;
use super::session::{
    CommanderInbox, CommanderSession, CommanderView, ExploreAction, ScreenshotRequests, StoryAction, TimeMode,
    ensure_resources,
};
use super::{ToolOutput, ToolSpec, require};
use crate::events::{ActivationMode, ScriptRegistration};
use crate::lua_runtime::{self, LuaState};
use crate::runner::{ManualScriptTriggers, PlayerScriptState};
use crate::script_context::{ComputeBudget, ScriptContext};
use crate::script_registry::ScriptRegistry;
use crate::snapshot::visible_snapshot;
use crate::tool_tier::ToolTier;

/// Query budget for one `query` call (a lieutenant gets 500 per run).
pub const QUERY_BUDGET: u32 = 5_000;
/// Query budget per run of a commander-installed lieutenant.
pub const LIEUTENANT_BUDGET: u32 = 2_000;
/// Lua instructions for one `query` or `command` Lua chunk.
pub const QUERY_INSTRUCTIONS: u32 = 500_000;
/// Lua instructions per run of a commander-installed lieutenant.
pub const LIEUTENANT_INSTRUCTIONS: u32 = 100_000;

pub const INSTRUCTIONS: &str = "You command one side of ClawedCommand, a real-time strategy game of cats and other animals. \
The battle runs while you think, ten ticks a second, and waits for nobody. You are the commander: you decide every few seconds. \
Lua scripts are your lieutenants: they run inside the game several times a second and fight while you think.\n\n\
How a good commander plays:\n\
1. observe (its first answer also lists what everything costs). Then at once one command with the whole opening: \
workers on food, more workers, a barracks, fighters. What you cannot pay yet waits its turn and is carried out as soon as there is food, \
so order far ahead in one call and do not order the same again. waiting_orders shows what still waits.\n\
2. In the first minute install lieutenants (install_script): one that gathers, builds and trains without you, one that leads the fighters: \
all at the same enemy, home to the towers when they are too many, at the enemy's base when you set a flag. \
ready in list_scripts names some that stand ready: install_script {name, ready} takes one in a second, and you can read and change it. \
Read cc://lua-api before you write your own.\n\
3. Then again and again: observe {wait: 10}. It waits until something happens, and new says what happened since your last look. \
Steer the lieutenants with flags (command lua: ctx:blackboard_set), change their text when they do something stupid, and give direct orders \
where it matters: a direct order stands for 5 seconds against your lieutenants.\n\n\
Say in plan, in a few words, what you are up to: a person watches and reads it. That person may give orders too: \
units they touched are theirs for 15 seconds, and what they say to you comes as player_said. Do what they ask.\n\
next_step is the line at the top of the player's screen: what this mission wants now, and where. enemy_base is where the enemy lives. \
You see only what your units see. The battle is over when over is there: then say one last sentence and stop. \
Positions are tiles (x, y). Ids come from observe. On the title screen no battle runs yet: start one with story {action: start, skirmish: {}}. \
Outside battles, story moves the talk on and picks choices, and explore walks the hero.";

/// Where a session's `events` continues from when the caller gives no cursor.
pub type EventCursor = Arc<Mutex<Option<u64>>>;

pub fn tools() -> Vec<ToolSpec> {
    vec![
        ToolSpec::new(
            "observe",
            "What you can see and have to know: time, resources, your units and buildings, enemies in sight, deposits, objectives, \
             next_step, an open dialogue or choice, and new: what happened since your last look (fights, losses, who is ready, what the player said). \
             wait: first wait up to so many seconds (max 30) until something happens; this is how you watch a battle. \
             Rows are [id, kind, x, y, hp%, state, hero]; empty cells at the end are left out. States: idle, moving, attack_moving, fighting, gathering; \
             \"the player has it\": the person gave it an order. \
             Sight: 8 tiles around each of your units and 6 around buildings (square; the same as ctx:is_visible), less in a mission's dense fog. \
             map adds the terrain, one char per tile. costs lists what you can train, build and research (the first observe does).",
            json!({"type": "object", "properties": {
                "wait": {"type": "number", "description": "Seconds to wait for something to happen, 0 to 30."},
                "map": {"type": "boolean"},
                "costs": {"type": "boolean"}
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
            "Give orders now, as many as you like in one call. Each has 'do' plus fields: \
             move|attack_move {units, x, y}; attack {units, target}; stop|hold {units}; gather {units, deposit: id, \"Food\" or \"GpuCores\"}; \
             build {building, x?, y?, unit?}: a free spot near your base and the nearest worker unless you say; \
             train {unit, count?, building?}; research {upgrade}; ability {unit, ability, x?, y?, target?}; \
             rally {building, x, y}; cancel {building}; squad {name, units}: a name for some units, which orders and lieutenants then know; \
             run_script {script}; cancel_waiting: forget every order that waits. \
             What cannot be paid yet waits and is carried out in its turn. \
             units is a list of ids, or names: \"all\", \"army\" (who is no worker), \"workers\", \"idle\", a kind (\"Hisser\") or a squad. \
             Six or more that attack_move far gather before the fight and go in as a front. \
             plan: what you are up to, in a few words, for the person who watches. \
             lua: a one-shot Lua chunk whose ctx orders are applied too (budget 2000). \
             The answer says what was issued, what waits and why, and what cannot be. \
             Example: {\"plan\":\"Two more workers, then a barracks\",\"orders\":[{\"do\":\"train\",\"unit\":\"Pawdler\",\"count\":2},{\"do\":\"build\",\"building\":\"CatTree\"},{\"do\":\"train\",\"unit\":\"Hisser\",\"count\":4}]}",
            json!({"type": "object", "properties": {
                "plan": {"type": "string"},
                "orders": {"type": "array", "items": {"type": "object"}},
                "lua": {"type": "string"}
            }}),
        ),
        ToolSpec::new(
            "install_script",
            "Install (or replace) a Lua lieutenant that runs inside the game: every `every` ticks (default 5; 10 = 1 s) \
             and/or on events (on_enemy_spotted, on_unit_attacked, on_unit_idle, on_unit_died). \
             ready takes one that stands ready, without lua: \"quartermaster\" runs the base and trains, \"captain\" leads the fighters; \
             both work at once and for every army. They follow flags (ctx:blackboard_set in command lua): \
             quartermaster workers, chips, barracks, towers, train, save; captain mode (\"defend\", \"attack\", \"hold\"), rally_x, rally_y, goal_x, goal_y. \
             list_scripts {name} shows its text, so that you can install a better one under the same name. \
             Your own lua sees the same ctx API and the same fog as query (only enemies you can see), at Advanced tier, budget 2000 per run. \
             intents are phrases the person may say that run it at once; you can run it yourself with command run_script. units limits it to some kinds. \
             Lieutenants, command lua and query share one blackboard: set a flag from command to steer one. \
             Your direct orders stand for 5 seconds against lieutenants. The script is checked once against the current state before it is installed.",
            json!({"type": "object", "properties": {
                "name": {"type": "string"},
                "ready": {"type": "string", "enum": ["quartermaster", "captain"]},
                "lua": {"type": "string"},
                "every": {"type": "integer", "description": "Run every N ticks (10 = 1 s). 0 = events only."},
                "on": {"type": "array", "items": {"type": "string"}},
                "intents": {"type": "array", "items": {"type": "string"}},
                "units": {"type": "array", "items": {"type": "string"}},
                "plan": {"type": "string", "description": "What it is for, in a few words, for the person who watches."}
            }, "required": ["name"]}),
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
             player_said (the human said or typed something that was not a unit order: it is meant for you), \
             player_order (what the human ordered with the mouse, whom, and where: reckon with it), \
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
             start {mission: id} or start {skirmish: {map?: ford|terraces|woods, mine?: cats|mice|badgers|crows|raccoons|frogs, enemy?, level?: easy|normal|hard}} \
             (a base each; what you leave out stays as the person picked it), retry (the same again).",
            json!({"type": "object", "properties": {
                "action": {"type": "string", "enum": ["advance", "skip", "choose", "start", "retry"]},
                "option": {"type": "integer"},
                "mission": {"type": "string"},
                "skirmish": {"type": "object"}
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
            "Only for a battle that nobody watches. In a live battle time cannot be paused or sped up, and you watch it with observe {wait}. \
             Control time. action: status; realtime (the game runs on its own clock, fair against a human); \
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

/// So long a call waits for Lua, which the page fetches for the first one that
/// needs it, in seconds.
const LUA_COMES: f64 = 30.0;

pub fn call(world: &mut World, now: f64, cursor: &EventCursor, campaign_tiers: bool, name: &str, args: &Value) -> Call {
    ensure_resources(world);
    let needs_lua = matches!(name, "query" | "install_script") || name == "command" && args.get("lua").is_some();
    if needs_lua && lua_runtime::state() != LuaState::Ready {
        lua_runtime::load();
        let (cursor, name, args) = (cursor.clone(), name.to_string(), args.clone());
        return Call::until(world, now, move |world, later| match lua_runtime::state() {
            LuaState::Loading | LuaState::NotLoaded if later - now < LUA_COMES => None,
            LuaState::Ready => match call(world, later, &cursor, campaign_tiers, &name, &args) {
                Call::Done(out) => Some(out),
                Call::Waits(_) => None,
            },
            LuaState::Failed(why) => Some(ToolOutput::error(format!("Lua did not load: {why}. Command with orders"))),
            _ => Some(ToolOutput::error("Lua did not come within 30 s. Command with orders, and try again later")),
        });
    }
    let text = |key: &str, example: &str| {
        require(args, key, example).map(|v| v.as_str().unwrap_or_default().to_string())
    };
    match name {
        "observe" => observe(world, now, cursor, args),
        "query" => text("lua", "{\"lua\": \"return ctx:my_units()\"}").and_then(|lua| query(world, &lua)).into(),
        "command" => command(world, args).into(),
        "install_script" => install_script(world, args, campaign_tiers).into(),
        "remove_script" => {
            text("name", "{\"name\": \"focus_fire\"}").and_then(|name| remove_script(world, &name)).into()
        }
        "list_scripts" => list_scripts(world, args.get("name").and_then(Value::as_str)).into(),
        "events" => events(world, now, cursor, args),
        "screenshot" => screenshot(world, now),
        "story" => story(world, now, args),
        "explore" => explore(world, now, args),
        "time" => time(world, now, cursor, args),
        other => Call::error(format!(
            "unknown tool '{other}'. Tools: observe, query, command, install_script, remove_script, \
             list_scripts, events, screenshot, story, explore, time"
        )),
    }
}

pub fn clock(tick: u64) -> String {
    let s = tick / 10;
    format!("{}:{:02}", s / 60, s % 60)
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
    let player = world.resource::<CommanderSession>().player_id;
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
    if strait::running(world) {
        let (orders, value) = strait::run_lua(world, "query", lua, QUERY_BUDGET, QUERY_INSTRUCTIONS)?;
        return Ok(json!({"result": value, "orders_dropped": orders.len()}));
    }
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

fn command(world: &mut World, args: &Value) -> Result<Value, String> {
    let player = world.resource::<CommanderSession>().player_id;
    let orders = args.get("orders").and_then(Value::as_array);
    let lua = args.get("lua").and_then(Value::as_str);
    if orders.is_none() && lua.is_none() && args.get("plan").is_none() {
        return Err("give 'orders' (a list) or 'lua'. Example: {\"orders\":[{\"do\":\"attack_move\",\"units\":\"army\",\"x\":40,\"y\":12}]}".into());
    }
    let mut out = json!({"clock": clock(tick_of(world))});
    if strait::running(world) {
        note_plan(world, args);
        if let Some(lua) = lua {
            let (given, value) = strait::run_lua(world, "command", lua, LIEUTENANT_BUDGET, QUERY_INSTRUCTIONS)?;
            (out["lua_orders"], out["lua_result"]) = (json!(given.len()), value);
            world.resource_mut::<StraitCommands>().0.extend(given);
        }
        let (issued, errors) = strait::take_orders(world, orders.map_or(&[][..], Vec::as_slice));
        out["issued"] = json!(issued);
        if !errors.is_empty() {
            out["errors"] = json!(errors);
        }
        return Ok(out);
    }
    // The Lua chunk runs first: if it fails, nothing in the call is issued.
    let mut from_lua = Vec::new();
    if let Some(lua) = lua {
        let (mut orders, value, left) = run_lua(world, "command", lua, LIEUTENANT_BUDGET, true)
            .map_err(|e| format!("{e} Nothing was issued, orders included."))?;
        // The same ownership rule as the orders list: the sim would drop
        // these silently, so say which ids were not yours.
        let snap = visible_snapshot(world, player);
        let skipped = super::keep_own_units(&snap, &mut orders);
        out["lua_orders"] = json!(orders.len());
        if !skipped.is_empty() {
            out["lua_skipped_units"] = json!(skipped);
            out["lua_note"] = json!("those ids are not your living units (ids come from observe); orders naming only them were dropped");
        }
        out["lua_result"] = value;
        out["budget_left"] = json!(left);
        from_lua = orders;
    }
    note_plan(world, args);
    let mut outcome = take_orders(world, player, orders.map_or(&[][..], Vec::as_slice));
    out["issued"] = json!(outcome.go.len() + outcome.run.len());
    if outcome.wait > 0 {
        out["wait_for_food_or_room"] = json!(outcome.wait);
    }
    for (key, rows) in [("notes", outcome.notes), ("errors", outcome.errors)] {
        if !rows.is_empty() {
            out[key] = json!(rows);
        }
    }
    outcome.go.extend(from_lua);
    let held = held_by_the_person(world, &outcome.go);
    if held > 0 {
        out["player_has"] = json!(format!("{held} of these units: the player gave them an order just now"));
    }
    push_orders(world, player, outcome.go);
    if !outcome.run.is_empty() {
        world.get_resource_or_insert_with(ManualScriptTriggers::default).triggered.extend(outcome.run);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Lieutenants
// ---------------------------------------------------------------------------

fn install_script(world: &mut World, args: &Value, campaign_tiers: bool) -> Result<Value, String> {
    let player = world.resource::<CommanderSession>().player_id;
    let text = |key: &str| args.get(key).and_then(Value::as_str).filter(|t| !t.trim().is_empty()).map(String::from);
    let (ready, lua) = (text("ready"), text("lua"));
    let name = text("name").or(ready.clone()).ok_or("install_script needs 'name'")?;
    let lua = match (lua, ready) {
        (Some(lua), _) => lua,
        (None, Some(ready)) => {
            let snap = visible_snapshot(world, player);
            ready::text(world, &snap, &ready)
                .ok_or_else(|| format!("no lieutenant '{ready}' stands ready: {:?}", READY.map(|(n, ..)| n)))?
        }
        _ => return Err("install_script needs 'lua', its text, or 'ready', one that stands ready (see list_scripts)".into()),
    };

    try_out(world, &name, &lua).map_err(|e| format!("not installed: {e}"))?;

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
        of_a_commander(&mut reg);
    }
    note_plan(world, args);
    let summary = script_summary(&reg);
    let mut registry = world.resource_mut::<ScriptRegistry>();
    let replaced = registry.find_for(player, &name).is_some();
    registry.scripts.retain(|s| !(s.player_id == player && s.name == name));
    registry.register(reg);
    Ok(json!({"installed": summary, "replaced": replaced}))
}

/// Run a text once against the world as it is; its orders are dropped.
fn try_out(world: &mut World, name: &str, lua: &str) -> Result<(), String> {
    if strait::running(world) {
        strait::run_lua(world, name, lua, LIEUTENANT_BUDGET, LIEUTENANT_INSTRUCTIONS).map(|_| ())
    } else {
        run_lua(world, name, lua, LIEUTENANT_BUDGET, false).map(|_| ())
    }
}

/// A lieutenant gets another text from the person who plays, tried out like any
/// other: if it fails, the old one stays. What its commander has set beside the
/// text stays too, but for what the person changed in the notes at its top
/// (`@interval` and so on). Whoever is not there yet is installed.
pub fn rewrite_script(world: &mut World, name: &str, lua: &str) -> Result<(), String> {
    ensure_resources(world);
    let player = world.resource::<CommanderSession>().player_id;
    let wrong = |why: String| super::what_is_wrong(&why);
    if world.resource::<ScriptRegistry>().find_for(player, name).is_none() {
        return install_script(world, &json!({"name": name, "lua": lua}), false).map(|_| ()).map_err(wrong);
    }
    try_out(world, name, lua).map_err(wrong)?;
    let mut registry = world.resource_mut::<ScriptRegistry>();
    let Some(script) = registry.scripts.iter_mut().find(|s| s.player_id == player && s.name == name) else {
        return Ok(());
    };
    let was = ScriptRegistration::from_source(&script.source, name, player);
    let is = ScriptRegistration::from_source(lua, name, player);
    script.source = lua.to_string();
    if is.tick_interval != was.tick_interval {
        script.tick_interval = is.tick_interval;
    }
    if is.events != was.events {
        script.events = is.events;
    }
    if is.unit_filter != was.unit_filter {
        script.unit_filter = is.unit_filter;
    }
    if is.squad_filter != was.squad_filter {
        script.squad_filter = is.squad_filter;
    }
    if is.when_condition != was.when_condition {
        script.when_condition = is.when_condition;
    }
    if is.activation_mode != was.activation_mode {
        script.activation_mode = is.activation_mode;
    }
    if is.intents != was.intents {
        script.intents = is.intents;
    }
    Ok(())
}

/// A lieutenant that somebody wrote for an earlier battle comes along into this
/// one, without being tried out: there is nobody here yet.
pub fn bring_along(world: &mut World, name: &str, lua: &str, enabled: bool) {
    ensure_resources(world);
    let player = world.resource::<CommanderSession>().player_id;
    let mut script = ScriptRegistration::from_source(lua, name, player);
    script.name = name.to_string();
    script.enabled = enabled;
    script.honest_fog = true;
    of_a_commander(&mut script);
    world.resource_mut::<ScriptRegistry>().register(script);
}

/// What a commander's lieutenant may use.
fn of_a_commander(script: &mut ScriptRegistration) {
    script.tier = Some(ToolTier::Advanced);
    script.budget = Some(LIEUTENANT_BUDGET);
    script.instruction_limit = Some(LIEUTENANT_INSTRUCTIONS);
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
    let player = world.resource::<CommanderSession>().player_id;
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
    let player = world.resource::<CommanderSession>().player_id;
    let registry = world.resource::<ScriptRegistry>();
    if let Some(name) = name {
        let script = registry
            .find_for(player, name)
            .ok_or_else(|| format!("no script '{name}' (list_scripts with no name lists them)"))?;
        let mut out = script_summary(script);
        out["source"] = json!(script.source);
        return Ok(out);
    }
    let stand_ready: Vec<Value> = READY.iter().map(|(name, what, ..)| json!({"ready": name, "does": what})).collect();
    Ok(json!({
        "scripts": registry.scripts_for_player(player).iter().map(|s| script_summary(s)).collect::<Vec<_>>(),
        "stand_ready": stand_ready,
    }))
}

// ---------------------------------------------------------------------------
// events, story, explore, time
// ---------------------------------------------------------------------------

/// The longest `events` waits, in milliseconds.
const LONGEST_WAIT: u64 = 30_000;

fn events(world: &mut World, now: f64, cursor: &EventCursor, args: &Value) -> Call {
    let max = args.get("max").and_then(Value::as_u64).unwrap_or(50).clamp(1, 200) as usize;
    let wait = args.get("wait_ms").and_then(Value::as_u64).unwrap_or(0).min(LONGEST_WAIT);
    // A session's first call starts at the top of the log, as
    // time(advance)'s unread counts.
    let since = args.get("since").and_then(Value::as_u64).or(*cursor.lock().unwrap()).unwrap_or(0);
    let (cursor, deadline) = (cursor.clone(), now + wait as f64 / 1000.0);
    Call::until(world, now, move |world, now| {
        let (events, dropped) = world.resource::<CommanderEvents>().since(since, max);
        if events.is_empty() && now < deadline {
            return None;
        }
        let next = events.last().map_or(since, |e| e.seq + 1);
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
        Some(ToolOutput::json(out))
    })
}

fn screenshot(world: &mut World, now: f64) -> Call {
    let Some(mut requests) = world.get_resource_mut::<ScreenshotRequests>() else {
        return Call::error("this game has no screen (headless sim): use observe");
    };
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    requests.0.push(tx);
    let rx = Mutex::new(rx);
    Call::until(world, now, move |_, later| match rx.lock().unwrap().try_recv() {
        Ok(Ok(png)) => Some(ToolOutput::png(png)),
        Ok(Err(why)) => Some(ToolOutput::error(why)),
        Err(_) if later - now > 10.0 => Some(ToolOutput::error("no frame was captured within 10 s")),
        Err(_) => None,
    })
}

/// The presentation layer has taken every request, and has had a picture or
/// two to show what came of it.
struct Taken {
    since: f64,
    empty_since: Option<f64>,
}

impl Taken {
    fn new(now: f64) -> Self {
        Self { since: now, empty_since: None }
    }

    fn look(&mut self, world: &World, now: f64) -> bool {
        let inbox = world.resource::<CommanderInbox>();
        if inbox.story.is_empty() && inbox.explore.is_empty() {
            self.empty_since.get_or_insert(now);
        }
        self.empty_since.is_some_and(|at| now - at > 0.15) || now - self.since > 3.0
    }
}

fn story(world: &mut World, now: f64, args: &Value) -> Call {
    let action = match args.get("action").and_then(Value::as_str) {
        Some("advance") => StoryAction::Advance,
        Some("skip") => StoryAction::Skip,
        Some("choose") => match args.get("option").and_then(Value::as_u64) {
            Some(n) => StoryAction::Choose(n as usize),
            None => return Call::error("choose needs 'option', the 0-based index of a choice from observe"),
        },
        Some("start") => match (args.get("mission").and_then(Value::as_str), args.get("skirmish")) {
            (Some(m), _) => StoryAction::Start(m.to_string()),
            (None, Some(wanted)) => match skirmish(wanted) {
                Ok(action) => action,
                Err(why) => return Call::error(why),
            },
            _ => return Call::error("start needs 'skirmish': {} or 'mission', such as \"prologue\""),
        },
        Some("retry") => StoryAction::Retry,
        _ => return Call::error("action must be advance, skip, choose, start or retry"),
    };
    let view = world.resource::<CommanderView>().clone();
    if view.scene.is_empty() {
        return Call::error("this is a bare sim with no story; story works in the live game");
    }
    let skipped = view.dialogue.filter(|_| action == StoryAction::Skip).map(|d| {
        std::iter::once(format!("{}: {}", d.speaker, d.text)).chain(d.upcoming).collect::<Vec<_>>()
    });
    world.resource_mut::<CommanderInbox>().story.push(action);
    let mut taken = Taken::new(now);
    Call::until(world, now, move |world, now| {
        taken.look(world, now).then(|| {
            let mut out = scene_view(world, false);
            if let Some(skipped) = &skipped {
                out["skipped"] = json!(skipped);
            }
            ToolOutput::json(out)
        })
    })
}

/// Six armies and three levels, by the names a person calls them.
fn skirmish(wanted: &Value) -> Result<StoryAction, String> {
    let text = |key: &str| wanted.get(key).and_then(Value::as_str).map(str::to_lowercase);
    let army = |key: &str| {
        text(key)
            .map(|name| {
                Ok(match name.as_str() {
                    "cats" => Faction::CatGpt,
                    "mice" => Faction::TheClawed,
                    "badgers" => Faction::SeekersOfTheDeep,
                    "crows" => Faction::TheMurder,
                    "raccoons" => Faction::Llama,
                    "frogs" => Faction::Croak,
                    other => return Err(format!("'{other}' is no army: cats, mice, badgers, crows, raccoons, frogs")),
                })
            })
            .transpose()
    };
    let level = match text("level").as_deref() {
        None => None,
        Some("easy") => Some(AiDifficulty::Easy),
        Some("normal") => Some(AiDifficulty::Medium),
        Some("hard") => Some(AiDifficulty::Hard),
        Some(other) => return Err(format!("'{other}' is no level: easy, normal, hard")),
    };
    let map = text("map");
    if map.as_ref().is_some_and(|m| !["ford", "terraces", "woods"].contains(&m.as_str())) {
        return Err("map is ford, terraces or woods".into());
    }
    Ok(StoryAction::Skirmish { map, mine: army("mine")?, enemy: army("enemy")?, level })
}

/// The scene after an action: dialogue, choice, and the explore scene. Its
/// list of things only when asked: `explore look` and `observe` carry that.
fn scene_view(world: &World, things: bool) -> Value {
    let view = world.resource::<CommanderView>();
    let mut explore = json!(view.explore);
    if !things && let Some(e) = explore.as_object_mut() {
        e.remove("things");
    }
    json!({
        "scene": view.scene, "mission": view.mission, "dialogue": view.dialogue,
        "choice": view.choice, "explore": explore,
    })
}

/// So long the hero may take to walk up to something, and what it does there
/// may last, in seconds.
const WALK_UP: f64 = 20.0;
const LONGEST_DEED: f64 = 30.0;

fn explore(world: &mut World, now: f64, args: &Value) -> Call {
    let action = match args.get("action").and_then(Value::as_str) {
        Some("look") => None,
        Some("walk") => match (args.get("x").and_then(Value::as_i64), args.get("y").and_then(Value::as_i64)) {
            (Some(x), Some(y)) => Some(ExploreAction::Walk(GridPos::new(x as i32, y as i32))),
            _ => return Call::error("walk needs x and y, a tile from explore look"),
        },
        Some("interact") => match args.get("id").and_then(Value::as_str) {
            Some(id) => Some(ExploreAction::Interact(id.to_string())),
            None => return Call::error("interact needs 'id', a thing or NPC id from explore look"),
        },
        _ => return Call::error("action must be walk, interact or look"),
    };
    if world.resource::<CommanderView>().explore.is_none() {
        return Call::error("not in an explore scene right now (see observe.scene)");
    }
    let Some(action) = action else {
        return Ok(scene_view(world, true)).into();
    };
    let interact = matches!(action, ExploreAction::Interact(_));
    let cursor = world.resource::<CommanderEvents>().cursor();
    world.resource_mut::<CommanderInbox>().explore.push(action);
    if !interact {
        let mut taken = Taken::new(now);
        return Call::until(world, now, move |world, now| {
            taken.look(world, now).then(|| ToolOutput::json(scene_view(world, false)))
        });
    }
    // Walking up takes a while: wait for the press, or a refusal. A timed
    // action (working, a workout) then keeps the scene busy: wait for it to
    // end as well, and report what was said.
    let mut pressed: Option<f64> = None;
    Call::until(world, now, move |world, later| {
        let (log, _) = world.resource::<CommanderEvents>().since(cursor, 100);
        let Some(at) = pressed else {
            if let Some(failed) = log.iter().find(|e| e.kind == "interact_failed") {
                let why = failed.data["reason"].as_str().unwrap_or("could not interact");
                return Some(ToolOutput::error(why));
            }
            if log.iter().any(|e| e.kind == "interacted") {
                pressed = Some(later);
            } else if later - now > WALK_UP {
                return Some(ToolOutput::error(
                    "the hero did not get there within 20 s; walk closer or check explore look",
                ));
            }
            return None;
        };
        let view = world.resource::<CommanderView>();
        let busy = view.explore.as_ref().is_some_and(|e| e.busy) && view.dialogue.is_none();
        if later - at < 0.3 || busy && later - at < LONGEST_DEED {
            return None;
        }
        let said: Vec<String> = log
            .iter()
            .filter(|e| e.kind == "said" || e.kind == "dialogue")
            .map(|e| match e.data.get("line") {
                Some(l) => l.as_str().unwrap_or_default().to_string(),
                None => format!(
                    "{}: {}",
                    e.data["speaker"].as_str().unwrap_or_default(),
                    e.data["text"].as_str().unwrap_or_default()
                ),
            })
            .collect();
        let mut out = scene_view(world, false);
        out["said"] = json!(said);
        Some(ToolOutput::json(out))
    })
}

fn time(world: &mut World, now: f64, cursor: &EventCursor, args: &Value) -> Call {
    let action = args.get("action").and_then(Value::as_str).unwrap_or("status");
    let session = world.resource::<CommanderSession>();
    if matches!(action, "pause" | "speed") && session.waits_for_nobody {
        return Call::error(
            "this battle runs in real time and waits for nobody. Let lieutenants (install_script) act while you think",
        );
    }
    match action {
        "status" => {}
        "realtime" | "pause" => {
            let mut s = world.resource_mut::<CommanderSession>();
            s.mode = if action == "pause" { TimeMode::Paused } else { TimeMode::Realtime };
            s.run_until = None;
        }
        "speed" => {
            let Some(speed) = args.get("speed").and_then(Value::as_f64) else {
                return Call::error("speed needs 'speed', for example 2.0");
            };
            world.resource_mut::<CommanderSession>().speed = speed.clamp(0.25, 8.0) as f32;
        }
        // A battle in real time goes on by itself: whoever waits wants to see.
        "advance" if session.waits_for_nobody => {
            let ticks = args.get("ticks").and_then(Value::as_u64).unwrap_or(50);
            return observe(world, now, cursor, &json!({"wait": ticks as f64 / 10.0}));
        }
        "advance" => {
            let ticks = args.get("ticks").and_then(Value::as_u64).unwrap_or(50).clamp(1, 600);
            let until: Vec<String> = match args.get("until").and_then(Value::as_array) {
                Some(kinds) => kinds.iter().filter_map(Value::as_str).map(String::from).collect(),
                None => DEFAULT_STOPS.iter().map(|s| s.to_string()).collect(),
            };
            return advance(world, now, cursor, ticks, until);
        }
        other => {
            return Call::error(format!("unknown time action '{other}': status, realtime, pause, advance, speed"));
        }
    }
    let tick = tick_of(world);
    let s = world.resource::<CommanderSession>();
    Ok(json!({"tick": tick, "clock": clock(tick), "mode": s.mode, "speed": s.speed})).into()
}

pub fn tick_of(world: &World) -> u64 {
    world.get_resource::<SimClock>().map_or(0, |c| c.tick)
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

/// Wait until so many ticks have passed, or something happens. In the
/// commander's pause the sim runs so far and no further (`run_until`): whoever
/// owns its clock steps it.
fn advance(world: &mut World, now: f64, cursor: &EventCursor, ticks: u64, mut until: Vec<String>) -> Call {
    let target = tick_of(world) + ticks;
    let first_new = world.resource::<CommanderEvents>().cursor();
    let unread_since = cursor.lock().unwrap().unwrap_or(0);
    // A hero the mission needs alive being hit always stops time, unless
    // the caller asked never to stop (`until: []`).
    if !until.is_empty() && !until.iter().any(|k| k == "hero_under_attack") {
        until.push("hero_under_attack".into());
    }
    let mut session = world.resource_mut::<CommanderSession>();
    if session.mode == TimeMode::Paused {
        session.run_until = Some(target);
    }
    let deadline = now + ticks as f64 / 10.0 / session.sim_speed() as f64 * 2.0 + 5.0;
    Call::until(world, now, move |world, now| {
        let tick = tick_of(world);
        let log = world.resource::<CommanderEvents>();
        let stopped_by = log.since(first_new, 512).0.into_iter().find(|e| until.contains(&e.kind)).map(|e| e.kind);
        let short = tick < target && stopped_by.is_none();
        if short && now < deadline {
            return None;
        }
        let next = log.cursor();
        let mut session = world.resource_mut::<CommanderSession>();
        session.run_until = None;
        // new_events: what this advance logged. unread: what an events call
        // without since returns (everything since your last events call).
        let mut out = json!({
            "tick": tick,
            "clock": clock(tick),
            "mode": session.mode,
            "new_events": next.saturating_sub(first_new),
            "unread": next.saturating_sub(unread_since),
        });
        if let Some(kind) = stopped_by {
            out["stopped_by"] = json!(kind);
        } else if short {
            out["note"] = json!("time stopped short: the game is not simulating (a menu, briefing, dialogue pause or the end screen)");
        }
        Some(ToolOutput::json(out))
    })
}
