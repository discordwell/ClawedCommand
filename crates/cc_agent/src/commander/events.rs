//! What happened since the commander last looked: a numbered log of coarse
//! events (under attack, units lost, enemy spotted, objective done, dialogue,
//! a choice, "player said ...") that `events(since)` long-polls.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use bevy::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use cc_core::abilities::unit_abilities;
use cc_core::commands::{AbilityTarget, CommandSource, EntityId, GameCommand};
use cc_core::components::{Born, Building, Position, ResourceDeposit, UnitType};
use cc_core::coords::GridPos;
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::{CommandQueue, GameState, Hand, SimClock, sent_by};

use super::session::CommanderSession;
use crate::numbers::number;
use crate::snapshot::{GameStateSnapshot, UnitSnapshot, snapshot_from_world};

/// Events kept for late readers; older ones are dropped.
const LOG_CAP: usize = 512;
/// The watcher compares the world this often (ticks; 10 ticks = 1 s).
pub const WATCH_INTERVAL: u64 = 5;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CommanderEvent {
    pub seq: u64,
    pub tick: u64,
    pub kind: String,
    pub data: Value,
}

/// The event log.
#[derive(Resource, Debug, Default)]
pub struct CommanderEvents {
    next_seq: u64,
    log: VecDeque<CommanderEvent>,
}

impl CommanderEvents {
    pub fn push(&mut self, tick: u64, kind: &str, data: Value) {
        self.log.push_back(CommanderEvent {
            seq: self.next_seq,
            tick,
            kind: kind.to_string(),
            data,
        });
        self.next_seq += 1;
        while self.log.len() > LOG_CAP {
            self.log.pop_front();
        }
    }

    /// The cursor a reader passes to get only what comes next.
    pub fn cursor(&self) -> u64 {
        self.next_seq
    }

    /// Events with `seq >= since`, at most `max`; and whether some between
    /// `since` and the oldest kept were dropped.
    pub fn since(&self, since: u64, max: usize) -> (Vec<CommanderEvent>, bool) {
        let dropped = self.log.front().is_some_and(|e| e.seq > since) && since < self.next_seq;
        let events = self
            .log
            .iter()
            .filter(|e| e.seq >= since)
            .take(max)
            .cloned()
            .collect();
        (events, dropped)
    }

    pub fn iter(&self) -> impl Iterator<Item = &CommanderEvent> {
        self.log.iter()
    }
}

/// Where each enemy was when the commander's side saw it last, by its id. The
/// dead stay in it: whoever was sent at one goes on to where it fell.
#[derive(Resource, Debug, Default)]
pub struct LastSeen(pub HashMap<u64, GridPos>);

/// A fight is over when nobody was hurt for so long, in ticks.
const CALM: u64 = 50;

/// Blows that fall one after the other, as one thing.
#[derive(Default)]
struct Fight {
    since: u64,
    last: u64,
    lost: BTreeMap<String, u64>,
    killed: BTreeMap<String, u64>,
}

impl Fight {
    fn count(into: &mut BTreeMap<String, u64>, data: &Value) {
        for (kind, n) in data["kinds"].as_object().into_iter().flatten() {
            *into.entry(kind.clone()).or_default() += n.as_u64().unwrap_or(0);
        }
    }
}

/// What the watcher remembers between looks.
#[derive(Resource, Default)]
pub struct WatchState {
    fight: Option<Fight>,
    prev: Option<GameStateSnapshot>,
    /// The tick of the last world comparison.
    looked_at: Option<u64>,
    seen_enemies: HashSet<u64>,
    objectives_done: HashSet<String>,
    over: bool,
    /// The campaign's mission generation this look belongs to; a retry or a
    /// new mission starts the watch over.
    generation: u64,
}

fn centroid(units: &[&UnitSnapshot]) -> [i32; 2] {
    let n = units.len().max(1) as i32;
    let (sx, sy) = units
        .iter()
        .fold((0, 0), |(x, y), u| (x + u.pos.x, y + u.pos.y));
    [sx / n, sy / n]
}

