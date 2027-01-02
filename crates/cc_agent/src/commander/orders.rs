//! The `command` tool: what each order becomes, and what is said about it. An
//! order that cannot be carried out is never dropped without a word. What is
//! only too dear for now waits ([`Wishes`]) and is carried out as soon as there
//! is food and room for it, so that one call can order a whole base.

use bevy::prelude::*;
use serde_json::{Value, json};

use cc_core::abilities::unit_abilities;
use cc_core::building_stats::building_stats;
use cc_core::commands::{AbilityTarget, CommandSource, EntityId, GameCommand};
use cc_core::components::{Births, BuildingKind, Faction, UnitKind, UpgradeType};
use cc_core::coords::GridPos;
use cc_core::unit_stats::base_stats;
use cc_core::upgrade_stats::upgrade_stats;
use cc_sim::ai::fsm::{FactionMap, faction_map};
use cc_core::mission::DialogueLine;
use cc_sim::campaign::air::Air;
use cc_sim::campaign::mutator_state::ControlRestrictions;
use cc_sim::resources::{CommandQueue, Hand, Holds, MapResource, PlayerResourceState, SimClock};

use super::events::{CommanderEvents, LastSeen};
use super::session::{CommanderSession, Plan};
use crate::numbers;
use crate::runner::PlayerScriptState;
use crate::snapshot::{BuildingSnapshot, GameStateSnapshot, UnitSnapshot, visible_snapshot};

/// So long an order waits for food before it is given up, in ticks.
const PATIENCE: u64 = 1200;
/// Ticks between two looks at what waits.
const LOOK: u64 = 5;
/// No more than this wait at once.
const MOST: usize = 40;

/// An order that waits until it can be paid.
#[derive(Debug, Clone)]
pub struct Wish {
    pub order: GameCommand,
    since: u64,
}

/// What the commander has ordered and could not pay yet, the oldest first.
#[derive(Resource, Default, Debug)]
pub struct Wishes(pub Vec<Wish>);

/// Why an order is not carried out now.
#[derive(Debug, PartialEq)]
enum No {
    /// It never will be.
    Never(String),
    /// Food or chips are short. Whatever comes after it waits as well: they save.
    Short(String),
    /// Something else has to be there first.
    NotYet(String),
}

/// The side a player plays, by its houses and people: who plays the mice is
/// player 0 as well.
pub fn side_of(snap: &GameStateSnapshot) -> FactionMap {
    let all = [
        Faction::CatGpt, Faction::TheClawed, Faction::SeekersOfTheDeep, Faction::TheMurder, Faction::Llama, Faction::Croak,
    ];
    let sides = || all.iter().map(|f| faction_map(*f));
    let has = |side: &FactionMap| {
        snap.my_buildings.iter().any(|b| b.kind == side.hq || b.kind == side.barracks)
            || snap.my_units.iter().any(|u| u.kind == side.worker)
    };
    sides().find(has).unwrap_or_else(|| faction_map(Faction::CatGpt))
}

/// What a unit needs besides food: an upgrade that unlocks it.
pub fn locked_behind(kind: UnitKind) -> Option<UpgradeType> {
    match kind {
        UnitKind::Catnapper => Some(UpgradeType::SiegeTraining),
        UnitKind::MechCommander => Some(UpgradeType::MechPrototype),
        _ => None,
    }
}

fn cost(order: &GameCommand) -> (u32, u32, u32) {
    match order {
        GameCommand::TrainUnit { unit_kind, .. } => {
            let s = base_stats(*unit_kind);
            (s.food_cost, s.gpu_cost, s.supply_cost)
        }
        GameCommand::Build { building_kind, .. } => {
            let s = building_stats(*building_kind);
            (s.food_cost, s.gpu_cost, 0)
        }
        GameCommand::Research { upgrade, .. } => {
            let s = upgrade_stats(*upgrade);
            (s.food_cost, s.gpu_cost, 0)
        }
        _ => (0, 0, 0),
    }
}

