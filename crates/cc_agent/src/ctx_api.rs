//! Every function a script can call on `ctx`: once, whichever machine runs the
//! script (`cc_lua`). `cc://lua-api` lists them from here.
//!
//! A function takes its arguments in order and writes what it returns. To add
//! one, add a line; nothing has to be compiled for the browser.

use std::str::FromStr;

use cc_core::commands::{AbilityTarget, EntityId};
use cc_core::components::{BuildingKind, ResourceType, UnitKind, UpgradeType};
use cc_core::coords::GridPos;
use cc_core::math::Fixed;
use cc_core::strait::{ComputeAllocation, ZeroDayState};
use cc_lua::wire::{In, Out, Value};

use crate::behaviors::{self, BehaviorResult};
use crate::script_context::{BlackboardValue, EnemyMemoryEntry, ScriptContext, ScriptEvent, UnitState};
use crate::snapshot::{BuildingSnapshot, UnitSnapshot};
use crate::strait_bindings::{self, StraitCommand, StraitSnapshot};
use crate::tool_tier::ToolTier;

type Done = Result<(), String>;
type Call = fn(&mut ScriptContext, &mut Arguments, &mut Out) -> Done;

pub struct Function {
    /// How a script calls it, and what it returns: `ctx.behaviors:kite_squad(unit_ids)`.
    pub signature: &'static str,
    call: Call,
}

impl Function {
    /// Its name for [`cc_lua::Job`]: `behaviors.kite_squad`.
    pub fn name(&self) -> String {
        let name = self.signature.split('(').next().unwrap_or_default();
        name.trim_start_matches("ctx").trim_start_matches([':', '.']).replace(':', ".")
    }

    pub fn call(&self, ctx: &mut ScriptContext, arguments: &[u8], results: &mut Out) -> Done {
        // Lua counts the `ctx` before the colon as the first.
        let mut arguments = Arguments { left: In(arguments), place: 1, map: ctx.map_size() };
        let given = ctx.commands.len();
        (self.call)(ctx, &mut arguments, results)?;
        ctx.count_orders(given)
    }
}

const fn f(signature: &'static str, call: Call) -> Function {
    Function { signature, call }
}

/// The functions of a script that has unlocked `tier`.
pub fn functions(tier: ToolTier, strait: bool) -> Vec<&'static Function> {
    let behaviors = BEHAVIORS.iter().filter(|(needs, _)| tier >= *needs).flat_map(|(_, f)| *f);
    let strait = STRAIT.iter().filter(|_| strait);
    CTX.iter().chain(behaviors).chain(strait).collect()
}

/// The functions on `ctx` itself.
pub fn ctx_functions() -> &'static [Function] {
    CTX
}

/// What a `@when` condition can ask.
pub fn condition_functions() -> Vec<&'static Function> {
    const NAMES: [&str; 5] = ["my_units", "enemy_units", "tick", "get_resources", "count_units"];
    CTX.iter().filter(|f| NAMES.contains(&f.name().as_str())).collect()
}