fn kind_counts<'a>(units: impl Iterator<Item = &'a UnitSnapshot>) -> BTreeMap<String, u32> {
    let mut counts = BTreeMap::new();
    for u in units {
        *counts.entry(u.kind.to_string()).or_insert(0) += 1;
    }
    counts
}

/// Compare two looks at the world (fog-filtered `now`, omniscient enemy ids
/// `alive_enemies`) and describe what changed.
pub fn diff_events(
    prev: &GameStateSnapshot,
    now: &GameStateSnapshot,
    alive_enemies: &HashSet<u64>,
    seen_enemies: &mut HashSet<u64>,
) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();

    // Damage taken.
    let damaged: Vec<&UnitSnapshot> = now
        .my_units
        .iter()
        .filter(|u| {
            prev.my_units
                .iter()
                .find(|p| p.id == u.id)
                .is_some_and(|p| u.health_current < p.health_current)
        })
        .collect();
    if !damaged.is_empty() {
        let damage: f64 = damaged
            .iter()
            .map(|u| {
                let before = prev.my_units.iter().find(|p| p.id == u.id).unwrap();
                (before.health_current - u.health_current).to_num::<f64>()
            })
            .sum();
        out.push((
            "under_attack",
            json!({"units": damaged.len(), "damage": damage.round(), "near": centroid(&damaged)}),
        ));
    }

    // Own units gone.
    let lost: Vec<&UnitSnapshot> = prev
        .my_units
        .iter()
        .filter(|p| !p.is_dead && !now.my_units.iter().any(|u| u.id == p.id && !u.is_dead))
        .collect();
    if !lost.is_empty() {
        out.push((
            "units_lost",
            json!({"count": lost.len(), "kinds": kind_counts(lost.iter().copied()), "near": centroid(&lost)}),
        ));
    }

    // New own units.
    let ready: Vec<&UnitSnapshot> = now
        .my_units
        .iter()
        .filter(|u| !prev.my_units.iter().any(|p| p.id == u.id))
        .collect();
    if !ready.is_empty() {
        out.push((
            "units_ready",
            json!({"count": ready.len(), "kinds": kind_counts(ready.iter().copied()), "ids": ready.iter().map(|u| u.id.0).collect::<Vec<_>>()}),
        ));
    }

    // Buildings finished or lost.
    for b in &now.my_buildings {
        if !b.under_construction
            && prev
                .my_buildings
                .iter()
                .any(|p| p.id == b.id && p.under_construction)
        {
            out.push((
                "building_done",
                json!({"id": b.id.0, "kind": b.kind.to_string(), "at": [b.pos.x, b.pos.y]}),
            ));
        }
    }
    for p in &prev.my_buildings {
        if !now.my_buildings.iter().any(|b| b.id == p.id) {
            out.push((
                "building_lost",
                json!({"id": p.id.0, "kind": p.kind.to_string(), "at": [p.pos.x, p.pos.y]}),
            ));
        }
    }

    // Enemies seen for the first time.
    let spotted: Vec<&UnitSnapshot> = now
        .enemy_units
        .iter()
        .filter(|u| !u.is_dead && seen_enemies.insert(u.id.0))
        .collect();
    if !spotted.is_empty() {
        out.push((
            "enemy_spotted",
            json!({"count": spotted.len(), "kinds": kind_counts(spotted.iter().copied()), "near": centroid(&spotted)}),
        ));
    }

    // Visible enemies that died. A dead body can linger (the client fades it
    // out), so only one that was alive last look counts.
    let killed: Vec<&UnitSnapshot> = prev
        .enemy_units
        .iter()
        .filter(|u| !u.is_dead && !alive_enemies.contains(&u.id.0))
        .collect();
    if !killed.is_empty() {
        out.push((
            "enemies_killed",
            json!({"count": killed.len(), "kinds": kind_counts(killed.iter().copied())}),
        ));
    }
    out
}