fn pay(purse: &mut PlayerResourceState, order: &GameCommand) {
    let (food, chips, room) = cost(order);
    purse.food = purse.food.saturating_sub(food);
    purse.gpu_cores = purse.gpu_cores.saturating_sub(chips);
    purse.supply += room;
}

/// No house yet: whichever can do it, once there is one.
const ANY_HOUSE: EntityId = EntityId(0);

/// An order for a house that is gone, or that was not there when it was given,
/// goes to one that can do it.
fn find_a_house(snap: &GameStateSnapshot, order: &mut GameCommand) -> Result<(), No> {
    let side = side_of(snap);
    let houses = [side.hq, side.barracks, side.tech, side.research, side.garrison];
    let (building, fits): (&mut EntityId, Vec<BuildingKind>) = match order {
        GameCommand::TrainUnit { building, unit_kind } => {
            (building, houses.into_iter().filter(|h| building_stats(*h).can_produce.contains(unit_kind)).collect())
        }
        GameCommand::Research { building, .. } => (building, vec![side.research]),
        _ => return Ok(()),
    };
    if snap.my_buildings.iter().any(|b| b.id == *building) {
        return Ok(());
    }
    let free = snap.my_buildings.iter().filter(|b| fits.contains(&b.kind));
    match free.min_by_key(|b| (b.under_construction, b.production_queue.len() + b.research_queue.len())) {
        Some(house) => *building = house.id,
        None => return Err(fits.first().map_or(No::Never("nobody of yours can do that".into()), |h| No::NotYet(format!("needs a {h}")))),
    }
    Ok(())
}

/// The rules of `process_commands`, with their reasons.
fn allowed(
    snap: &GameStateSnapshot,
    purse: &PlayerResourceState,
    rules: Option<&ControlRestrictions>,
    order: &GameCommand,
) -> Result<(), No> {
    let house = |id: &EntityId| {
        snap.my_buildings.iter().find(|b| b.id == *id).ok_or(No::Never(format!("building {} is gone", id.0)))
    };
    let (food, chips, room) = cost(order);
    match order {
        GameCommand::TrainUnit { building, unit_kind } => {
            let house = house(building)?;
            let makes = building_stats(house.kind).can_produce;
            if !makes.contains(unit_kind) {
                let list = makes.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(", ");
                let list = if list.is_empty() { "nobody".into() } else { list };
                return Err(No::Never(format!("a {} trains {list}", house.kind)));
            }
            if let Some(key) = locked_behind(*unit_kind).filter(|key| !purse.completed_upgrades.contains(key)) {
                return Err(No::Never(format!("{unit_kind} needs {key:?} first (research)")));
            }
            if let Some(rules) = rules {
                if rules.allowed_unit_kinds.as_ref().is_some_and(|kinds| !kinds.contains(unit_kind)) {
                    return Err(No::Never(format!("no {unit_kind} in this mission")));
                }
                if rules.max_unit_count.is_some_and(|most| snap.my_units.len() as u32 >= most) {
                    return Err(No::NotYet("this mission allows no more units".into()));
                }
            }
            if house.under_construction {
                return Err(No::NotYet(format!("the {} is not finished", house.kind)));
            }
            if purse.supply + room > purse.supply_cap {
                let (have, most, more) = (purse.supply, purse.supply_cap, side_of(snap).supply);
                return Err(No::NotYet(format!("no room: supply {have}/{most}, a {more} gives more")));
            }
        }
        GameCommand::Build { .. } if rules.is_some_and(|r| !r.building_enabled) => {
            return Err(No::Never("nobody builds in this mission".into()));
        }
        GameCommand::Research { building, upgrade } => {
            let house = house(building)?;
            if purse.completed_upgrades.contains(upgrade) {
                return Err(No::Never(format!("{upgrade:?} is done already")));
            }
            if snap.my_buildings.iter().any(|b| b.research_queue.contains(&format!("{upgrade:?}"))) {
                return Err(No::Never(format!("{upgrade:?} is on its way already")));
            }
            if house.under_construction {
                return Err(No::NotYet(format!("the {} is not finished", house.kind)));
            }
        }
        _ => {}
    }
    if purse.food < food || purse.gpu_cores < chips {
        return Err(No::Short(format!(
            "costs {food} food, {chips} gpu; you have {}, {}",
            purse.food, purse.gpu_cores
        )));
    }
    Ok(())
}