static CTX: &[Function] = &[
    // Units
    f("ctx:my_units(kind_filter?)", |ctx, a, out| {
        let kind = a.name()?;
        units(out, ctx.my_units(kind))
    }),
    f("ctx:enemy_units()", |ctx, _, out| units(out, ctx.enemy_units())),
    f("ctx:enemies_in_range(x, y, range)", |ctx, a, out| {
        let (at, range) = (a.tile()?, a.reach()?);
        units(out, ctx.enemies_in_range(at, range))
    }),
    f("ctx:allies_in_range(x, y, range)", |ctx, a, out| {
        let (at, range) = (a.tile()?, a.reach()?);
        units(out, ctx.allies_in_range(at, range))
    }),
    f("ctx:nearest_enemy(x, y)", |ctx, a, out| {
        let at = a.tile()?;
        maybe(out, ctx.nearest_enemy(at), unit)
    }),
    f("ctx:nearest_ally(x, y, kind?)", |ctx, a, out| {
        let (at, kind) = (a.tile()?, a.name()?);
        maybe(out, ctx.nearest_ally(at, kind), unit)
    }),
    f("ctx:threats_to(unit_id)", |ctx, a, out| {
        let found = ctx.state.unit_by_id(a.entity()?);
        units(out, found.map(|u| ctx.threats_to(u)).unwrap_or_default())
    }),
    f("ctx:targets_for(unit_id)", |ctx, a, out| {
        let found = ctx.state.unit_by_id(a.entity()?);
        units(out, found.map(|u| ctx.targets_for(u)).unwrap_or_default())
    }),
    f("ctx:distance_squared_between(a_id, b_id)", |ctx, a, out| {
        let (one, other) = (a.entity()?, a.entity()?);
        give(out, ctx.distance_squared_between(one, other))
    }),
    f("ctx:distance_squared_to_nearest_enemy(unit_id)", |ctx, a, out| {
        let id = a.entity()?;
        give(out, ctx.distance_squared_to_nearest_enemy(id))
    }),
    f("ctx:idle_units(kind?)", |ctx, a, out| {
        let kind = a.name()?;
        units(out, ctx.idle_units(kind))
    }),
    f("ctx:wounded_units(threshold)", |ctx, a, out| {
        let threshold = a.next()?;
        units(out, ctx.wounded_units(threshold))
    }),
    f("ctx:units_by_state(state_str)", |ctx, a, out| {
        let state: String = a.next()?;
        let state = match state.as_str() {
            "Moving" => UnitState::Moving,
            "Attacking" => UnitState::Attacking,
            "Idle" => UnitState::Idle,
            "Gathering" => UnitState::Gathering,
            _ => return Err(format!("Unknown unit state: {state}")),
        };
        units(out, ctx.units_by_state(state))
    }),
    f("ctx:count_units(kind?)", |ctx, a, out| {
        let kind = a.name()?;
        give(out, ctx.count_units(kind) as f64)
    }),
    f("ctx:army_supply()", |ctx, _, out| give(out, ctx.army_supply())),
    f("ctx:enemy_buildings()", |ctx, _, out| list(out, ctx.enemy_buildings(), building)),
    f("ctx:weakest_enemy_in_range(x, y, range)", |ctx, a, out| {
        let (at, range) = (a.tile()?, a.reach()?);
        maybe(out, ctx.weakest_enemy_in_range(at, range), unit)
    }),
    f("ctx:strongest_enemy_in_range(x, y, range)", |ctx, a, out| {
        let (at, range) = (a.tile()?, a.reach()?);
        maybe(out, ctx.strongest_enemy_in_range(at, range), unit)
    }),
    f("ctx:hp_pct(unit_id)", |ctx, a, out| {
        let id = a.entity()?;
        give(out, ctx.hp_pct(id))
    }),
    // Places
    f("ctx:position_at_range(from_x, from_y, target_x, target_y, desired_range)", |ctx, a, out| {
        let (from, target, range) = (a.tile()?, a.tile()?, a.steps()?);
        two(out, ctx.position_at_range(from, target, range).map(|p| (p.x, p.y)))
    }),
    f("ctx:safe_positions(unit_id, search_radius)", |ctx, a, out| {
        let (id, radius) = (a.entity()?, a.steps()?);
        let found = ctx.state.unit_by_id(id);
        list(out, found.map(|u| ctx.safe_positions(u, radius)).unwrap_or_default(), |out, p| {
            Row::new(out).put("x", p.x).put("y", p.y).end()
        })
    }),
    f("ctx:terrain_at(x, y)", |ctx, a, out| {
        let at = a.tile()?;
        give(out, ctx.terrain_at(at).map(|t| t.to_string()))
    }),
    f("ctx:elevation_at(x, y)", |ctx, a, out| {
        let at = a.tile()?;
        give(out, ctx.elevation_at(at) as u32)
    }),
    f("ctx:cover_at(x, y)", |ctx, a, out| {
        let at = a.tile()?;
        give(out, ctx.cover_at(at).to_string())
    }),
    f("ctx:is_passable(x, y)", |ctx, a, out| {
        let at = a.tile()?;
        give(out, ctx.is_passable(at))
    }),
    f("ctx:movement_cost(x, y) → number (multiplier) or nil if impassable", |ctx, a, out| {
        let at = a.tile()?;
        give(out, ctx.movement_cost(at))
    }),
    f("ctx:can_reach(from_x, from_y, to_x, to_y)", |ctx, a, out| {
        let (from, to) = (a.tile()?, a.tile()?);
        give(out, ctx.can_reach(from, to))
    }),
    f("ctx:path_length(from_x, from_y, to_x, to_y)", |ctx, a, out| {
        let (from, to) = (a.tile()?, a.tile()?);
        give(out, ctx.path_length(from, to))
    }),
    // Economy
    f("ctx:resources()", |ctx, _, out| resources(out, ctx)),
    f("ctx:nearest_deposit(x, y, kind?)", |ctx, a, out| {
        let (at, kind) = (a.tile()?, a.name::<ResourceType>()?);
        maybe(out, ctx.nearest_deposit(at, kind), |out, d| {
            Row::new(out)
                .put("id", d.id.0)
                .put("kind", d.resource_type.to_string())
                .put("x", d.pos.x)
                .put("y", d.pos.y)
                .put("remaining", d.remaining)
                .end()
        })
    }),
    f("ctx:my_buildings(kind_filter?)", |ctx, a, out| {
        let kind = a.name()?;
        list(out, ctx.my_buildings(kind), building)
    }),
    // The game
    f("ctx:tick()", |ctx, _, out| give(out, ctx.tick())),
    f("ctx:my_faction()", |ctx, _, out| give(out, ctx.my_faction().as_str())),
    f("ctx:map_size()", |ctx, _, out| {
        let (w, h) = ctx.map_size();
        give(out, w)?;
        give(out, h)
    }),
    // What is seen, and was seen
    f("ctx:is_visible(x, y) → bool", |ctx, a, out| give(out, ctx.is_visible(a.tile()?))),
    f("ctx:fog_state(x, y) → \"visible\" or \"fog\"", |ctx, a, out| give(out, ctx.fog_state(a.tile()?))),
    f("ctx:last_seen_enemies() → table of memory entries", |ctx, _, out| {
        list(out, ctx.last_seen_enemies(), |out, e| remembered(out, &e))
    }),
    f("ctx:last_seen_at(unit_id) → memory entry or nil", |ctx, a, out| {
        let id: u64 = a.next()?;
        maybe(out, ctx.last_seen_at(id), |out, e| remembered(out, &e))
    }),
    // Judging a fight
    f("ctx:threat_level(x, y, radius) → number", |ctx, a, out| {
        let (at, radius) = (a.tile()?, a.steps()?);
        give(out, ctx.threat_level(at, radius))
    }),
    f("ctx:army_strength() → {total_hp, total_dps, unit_count}", |ctx, _, out| {
        let army = ctx.army_strength();
        Row::new(out)
            .put("total_hp", army.total_hp)
            .put("total_dps", army.total_dps)
            .put("unit_count", army.unit_count)
            .end()
    }),
    // Events between scripts
    f("ctx:emit_event(name, data_string)", |ctx, a, _| {
        let (name, data): (String, String) = (a.next()?, a.next()?);
        ctx.make_room(name.len() + data.len())?;
        ctx.emit_event(name, data);
        Ok(())
    }),
    f("ctx:poll_events(name) → table of {name, data, tick}", |ctx, a, out| {
        let name: String = a.next()?;
        list(out, ctx.poll_events(&name), event)
    }),
    f("ctx:drain_events(name) → table of {name, data, tick}", |ctx, a, out| {
        let name: String = a.next()?;
        list(out, ctx.drain_events(&name), event)
    }),
    // The course of the battle
    f("ctx:game_phase() → \"early\", \"mid\", or \"late\"", |ctx, _, out| give(out, ctx.game_phase())),
    f(
        "ctx:expansion_sites() → table of {deposit_id, resource_type, x, y, remaining, distance_to_base}",
        |ctx, _, out| {
            list(out, ctx.expansion_sites(), |out, site| {
                Row::new(out)
                    .put("deposit_id", site.deposit_id)
                    .put("resource_type", site.resource_type)
                    .put("x", site.x)
                    .put("y", site.y)
                    .put("remaining", site.remaining)
                    .put("distance_to_base", site.distance_to_base)
                    .end()
            })
        },
    ),
    f(
        "ctx:predict_engagement({my_id1, my_id2}, {enemy_id1, enemy_id2}) → {winner, confidence, my_survivors, enemy_survivors}",
        |ctx, a, out| {
            let (mine, theirs) = (a.entities()?, a.entities()?);
            let guess = ctx.predict_engagement(&mine, &theirs);
            Row::new(out)
                .put("winner", guess.winner)
                .put("confidence", guess.confidence)
                .put("my_survivors", guess.my_survivors)
                .put("enemy_survivors", guess.enemy_survivors)
                .end()
        },
    ),
    // Squads
    f("ctx:squad_create(name, {id1, id2, ...})", |ctx, a, _| {
        let (name, ids): (String, Vec<u64>) = (a.next()?, a.next()?);
        ctx.make_room(name.len() + ids.len() * 8)?;
        ctx.squad_create(name, ids);
        Ok(())
    }),
    f("ctx:squad_add(name, {id1, id2})", |ctx, a, _| {
        let (name, ids): (String, Vec<u64>) = (a.next()?, a.next()?);
        ctx.make_room(name.len() + ids.len() * 8)?;
        ctx.squad_add(&name, ids);
        Ok(())
    }),
    f("ctx:squad_remove(name, {id1, id2})", |ctx, a, _| {
        let (name, ids): (String, Vec<u64>) = (a.next()?, a.next()?);
        ctx.squad_remove(&name, &ids);
        Ok(())
    }),
    f("ctx:squad_units(name) → table of unit IDs (auto-prunes dead)", |ctx, a, out| {
        let name: String = a.next()?;
        list(out, ctx.squad_units(&name), give)
    }),
    f("ctx:squad_centroid(name) → x, y (two return values) or nil, nil", |ctx, a, out| {
        let name: String = a.next()?;
        two(out, ctx.squad_centroid(&name))
    }),
    f("ctx:squad_disband(name)", |ctx, a, _| {
        let name: String = a.next()?;
        ctx.squad_disband(&name);
        Ok(())
    }),
    f("ctx:squad_list() → table of squad name strings", |ctx, _, out| list(out, ctx.squad_list(), give)),
    f("ctx:game_score() → number (positive = winning)", |ctx, _, out| give(out, ctx.game_score())),
    // Orders
    f("ctx:move_units(unit_ids, x, y)", |ctx, a, _| {
        let (ids, to) = (a.entities()?, a.tile()?);
        ctx.cmd_move(ids, to);
        Ok(())
    }),
    f("ctx:attack_units(unit_ids, target_id)", |ctx, a, _| {
        let (ids, target) = (a.entities()?, a.entity()?);
        ctx.cmd_attack(ids, target);
        Ok(())
    }),
    f("ctx:attack_move(unit_ids, x, y)", |ctx, a, _| {
        let (ids, to) = (a.entities()?, a.tile()?);
        ctx.cmd_attack_move(ids, to);
        Ok(())
    }),
    f("ctx:stop(unit_ids)", |ctx, a, _| {
        let ids = a.entities()?;
        ctx.cmd_stop(ids);
        Ok(())
    }),
    f("ctx:hold(unit_ids)", |ctx, a, _| {
        let ids = a.entities()?;
        ctx.cmd_hold(ids);
        Ok(())
    }),
    f("ctx:gather(unit_ids, deposit_id)", |ctx, a, _| {
        let (ids, deposit) = (a.entities()?, a.entity()?);
        ctx.cmd_gather(ids, deposit);
        Ok(())
    }),
    f("ctx:build(builder_id, building_type, x, y)", |ctx, a, _| {
        let (builder, kind, at) = (a.entity()?, a.next::<String>()?, a.tile()?);
        ctx.cmd_build(builder, known::<BuildingKind>(&kind, "building")?, at);
        Ok(())
    }),
    f("ctx:train(building_id, unit_type)", |ctx, a, _| {
        let (house, kind) = (a.entity()?, a.next::<String>()?);
        ctx.cmd_train(house, known::<UnitKind>(&kind, "unit")?);
        Ok(())
    }),
    f("ctx:ability(unit_id, slot, target_type, x?, y?, entity_id?)", |ctx, a, _| {
        let (id, slot, target) = ability(a)?;
        ctx.cmd_ability(id, slot, target);
        Ok(())
    }),
    f("ctx:research(building_id, upgrade_type)", |ctx, a, _| {
        let (house, upgrade) = (a.entity()?, a.next::<String>()?);
        ctx.cmd_research(house, known::<UpgradeType>(&upgrade, "upgrade")?);
        Ok(())
    }),
    f("ctx:cancel_queue(building_id)", |ctx, a, _| {
        ctx.cmd_cancel_queue(a.entity()?);
        Ok(())
    }),
    f("ctx:cancel_research(building_id)", |ctx, a, _| {
        ctx.cmd_cancel_research(a.entity()?);
        Ok(())
    }),
    f("ctx:set_control_group(group, unit_ids)", |ctx, a, _| {
        let (group, ids) = (a.next()?, a.entities()?);
        ctx.cmd_set_control_group(group, ids);
        Ok(())
    }),
    f("ctx:rally(building_id, x, y)", |ctx, a, _| {
        let (house, to) = (a.entity()?, a.tile()?);
        ctx.cmd_rally(house, to);
        Ok(())
    }),
    f("ctx:get_resources()", |ctx, _, out| resources(out, ctx)),
    f("ctx:resource_deposits()", |ctx, _, out| {
        list(out, ctx.resource_deposits(), |out, d| {
            Row::new(out)
                .put("id", d.id.0)
                .put("x", d.pos.x)
                .put("y", d.pos.y)
                .put("remaining", d.remaining)
                .put("kind", d.resource_type.to_string())
                .end()
        })
    }),
    // Notes that stay from one run to the next
    f("ctx:blackboard_get(key)", |ctx, a, out| {
        let key: String = a.next()?;
        match ctx.blackboard_get(&key) {
            Some(BlackboardValue::String(s)) => give(out, s.as_str()),
            Some(BlackboardValue::Number(n)) => give(out, *n),
            Some(BlackboardValue::Bool(b)) => give(out, *b),
            None => give(out, None::<bool>),
        }
    }),
    f("ctx:blackboard_set(key, value)", |ctx, a, _| {
        let key: String = a.next()?;
        let value = match a.next()? {
            Value::Nil => {
                ctx.blackboard_remove(&key);
                return Ok(());
            }
            Value::Bool(b) => BlackboardValue::Bool(b),
            Value::Number(n) => BlackboardValue::Number(n),
            Value::Text(s) => BlackboardValue::String(String::from_utf8(s).unwrap_or_default()),
            // A table or function cannot be kept.
            Value::Table(_) | Value::Opaque { .. } => return Ok(()),
        };
        let text = if let BlackboardValue::String(s) = &value { s.len() } else { 0 };
        ctx.make_room(key.len() + text)?;
        ctx.blackboard_set(key, value);
        Ok(())
    }),
    f("ctx:blackboard_keys()", |ctx, _, out| list(out, ctx.blackboard_keys(), |out, k| give(out, k.as_str()))),
    f("ctx:remaining_budget()", |ctx, _, out| give(out, ctx.remaining_budget())),
    // What things cost
    f("ctx:income_rate()", |ctx, _, out| {
        let income = ctx.income_rate();
        Row::new(out).put("food_per_tick", income.food_per_tick).put("gpu_per_tick", income.gpu_per_tick).end()
    }),
    f("ctx:can_afford(kind_str) — tries UnitKind first, then BuildingKind", |ctx, a, out| {
        let kind: String = a.next()?;
        give(
            out,
            match (kind.parse(), kind.parse()) {
                (Ok(unit), _) => ctx.can_afford_unit(unit),
                (_, Ok(building)) => ctx.can_afford_building(building),
                _ => false,
            },
        )
    }),
    f("ctx:time_until_afford(kind_str)", |ctx, a, out| {
        let kind: String = a.next()?;
        give(
            out,
            match (kind.parse(), kind.parse()) {
                (Ok(unit), _) => ctx.time_until_afford_unit(unit),
                (_, Ok(building)) => ctx.time_until_afford_building(building),
                _ => None,
            },
        )
    }),
    f("ctx:army_composition()", |ctx, _, out| counts(out, ctx.army_composition())),
    f("ctx:enemy_composition()", |ctx, _, out| counts(out, ctx.enemy_composition())),
    f("ctx:worker_saturation()", |ctx, _, out| {
        let workers = ctx.worker_saturation();
        Row::new(out)
            .put("total", workers.total)
            .put("gathering", workers.gathering)
            .put("idle", workers.idle)
            .end()
    }),
];

