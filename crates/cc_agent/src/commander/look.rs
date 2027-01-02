//! The `observe` tool: everything one side can see and has to know, in rows.
//! It can wait first, until something happens, and it says what happened since
//! the last look, so that one call is a whole turn of watching.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde_json::{Map, Value, json};

use cc_core::abilities::{AbilityActivation, ability_def, unit_abilities};
use cc_core::building_stats::building_stats;
use cc_core::commands::EntityId;
use cc_core::components::{Born, Dead, HeroIdentity, Owner, Position, UnitKind, WaveMember};
use cc_core::coords::GridPos;
use cc_core::mission::GuideMark;
use cc_core::terrain::TerrainType;
use cc_core::unit_stats::base_stats;
use cc_core::upgrade_stats::upgrade_stats;
use cc_sim::campaign::state::CampaignState;
use cc_sim::systems::parcel_system::{PARCEL_FOOD, Parcel};
use cc_sim::resources::{GameState, Holds, MapResource, SpawnPositions};

use super::ToolOutput;
use super::call::Call;
use super::events::{CommanderEvent, CommanderEvents};
use super::frontier::{EventCursor, clock};
use super::orders::{Wishes, is_the_persons, locked_behind, side_of, waiting};
use super::session::{CommanderSession, CommanderView};
use crate::numbers::number;
use crate::script_registry::ScriptRegistry;
use crate::snapshot::{GameStateSnapshot, UnitSnapshot, sight_loss, visible_snapshot};

/// The longest `observe` waits, in seconds.
const LONGEST: f64 = 30.0;
/// In a fight something happens all the time: it waits at least so long.
const SHORTEST: f64 = 2.0;
/// What ends the waiting, and what ends it even at once.
const STIRS: [&str; 13] = [
    "under_attack", "enemy_spotted", "building_lost", "objective_done", "hero_under_attack", "fight_over", "script_error",
    "building_done", "missile_launched", "tanker_sunk", "tanker_arrived", "drone_lost", "base_hit",
];
const CRIES: [&str; 4] = ["player_said", "mission_over", "choice", "scene"];
/// As many events as one look reads.
const MOST_EVENTS: usize = 400;

pub fn observe(world: &mut World, now: f64, cursor: &EventCursor, args: &Value) -> Call {
    let flag = |key: &str| args.get(key).and_then(Value::as_bool).unwrap_or(false);
    let wait = args.get("wait").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, LONGEST);
    let read = *cursor.lock().unwrap();
    let (map, costs) = (flag("map"), flag("costs") || read.is_none());
    let since = read.unwrap_or(0);
    let cursor = cursor.clone();
    Call::until(world, now, move |world, later| {
        let log = world.resource::<CommanderEvents>();
        let (new, _) = log.since(since, MOST_EVENTS);
        let stirs = |kinds: &[&str]| new.iter().any(|e| kinds.contains(&e.kind.as_str()));
        let waited = later - now;
        if waited < wait && !stirs(&CRIES) && !(waited >= SHORTEST && stirs(&STIRS)) {
            return None;
        }
        *cursor.lock().unwrap() = Some(log.cursor());
        let mut out = match super::strait::see(world, costs) {
            Some(board) => json!({"scene": "strait", "strait": board}),
            None => see(world, map, costs),
        };
        out["new"] = json!(digest(new));
        Some(ToolOutput::json(out))
    })
}

