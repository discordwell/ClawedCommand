//! An army sent at a distant enemy comes as a front. It walks there, gathers on
//! open ground before the enemy can reach it, thick ones first and spitters
//! behind, and goes in together. One order to attack by many is one march, for
//! the player's army and for the computer's. Whoever gets another order leaves
//! it, and nobody waits who is hit.

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::commands::{CommandSource, EntityId, GameCommand};
use cc_core::components::{
    AttackMoveTarget, AttackStats, AttackTarget, Backdrop, Born, Building, ChasingTarget, Dead, Downed, Health,
    HeroIdentity, MoveTarget, Owner, Path, Position, Swims, UnderWater, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::math::{FIXED_ZERO, Fixed};
use cc_core::terrain::{FactionId, TerrainType};

use super::barriers::Bars;
use super::instincts::{FRAIL, Leaving, apart, open_tile_near, send_as, tiles_around};
use super::levers::Lever;
use super::mutator_state::ControlRestrictions;
use super::state::CampaignState;
use super::thief::Flighty;
use super::water::OnFoot;
use crate::pathfinding;
use crate::resources::{CommandQueue, MapResource, QueuedCommand, SimClock};

/// Fewer than this are a raid, and a raid is quick.
pub const MANY: usize = 6;
/// They gather this far from the enemy, in tiles: nobody sees or reaches so far,
/// and it is near enough to come there as they stood.
const STANDOFF: i32 = 9;
/// So far away they notice one of theirs who walks, in tiles.
const SIGHT: i32 = 11;
/// One or two in the way are no reason to gather.
const A_FIGHT: usize = 3;
/// Who meets the enemy after fewer steps than this goes straight in.
const SHORT: usize = 8;
/// They look for room along so many steps before the danger.
const LOOK_BACK: usize = 8;
/// The first one is so many steps from there when each goes to its own place.
const FAN_OUT: i32 = 8;
/// In the charge they fall into line again after so many steps.
const LEG: usize = 4;
/// Nobody waits for one who has more steps to go than this.
const TOO_FAR: usize = 26;
/// So long they wait for the last ones, in ticks: from when half of them stand
/// there and the first line does, and from when the first one does.
const PATIENCE: u64 = 40;
const LONGEST_WAIT: u64 = 150;
/// Nobody leaves the thick ones behind, and in the charge they go first.
const MARCH_PACE: f32 = 0.08;
const CHARGE_PACE: f32 = 0.07;
/// A fight is over when they have seen nobody for so long, in ticks.
const CALM: u64 = 60;
/// Nobody gathers on the way to a fight of their own this near to where they
/// are sent, in tiles.
const HELP: i32 = 10;
/// Who reaches so far shoots from the second line, and so far from the last.
const SPITS: i32 = 3;
const SHELLS: i32 = 8;
/// With this much health one stands in front, whatever it shoots with.
pub(super) const THICK: i32 = 200;
/// The widest row, and how far behind the first there may be a last one, in
/// tiles.
const WIDEST: f32 = 9.0;
const DEEPEST: f32 = 6.0;

/// What a unit has that is on a march.
pub type OnAMarch = (Marcher, Place);

/// The march a unit is on.
#[derive(Component, Clone, Copy)]
pub struct Marcher(u32);

/// Its place in the front, as long as they gather.
#[derive(Component, Clone, Copy)]
pub struct Place {
    at: GridPos,
    /// Where the enemy is.
    pub ahead: GridPos,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Walk { foe_ahead: bool },
    Gather { middle: GridPos, first: Option<u64>, enough: Option<u64>, there: usize, of: usize },
    /// Going in, or in the fight. It is over when nobody is near for a while.
    /// Who stood as a front `from` a place keeps in step on the way.
    Charge { last_foe: u64, from: Option<GridPos> },
}

struct March {
    id: u32,
    player: u8,
    order: QueuedCommand,
    goal: GridPos,
    stage: Stage,
    /// How many they were a tick ago, and the health of all of them together.
    before: (usize, Fixed),
}

#[derive(Resource, Default)]
pub struct Marches {
    all: Vec<March>,
    last_id: u32,
    /// The orders of those who stand as a front now.
    go: Vec<QueuedCommand>,
}

/// An army that gathers: where, and how many are there.
pub struct Gathering {
    pub middle: GridPos,
    pub there: usize,
    pub of: usize,
}

impl Marches {
    pub fn gathering(&self, player: u8) -> impl Iterator<Item = Gathering> {
        self.all.iter().filter(move |m| m.player == player).filter_map(|m| match m.stage {
            Stage::Gather { middle, there, of, .. } => Some(Gathering { middle, there, of }),
            _ => None,
        })
    }

    /// Where a march goes in the end, also while each of them goes to a place
    /// in the front.
    pub fn goal(&self, marcher: &Marcher) -> Option<GridPos> {
        self.of(marcher).map(|m| m.goal)
    }

    fn of(&self, marcher: &Marcher) -> Option<&March> {
        self.all.iter().find(|m| m.id == marcher.0)
    }

    pub(super) fn charges(&self, marcher: &Marcher) -> bool {
        self.of(marcher).is_some_and(|m| matches!(m.stage, Stage::Charge { .. }))
    }

    /// A march to a fight goes as fast as the slowest, but no slower than this
    /// (tiles a tick).
    pub fn slowest(&self, marcher: &Marcher) -> Option<f32> {
        match self.of(marcher)?.stage {
            Stage::Charge { .. } => Some(CHARGE_PACE),
            Stage::Walk { foe_ahead } => foe_ahead.then_some(MARCH_PACE),
            Stage::Gather { .. } => None,
        }
    }
}

type Foe = (
    With<UnitType>,
    Without<Dead>,
    Without<Downed>,
    Without<Backdrop>,
    Without<UnderWater>,
    Without<Flighty>,
    Without<Leaving>,
);

/// Who and what may hurt an army, as far as it knows.
#[derive(SystemParam)]
pub struct Dangers<'w, 's> {
    houses: Query<
        'w,
        's,
        (&'static Position, &'static Owner, &'static Building, Has<AttackStats>),
        (Without<Dead>, Without<Bars>, Without<Lever>),
    >,
    foes: Query<'w, 's, (&'static Position, &'static Owner, &'static UnitType), Foe>,
}

impl Dangers<'_, '_> {
    fn known(&self, player: u8, eyes: &[GridPos]) -> Vec<Danger> {
        // Of their houses those that shoot, or train somebody.
        let houses = self.houses.iter().filter(|(_, o, house, shoots)| {
            o.player_id != player && (*shoots || !building_stats(house.kind).can_produce.is_empty())
        });
        let foes = self.foes.iter().filter(|(_, o, u)| o.player_id != player && !u.kind.is_worker());
        let seen = foes.map(|(p, ..)| p.world.to_grid()).filter(|at| eyes.iter().any(|e| apart(*e, *at) <= SIGHT));
        let houses = houses.map(|(p, ..)| Danger { at: p.world.to_grid(), house: true });
        houses.chain(seen.map(|at| Danger { at, house: false })).collect()
    }
}

struct Danger {
    at: GridPos,
    house: bool,
}

fn dangerous(at: GridPos, dangers: &[Danger]) -> bool {
    let near = |house: bool| dangers.iter().filter(|d| d.house == house && apart(d.at, at) <= STANDOFF).count();
    near(true) > 0 || near(false) >= A_FIGHT
}

/// An order to many to attack somebody far away starts a march. Whoever gets an
/// order leaves the march it was on.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn start_marches_system(
    mut commands: Commands,
    (map, clock): (Res<MapResource>, Res<SimClock>),
    mut marches: ResMut<Marches>,
    mut queue: ResMut<CommandQueue>,
    restrictions: Option<Res<ControlRestrictions>>,
    marchers: Query<&Marcher, Without<Dead>>,
    fighters: Query<(&Position, &Owner, &UnitType, Has<Swims>, Has<AttackTarget>, &Born), (Without<Dead>, Without<Downed>)>,
    targets: Query<(&Position, &Owner), Without<Dead>>,
    mine: Query<(Entity, &Position, &Owner), (Or<(With<Building>, With<AttackTarget>)>, Without<Dead>)>,
    dangers: Dangers,
) {
    let entity = |id: &EntityId| Entity::from_bits(id.0);
    let marches = &mut *marches;
    for mut order in std::mem::take(&mut queue.commands) {
        let no_order = matches!(order.command, GameCommand::Select { .. } | GameCommand::SetControlGroup { .. });
        if no_order || restrictions.as_ref().is_some_and(|r| !r.allows(order.source)) {
            queue.commands.push(order);
            continue;
        }
        let player = order.player_id.unwrap_or(0);
        let goal = match &order.command {
            GameCommand::AttackMove { target, .. } => Some(*target),
            GameCommand::Attack { target, .. } => Entity::try_from_bits(target.0)
                .and_then(|t| targets.get(t).ok())
                .filter(|(_, o)| o.player_id != player)
                .map(|(at, _)| at.world.to_grid()),
            _ => None,
        };
        let march_of = |id: &EntityId| marchers.get(entity(id)).ok().and_then(|m| marches.of(m));
        // The computer and scripts say the same again and again, and an army
        // that is on its way does not start anew, nor does the computer's run
        // at a single one while it gathers. A person who repeats an order to
        // those who gather wants them to go.
        let person = player == 0 && matches!(order.source, CommandSource::PlayerInput | CommandSource::VoiceCommand);
        let one = player != 0 && matches!(order.command, GameCommand::Attack { .. });
        if let (Some(goal), Some(ids), false) = (goal, order.command.unit_ids_mut(), person) {
            ids.retain(|id| {
                !march_of(id).is_some_and(|m| match m.stage {
                    Stage::Walk { .. } => apart(m.goal, goal) <= STANDOFF,
                    Stage::Gather { .. } => one || apart(m.goal, goal) <= STANDOFF,
                    Stage::Charge { .. } => false,
                })
            });
            if ids.is_empty() {
                continue;
            }
        }
        let Some(ids) = order.command.unit_ids().cloned() else {
            queue.commands.push(order);
            continue;
        };
        let gathered = ids.iter().filter_map(march_of).any(|m| !matches!(m.stage, Stage::Walk { .. }));
        let fights = ids.iter().any(|id| fighters.get(entity(id)).is_ok_and(|f| f.4));
        for id in ids.iter().filter(|id| marchers.contains(entity(id))) {
            commands.entity(entity(id)).remove::<OnAMarch>();
        }
        let mut army: Vec<(EntityId, GridPos, bool, Born)> = ids
            .iter()
            .filter_map(|id| Some((*id, fighters.get(entity(id)).ok()?)))
            .filter(|(_, (_, o, unit, ..))| o.player_id == player && !unit.kind.is_worker())
            .map(|(id, (at, .., swims, _, born))| (id, at.world.to_grid(), swims, *born))
            .collect();
        let Some(goal) = goal.filter(|_| army.len() >= MANY) else {
            queue.commands.push(order);
            continue;
        };
        let walker = FactionId::of_walker(player, army.iter().all(|(.., swims, _)| *swims));
        let goal = open_tile_near(&map.map, goal, walker);
        let needed = mine.iter().any(|(unit, at, o)| {
            o.player_id == player
                && apart(at.world.to_grid(), goal) <= HELP
                && !ids.contains(&EntityId::from_entity(unit))
        });
        army.sort_by_key(|(_, at, _, born)| (apart(*at, goal), *born));
        let eyes: Vec<GridPos> = army.iter().map(|(_, at, ..)| *at).collect();
        // One scout far ahead does not make it a short way for the others.
        let way = pathfinding::find_way(&map.map, eyes[eyes.len() / 2], goal, walker).unwrap_or_default();
        let known = dangers.known(player, &eyes);
        let stage = match way.iter().position(|at| dangerous(*at, &known)) {
            _ if needed || way.is_empty() => None,
            _ if gathered && !fights => Some(Stage::Charge { last_foe: clock.tick, from: None }),
            Some(steps) => (steps >= SHORT).then_some(Stage::Walk { foe_ahead: true }),
            // Nobody they know of is there, but they may meet somebody.
            None => matches!(order.command, GameCommand::AttackMove { .. }).then_some(Stage::Walk { foe_ahead: false }),
        };
        if let Some(stage) = stage {
            marches.last_id += 1;
            let id = marches.last_id;
            for (unit, ..) in &army {
                commands.entity(entity(unit)).insert(Marcher(id));
            }
            marches.all.push(March { id, player, order: order.clone(), goal, stage, before: (0, FIXED_ZERO) });
            if matches!(stage, Stage::Walk { .. }) {
                order.command = GameCommand::AttackMove { unit_ids: ids, target: goal };
            }
        }
        queue.commands.push(order);
    }
    queue.commands.append(&mut marches.go);
}

/// Which line of the front a unit stands in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Line {
    First,
    Spitters,
    /// Artillery, and heroes who must live.
    Last,
}

#[derive(Clone)]
struct Member {
    unit: Entity,
    born: Born,
    at: GridPos,
    line: Line,
    thick: Fixed,
    health: Fixed,
    steps: usize,
    moving: bool,
    fights: bool,
    sent: Option<GridPos>,
    place: Option<Place>,
    walker: FactionId,
}

fn line_of(stats: &AttackStats, health: &Health, hero: Option<&HeroIdentity>) -> Line {
    if hero.is_some_and(|h| h.mission_critical || health.max < Fixed::from_num(FRAIL)) || stats.range >= SHELLS {
        Line::Last
    } else if stats.range >= SPITS && health.max < THICK {
        Line::Spitters
    } else {
        Line::First
    }
}

/// Lead the marches: when to gather, where, and when to go in.
#[allow(clippy::type_complexity)]
pub fn march_system(
    mut commands: Commands,
    map: Res<MapResource>,
    clock: Res<SimClock>,
    mut marches: ResMut<Marches>,
    units: Query<
        (
            (Entity, &Born),
            &Marcher,
            (&Position, &Owner, &Health, &AttackStats, Option<&HeroIdentity>),
            (Option<&Path>, Has<MoveTarget>, Has<AttackTarget>, Option<&AttackMoveTarget>),
            (Option<&Place>, Has<Swims>, Has<OnFoot>),
        ),
        (Without<Dead>, Without<Downed>),
    >,
    targets: Query<(), (With<Health>, Without<Dead>)>,
    dangers: Dangers,
) {
    let ids = |army: &[Member]| army.iter().map(|m| EntityId::from_entity(m.unit)).collect();
    let tick = clock.tick;
    let marches = &mut *marches;
    for march in &mut marches.all {
        let mut army: Vec<Member> = units
            .iter()
            .filter(|(_, marcher, ..)| marcher.0 == march.id)
            .map(|((unit, born), _, (at, owner, health, stats, hero), (path, moving, fights, sent), (place, swims, on_foot))| Member {
                unit,
                born: *born,
                at: at.world.to_grid(),
                line: line_of(stats, health, hero),
                thick: health.max,
                health: health.current,
                steps: path.map_or(0, |p| p.waypoints.len()),
                moving,
                fights,
                sent: sent.map(|s| s.target),
                place: place.copied(),
                walker: FactionId::of_walker(owner.player_id, swims && !on_foot),
            })
            .collect();
        army.sort_by_key(|m| (m.line, std::cmp::Reverse(m.thick), m.born));
        let now = (army.len(), army.iter().map(|m| m.health).fold(FIXED_ZERO, Fixed::saturating_add));
        let before = std::mem::replace(&mut march.before, now);
        // Who was sent elsewhere is not hit.
        let hit = now.0 == before.0 && now.1 < before.1;
        let fights = army.iter().any(|m| m.fights);
        let eyes: Vec<GridPos> = army.iter().map(|m| m.at).collect();
        let looks = (tick + march.id as u64).is_multiple_of(5);
        // All are where they were sent, or gone.
        let walks = matches!(march.stage, Stage::Walk { .. });
        if army.is_empty() || walks && !army.iter().any(|m| m.moving || m.fights) {
            for m in &army {
                commands.entity(m.unit).remove::<Marcher>();
            }
            march.id = 0;
            continue;
        }
        match march.stage {
            Stage::Gather { middle, mut first, mut enough, .. } => {
                for m in army.iter().filter(|m| !m.moving && m.sent != Some(march.goal)) {
                    // Who waits is still on its way, for everybody who asks.
                    commands.entity(m.unit).insert(AttackMoveTarget { target: march.goal });
                }
                let in_place = |m: &&Member| !m.moving && m.place.is_some_and(|p| apart(p.at, m.at) <= 1);
                let expected = || army.iter().filter(|m| m.steps <= TOO_FAR);
                let (there, of) = (army.iter().filter(in_place).count(), expected().count());
                if there > 0 {
                    first.get_or_insert(tick);
                }
                if there * 2 >= of && expected().filter(|m| m.line == Line::First).all(|m| in_place(&m)) {
                    enough.get_or_insert(tick);
                }
                let long = |since: Option<u64>, most: u64| since.is_some_and(|t| tick >= t + most);
                march.stage = Stage::Gather { middle, first, enough, there, of };
                // Somebody they did not see before stands near that place: then
                // around the first of them who is not near him.
                if looks && there * 2 < of {
                    let known = dangers.known(march.player, &eyes);
                    let safe = army.iter().filter(|m| !dangerous(m.at, &known)).min_by_key(|m| apart(m.at, middle));
                    if let (true, Some(safe), Some(Place { ahead, .. })) = (dangerous(middle, &known), safe, army[0].place) {
                        let front = place_to_gather(&map.map, safe.at, &[], ahead, &army);
                        take_places(&mut commands, &map.map, &front, ahead, &army);
                        march.stage = Stage::Gather { middle: front.middle, first, enough, there: 0, of };
                    }
                }
                let nobody_comes = there >= of || !army.iter().any(|m| m.moving);
                if hit || fights || nobody_comes || long(enough, PATIENCE) || long(first, LONGEST_WAIT) {
                    for m in &army {
                        commands.entity(m.unit).remove::<Place>();
                    }
                    let command = GameCommand::AttackMove { unit_ids: ids(&army), target: march.goal };
                    marches.go.push(QueuedCommand { command, ..march.order.clone() });
                    march.stage = Stage::Charge { last_foe: tick, from: (!hit && !fights).then_some(middle) };
                }
            }
            // The order to go in has reached them.
            Stage::Charge { last_foe, from: Some(from) } => {
                march.stage = Stage::Charge { last_foe, from: None };
                let known = dangers.known(march.player, &eyes);
                for (unit, way) in in_step(&map.map, from, march.goal, &known, &army) {
                    let first = MoveTarget { target: WorldPos::from_grid(way[0]) };
                    commands.entity(unit).insert((first, Path { waypoints: way.into() }));
                }
            }
            Stage::Walk { .. } if fights => march.stage = Stage::Charge { last_foe: tick, from: None },
            Stage::Walk { .. } if looks => {
                let known = dangers.known(march.player, &eyes);
                let lead = army.iter().filter(|m| m.steps > 0 && !dangerous(m.at, &known)).min_by_key(|m| m.steps);
                let Some((lead, path)) = lead.and_then(|m| Some((m, units.get(m.unit).ok()?.3.0?))) else { continue };
                let way: Vec<GridPos> = path.waypoints.iter().copied().collect();
                let Some(steps) = way.iter().position(|at| dangerous(*at, &known)) else { continue };
                let ahead = way[(steps + 4).min(way.len() - 1)];
                let front = place_to_gather(&map.map, lead.at, &way[..steps], ahead, &army);
                if apart(lead.at, front.middle) > FAN_OUT {
                    continue;
                }
                take_places(&mut commands, &map.map, &front, ahead, &army);
                march.stage = Stage::Gather { middle: front.middle, first: None, enough: None, there: 0, of: army.len() };
            }
            Stage::Charge { last_foe, .. } if looks => {
                let known = dangers.known(march.player, &eyes);
                // First whoever stands in the way, then what they were sent at.
                let near = eyes.iter().any(|at| apart(*at, march.goal) <= SHORT as i32);
                if let (GameCommand::Attack { target, .. }, true) = (&march.order.command, near && known.iter().all(|d| d.house)) {
                    if Entity::try_from_bits(target.0).is_some_and(|t| targets.contains(t)) {
                        let command = GameCommand::Attack { unit_ids: ids(&army), target: *target };
                        marches.go.push(QueuedCommand { command, ..march.order.clone() });
                    }
                    march.order.command = GameCommand::AttackMove { unit_ids: Vec::new(), target: march.goal };
                }
                if fights || eyes.iter().any(|at| dangerous(*at, &known)) {
                    march.stage = Stage::Charge { last_foe: tick, from: None };
                } else if tick > last_foe + CALM {
                    march.stage = Stage::Walk { foe_ahead: false };
                }
            }
            _ => {}
        }
    }
    marches.all.retain(|m| m.id != 0);
}

/// Open and dry, and nobody needs a ramp.
fn has_room(map: &GameMap, at: GridPos) -> bool {
    use TerrainType::*;
    map.is_passable(at) && !matches!(map.terrain_at(at), Some(Water | Shallows | Ramp | Steps) | None)
}

/// Where the front row stands: across the way to the enemy.
struct Front {
    middle: GridPos,
    /// One tile towards the enemy.
    ahead: (f32, f32),
}

impl Front {
    fn new(middle: GridPos, ahead: GridPos) -> Self {
        let (dx, dy) = ((ahead.x - middle.x) as f32, (ahead.y - middle.y) as f32);
        let length = (dx * dx + dy * dy).sqrt().max(1.0);
        Self { middle, ahead: (dx / length, dy / length) }
    }

    fn side(&self, at: GridPos) -> f32 {
        (at.y - self.middle.y) as f32 * self.ahead.0 - (at.x - self.middle.x) as f32 * self.ahead.1
    }

    fn back(&self, at: GridPos) -> f32 {
        -((at.x - self.middle.x) as f32 * self.ahead.0 + (at.y - self.middle.y) as f32 * self.ahead.1)
    }

    /// The open tiles from the front row back, row by row, for so many. One can
    /// walk from each to the next.
    fn rows(&self, map: &GameMap, walker: FactionId, many: usize) -> BTreeMap<i32, Vec<GridPos>> {
        let wide = (many as f32 * 2.0).sqrt().ceil().clamp(4.0, WIDEST) / 2.0;
        let mut open = vec![self.middle];
        let mut next = 0;
        while let Some(from) = open.get(next).copied() {
            next += 1;
            for tile in map.neighbors_for_faction(from, walker) {
                let near = self.side(tile).abs() <= wide && (-0.5..=DEEPEST).contains(&self.back(tile));
                if near && has_room(map, tile) && map.can_move_between(from, tile) && !open.contains(&tile) {
                    open.push(tile);
                }
            }
        }
        let mut rows: BTreeMap<i32, Vec<GridPos>> = BTreeMap::new();
        for tile in open.into_iter().filter(|tile| has_room(map, *tile)) {
            rows.entry(self.back(tile).round() as i32).or_default().push(tile);
        }
        rows
    }
}

/// The last place on the way to the danger with room for all of them, or the one
/// with the most room. Who is near the danger already looks back to those who
/// come behind.
fn place_to_gather(map: &GameMap, lead: GridPos, way: &[GridPos], ahead: GridPos, army: &[Member]) -> Front {
    let enough = army.len() * 3 / 2;
    let back = LOOK_BACK.saturating_sub(way.len()) as i32;
    let behind = army.iter().map(|m| m.at).filter(|at| apart(*at, lead) < back && apart(*at, ahead) > apart(lead, ahead));
    let spots = way.iter().rev().take(LOOK_BACK).copied().chain([lead]).chain(behind);
    let fronts = spots.map(|at| Front::new(at, ahead));
    let room = |front: &Front| front.rows(map, army[0].walker, army.len()).values().map(Vec::len).sum::<usize>();
    let mut best = (0, Front::new(lead, ahead));
    for front in fronts {
        let room = room(&front).min(enough);
        if room > best.0 {
            best = (room, front);
        }
    }
    best.1
}

/// A place for each. The army comes sorted, and each line begins a row of its
/// own.
fn places<'a>(map: &GameMap, front: &Front, army: &'a [Member]) -> Vec<(&'a Member, GridPos)> {
    let mut rows = front.rows(map, army[0].walker, army.len()).into_values();
    let mut placed = Vec::new();
    for line in [Line::First, Line::Spitters, Line::Last] {
        let mut left: Vec<&Member> = army.iter().filter(|m| m.line == line).collect();
        let in_line = left.len();
        while !left.is_empty() {
            let Some(mut row) = rows.next() else {
                // No room for these: around the others, as near as they get.
                let around = tiles_around(map, front.middle, army.len() * 2, army[0].walker);
                let free: Vec<GridPos> = around.into_iter().filter(|t| !placed.iter().any(|(_, at)| at == t)).collect();
                placed.extend(left.drain(..).zip(free));
                break;
            };
            // A gap, so that one sees the lines.
            if line != Line::First && !placed.is_empty() && left.len() == in_line {
                row = rows.next().unwrap_or(row);
            }
            row.sort_by(|a, b| front.side(*a).abs().total_cmp(&front.side(*b).abs()));
            row.truncate(left.len());
            let who: Vec<&Member> = left.drain(..row.len()).collect();
            // The thick ones in the middle, and nobody crosses the way of the next one.
            for alike in who.chunk_by(|a, b| (a.thick >= THICK) == (b.thick >= THICK)) {
                let (mut alike, mut tiles) = (alike.to_vec(), row.drain(..alike.len()).collect::<Vec<_>>());
                tiles.sort_by(|a, b| front.side(*a).total_cmp(&front.side(*b)));
                alike.sort_by(|a, b| front.side(a.at).total_cmp(&front.side(b.at)));
                placed.extend(alike.into_iter().zip(tiles));
            }
        }
    }
    placed
}