/// Whole manoeuvres, and the tier that unlocks them. They return how many
/// orders they gave.
static BEHAVIORS: &[(ToolTier, &[Function])] = &[
    (ToolTier::Basic, &[
        f("ctx.behaviors:assign_idle_workers()", |ctx, _, out| gave(out, behaviors::assign_idle_workers(ctx))),
        f("ctx.behaviors:attack_move_group(unit_ids, x, y)", |ctx, a, out| {
            let (ids, to) = (a.entities()?, a.tile()?);
            gave(out, behaviors::attack_move_group(ctx, &ids, to))
        }),
    ]),
    (ToolTier::Tactical, &[
        f("ctx.behaviors:focus_fire(attacker_ids, target_id)", |ctx, a, out| {
            let (ids, target) = (a.entities()?, a.entity()?);
            gave(out, behaviors::focus_fire(ctx, &ids, target))
        }),
        f("ctx.behaviors:kite_squad(unit_ids)", |ctx, a, out| {
            let ids = a.entities()?;
            gave(out, behaviors::kite_squad(ctx, &ids))
        }),
        f("ctx.behaviors:retreat_wounded(threshold)", |ctx, a, out| {
            let threshold = a.next()?;
            gave(out, behaviors::retreat_wounded(ctx, threshold))
        }),
        f("ctx.behaviors:defend_area(unit_ids, cx, cy, radius)", |ctx, a, out| {
            let (ids, middle, radius) = (a.entities()?, a.tile()?, a.reach()?);
            gave(out, behaviors::defend_area(ctx, &ids, middle, radius))
        }),
        f("ctx.behaviors:harass_economy(raider_ids)", |ctx, a, out| {
            let ids = a.entities()?;
            gave(out, behaviors::harass_economy(ctx, &ids))
        }),
        f("ctx.behaviors:scout_pattern(scout_id, waypoints)", |ctx, a, out| {
            let (scout, way) = (a.entity()?, a.waypoints()?);
            let way: Vec<GridPos> = way.into_iter().map(|(x, y)| a.on_map(x, y)).collect();
            gave(out, behaviors::scout_pattern(ctx, scout, &way))
        }),
        f("ctx.behaviors:focus_weakest(unit_ids, range)", |ctx, a, out| {
            let (ids, range) = (a.entities()?, a.reach()?);
            gave(out, behaviors::focus_weakest(ctx, &ids, range))
        }),
        f("ctx.behaviors:use_ability(unit_id, slot, target_type, x?, y?, entity_id?)", |ctx, a, out| {
            let (id, slot, target) = ability(a)?;
            gave(out, behaviors::use_ability(ctx, id, slot, target))
        }),
        f("ctx.behaviors:split_squads(unit_ids) → {melee={}, ranged={}, support={}}", |ctx, a, out| {
            let ids = a.entities()?;
            let (melee, ranged, support, _) = behaviors::split_squads(ctx, &ids);
            Row::new(out).put("melee", melee).put("ranged", ranged).put("support", support).end()
        }),
        f("ctx.behaviors:protect_unit(escort_ids, vip_id, guard_radius?)", |ctx, a, out| {
            let (ids, vip, radius) = (a.entities()?, a.entity()?, a.reach_or(5.0)?);
            gave(out, behaviors::protect_unit(ctx, &ids, vip, radius))
        }),
        f("ctx.behaviors:surround_target(unit_ids, target_id, ring_radius?)", |ctx, a, out| {
            let (ids, target, radius) = (a.entities()?, a.entity()?, a.reach_or(3.0)?);
            gave(out, behaviors::surround_target(ctx, &ids, target, radius))
        }),
    ]),
    (ToolTier::Strategic, &[
        f("ctx.behaviors:auto_produce(building_id, unit_type_str)", |ctx, a, out| {
            let (house, kind) = (a.entity()?, a.next::<String>()?);
            gave(out, behaviors::auto_produce(ctx, house, known(&kind, "unit")?))
        }),
        f("ctx.behaviors:balanced_production(building_id)", |ctx, a, out| {
            let house = a.entity()?;
            gave(out, behaviors::balanced_production(ctx, house))
        }),
        f("ctx.behaviors:expand_economy(builder_id)", |ctx, a, out| {
            let builder = a.entity()?;
            gave(out, behaviors::expand_economy(ctx, builder))
        }),
        f("ctx.behaviors:coordinate_assault(unit_ids, x, y)", |ctx, a, out| {
            let (ids, to) = (a.entities()?, a.tile()?);
            gave(out, behaviors::coordinate_assault(ctx, &ids, to))
        }),
    ]),
    (ToolTier::Advanced, &[
        f("ctx.behaviors:research_priority(building_id)", |ctx, a, out| {
            let house = a.entity()?;
            gave(out, behaviors::research_priority(ctx, house))
        }),
        f("ctx.behaviors:adaptive_defense(unit_ids, cx, cy, radius)", |ctx, a, out| {
            let (ids, middle, radius) = (a.entities()?, a.tile()?, a.reach()?);
            gave(out, behaviors::adaptive_defense(ctx, &ids, middle, radius))
        }),
    ]),
];