/// Many small events as one row for each kind: a fight is one thing and not
/// forty. What is said or told keeps its own row.
fn digest(events: Vec<CommanderEvent>) -> Vec<Value> {
    let mut rows: Vec<(String, Map<String, Value>)> = Vec::new();
    for event in events {
        let Value::Object(data) = event.data else { continue };
        let joins = ["under_attack", "units_lost", "enemies_killed", "units_ready", "enemy_spotted", "script_error", "hero_under_attack"]
            .contains(&event.kind.as_str());
        let same = rows.iter_mut().find(|(kind, row)| joins && *kind == event.kind && row.get("script") == data.get("script"));
        let Some((_, row)) = same else {
            let mut row = data;
            row.insert("at".into(), json!(clock(event.tick)));
            rows.push((event.kind, row));
            continue;
        };
        for (key, new) in data {
            match (row.get_mut(&key), new) {
                (Some(Value::Object(old)), Value::Object(new)) => {
                    for (kind, n) in new {
                        let sum = old.get(&kind).and_then(Value::as_u64).unwrap_or(0) + n.as_u64().unwrap_or(0);
                        old.insert(kind, json!(sum));
                    }
                }
                (Some(Value::Array(old)), Value::Array(new)) if key == "ids" => old.extend(new),
                (Some(old), new) if key == "count" || key == "damage" => {
                    *old = json!(old.as_f64().unwrap_or(0.0) + new.as_f64().unwrap_or(0.0));
                }
                // The place and the health: as they are now.
                (_, new) => {
                    row.insert(key, new);
                }
            }
        }
        row.insert("to".into(), json!(clock(event.tick)));
    }
    rows.into_iter()
        .map(|(kind, mut row)| {
            row.insert("kind".into(), json!(kind));
            row.remove("count");
            Value::Object(row)
        })
        .collect()
}