/// Exclusive system: every [`WATCH_INTERVAL`] ticks, log what changed for
/// the commander's player.
///
/// Safe to run every frame: it compares the world once per interval of sim
/// time, and checks for a mission end on every call, so an end that stops
/// the sim clock is still reported.
pub fn commander_watch_system(world: &mut World) {
    let Some(tick) = world.get_resource::<SimClock>().map(|c| c.tick) else {
        return;
    };
    super::session::ensure_resources(world);
    if !world.contains_resource::<WatchState>() {
        world.insert_resource(WatchState::default());
    }
    let generation = world
        .get_resource::<CampaignState>()
        .map_or(0, |c| c.mission_generation);
    if world.resource::<WatchState>().generation != generation {
        world.insert_resource(WatchState {
            generation,
            ..Default::default()
        });
    }
    let looked_at = world.resource::<WatchState>().looked_at;
    if looked_at.is_some_and(|t| tick < t + WATCH_INTERVAL && tick >= t) {
        report_campaign(world, tick);
        return;
    }
    world.resource_mut::<WatchState>().looked_at = Some(tick);
    let player = world.resource::<CommanderSession>().player_id;
    let loss = crate::snapshot::sight_loss(world);
    let full = snapshot_from_world(world, player);
    let alive_enemies: HashSet<u64> = full
        .enemy_units
        .iter()
        .filter(|u| !u.is_dead)
        .map(|u| u.id.0)
        .collect();
    let now = full.fog_filtered(loss);
    let seen = now.enemy_units.iter().filter(|u| !u.is_dead).map(|u| (u.id.0, u.pos));
    let houses = now.enemy_buildings.iter().map(|b| (b.id.0, b.pos));
    world.resource_mut::<LastSeen>().0.extend(seen.chain(houses));

    let must_survive: Vec<(u64, String)> = {
        let mut q = world.query::<(Entity, &cc_core::components::HeroIdentity, Option<&cc_core::components::Born>)>();
        q.iter(world)
            .filter(|(_, h, _)| h.mission_critical)
            .map(|(e, h, born)| (crate::numbers::number(born, e).0, format!("{:?}", h.hero_id)))
            .collect()
    };
    let mut found: Vec<(&'static str, Value)> = Vec::new();
    {
        let mut watch = world.resource_mut::<WatchState>();
        if let Some(prev) = watch.prev.take() {
            let WatchState { seen_enemies, .. } = &mut *watch;
            found = diff_events(&prev, &now, &alive_enemies, seen_enemies);
            // A hero the mission needs alive, hit: its own event, so
            // time(advance) can always stop for it.
            for (id, name) in &must_survive {
                let hp = |s: &GameStateSnapshot| {
                    s.my_units.iter().find(|u| u.id.0 == *id).map(|u| u.health_current)
                };
                if let (Some(before), Some(after)) = (hp(&prev), hp(&now))
                    && after < before
                {
                    let unit = now.my_units.iter().find(|u| u.id.0 == *id).unwrap();
                    found.push((
                        "hero_under_attack",
                        json!({"hero": name, "id": id, "hp": after.to_num::<f64>().round(), "hp_max": unit.health_max.to_num::<f64>().round()}),
                    ));
                }
            }
        } else {
            for u in &now.enemy_units {
                watch.seen_enemies.insert(u.id.0);
            }
        }
        watch.prev = Some(now);
        one_fight(&mut watch.fight, tick, &mut found);
    }
    push_all(world, tick, found);
    report_campaign(world, tick);
}

/// Of the blows of a fight only the first is told, and at its end what it cost.
fn one_fight(fight: &mut Option<Fight>, tick: u64, found: &mut Vec<(&'static str, Value)>) {
    if found.iter().any(|(kind, _)| *kind == "under_attack") {
        match fight {
            Some(goes_on) => {
                goes_on.last = tick;
                found.retain(|(kind, _)| *kind != "under_attack");
            }
            None => *fight = Some(Fight { since: tick, last: tick, ..Default::default() }),
        }
    }
    let Some(now) = fight else { return };
    for (kind, data) in found.iter() {
        match *kind {
            "units_lost" => Fight::count(&mut now.lost, data),
            "enemies_killed" => Fight::count(&mut now.killed, data),
            _ => {}
        }
    }
    if tick > now.last + CALM {
        found.push(("fight_over", json!({"secs": (now.last - now.since) / 10, "lost": now.lost, "killed": now.killed})));
        *fight = None;
    }
}

fn push_all(world: &mut World, tick: u64, found: Vec<(&'static str, Value)>) {
    let mut log = world.resource_mut::<CommanderEvents>();
    for (kind, data) in found {
        log.push(tick, kind, data);
    }
}

/// A hand that clicks again this soon has changed its mind, in ticks.
const SAME_HAND: u64 = 8;

/// An order of the person's, until the hand rests.
struct Click {
    order: &'static str,
    /// What is trained, built or done.
    what: Option<String>,
    who: Vec<EntityId>,
    target: Option<EntityId>,
    at: Option<GridPos>,
    times: u32,
}

/// What the person ordered last, and how much of the queue was looked at.
#[derive(Default)]
pub struct Clicks {
    looked: u64,
    last: Option<Click>,
    tick: u64,
}

/// Tell what the person orders with the mouse: what, how many of which kind, and
/// where. Of several clicks for the same units in a row the last one counts, and
/// three Hissers are one order. Runs once a picture, after the player's hands.
pub fn player_order_system(
    queue: Res<CommandQueue>,
    clock: Res<SimClock>,
    units: Query<&UnitType>,
    houses: Query<&Building>,
    heaps: Query<&ResourceDeposit>,
    places: Query<(&Position, Option<&Born>)>,
    mut log: ResMut<CommanderEvents>,
    mut clicks: Local<Clicks>,
) {
    let tick = clock.tick;
    let kind_of = |id: &EntityId| {
        let thing = Entity::try_from_bits(id.0)?;
        let unit = units.get(thing).ok().map(|unit| unit.kind.to_string());
        let house = || houses.get(thing).ok().map(|house| house.kind.to_string());
        unit.or_else(house).or_else(|| heaps.get(thing).ok().map(|heap| heap.resource_type.to_string()))
    };
    let tell = |click: Click, log: &mut CommanderEvents| {
        let mut told = json!({"do": click.order});
        if let Some(what) = click.what {
            told["what"] = json!(what);
        }
        if click.times > 1 {
            told["count"] = json!(click.times);
        }
        let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
        for kind in click.who.iter().filter_map(kind_of) {
            *kinds.entry(kind).or_default() += 1;
        }
        if !kinds.is_empty() {
            told["units"] = json!(kinds);
        }
        let target = click.target.and_then(|id| Entity::try_from_bits(id.0));
        let stands = target.and_then(|thing| places.get(thing).ok().map(|(at, born)| (number(born, thing), at.world.to_grid())));
        if let Some((id, _)) = stands {
            told["target"] = json!({"id": id.0, "kind": click.target.as_ref().and_then(kind_of)});
        }
        if let Some(at) = click.at.or(stands.map(|(_, at)| at)) {
            told["at"] = json!([at.x, at.y]);
        }
        log.push(tick, "player_order", told);
    };
    let fresh = (queue.pushed.saturating_sub(clicks.looked) as usize).min(queue.commands.len());
    clicks.looked = queue.pushed;
    for order in &queue.commands[queue.commands.len() - fresh..] {
        if order.source != CommandSource::PlayerInput || Hand::of(order) != Some(Hand::Person) {
            continue;
        }
        let Some(mut now) = read_click(&order.command, &units) else { continue };
        if let Some(last) = clicks.last.take() {
            let again = last.order == now.order && last.what == now.what;
            match now.order {
                "train" if again => now.times += last.times,
                // Everybody who can does it, each by an order of their own.
                "ability" if again => now.who.extend(last.who),
                _ if !now.who.is_empty() && last.who == now.who => {}
                _ => tell(last, &mut log),
            }
        }
        (clicks.last, clicks.tick) = (Some(now), tick);
    }
    if !(clicks.tick..=clicks.tick + SAME_HAND).contains(&tick)
        && let Some(last) = clicks.last.take()
    {
        tell(last, &mut log);
    }
}

/// `None`: it is about the player's eyes, as picking somebody is.
fn read_click(order: &GameCommand, units: &Query<&UnitType>) -> Option<Click> {
    let (mut what, mut target, mut at) = (None, None, None);
    let name = match order {
        GameCommand::Move { target: place, .. } => {
            at = Some(*place);
            "move"
        }
        GameCommand::AttackMove { target: place, .. } => {
            at = Some(*place);
            "attack_move"
        }
        GameCommand::Attack { target: foe, .. } => {
            target = Some(*foe);
            "attack"
        }
        GameCommand::GatherResource { deposit, .. } => {
            target = Some(*deposit);
            "gather"
        }
        GameCommand::Stop { .. } => "stop",
        GameCommand::HoldPosition { .. } => "hold",
        GameCommand::SetRallyPoint { target: place, .. } => {
            at = Some(*place);
            "rally"
        }
        GameCommand::Build { building_kind, position, .. } => {
            (what, at) = (Some(building_kind.to_string()), Some(*position));
            "build"
        }
        GameCommand::TrainUnit { unit_kind, .. } => {
            what = Some(unit_kind.to_string());
            "train"
        }
        GameCommand::Research { upgrade, .. } => {
            what = Some(format!("{upgrade:?}"));
            "research"
        }
        GameCommand::ActivateAbility { unit_id, slot, target: aim } => {
            let unit = units.get(Entity::try_from_bits(unit_id.0)?).ok()?;
            what = unit_abilities(unit.kind).get(*slot as usize).map(|trick| format!("{trick:?}"));
            match aim {
                AbilityTarget::Position(place) => at = Some(*place),
                AbilityTarget::Entity(foe) => target = Some(*foe),
                AbilityTarget::SelfCast => {}
            }
            "ability"
        }
        _ => return None,
    };
    Some(Click { order: name, what, who: sent_by(order).to_vec(), target, at, times: 1 })
}

/// Forget the last look (a new mission started).
pub fn reset_watch(world: &mut World) {
    world.insert_resource(WatchState::default());
    world.insert_resource(LastSeen::default());
    world.insert_resource(super::orders::Wishes::default());
}

/// Objectives done and the mission's end, checked on every call.
fn report_campaign(world: &mut World, tick: u64) {
    let player = world.resource::<CommanderSession>().player_id;
    let mut found: Vec<(&'static str, Value)> = Vec::new();
    world.resource_scope(|world, mut watch: Mut<WatchState>| {
        if let Some(campaign) = world.get_resource::<CampaignState>() {
            if let Some(mission) = &campaign.current_mission {
                for status in campaign.objective_status.iter().filter(|s| s.completed) {
                    if watch.objectives_done.insert(status.id.clone()) {
                        let text = mission
                            .objectives
                            .iter()
                            .find(|o| o.id == status.id)
                            .map(|o| o.description.clone())
                            .unwrap_or_default();
                        found.push(("objective_done", json!({"id": status.id, "text": text})));
                    }
                }
            }
            if let Some(result) = campaign.last_mission_result
                && !watch.over
                && campaign.end_recorded
            {
                watch.over = true;
                found.push((
                    "mission_over",
                    json!({"result": format!("{result:?}").to_lowercase(), "reason": campaign.last_failure_reason}),
                ));
            }
        }
        if let Some(GameState::Victory { winner }) = world.get_resource::<GameState>().copied()
            && !watch.over
        {
            watch.over = true;
            let result = if winner == player { "victory" } else { "defeat" };
            found.push(("mission_over", json!({"result": result, "winner": winner})));
        }
    });
    push_all(world, tick, found);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::{make_snapshot, make_unit};

    /// Found by Claude playing the canyon: one Quillback death was reported
    /// 13 times, once per look while its body faded out.
    #[test]
    fn a_lingering_body_is_killed_once() {
        let mine = make_unit(1, cc_core::components::UnitKind::Hisser, 10, 10, 0);
        let enemy = make_unit(2, cc_core::components::UnitKind::Chonk, 12, 10, 1);
        let mut corpse = enemy.clone();
        corpse.is_dead = true;
        let alive_look = make_snapshot(vec![mine.clone()], vec![enemy]);
        let dead_look = make_snapshot(vec![mine], vec![corpse]);
        let mut seen = HashSet::new();
        let none = HashSet::new();
        let first = diff_events(&alive_look, &dead_look, &none, &mut seen);
        assert_eq!(first.iter().filter(|(k, _)| *k == "enemies_killed").count(), 1);
        let again = diff_events(&dead_look, &dead_look, &none, &mut seen);
        assert!(again.iter().all(|(k, _)| *k != "enemies_killed"), "{again:?}");
    }

    /// Found by Claude playing the prologue: the mission failed at tick 334,
    /// the sim clock stopped there, and no mission_over was ever logged
    /// because the watcher only ran on ticks divisible by 5.
    #[test]
    fn a_mission_end_on_an_odd_tick_is_reported() {
        use cc_sim::campaign::state::MissionResult;
        let mut world = World::new();
        world.insert_resource(SimClock { tick: 334 });
        world.insert_resource(CampaignState {
            current_mission: Some(std::sync::Arc::new(test_mission())),
            ..Default::default()
        });
        commander_watch_system(&mut world); // the first look
        {
            let mut c = world.resource_mut::<CampaignState>();
            c.last_mission_result = Some(MissionResult::Failure);
            c.last_failure_reason = Some("Kelpie has fallen.".into());
            c.end_recorded = true;
        }
        commander_watch_system(&mut world); // same tick: the clock has stopped
        let log = world.resource::<CommanderEvents>();
        let over: Vec<_> = log.iter().filter(|e| e.kind == "mission_over").collect();
        assert_eq!(over.len(), 1);
        assert_eq!(over[0].data["result"], "failure");
        assert_eq!(over[0].data["reason"], "Kelpie has fallen.");
        commander_watch_system(&mut world);
        assert_eq!(world.resource::<CommanderEvents>().iter().filter(|e| e.kind == "mission_over").count(), 1);
    }

    fn test_mission() -> cc_core::mission::MissionDefinition {
        ron::from_str(include_str!("../../../../assets/campaign/prologue.ron")).expect("prologue parses")
    }

    /// Found by Claude retrying the prologue: the new attempt opened with
    /// units_lost and enemies_killed carried over from the failed one.
    #[test]
    fn a_retry_starts_the_watch_over() {
        let mut world = World::new();
        world.insert_resource(SimClock { tick: 300 });
        world.insert_resource(CampaignState {
            current_mission: Some(std::sync::Arc::new(test_mission())),
            mission_generation: 1,
            ..Default::default()
        });
        commander_watch_system(&mut world);
        world.resource_mut::<WatchState>().objectives_done.insert("x".into());
        // Retry: a new generation, the clock back at 0.
        world.resource_mut::<CampaignState>().mission_generation = 2;
        world.resource_mut::<SimClock>().tick = 0;
        commander_watch_system(&mut world);
        let watch = world.resource::<WatchState>();
        assert_eq!(watch.generation, 2);
        assert!(watch.objectives_done.is_empty());
        assert_eq!(watch.looked_at, Some(0));
    }

    #[test]
    fn since_returns_only_newer_events_and_flags_drops() {
        let mut log = CommanderEvents::default();
        for i in 0..(LOG_CAP as u64 + 10) {
            log.push(i, "tick", json!({}));
        }
        let (events, dropped) = log.since(0, 5);
        assert!(dropped, "the first 10 fell off the log");
        assert_eq!(events[0].seq, 10);
        let (events, dropped) = log.since(log.cursor() - 2, 100);
        assert!(!dropped);
        assert_eq!(events.len(), 2);
        let (events, _) = log.since(log.cursor(), 100);
        assert!(events.is_empty());
    }
}