/// The strait of the dream sequence. Only while there is one.
static STRAIT: &[Function] = &[
    f("ctx.strait:my_drones() -> [{id, x, y, alive}]", |ctx, _, out| {
        list(out, &strait(ctx)?.drone_positions, |out, d| {
            Row::new(out).put("id", d.id).put("x", d.x).put("y", d.y).put("alive", d.alive).end()
        })
    }),
    f("ctx.strait:tanker_status() -> [{index, x, y, hp, arrived, destroyed}]", |ctx, _, out| {
        list(out, &strait(ctx)?.tanker_positions, |out, t| {
            Row::new(out)
                .put("index", t.index)
                .put("x", t.x)
                .put("y", t.y)
                .put("hp", t.hp)
                .put("arrived", t.arrived)
                .put("destroyed", t.destroyed)
                .end()
        })
    }),
    f("ctx.strait:visible_enemies() -> [{kind, x, y}]", |ctx, _, out| {
        list(out, &strait(ctx)?.visible_enemies, |out, e| {
            Row::new(out).put("kind", e.kind.as_str()).put("x", e.x).put("y", e.y).end()
        })
    }),
    f("ctx.strait:compute_status() -> {allocation, satellite_focal}", |ctx, _, out| {
        let now = strait(ctx)?;
        let mut row = Row::new(out).table("allocation", |row| {
            row.put("drone_vision", now.allocation.drone_vision)
                .put("satellite", now.allocation.satellite)
                .put("zero_day", now.allocation.zero_day)
        });
        if let Some((x, y)) = now.satellite_focal {
            row = row.table("satellite_focal", |row| row.put("x", x).put("y", y));
        }
        row.end()
    }),
    f("ctx.strait:logistics_status() -> {airstrike: {charges, max}, drone_rebuild: {charges, max}}", |ctx, _, out| {
        let now = strait(ctx)?;
        Row::new(out)
            .table("airstrike", |row| row.put("charges", now.airstrike_charges).put("max", now.airstrike_max_charges))
            .table("drone_rebuild", |row| {
                row.put("charges", now.drone_rebuild_charges).put("max", now.drone_rebuild_max_charges)
            })
            .end()
    }),
    // The older name of `patriot_status().count`.
    f("ctx.strait:interceptor_count() -> number", |ctx, _, out| give(out, strait(ctx)?.patriot_count)),
    f("ctx.strait:zero_day_status() -> {state, type?, progress?}", |ctx, _, out| {
        let slot = &strait(ctx)?.zero_day_slot;
        let row = Row::new(out).put("state", strait_bindings::zero_day_state_string(slot));
        let (kind, progress) = match slot {
            ZeroDayState::Building { exploit_type, progress, required } => {
                (exploit_type, if *required > 0.0 { *progress / *required } else { 1.0 })
            }
            ZeroDayState::Ready(kind) => (kind, 1.0),
            _ => return row.end(),
        };
        row.put("type", format!("{kind:?}").to_lowercase()).put("progress", progress).end()
    }),
    f("ctx.strait:mission_tick() -> number", |ctx, _, out| give(out, strait(ctx)?.mission_tick)),
    f("ctx.strait:map_size() -> width, height", |ctx, _, out| {
        let now = strait(ctx)?;
        give(out, now.map_width)?;
        give(out, now.map_height)
    }),
    f("ctx.strait:set_patrol(drone_id, waypoints)", |ctx, a, _| {
        let (drone_id, waypoints) = (a.next()?, a.waypoints()?);
        order(ctx, StraitCommand::SetPatrol { drone_id, waypoints })
    }),
    f("ctx.strait:set_satellite_focal(x, y)", |ctx, a, _| {
        let (x, y) = (a.next()?, a.next()?);
        order(ctx, StraitCommand::SetSatelliteFocal { x, y })
    }),
    // Brought to between 0 and 1, and to a sum of 1.
    f("ctx.strait:allocate_compute({drone_vision, satellite, zero_day})", |ctx, a, _| {
        let Value::Table(shares) = a.next()? else { return Err(a.wrong("expected a table")) };
        let share = |name: &str, without: f32| f32::take(field(&shares, name)).unwrap_or(without).clamp(0.0, 1.0);
        let (drone_vision, satellite, zero_day) =
            (share("drone_vision", 0.33), share("satellite", 0.33), share("zero_day", 0.34));
        let sum = drone_vision + satellite + zero_day;
        let shares = if sum > 0.0 {
            ComputeAllocation {
                drone_vision: drone_vision / sum,
                satellite: satellite / sum,
                zero_day: zero_day / sum,
            }
        } else {
            ComputeAllocation { drone_vision: 0.34, satellite: 0.33, zero_day: 0.33 }
        };
        order(ctx, StraitCommand::AllocateCompute(shares))
    }),
    f("ctx.strait:build_zero_day(type_str)", |ctx, a, _| {
        let kind: String = a.next()?;
        match strait_bindings::parse_zero_day_type(&kind) {
            Some(kind) => order(ctx, StraitCommand::BuildZeroDay(kind)),
            None => Ok(()),
        }
    }),
    f("ctx.strait:deploy_exploit(type_str, x, y)", |ctx, a, _| {
        let (kind, target_x, target_y): (String, _, _) = (a.next()?, a.next()?, a.next()?);
        match strait_bindings::parse_zero_day_type(&kind) {
            Some(exploit_type) => order(ctx, StraitCommand::DeployZeroDay { exploit_type, target_x, target_y }),
            None => Ok(()),
        }
    }),
    f("ctx.strait:drone_bomb(drone_id, x, y)", |ctx, a, _| {
        let (drone_id, target_x, target_y) = (a.next()?, a.next()?, a.next()?);
        order(ctx, StraitCommand::DroneBomb { drone_id, target_x, target_y })
    }),
    f("ctx.strait:drone_guard_base(drone_id)", |ctx, a, _| {
        let drone_id = a.next()?;
        order(ctx, StraitCommand::DroneGuardBase { drone_id })
    }),
    f("ctx.strait:drone_move_to(drone_id, x, y)", |ctx, a, _| {
        let (drone_id, x, y) = (a.next()?, a.next()?, a.next()?);
        order(ctx, StraitCommand::DroneMoveTo { drone_id, x, y })
    }),
    f("ctx.strait:call_airstrike(x, y)", |ctx, a, _| {
        let (x, y) = (a.next()?, a.next()?);
        order(ctx, StraitCommand::CallAirstrike { x, y })
    }),
    f("ctx.strait:rebuild_drone()", |ctx, _, _| order(ctx, StraitCommand::RebuildDrone)),
    f("ctx.strait:launch_all_boats()", |ctx, _, _| order(ctx, StraitCommand::LaunchAllBoats)),
    f("ctx.strait:hold_boats()", |ctx, _, _| order(ctx, StraitCommand::HoldBoats)),
    f("ctx.strait:set_patriot_mode(missiles_only)", |ctx, a, _| {
        let missiles_only = a.next()?;
        order(ctx, StraitCommand::SetPatriotMode { missiles_only })
    }),
    f("ctx.strait:patriot_status() -> {count, mode, base_hp}", |ctx, _, out| {
        let now = strait(ctx)?;
        Row::new(out)
            .put("count", now.patriot_count)
            .put("mode", strait_bindings::patriot_mode_string(&now.patriot_mode))
            .put("base_hp", now.base_hp)
            .end()
    }),
    f(
        "ctx.strait:convoy_status() -> {hold, total_boats, arrived, destroyed, spawned, min_win, max_lost}",
        |ctx, _, out| {
            let now = strait(ctx)?;
            Row::new(out)
                .put("hold", now.convoy_hold)
                .put("total_boats", now.total_tankers)
                .put("arrived", now.tankers_arrived)
                .put("destroyed", now.tankers_destroyed)
                .put("spawned", now.tankers_spawned)
                .put("min_win", now.min_tankers_win)
                .put("max_lost", now.max_tankers_lost)
                .end()
        },
    ),
    f("ctx.strait:incoming_threats() -> {shaheeds=[...], missiles=[...]}", |ctx, _, out| {
        let now = strait(ctx)?;
        Row::new(out)
            .list("shaheeds", &now.incoming_shaheeds, |out, s| {
                Row::new(out)
                    .put("id", s.entity_id)
                    .put("x", s.x)
                    .put("y", s.y)
                    .put("target", s.target.as_str())
                    .end()
            })
            .list("missiles", &now.incoming_missiles, |out, m| {
                Row::new(out).put("x", m.x).put("y", m.y).put("progress", m.progress).end()
            })
            .end()
    }),
    f("ctx.strait:drone_abilities(drone_id) -> {flare_cooldown, bomb_ready, mode}", |ctx, a, out| {
        let id: u32 = a.next()?;
        let row = Row::new(out);
        match strait(ctx)?.drone_positions.iter().find(|d| d.id == id) {
            Some(d) => row
                .put("flare_cooldown", d.flare_cooldown)
                .put("bomb_ready", d.bomb_ready)
                .put("mode", d.mode.as_str())
                .end(),
            None => row.end(),
        }
    }),
    f("ctx.strait:mission_outcome() -> nil | \"win\" | \"lose\"", |ctx, _, out| {
        let now = strait(ctx)?;
        let won = now.tankers_arrived >= now.min_tankers_win;
        give(out, now.mission_complete.then_some(if won { "win" } else { "lose" }))
    }),
];