pub fn hp_pct(u: &UnitSnapshot) -> i64 {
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

/// A row without the empty cells at its end.
fn row(cells: Value) -> Value {
    let Value::Array(mut cells) = cells else { return cells };
    while cells.last().is_some_and(Value::is_null) {
        cells.pop();
    }
    Value::Array(cells)
}

/// What the commander's player can see, compact.
fn see(world: &mut World, with_map: bool, with_costs: bool) -> Value {
    let player = world.resource::<CommanderSession>().player_id;
    let snap = visible_snapshot(world, player);
    let loss = sight_loss(world);
    let heroes = hero_tags(world);
    let tag = |id: u64| heroes.iter().find(|(h, _)| *h == id).map(|(_, t)| t.clone());
    let session = world.resource::<CommanderSession>().clone();
    let view = world.resource::<CommanderView>().clone();
    let side = side_of(&snap);
    let holds = world.get_resource::<Holds>();
    let persons = |id: EntityId| holds.is_some_and(|holds| is_the_persons(world, holds, id));

    let units: Vec<Value> = snap
        .my_units
        .iter()
        .filter(|u| !u.is_dead)
        .map(|u| {
            let state = if persons(u.id) { format!("{}, the player has it", state_of(u)) } else { state_of(u).into() };
            row(json!([u.id.0, u.kind.to_string(), u.pos.x, u.pos.y, hp_pct(u), state, tag(u.id.0)]))
        })
        .collect();
    let buildings: Vec<Value> = snap
        .my_buildings
        .iter()
        .map(|b| {
            let state = if b.under_construction {
                format!("building {}%", (b.construction_progress * 100.0).round())
            } else if !b.production_queue.is_empty() {
                format!("training {}", b.production_queue.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(","))
            } else if !b.research_queue.is_empty() {
                format!("researching {}", b.research_queue.join(","))
            } else if !building_stats(b.kind).can_produce.is_empty() {
                "trains nobody".into()
            } else {
                "ready".into()
            };
            let hp = (b.health_current.to_num::<f64>() / b.health_max.to_num::<f64>().max(1.0) * 100.0).round() as i64;
            json!([b.id.0, b.kind.to_string(), b.pos.x, b.pos.y, hp, state])
        })
        .collect();
    let enemies: Vec<Value> = snap
        .enemy_units
        .iter()
        .filter(|u| !u.is_dead)
        .map(|u| row(json!([u.id.0, u.kind.to_string(), u.pos.x, u.pos.y, hp_pct(u), tag(u.id.0)])))
        .collect();
    let enemy_buildings: Vec<Value> =
        snap.enemy_buildings.iter().map(|b| json!([b.id.0, b.kind.to_string(), b.pos.x, b.pos.y])).collect();
    // A heap is on every map, but how much is left of it one has to see.
    let deposits: Vec<Value> = snap
        .resource_deposits
        .iter()
        .map(|d| (d, snap.sees(d.pos, loss)))
        .filter(|(d, seen)| !seen || d.remaining > 0)
        .map(|(d, seen)| row(json!([d.id.0, d.resource_type.to_string(), d.pos.x, d.pos.y, seen.then_some(d.remaining)])))
        .collect();
    let purse = &snap.my_resources;

    let mut out = json!({
        "time": {"tick": snap.tick, "clock": clock(snap.tick), "mode": session.mode, "speed": session.speed},
        "resources": {
            "food": purse.food, "gpu_cores": purse.gpu_cores, "nfts": purse.nfts,
            "supply": format!("{}/{}", purse.supply, purse.supply_cap),
        },
        "units": {"cols": ["id", "kind", "x", "y", "hp%", "state", "hero"], "rows": units},
        "buildings": {"cols": ["id", "kind", "x", "y", "hp%", "state"], "rows": buildings},
        "enemies": {"cols": ["id", "kind", "x", "y", "hp%", "hero"], "rows": enemies},
        "enemy_buildings": {"cols": ["id", "kind", "x", "y"], "rows": enemy_buildings},
        "deposits": {"cols": ["id", "type", "x", "y", "left"], "rows": deposits},
    });
    let scene = if view.scene.is_empty() { "rts".to_string() } else { view.scene.clone() };
    out["scene"] = json!(scene);
    if let Some(m) = &view.mission {
        out["mission"] = json!(m);
    }
    let orders = world.get_resource::<Wishes>().map(waiting).unwrap_or_default();
    if !orders.is_empty() {
        out["waiting_orders"] = json!(orders);
    }
    let lieutenants: Vec<String> = world
        .resource::<ScriptRegistry>()
        .scripts_for_player(player)
        .iter()
        .map(|s| if s.enabled { s.name.clone() } else { format!("{} (switched off)", s.name) })
        .collect();
    out["lieutenants"] = json!(lieutenants);
    let homes = world.get_resource::<SpawnPositions>().map(|s| s.positions.clone()).unwrap_or_default();
    if let Some((_, at)) = homes.iter().find(|(p, _)| *p != player) {
        out["enemy_base"] = json!([at.x, at.y]);
    }
    // The player's small map shows it too.
    let parcels: Vec<Value> = world
        .query_filtered::<&Position, With<Parcel>>()
        .iter(world)
        .map(|at| at.world.to_grid())
        .map(|at| json!([at.x, at.y, format!("{PARCEL_FOOD} food for whoever steps on it")]))
        .collect();
    if !parcels.is_empty() {
        out["parcels"] = json!(parcels);
    }
    if let Some(GameState::Victory { winner }) = world.get_resource::<GameState>() {
        out["over"] = json!(if *winner == player { "victory" } else { "defeat" });
    }
    mission(world, &snap, &mut out);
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
    if with_costs {
        out["map"] = json!({"width": snap.map_width, "height": snap.map_height});
        out["costs"] = costs(&snap, &side);
    }
    if with_map {
        out["terrain"] = ascii_map(world, &snap);
    }
    out
}

/// What a mission asks for: its goals, and the line at the top of the player's
/// screen that says what to do next, with the place the arrow points at.
fn mission(world: &mut World, snap: &GameStateSnapshot, out: &mut Value) {
    let Some(campaign) = world.get_resource::<CampaignState>() else { return };
    let Some(mission) = campaign.current_mission.clone() else { return };
    out["mission"] = json!(mission.id);
    if let Some(result) = campaign.last_mission_result {
        out["over"] = json!(format!("{result:?}").to_lowercase());
        out["why"] = json!(campaign.last_failure_reason);
    }
    let done = |id: &str| campaign.objective_status.iter().any(|s| s.id == id && s.completed);
    out["objectives"] = mission
        .objectives
        .iter()
        .map(|o| json!({"id": o.id, "text": o.description, "primary": o.primary, "done": done(&o.id)}))
        .collect();
    let questions: Vec<Value> = campaign
        .questions
        .iter()
        .map(|q| json!({"prompt": q.prompt, "options": q.options.iter().map(|o| o.label.clone()).collect::<Vec<_>>()}))
        .collect();
    if !questions.is_empty() {
        out["questions"] = json!(questions);
    }
    let step = campaign.guide_shown.then(|| mission.guide.get(campaign.guide_step)).flatten();
    let Some(step) = step.map(|s| s.as_shown(campaign.guide_hint)) else { return };
    let at = step.marks().into_iter().find_map(|mark| match mark {
        GuideMark::Pos(at) => Some(at),
        GuideMark::House(kind) => snap.my_buildings.iter().find(|b| b.kind == kind).map(|b| b.pos),
        GuideMark::Wave(wave) => {
            let mut members = world.query_filtered::<(&WaveMember, &Position, &Owner), Without<Dead>>();
            members.iter(world).find(|(m, ..)| m.wave_id == wave).map(|(_, at, _)| at.world.to_grid())
        }
        GuideMark::Nowhere => None,
    });
    out["next_step"] = json!({"do": step.text, "how": step.hint, "at": at.map(|p| [p.x, p.y])});
}

/// Named heroes by unit id: "Kelpie, must survive, 24/120 HP". A hero's
/// stats differ from its base kind's row in cc://units.
fn hero_tags(world: &mut World) -> Vec<(u64, String)> {
    let mut q = world.query::<(Entity, &HeroIdentity, &cc_core::components::Health, Option<&Born>)>();
    q.iter(world)
        .map(|(e, h, hp, born)| {
            let must = if h.mission_critical { ", must survive" } else { "" };
            let (now, max) = (hp.current.to_num::<f64>().round(), hp.max.to_num::<f64>().round());
            (number(born, e).0, format!("{:?}{must}, {now}/{max} HP", h.hero_id))
        })
        .collect()
}

/// What this side can train, build and research, and for how much. It is told
/// once, so that nobody has to read the whole book of units in a battle.
fn costs(snap: &GameStateSnapshot, side: &cc_sim::ai::fsm::FactionMap) -> Value {
    let houses = [
        (side.hq, "the main house: lose it and you lose"),
        (side.barracks, "trains fighters"),
        (side.supply, "room for more units"),
        (side.resource_depot, "workers drop food here too: build it beside far food"),
        (side.tech, "trains the strong ones"),
        (side.research, "researches upgrades"),
        (side.defense_tower, "shoots at who comes near"),
        (side.garrison, "a strong place"),
    ];
    let mut from: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut kinds: Vec<UnitKind> = Vec::new();
    for house in houses.iter().map(|(k, _)| *k).chain(snap.my_buildings.iter().map(|b| b.kind)) {
        for kind in building_stats(house).can_produce {
            let houses = from.entry(kind.to_string()).or_default();
            if !houses.contains(&house.to_string()) {
                houses.push(house.to_string());
            }
            if !kinds.contains(kind) {
                kinds.push(*kind);
            }
        }
    }
    for u in &snap.my_units {
        if !kinds.contains(&u.kind) {
            kinds.push(u.kind);
        }
    }
    let active = |kind: UnitKind| -> Vec<String> {
        unit_abilities(kind)
            .iter()
            .filter(|a| !matches!(ability_def(**a).activation, AbilityActivation::Passive))
            .map(|a| format!("{a:?}"))
            .collect()
    };
    let train: Vec<Value> = kinds
        .into_iter()
        .map(|kind| {
            let s = base_stats(kind);
            row(json!([
                kind.to_string(), from.get(&kind.to_string()).map(|f| f.join("/")), s.food_cost, s.gpu_cost, s.supply_cost,
                s.train_time / 10, s.health.to_num::<f64>().round(), s.damage.to_num::<f64>().round(),
                (s.range.to_num::<f64>() * 10.0).round() / 10.0, s.attack_speed as f64 / 10.0,
                (s.speed.to_num::<f64>() * 100.0).round() / 10.0, active(kind),
                locked_behind(kind).map(|u| format!("{u:?}")),
            ]))
        })
        .collect();
    let build: Vec<Value> = houses
        .iter()
        .skip(1)
        .map(|(kind, what)| {
            let s = building_stats(*kind);
            json!([kind.to_string(), s.food_cost, s.gpu_cost, s.build_time / 10, s.supply_provided, what])
        })
        .collect();
    let research: Vec<Value> = side
        .research_upgrades
        .iter()
        .map(|u| {
            let s = upgrade_stats(*u);
            json!([format!("{u:?}"), s.food_cost, s.gpu_cost, s.research_time / 10])
        })
        .collect();
    json!({
        "train": {"cols": ["unit", "from", "food", "gpu", "supply", "secs", "hp", "damage", "range", "secs per hit", "tiles per sec", "abilities", "needs"], "rows": train},
        "build": {"cols": ["building", "food", "gpu", "secs", "supply+", "what for"], "rows": build},
        "research": {"cols": ["upgrade", "food", "gpu", "secs"], "rows": research},
    })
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