/// In three or four words, for the list of what waits.
fn name(order: &GameCommand) -> String {
    match order {
        GameCommand::TrainUnit { unit_kind, .. } => format!("train {unit_kind}"),
        GameCommand::Build { building_kind, position, .. } => {
            format!("build {building_kind} at {},{}", position.x, position.y)
        }
        GameCommand::Research { upgrade, .. } => format!("research {upgrade:?}"),
        _ => "order".into(),
    }
}

/// What waits, in short: "train Hisser x3".
pub fn waiting(wishes: &Wishes) -> Vec<String> {
    let mut rows: Vec<(String, usize)> = Vec::new();
    for wish in &wishes.0 {
        let name = name(&wish.order);
        match rows.iter_mut().find(|(n, _)| *n == name) {
            Some((_, n)) => *n += 1,
            None => rows.push((name, 1)),
        }
    }
    rows.into_iter().map(|(name, n)| if n > 1 { format!("{name} x{n}") } else { name }).collect()
}

/// Carry out what can be paid by now. The first that is too dear holds back
/// those behind it; one that waits for room or for a house lets them pass.
pub fn grant_wishes_system(world: &mut World) {
    let tick = world.resource::<SimClock>().tick;
    if tick % LOOK != 0 || world.get_resource::<Wishes>().is_none_or(|w| w.0.is_empty()) {
        return;
    }
    let player = world.resource::<CommanderSession>().player_id;
    let snap = visible_snapshot(world, player);
    let mut purse = snap.my_resources.clone();
    let wishes = std::mem::take(&mut world.resource_mut::<Wishes>().0);
    let (mut wait, mut go, mut given_up) = (Vec::new(), Vec::new(), Vec::new());
    let mut saving = false;
    for mut wish in wishes {
        // Somebody else builds it when the one who was to has fallen.
        if let GameCommand::Build { builder, position, .. } = &mut wish.order
            && !snap.my_units.iter().any(|u| u.id == *builder && !u.is_dead)
            && let Some(other) = nearest_worker(&snap, *position, &[])
        {
            *builder = other;
        }
        let verdict = find_a_house(&snap, &mut wish.order)
            .and_then(|()| allowed(&snap, &purse, world.get_resource::<ControlRestrictions>(), &wish.order));
        match verdict {
            Ok(()) if !saving => {
                pay(&mut purse, &wish.order);
                go.push(wish.order);
            }
            Err(No::Never(why)) => given_up.push((name(&wish.order), why)),
            _ if tick > wish.since + PATIENCE => {
                given_up.push((name(&wish.order), "it waited two minutes for food or room".into()));
            }
            verdict => {
                saving |= matches!(verdict, Err(No::Short(_)));
                wait.push(wish);
            }
        }
    }
    world.resource_mut::<Wishes>().0 = wait;
    push_orders(world, player, go);
    let mut log = world.resource_mut::<CommanderEvents>();
    for (what, why) in given_up {
        log.push(tick, "order_given_up", json!({"order": what, "why": why}));
    }
}

/// The numbers in these orders become entities here, and only here.
pub fn push_orders(world: &mut World, player: u8, mut cmds: Vec<GameCommand>) {
    numbers::to_entities(world.resource::<Births>(), &mut cmds);
    let mut queue = world.resource_mut::<CommandQueue>();
    for cmd in cmds {
        queue.push_sourced(Some(player), CommandSource::AiAgent, cmd);
    }
}