fn strait<'c>(ctx: &'c ScriptContext) -> Result<&'c StraitSnapshot, String> {
    ctx.strait_snapshot.as_ref().ok_or_else(|| "There is no strait here".into())
}

fn order(ctx: &mut ScriptContext, order: StraitCommand) -> Done {
    ctx.strait_commands.push(order);
    Ok(())
}

// ---------------------------------------------------------------------------
// What a script passes
// ---------------------------------------------------------------------------

/// The arguments of a call, taken one after the other. What a script leaves
/// out is nil.
struct Arguments<'a> {
    left: In<'a>,
    place: usize,
    map: (u32, u32),
}

impl Arguments<'_> {
    fn next<T: FromScript>(&mut self) -> Result<T, String> {
        self.place += 1;
        let value = self.left.value().unwrap_or(Value::Nil);
        T::take(value).map_err(|e| self.wrong(&e))
    }

    fn wrong(&self, what: &str) -> String {
        format!("bad argument #{}: {what}", self.place)
    }

    fn entity(&mut self) -> Result<EntityId, String> {
        self.next().map(EntityId)
    }

    fn entities(&mut self) -> Result<Vec<EntityId>, String> {
        let ids: Vec<u64> = self.next()?;
        Ok(ids.into_iter().map(EntityId).collect())
    }

    /// A unit, building or resource by name. One the game does not know counts
    /// as left out.
    fn name<T: FromStr>(&mut self) -> Result<Option<T>, String> {
        let name: Option<String> = self.next()?;
        Ok(name.and_then(|n| n.parse().ok()))
    }

    fn tile(&mut self) -> Result<GridPos, String> {
        let (x, y) = (self.next()?, self.next()?);
        Ok(self.on_map(x, y))
    }

    /// A tile far off the map is taken as one nearer to it: the square of a
    /// distance has to stay below 32768 in the numbers the game reckons with.
    fn on_map(&self, x: i32, y: i32) -> GridPos {
        let (w, h) = (self.map.0 as i32, self.map.1 as i32);
        let beyond = (127 - w.max(h)).clamp(1, Self::BEYOND);
        GridPos::new(x.clamp(-beyond, w + beyond), y.clamp(-beyond, h + beyond))
    }

    /// The farthest off the map that a place can be.
    const BEYOND: i32 = 32;

    fn across(&self) -> i32 {
        self.map.0.max(self.map.1) as i32 + Self::BEYOND
    }

    /// A distance in whole tiles, at most across the map.
    fn steps(&mut self) -> Result<i32, String> {
        let steps: i32 = self.next()?;
        Ok(steps.clamp(-1, self.across()))
    }

    /// A distance, at most from corner to corner.
    fn reach(&mut self) -> Result<Fixed, String> {
        let tiles: f64 = self.next()?;
        Ok(self.within_map(tiles))
    }

    fn reach_or(&mut self, without: f64) -> Result<Fixed, String> {
        let tiles: Option<f64> = self.next()?;
        Ok(self.within_map(tiles.unwrap_or(without)))
    }

    fn within_map(&self, tiles: f64) -> Fixed {
        let farthest = (self.across() as f64 * 1.5).min(180.0);
        Fixed::from_num(if tiles.is_nan() { 0.0 } else { tiles.clamp(-1.0, farthest) })
    }

    /// A list of `{x = 1, y = 2}`. What is no such table is left out.
    fn waypoints(&mut self) -> Result<Vec<(i32, i32)>, String> {
        let points: Vec<Value> = self.next()?;
        let points = points.into_iter().map(|point| match point {
            Value::Table(point) => Ok(i32::take(field(&point, "x")).ok().zip(i32::take(field(&point, "y")).ok())),
            other => Err(self.wrong(&unfit(&other, "table", None))),
        });
        Ok(points.collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect())
    }
}