fn take_places(commands: &mut Commands, map: &GameMap, front: &Front, ahead: GridPos, army: &[Member]) {
    for (m, at) in places(map, front, army) {
        send_as(commands, map, m.unit, m.at, at, m.walker, true);
        commands.entity(m.unit).insert(Place { at, ahead });
    }
}

/// From front to front every few steps until they are near somebody, and then
/// each to where it was sent. By itself everybody takes the same road, and they
/// come in a file.
fn in_step(map: &GameMap, from: GridPos, goal: GridPos, known: &[Danger], army: &[Member]) -> Vec<(Entity, Vec<GridPos>)> {
    let way = pathfinding::find_way(map, from, goal, army[0].walker).unwrap_or_default();
    let near = way.iter().position(|at| known.iter().any(|d| apart(d.at, *at) <= LEG as i32)).unwrap_or(way.len());
    let mut army = army.to_vec();
    let mut ways: Vec<Vec<GridPos>> = vec![Vec::new(); army.len()];
    let mut walk = |army: &mut [Member], to: Vec<(Entity, GridPos)>| {
        for (unit, to) in to {
            let i = army.iter().position(|m| m.unit == unit).expect("one of them");
            if let Some(leg) = pathfinding::find_path(map, army[i].at, to, army[i].walker) {
                ways[i].extend(leg);
                army[i].at = to;
            }
        }
    };
    for steps in (LEG..near).step_by(LEG) {
        let front = Front::new(way[steps], way[(steps + LEG).min(way.len() - 1)]);
        let to = places(map, &front, &army).into_iter().map(|(m, at)| (m.unit, at)).collect();
        walk(&mut army, to);
    }
    let sent = army.iter().filter_map(|m| Some((m.unit, m.sent?))).collect();
    walk(&mut army, sent);
    army.iter().map(|m| m.unit).zip(ways).filter(|(_, way)| !way.is_empty()).collect()
}

/// Who shoots stands still as soon as the enemy is within reach, or the
/// spitters of a front walk past its first line. In a skirmish everybody does:
/// walking on, they all end on the spot where the enemy stands.
#[allow(clippy::type_complexity)]
pub fn keep_behind_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    marches: Res<Marches>,
    shooters: Query<
        (Entity, &Position, &AttackStats, &AttackTarget, Option<&Marcher>),
        (With<MoveTarget>, Without<Dead>),
    >,
    targets: Query<&Position, Without<Dead>>,
) {
    let skirmish = campaign.current_mission.is_none();
    for (unit, pos, stats, target, marcher) in shooters.iter() {
        let Some(at) = Entity::try_from_bits(target.target.0).and_then(|e| targets.get(e).ok()) else {
            continue;
        };
        let reach = stats.range;
        let stops = skirmish || reach >= SPITS && marcher.is_some_and(|m| marches.charges(m));
        if stops && pos.world.distance_squared(at.world) <= reach * reach {
            commands.entity(unit).remove::<(MoveTarget, Path, ChasingTarget)>();
        }
    }
}