/// The plan, as the person who watches reads it: one line, not too long.
pub fn note_plan(world: &mut World, args: &Value) {
    let Some(text) = args.get("plan").and_then(Value::as_str) else { return };
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
    if text.is_empty() {
        return;
    }
    let tick = world.resource::<SimClock>().tick;
    let mut plan = world.resource_mut::<Plan>();
    *plan = Plan { text: text.clone(), tick, number: plan.number + 1 };
    // Who wants to read what it was up to finds it in the log.
    if let Some(mut air) = world.get_resource_mut::<Air>() {
        air.note(DialogueLine { speaker: "Claude".into(), text, ..Default::default() }, tick, true, false);
    }
}

/// A selector's units. Who is gone, or of whom there is none, is left out and named.
struct Picked {
    units: Vec<EntityId>,
    gone: Vec<String>,
}

/// An id, also as a string of digits.
fn as_id(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.trim().parse().ok())
}

struct Reader<'a> {
    snap: &'a GameStateSnapshot,
    squads: Option<&'a std::collections::HashMap<String, Vec<u64>>>,
    map: &'a cc_core::map::GameMap,
    seen: &'a LastSeen,
}

impl Reader<'_> {
    fn alive(&self) -> impl Iterator<Item = &UnitSnapshot> {
        self.snap.my_units.iter().filter(|u| !u.is_dead)
    }

    fn named(&self, name: &str) -> Result<Vec<EntityId>, String> {
        let of = |wanted: &dyn Fn(&UnitSnapshot) -> bool| self.alive().filter(|u| wanted(u)).map(|u| u.id).collect();
        let picked: Vec<EntityId> = match name {
            "all" => of(&|_| true),
            "army" => of(&|u| !u.kind.is_worker()),
            "workers" => of(&|u| u.kind.is_worker()),
            "idle" => of(&|u| u.is_idle),
            squad if self.squads.is_some_and(|s| s.contains_key(squad)) => {
                let ids = &self.squads.unwrap()[squad];
                of(&|u| ids.contains(&u.id.0))
            }
            kind => match kind.parse::<UnitKind>() {
                Ok(kind) => of(&|u| u.kind == kind),
                Err(_) => {
                    return Err(format!(
                        "'{kind}' is nobody: use ids, \"all\", \"army\", \"workers\", \"idle\", a unit kind or a squad's name"
                    ));
                }
            },
        };
        Ok(picked)
    }

    fn pick(&self, sel: &Value) -> Result<Picked, String> {
        let mut out = Picked { units: Vec::new(), gone: Vec::new() };
        let list = match sel {
            Value::Array(list) => list.as_slice(),
            one => std::slice::from_ref(one),
        };
        for one in list {
            match (as_id(one), one.as_str()) {
                (Some(id), _) if self.alive().any(|u| u.id.0 == id) => out.units.push(EntityId(id)),
                (Some(id), _) => out.gone.push(id.to_string()),
                (None, Some(name)) => match self.named(name)? {
                    nobody if nobody.is_empty() => out.gone.push(name.to_string()),
                    some => out.units.extend(some),
                },
                _ => return Err("units is a list of ids, or a name such as \"army\"".into()),
            }
        }
        if out.units.is_empty() {
            return Err(match out.gone.as_slice() {
                [] => "units is empty".into(),
                [name] if name.parse::<u64>().is_err() => format!("you have no \"{name}\""),
                gone => format!("none of these are your living units: {}", gone.join(", ")),
            });
        }
        out.units.sort_by_key(|u| u.0);
        out.units.dedup();
        Ok(out)
    }

    fn house(&self, order: &Value, makes: impl Fn(&BuildingSnapshot) -> bool) -> Result<EntityId, String> {
        let mine = &self.snap.my_buildings;
        match order.get("building") {
            Some(at) if as_id(at).is_some() => {
                let id = as_id(at).unwrap_or_default();
                mine.iter().find(|b| b.id.0 == id).map(|b| b.id).ok_or(format!("building {id} is not yours, or it is gone"))
            }
            // By its kind, or the one that can do it: where the fewest wait.
            other => {
                let kind = other.and_then(Value::as_str);
                let fits = |b: &&BuildingSnapshot| match kind {
                    Some(kind) => b.kind.to_string() == kind,
                    None => makes(b),
                };
                mine.iter()
                    .filter(fits)
                    .min_by_key(|b| (b.under_construction, b.production_queue.len() + b.research_queue.len()))
                    .map(|b| b.id)
                    .ok_or_else(|| match kind {
                        Some(kind) => format!("you have no {kind}"),
                        None => "you have no building for that".into(),
                    })
            }
        }
    }
}