/// The kind and target of an ability.
fn ability(a: &mut Arguments) -> Result<(EntityId, u8, AbilityTarget), String> {
    let (id, slot, target): (_, _, String) = (a.entity()?, a.next()?, a.next()?);
    let (x, y, entity): (Option<i32>, Option<i32>, Option<u64>) = (a.next()?, a.next()?, a.next()?);
    let target = match target.as_str() {
        "self" => AbilityTarget::SelfCast,
        "position" => AbilityTarget::Position(
            a.on_map(x.ok_or("position target requires x")?, y.ok_or("position target requires y")?),
        ),
        "entity" => AbilityTarget::Entity(EntityId(entity.ok_or("entity target requires entity_id")?)),
        _ => return Err(format!("Unknown target type: {target}")),
    };
    Ok((id, slot, target))
}

fn known<T: FromStr>(name: &str, what: &str) -> Result<T, String> {
    name.parse().map_err(|_| format!("Unknown {what} type: {name}"))
}

fn field(table: &[(Value, Value)], name: &str) -> Value {
    let found = table.iter().find(|(key, _)| matches!(key, Value::Text(t) if t == name.as_bytes()));
    found.map_or(Value::Nil, |(_, value)| value.clone())
}

/// A type that an argument can have. Takes what Lua itself would take: numbers
/// for text, and text that reads as a number.
trait FromScript: Sized {
    fn take(value: Value) -> Result<Self, String>;
}

fn unfit(value: &Value, to: &str, why: Option<&str>) -> String {
    let from = match value {
        Value::Number(n) if (*n as i32) as f64 == *n => "integer",
        other => other.kind(),
    };
    let why = why.map(|w| format!(" ({w})")).unwrap_or_default();
    format!("error converting Lua {from} to {to}{why}")
}

fn number(value: &Value, to: &str) -> Result<f64, String> {
    let n = match value {
        Value::Number(n) => Some(*n),
        Value::Text(text) => str::from_utf8(text).ok().and_then(number_in),
        _ => None,
    };
    n.ok_or_else(|| unfit(value, to, Some("expected number or string coercible to number")))
}

/// The number a text reads as: `12`, ` 1.5e3 `, `0x1F`.
fn number_in(text: &str) -> Option<f64> {
    let text = text.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text),
    };
    match digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok().map(|n| sign * n as f64),
        None => text.parse().ok(),
    }
}

/// How Lua writes a number.
fn number_text(n: f64) -> String {
    let size = n.abs();
    if size == 0.0 || (1e-6..1e21).contains(&size) || !n.is_finite() {
        return if n.is_nan() { "nan".into() } else { n.to_string() };
    }
    let text = format!("{n:e}");
    match text.split_once('e') {
        Some((digits, power)) if !power.starts_with('-') => format!("{digits}e+{power}"),
        Some((digits, power)) if power.len() == 2 => format!("{digits}e-0{}", &power[1..]),
        _ => text,
    }
}

macro_rules! whole_numbers {
    ($($t:ty),*) => {$(
        impl FromScript for $t {
            fn take(value: Value) -> Result<Self, String> {
                let n = number(&value, stringify!($t))?.trunc();
                // One past the largest: that is a power of two, so it is exact.
                if n >= <$t>::MIN as f64 && n < <$t>::MAX as f64 + 1.0 {
                    Ok(n as $t)
                } else {
                    Err(unfit(&value, stringify!($t), Some("out of range")))
                }
            }
        }
    )*};
}
whole_numbers!(u8, i32, u32, u64);

impl FromScript for f64 {
    fn take(value: Value) -> Result<Self, String> {
        number(&value, "f64")
    }
}

impl FromScript for f32 {
    fn take(value: Value) -> Result<Self, String> {
        number(&value, "f32").map(|n| n as f32)
    }
}

impl FromScript for bool {
    fn take(value: Value) -> Result<Self, String> {
        Ok(!matches!(value, Value::Nil | Value::Bool(false)))
    }
}

impl FromScript for String {
    fn take(value: Value) -> Result<Self, String> {
        match value {
            Value::Text(text) => String::from_utf8(text)
                .map_err(|e| format!("error converting Lua string to String ({})", e.utf8_error())),
            Value::Number(n) => Ok(number_text(n)),
            other => Err(unfit(&other, "String", Some("expected string or number"))),
        }
    }
}

impl FromScript for Value {
    fn take(value: Value) -> Result<Self, String> {
        Ok(value)
    }
}

impl<T: FromScript> FromScript for Option<T> {
    fn take(value: Value) -> Result<Self, String> {
        match value {
            Value::Nil => Ok(None),
            value => T::take(value).map(Some),
        }
    }
}

/// The values at 1, 2, 3 and so on, up to the first that is missing.
impl<T: FromScript> FromScript for Vec<T> {
    fn take(value: Value) -> Result<Self, String> {
        let Value::Table(mut pairs) = value else {
            return Err(unfit(&value, "list", Some("expected table")));
        };
        pairs.retain(|(key, _)| matches!(key, Value::Number(_)));
        let place = |key: &Value| if let Value::Number(n) = key { *n } else { 0.0 };
        pairs.sort_by(|(a, _), (b, _)| place(a).total_cmp(&place(b)));
        let from_one = pairs.into_iter().skip_while(|(key, _)| place(key) < 1.0);
        from_one
            .zip(1..)
            .take_while(|((key, _), i)| place(key) == f64::from(*i))
            .map(|((_, value), _)| T::take(value))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// What a script gets back
// ---------------------------------------------------------------------------

/// A value that a function can return.
trait ToScript {
    fn write(self, out: &mut Out);
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl ToScript for $t {
            fn write(self, out: &mut Out) {
                out.number(self as f64);
            }
        }
    )*};
}
numbers!(u32, i32, u64, f32, f64);