fn int(order: &Value, key: &str) -> Result<i32, String> {
    let n = order.get(key).and_then(|v| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()));
    n.map(|v| v.round() as i32).ok_or_else(|| format!("'{key}' must be a number"))
}

fn place(order: &Value) -> Result<GridPos, String> {
    Ok(GridPos::new(int(order, "x")?, int(order, "y")?))
}

fn kind_of<T: std::str::FromStr>(order: &Value, key: &str, example: &str) -> Result<T, String> {
    let name = order.get(key).and_then(Value::as_str).ok_or(format!("needs '{key}', such as \"{example}\""))?;
    name.parse().map_err(|_| format!("there is no '{name}' (observe with costs:true lists what you can have)"))
}

fn apart(a: GridPos, b: GridPos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

fn nearest_worker(snap: &GameStateSnapshot, to: GridPos, busy: &[EntityId]) -> Option<EntityId> {
    let workers = snap.my_units.iter().filter(|u| u.kind.is_worker() && !u.is_dead && !busy.contains(&u.id));
    workers.min_by_key(|u| (u.pos.x - to.x).pow(2) + (u.pos.y - to.y).pow(2)).map(|u| u.id)
}

/// A free spot for a house: the wanted one, or the nearest to it where one can
/// stand, with a tile to walk around it.
fn free_spot(reader: &Reader, wanted: GridPos, taken: &[GridPos], exact: bool) -> Option<GridPos> {
    let open = |at: GridPos| reader.map.is_passable(at) && reader.map.in_bounds(at);
    let houses = || reader.snap.my_buildings.iter().chain(&reader.snap.enemy_buildings).map(|b| b.pos).chain(taken.iter().copied());
    if exact && open(wanted) && houses().all(|h| h != wanted) {
        return Some(wanted);
    }
    let clear = |at: GridPos| {
        open(at)
            && houses().all(|h| apart(h, at) >= 2)
            && reader.snap.resource_deposits.iter().all(|d| apart(d.pos, at) >= 2)
    };
    (1..=8).find_map(|far| {
        let ring = (-far..=far).flat_map(|x| (-far..=far).map(move |y| (x, y)));
        ring.filter(|(x, y): &(i32, i32)| x.abs().max(y.abs()) == far)
            .map(|(x, y)| GridPos::new(wanted.x + x, wanted.y + y))
            .filter(|at| clear(*at))
            .min_by_key(|at| (at.x - wanted.x).pow(2) + (at.y - wanted.y).pow(2))
    })
}

/// What one order has become.
#[derive(Default)]
struct Read {
    orders: Vec<GameCommand>,
    /// What the commander should know about it.
    note: Option<String>,
}

/// `sites` and `builders`: where this call builds already, and who.
fn read(reader: &Reader, order: &Value, sites: &mut Vec<GridPos>, builders: &mut Vec<EntityId>) -> Result<Read, String> {
    let snap = reader.snap;
    let what = order.get("do").and_then(Value::as_str).ok_or(
        "each order needs 'do': move, attack_move, attack, stop, hold, gather, build, train, ability, research, rally, cancel, squad, run_script",
    )?;
    let mut note = None;
    let mut units = || -> Result<Vec<EntityId>, String> {
        let picked = reader.pick(order.get("units").or(order.get("unit")).ok_or("this order needs 'units'")?)?;
        if !picked.gone.is_empty() {
            note = Some(format!("without {}: gone", picked.gone.join(", ")));
        }
        Ok(picked.units)
    };
    let orders = match what {
        "move" => vec![GameCommand::Move { unit_ids: units()?, target: place(order)? }],
        "attack_move" => vec![GameCommand::AttackMove { unit_ids: units()?, target: place(order)? }],
        "attack" => {
            let id = order.get("target").and_then(as_id).ok_or("attack needs 'target', an enemy's id from observe")?;
            let unit_ids = units()?;
            let visible = snap.enemy_units.iter().filter(|u| !u.is_dead).map(|u| u.id)
                .chain(snap.enemy_buildings.iter().map(|b| b.id))
                .any(|e| e.0 == id);
            if visible {
                vec![GameCommand::Attack { unit_ids, target: EntityId(id) }]
            } else {
                // It fell or went into the fog: whoever was sent goes on there.
                let at = reader.seen.0.get(&id).copied().ok_or(format!("there is no enemy {id} that you have seen"))?;
                note = Some(format!("{id} is out of sight or dead: they attack-move to {},{} where it was last seen", at.x, at.y));
                vec![GameCommand::AttackMove { unit_ids, target: at }]
            }
        }
        "stop" => vec![GameCommand::Stop { unit_ids: units()? }],
        "hold" => vec![GameCommand::HoldPosition { unit_ids: units()? }],
        "gather" => {
            let mut unit_ids = units()?;
            let works = |id: &EntityId| snap.my_units.iter().any(|u| u.id == *id && u.kind.is_worker());
            let all = unit_ids.len();
            unit_ids.retain(works);
            if unit_ids.is_empty() {
                return Err("only workers gather".into());
            } else if unit_ids.len() < all {
                note = Some(format!("only workers gather: {} fighters stay", all - unit_ids.len()));
            }
            let heap = match order.get("deposit") {
                Some(at) if as_id(at).is_some() => as_id(at).map(EntityId),
                // "Food" or "GpuCores": the nearest heap to the first of them.
                name => {
                    let wanted = name.and_then(Value::as_str).unwrap_or("Food");
                    let from = snap.my_units.iter().find(|u| u.id == unit_ids[0]).map_or(GridPos::new(0, 0), |u| u.pos);
                    snap.resource_deposits
                        .iter()
                        .filter(|d| d.remaining > 0 && d.resource_type.to_string().eq_ignore_ascii_case(wanted))
                        .min_by_key(|d| (d.pos.x - from.x).pow(2) + (d.pos.y - from.y).pow(2))
                        .map(|d| d.id)
                }
            };
            let deposit = heap.ok_or("gather needs 'deposit': an id from observe, \"Food\" or \"GpuCores\"")?;
            vec![GameCommand::GatherResource { unit_ids, deposit }]
        }
        "build" => {
            let kind: BuildingKind = kind_of(order, "building", "CatTree")?;
            let home = snap.my_buildings.iter().find(|b| b.kind.is_hq()).or(snap.my_buildings.first()).map(|b| b.pos);
            let given = order.get("x").is_some();
            let wanted = if given { place(order)? } else { home.ok_or("build needs 'x' and 'y'")? };
            let at = free_spot(reader, wanted, sites, given)
                .ok_or_else(|| format!("no free ground near {},{}", wanted.x, wanted.y))?;
            let builder = match order.get("unit").or(order.get("units")) {
                Some(unit) => *reader.pick(unit)?.units.iter().find(|u| snap.my_units.iter().any(|w| w.id == **u && w.kind.is_worker()))
                    .ok_or("only workers build")?,
                None => nearest_worker(snap, at, builders).or(nearest_worker(snap, at, &[])).ok_or("you have no worker")?,
            };
            if at != wanted && given {
                note = Some(format!("{},{} is not free: at {},{} instead", wanted.x, wanted.y, at.x, at.y));
            } else if !given {
                note = Some(format!("at {},{}", at.x, at.y));
            }
            sites.push(at);
            builders.push(builder);
            vec![GameCommand::Build { builder, building_kind: kind, position: at }]
        }
        "train" => {
            let unit_kind: UnitKind = kind_of(order, "unit", "Hisser")?;
            let building = match order.get("building") {
                Some(_) => reader.house(order, |_| true)?,
                None => ANY_HOUSE,
            };
            let count = int(order, "count").unwrap_or(1).clamp(1, 20);
            (0..count).map(|_| GameCommand::TrainUnit { building, unit_kind }).collect()
        }
        "ability" => {
            let unit = units()?[0];
            let kind = snap.my_units.iter().find(|u| u.id == unit).map(|u| u.kind).ok_or("that unit is gone")?;
            let has = unit_abilities(kind);
            let slot = match order.get("ability").and_then(Value::as_str) {
                Some(name) => has.iter().position(|a| format!("{a:?}").eq_ignore_ascii_case(name))
                    .ok_or(format!("a {kind} has {has:?}"))? as u8,
                None => int(order, "slot")? as u8,
            };
            let target = if let Some(t) = order.get("target").and_then(as_id) {
                AbilityTarget::Entity(EntityId(t))
            } else if order.get("x").is_some() {
                AbilityTarget::Position(place(order)?)
            } else {
                AbilityTarget::SelfCast
            };
            vec![GameCommand::ActivateAbility { unit_id: unit, slot, target }]
        }
        "research" => {
            let upgrade: UpgradeType = kind_of(order, "upgrade", "SharperClaws")?;
            vec![GameCommand::Research { building: ANY_HOUSE, upgrade }]
        }
        "rally" => {
            vec![GameCommand::SetRallyPoint {
                building: reader.house(order, |b| !building_stats(b.kind).can_produce.is_empty() && !b.kind.is_hq())?,
                target: place(order)?,
            }]
        }
        "cancel" => vec![GameCommand::CancelQueue { building: reader.house(order, |b| !b.production_queue.is_empty())? }],
        other => return Err(format!("unknown order '{other}'")),
    };
    Ok(Read { orders, note })
}

fn reader<'a>(world: &'a World, player: u8, snap: &'a GameStateSnapshot) -> Reader<'a> {
    Reader {
        snap,
        squads: world.get_resource::<PlayerScriptState>().and_then(|s| s.squads.get(&player)),
        map: &world.resource::<MapResource>().map,
        seen: world.resource::<LastSeen>(),
    }
}

/// A name for some units, which orders and lieutenants then know.
fn name_squad(world: &mut World, player: u8, snap: &GameStateSnapshot, order: &Value) -> Result<(), String> {
    let name = order.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or("squad needs 'name'")?;
    let picked = reader(world, player, snap).pick(order.get("units").ok_or("squad needs 'units'")?)?;
    let mut state = world.get_resource_or_insert_with(PlayerScriptState::default);
    let units = picked.units.into_iter().map(|u| u.0).collect();
    state.squads.entry(player).or_default().insert(name.to_string(), units);
    Ok(())
}

/// What came of a list of orders.
#[derive(Default)]
pub struct Outcome {
    pub go: Vec<GameCommand>,
    pub wait: usize,
    /// Lieutenants to run now.
    pub run: Vec<String>,
    pub notes: Vec<Value>,
    pub errors: Vec<Value>,
}

/// Read the orders, pay for them in their order, and sort them: what goes, what
/// waits, what cannot be.
pub fn take_orders(world: &mut World, player: u8, list: &[Value]) -> Outcome {
    let snap = visible_snapshot(world, player);
    let mut purse = snap.my_resources.clone();
    let mut out = Outcome::default();
    let tick = snap.tick;
    let (mut sites, mut builders) = (Vec::new(), Vec::new());
    let mut wishes: Vec<Wish> = Vec::new();
    for (i, order) in list.iter().enumerate() {
        let n = json!(i);
        match order.get("do").and_then(Value::as_str) {
            Some("run_script") => {
                match order.get("script").and_then(Value::as_str) {
                    Some(name) if world.resource::<crate::script_registry::ScriptRegistry>().find_for(player, name).is_some() => {
                        out.run.push(name.to_string());
                    }
                    Some(name) => out.errors.push(json!({"order": n, "error": format!("no script '{name}' (see list_scripts)")})),
                    None => out.errors.push(json!({"order": n, "error": "run_script needs 'script', a lieutenant's name"})),
                }
                continue;
            }
            Some("cancel_waiting") => {
                world.resource_mut::<Wishes>().0.clear();
                continue;
            }
            _ => {}
        }
        let read = if order.get("do").and_then(Value::as_str) == Some("squad") {
            name_squad(world, player, &snap, order).map(|()| Read::default())
        } else {
            read(&reader(world, player, &snap), order, &mut sites, &mut builders)
        };
        let read = match read {
            Ok(read) => read,
            Err(why) => {
                out.errors.push(json!({"order": n, "error": why}));
                continue;
            }
        };
        if let Some(note) = read.note {
            out.notes.push(json!({"order": n, "note": note}));
        }
        let rules = world.get_resource::<ControlRestrictions>().cloned();
        let (mut waits, mut reason) = (0, String::new());
        for mut order in read.orders {
            // What came before and waits has the first right to the food.
            let saving = wishes.iter().any(|w| cost(&w.order) != (0, 0, 0)) || !world.resource::<Wishes>().0.is_empty();
            match find_a_house(&snap, &mut order).and_then(|()| allowed(&snap, &purse, rules.as_ref(), &order)) {
                Ok(()) if cost(&order) == (0, 0, 0) || !saving => {
                    pay(&mut purse, &order);
                    out.go.push(order);
                }
                Err(No::Never(why)) => {
                    out.errors.push(json!({"order": n, "error": why}));
                    break;
                }
                verdict => {
                    if reason.is_empty() {
                        reason = match verdict {
                            Err(No::Short(why) | No::NotYet(why)) => why,
                            _ => "others wait before it".into(),
                        };
                    }
                    waits += 1;
                    wishes.push(Wish { order, since: tick });
                }
            }
        }
        if waits > 0 {
            out.notes.push(json!({"order": n, "waits": waits, "why": reason}));
        }
    }
    let mut waiting = world.resource_mut::<Wishes>();
    let room = MOST.saturating_sub(waiting.0.len());
    if wishes.len() > room {
        out.notes.push(json!({"note": format!("only {MOST} orders wait at once: {} were left out", wishes.len() - room)}));
        wishes.truncate(room);
    }
    out.wait = wishes.len();
    waiting.0.extend(wishes);
    out
}

pub fn is_the_persons(world: &World, holds: &Holds, unit: EntityId) -> bool {
    let births = world.resource::<Births>();
    numbers::entity(births, unit).is_some_and(|unit| holds.holder(&unit) == Some(Hand::Person))
}

/// Who of these a person has touched: their orders pass them by.
pub fn held_by_the_person(world: &World, orders: &[GameCommand]) -> usize {
    let holds = world.resource::<Holds>();
    let mut units: Vec<u64> = orders.iter().filter_map(|o| o.unit_ids()).flatten().map(|u| u.0).collect();
    units.sort_unstable();
    units.dedup();
    units.into_iter().filter(|u| is_the_persons(world, holds, EntityId(*u))).count()
}