impl ToScript for Fixed {
    fn write(self, out: &mut Out) {
        out.number(self.to_num());
    }
}

impl ToScript for bool {
    fn write(self, out: &mut Out) {
        out.bool(self);
    }
}

impl ToScript for &str {
    fn write(self, out: &mut Out) {
        out.text(self);
    }
}

impl ToScript for String {
    fn write(self, out: &mut Out) {
        out.text(self);
    }
}

impl ToScript for EntityId {
    fn write(self, out: &mut Out) {
        out.number(self.0 as f64);
    }
}

impl<T: ToScript> ToScript for Option<T> {
    fn write(self, out: &mut Out) {
        match self {
            Some(value) => value.write(out),
            None => out.nil(),
        }
    }
}

impl<T: ToScript> ToScript for Vec<T> {
    fn write(self, out: &mut Out) {
        out.list(self.len());
        self.into_iter().for_each(|value| value.write(out));
    }
}

fn give(out: &mut Out, value: impl ToScript) -> Done {
    value.write(out);
    Ok(())
}

/// Two values, or two nils.
fn two(out: &mut Out, both: Option<(i32, i32)>) -> Done {
    give(out, both.map(|b| b.0))?;
    give(out, both.map(|b| b.1))
}

fn maybe<T>(out: &mut Out, value: Option<T>, write: fn(&mut Out, T) -> Done) -> Done {
    match value {
        Some(value) => write(out, value),
        None => give(out, None::<bool>),
    }
}

fn list<I: IntoIterator<IntoIter: ExactSizeIterator>>(
    out: &mut Out,
    items: I,
    write: fn(&mut Out, I::Item) -> Done,
) -> Done {
    let items = items.into_iter();
    out.list(items.len());
    items.into_iter().try_for_each(|item| write(out, item))
}

fn gave(out: &mut Out, orders: BehaviorResult) -> Done {
    give(out, orders.commands_issued as u32)
}

/// A table with named values.
struct Row<'o> {
    out: &'o mut Out,
    place: usize,
    count: usize,
}

impl<'o> Row<'o> {
    fn new(out: &'o mut Out) -> Self {
        let place = out.open_table();
        Row { out, place, count: 0 }
    }

    fn put(mut self, name: &str, value: impl ToScript) -> Self {
        value.write(self.name(name));
        self
    }

    fn table(mut self, name: &str, fill: impl FnOnce(Row) -> Row) -> Self {
        let Row { out, place, count } = fill(Row::new(self.name(name)));
        out.close_table(place, count);
        self
    }

    fn list<T>(mut self, name: &str, items: &[T], write: fn(&mut Out, &T) -> Done) -> Self {
        let out = self.name(name);
        out.list(items.len());
        // The rows of a table cannot fail.
        let _ = items.iter().try_for_each(|item| write(out, item));
        self
    }

    fn name(&mut self, name: &str) -> &mut Out {
        self.count += 1;
        self.out.text(name);
        self.out
    }

    fn end(self) -> Done {
        self.out.close_table(self.place, self.count);
        Ok(())
    }
}

fn units(out: &mut Out, units: Vec<&UnitSnapshot>) -> Done {
    list(out, units, unit)
}

fn unit(out: &mut Out, u: &UnitSnapshot) -> Done {
    Row::new(out)
        .put("id", u.id)
        .put("kind", u.kind.to_string())
        .put("x", u.pos.x)
        .put("y", u.pos.y)
        .put("hp", u.health_current)
        .put("hp_max", u.health_max)
        .put("speed", u.speed)
        .put("damage", u.attack_damage)
        .put("range", u.attack_range)
        .put("attack_speed", u.attack_speed)
        .put("attack_type", u.attack_type.to_string())
        // Older scripts use these names.
        .put("atk_dmg", u.attack_damage)
        .put("atk_range", u.attack_range)
        .put("atk_speed", u.attack_speed)
        .put("atk_type", u.attack_type.to_string())
        .put("moving", u.is_moving)
        .put("attacking", u.is_attacking)
        .put("in_combat", u.in_combat)
        .put("idle", u.is_idle)
        .put("gathering", u.is_gathering)
        .put("owner", u.owner as u32)
        .list("status_effects", &u.status_effects, |out, effect| {
            Row::new(out)
                .put("effect_type", effect.effect_type.as_str())
                .put("remaining_ticks", effect.remaining_ticks)
                .put("stacks", effect.stacks)
                .end()
        })
        .list("abilities", &u.abilities, |out, ability| {
            Row::new(out)
                .put("slot", ability.slot as u32)
                .put("id", ability.id.as_str())
                .put("cooldown_remaining", ability.cooldown_remaining)
                .put("ready", ability.ready)
                .end()
        })
        .end()
}

fn building(out: &mut Out, b: &BuildingSnapshot) -> Done {
    Row::new(out)
        .put("id", b.id)
        .put("kind", b.kind.to_string())
        .put("x", b.pos.x)
        .put("y", b.pos.y)
        .put("hp", b.health_current)
        .put("hp_max", b.health_max)
        .put("under_construction", b.under_construction)
        .put("construction_progress", b.construction_progress)
        .put("producing", !b.production_queue.is_empty())
        .put("owner", b.owner as u32)
        .list("research_queue", &b.research_queue, |out, upgrade| give(out, upgrade.as_str()))
        .end()
}

fn resources(out: &mut Out, ctx: &ScriptContext) -> Done {
    let have = ctx.resources();
    Row::new(out)
        .put("food", have.food)
        .put("gpu_cores", have.gpu_cores)
        .put("nfts", have.nfts)
        .put("supply", have.supply)
        .put("supply_cap", have.supply_cap)
        .end()
}

fn remembered(out: &mut Out, e: &EnemyMemoryEntry) -> Done {
    Row::new(out)
        .put("id", e.unit_id)
        .put("kind", e.kind.as_str())
        .put("x", e.x)
        .put("y", e.y)
        .put("hp_pct", e.hp_pct)
        .put("tick_last_seen", e.tick_last_seen)
        .put("confirmed_dead", e.confirmed_dead)
        .end()
}

fn event(out: &mut Out, e: ScriptEvent) -> Done {
    Row::new(out).put("name", e.name).put("data", e.data).put("tick", e.tick).end()
}

fn counts(out: &mut Out, counts: std::collections::BTreeMap<String, u32>) -> Done {
    let mut row = Row::new(out);
    for (kind, count) in counts {
        row = row.put(&kind, count);
    }
    row.end()
}
