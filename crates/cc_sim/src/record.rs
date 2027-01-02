//! A battle that somebody played, to be shown again. The orders are enough for
//! that, because the same orders give the same battle. Every few seconds stands
//! beside them how everybody was, and so a battle still ends as it did when the
//! rules have changed since.
//!
//! The file calls everybody by their number in the battle ([`Born`]). Somebody
//! who fights it once more is found by what they are: the third Hisser of a side
//! is its third Hisser, whoever else was born before.

use std::collections::{BTreeMap, HashMap, VecDeque};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use cc_core::building_stats::building_stats;
use cc_core::commands::{CommandSource, EntityId, GameCommand};
use cc_core::components::{
    Births, Born, Building, BuildingKind, Dead, Faction, GridCell, Health, Owner, Position, ResourceDeposit,
    UnderConstruction, UnitKind, UnitType, Velocity,
};
use cc_core::coords::WorldPos;
use cc_core::math::{FIXED_ZERO, Fixed};

use crate::ai::fsm::AiDifficulty;
use crate::resources::{CommandQueue, GameState, PlayerResources, QueuedCommand, SimClock};
use crate::systems::production_system::spawn_unit;

/// Ticks between two looks at everybody.
pub const LOOK: u64 = 50;
/// Places are kept in parts of a tile, and health in parts of a hundred.
const PARTS: i32 = 4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    /// A file in `assets/skirmish`.
    pub map: String,
    pub mine: Faction,
    pub enemy: Faction,
    pub level: AiDifficulty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct End {
    pub tick: u64,
    pub won: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Unit(UnitKind),
    House(BuildingKind),
    Heap,
}

/// Who gave an order. The simulation's own, a worker's habits say, are not in
/// the record: it gives them again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum By {
    Claude,
    /// By its name.
    Lieutenant(String),
}

const CLAUDE: &str = "claude";

impl From<String> for By {
    fn from(name: String) -> Self {
        if name == CLAUDE { Self::Claude } else { Self::Lieutenant(name) }
    }
}

impl From<By> for String {
    fn from(by: By) -> Self {
        match by {
            By::Claude => CLAUDE.into(),
            // A lieutenant that is called so too is still no Claude.
            By::Lieutenant(name) if name == CLAUDE => format!("{name} "),
            By::Lieutenant(name) => name,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Given(pub u64, pub By, pub GameCommand);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Line {
    /// What it wrote.
    Says(String),
    /// Its plan in one line.
    Plans(String),
    /// What a call of its did, in a few words.
    Does(String),
    /// A lieutenant comes, or comes with a new text.
    Installs { name: String, lua: String },
    Removes { name: String },
}

/// How everybody was at the end of a tick, as far as it is new since the last
/// look.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Frame {
    pub tick: u64,
    /// Over all of it, to the last bit. While it is the same, nothing else here
    /// is needed.
    pub sum: u32,
    /// Food, chips, NFTs, supply and room of both sides.
    pub purses: [[u32; 5]; 2],
    /// Who came into the world, in the order of their numbers.
    pub born: Vec<(u8, Kind)>,
    /// Who moved or was hurt, four numbers each: whose number (less the one
    /// before), and by how much x, y and health changed.
    pub moved: Vec<i32>,
    pub gone: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub setup: Setup,
    /// Who played it, such as "Claude Opus 5.6".
    pub who: String,
    pub end: End,
    /// A line of its own, for the list of battles.
    pub words: String,
    pub orders: Vec<Given>,
    pub lines: Vec<(u64, Line)>,
    pub frames: Vec<Frame>,
}

// ---------------------------------------------------------------------------
// Looking at everybody
// ---------------------------------------------------------------------------

/// Where somebody is and how well: x, y, health.
type Stand = [i32; 3];

fn stand(at: &Position, health: &Health) -> Stand {
    let parts = |v: Fixed| (v * PARTS).round().to_num::<i32>();
    let share = if health.max > FIXED_ZERO { health.current / health.max * 100 } else { FIXED_ZERO };
    [parts(at.world.x), parts(at.world.y), share.ceil().to_num::<i32>()]
}

fn part_of(health: &Health, share: i32) -> Fixed {
    health.max * (Fixed::from_num(share) / 100)
}

fn purses(world: &World) -> [[u32; 5]; 2] {
    let players = &world.resource::<PlayerResources>().players;
    [0, 1].map(|p| players.get(p).map_or([0; 5], |p| [p.food, p.gpu_cores, p.nfts, p.supply, p.supply_cap]))
}

/// Everybody who lives and every house, by their number, and the sum over it all.
fn look(world: &mut World) -> (BTreeMap<u32, Stand>, u32) {
    let mut sum = 0x811c_9dc5_u32;
    let mut add = |v: u32| sum = (sum ^ v).wrapping_mul(0x0100_0193).rotate_left(5);
    let mut all = world.query_filtered::<(&Born, &Position, &Health, &Owner), Without<Dead>>();
    let stands = all
        .iter(world)
        .sort::<&Born>()
        .map(|(born, at, health, owner)| {
            for v in [at.world.x, at.world.y, health.current] {
                add(v.to_bits() as u32);
            }
            add(born.0 << 2 | u32::from(owner.player_id));
            (born.0, stand(at, health))
        })
        .collect();
    let mut heaps = world.query::<(&Born, &ResourceDeposit)>();
    heaps.iter(world).sort::<&Born>().for_each(|(_, heap)| add(heap.remaining));
    purses(world).iter().flatten().for_each(|v| add(*v));
    (stands, sum)
}

fn kind_of(world: &World, who: Entity) -> Option<(u8, Kind)> {
    let side = world.get::<Owner>(who).map_or(u8::MAX, |o| o.player_id);
    let kind = if let Some(unit) = world.get::<UnitType>(who) {
        Kind::Unit(unit.kind)
    } else if let Some(house) = world.get::<Building>(who) {
        Kind::House(house.kind)
    } else {
        world.get::<ResourceDeposit>(who).map(|_| Kind::Heap)?
    };
    Some((side, kind))
}

/// Looks at a battle while it is played.
#[derive(Default)]
pub struct Looker {
    before: BTreeMap<u32, Stand>,
    births: usize,
    /// Whoever was born since the last look may be gone again when it comes.
    new: Vec<(u8, Kind)>,
}

impl Looker {
    /// After every tick. A frame comes of it every few seconds, and at the end.
    pub fn look(&mut self, world: &mut World, over: bool) -> Option<Frame> {
        let all = world.resource::<Births>().all();
        for who in &all[self.births..] {
            self.new.push(kind_of(world, *who).unwrap_or((u8::MAX, Kind::Heap)));
        }
        self.births = all.len();
        let tick = world.resource::<SimClock>().tick;
        if !over && !tick.is_multiple_of(LOOK) {
            return None;
        }
        let (now, sum) = look(world);
        let mut moved = Vec::new();
        let mut last = 0;
        for (who, stand) in &now {
            let before = self.before.get(who).copied().unwrap_or_default();
            if before != *stand {
                moved.push((who - last) as i32);
                moved.extend((0..3).map(|i| stand[i] - before[i]));
                last = *who;
            }
        }
        let gone = self.before.keys().filter(|who| !now.contains_key(who)).copied().collect();
        self.before = now;
        Some(Frame { tick, sum, purses: purses(world), born: std::mem::take(&mut self.new), moved, gone })
    }
}

/// The simulation gives this order again by itself: the computer player's, and
/// the habits of the workers.
fn its_own(order: &QueuedCommand) -> bool {
    order.player_id == Some(1) || order.source == CommandSource::Script && order.by.is_none()
}

/// The orders from outside that wait for the next tick, with numbers for names.
pub fn orders_from_outside(world: &World) -> Vec<(By, GameCommand)> {
    let orders = world.resource::<CommandQueue>().commands.iter().filter(|order| !its_own(order));
    let births = world.resource::<Births>().all().iter().zip(1..);
    let numbers: HashMap<EntityId, u64> = births.map(|(who, n)| (EntityId::from_entity(*who), n)).collect();
    orders
        .filter_map(|order| {
            let name = || order.by.as_deref().unwrap_or("lieutenant").to_string();
            let by = if order.source == CommandSource::Script { By::Lieutenant(name()) } else { By::Claude };
            let mut order = order.command.clone();
            order.rename(|id| numbers.get(&id).map(|n| EntityId(*n))).then_some((by, order))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Playing it again
// ---------------------------------------------------------------------------

/// Nearer than this to where they should be, in tiles, is near enough.
const NEAR: i32 = 1;
/// Who is elsewhere makes up for so much of the way in a tick, in parts of it,
/// and for no more than so many tiles.
const CATCHES_UP: i32 = 10;
const FASTEST: f32 = 0.3;

/// A battle that plays again. [`Replay::give`] comes before every tick and
/// [`Replay::look`] after it.
#[derive(Resource)]
pub struct Replay {
    pub record: Record,
    orders: usize,
    frames: usize,
    births: usize,
    /// Who plays each number of the record.
    cast: Vec<Option<Entity>>,
    /// The numbers that wait for somebody of their kind.
    open: HashMap<(u8, Kind), VecDeque<u32>>,
    /// Up to this number they were born when it was last looked.
    known: u32,
    /// How everybody was then at the last look, and how they were at the next.
    then: BTreeMap<u32, Stand>,
    soon: BTreeMap<u32, Stand>,
    looked: u64,
    /// So many looks found the battle as it was, and so many did not.
    pub agreed: u32,
    pub off: u32,
}

impl Replay {
    pub fn new(record: Record) -> Self {
        let mut open: HashMap<(u8, Kind), VecDeque<u32>> = HashMap::new();
        let mut number = 0;
        for who in record.frames.iter().flat_map(|f| &f.born) {
            number += 1;
            open.entry(*who).or_default().push_back(number);
        }
        let mut replay = Self {
            record,
            orders: 0,
            frames: 0,
            births: 0,
            cast: vec![None; number as usize],
            open,
            known: 0,
            then: BTreeMap::new(),
            soon: BTreeMap::new(),
            looked: 0,
            agreed: 0,
            off: 0,
        };
        replay.read_on();
        replay
    }

    /// What the next frame says.
    fn read_on(&mut self) {
        let Some(frame) = self.record.frames.get(self.frames) else { return };
        let mut who = 0;
        for change in frame.moved.chunks_exact(4) {
            who += change[0] as u32;
            let stand = self.soon.entry(who).or_default();
            (0..3).for_each(|i| stand[i] += change[i + 1]);
        }
        for who in &frame.gone {
            self.soon.remove(who);
        }
    }

    /// Who plays a number of the record.
    pub fn who(&self, number: u64) -> Option<Entity> {
        *self.cast.get((number as usize).checked_sub(1)?)?
    }

    fn meet(&mut self, world: &World) {
        let all = world.resource::<Births>().all();
        for who in &all[self.births.min(all.len())..] {
            let number = kind_of(world, *who).and_then(|kind| self.open.get_mut(&kind)?.pop_front());
            if let Some(number) = number {
                self.cast[number as usize - 1] = Some(*who);
            }
        }
        self.births = all.len();
    }

    /// The orders of this tick. Nobody else gives any: who watches may click
    /// where they like.
    pub fn give(&mut self, world: &mut World) {
        self.meet(world);
        world.resource_mut::<CommandQueue>().commands.retain(its_own);
        let tick = world.resource::<SimClock>().tick;
        while let Some(Given(_, by, order)) = self.record.orders.get(self.orders).filter(|o| o.0 <= tick) {
            self.orders += 1;
            let (by, mut order) = (by.clone(), order.clone());
            if !order.rename(|id| self.who(id.0).map(EntityId::from_entity)) {
                continue;
            }
            let mut queue = world.resource_mut::<CommandQueue>();
            match by {
                By::Claude => queue.push_sourced(Some(0), CommandSource::AiAgent, order),
                By::Lieutenant(name) => queue.push_by(0, &name.into(), order),
            }
        }
    }

    pub fn look(&mut self, world: &mut World) {
        let tick = world.resource::<SimClock>().tick;
        if std::mem::replace(&mut self.looked, tick) == tick {
            return; // The battle stands still.
        }
        self.meet(world);
        if let Some(frame) = self.record.frames.get(self.frames).filter(|f| f.tick <= tick).cloned() {
            self.frames += 1;
            self.known += frame.born.len() as u32;
            self.then.clone_from(&self.soon);
            self.read_on();
            if look(world).1 == frame.sum {
                self.agreed += 1;
            } else {
                self.off += 1;
                self.follow(world, &frame);
            }
        }
        if self.off > 0 {
            self.lead(world, tick);
            self.hold_the_end(world, tick);
        }
    }

    /// The battle goes another way than it did. Nobody falls before their time,
    /// and who is elsewhere comes over, a little every tick.
    fn lead(&self, world: &mut World, tick: u64) {
        let at = |i: usize| self.record.frames.get(i).map(|f| f.tick);
        let (Some(last), Some(next)) = (self.frames.checked_sub(1).and_then(at), at(self.frames)) else { return };
        let done = Fixed::from_num(tick - last) / Fixed::from_num((next - last).max(1));
        for (number, soon) in &self.soon {
            let (Some(then), Some(who)) = (self.then.get(number), self.who(u64::from(*number))) else { continue };
            let Ok(mut who) = world.get_entity_mut(who) else { continue };
            if who.contains::<Dead>() {
                continue;
            }
            if let Some(mut health) = who.get_mut::<Health>() {
                health.current = health.current.max(part_of(&health, then[2].min(soon[2])));
            }
            let Some(mut place) = who.get_mut::<Position>() else { continue };
            let way = |i: usize| (Fixed::from_num(then[i]) + Fixed::from_num(soon[i] - then[i]) * done) / PARTS;
            let (dx, dy) = (way(0) - place.world.x, way(1) - place.world.y);
            if dx.abs().max(dy.abs()) > NEAR {
                let fastest = Fixed::from_num(FASTEST);
                let step = |d: Fixed| (d / CATCHES_UP).clamp(-fastest, fastest);
                place.world = WorldPos::new(place.world.x + step(dx), place.world.y + step(dy));
            }
        }
    }

    /// At a look that found it otherwise: who is missing comes, who should have
    /// fallen falls, and wounds and purses are as they were.
    fn follow(&mut self, world: &mut World, frame: &Frame) {
        let kinds: Vec<(u8, Kind)> = self.record.frames.iter().flat_map(|f| &f.born).copied().collect();
        let lives = |world: &World, who: Entity| world.get_entity(who).is_ok_and(|e| !e.contains::<Dead>());
        for (number, [x, y, share]) in self.then.clone() {
            let part = |v: i32| Fixed::from_num(v) / PARTS;
            let there = WorldPos::new(part(x), part(y));
            let who = match self.who(number.into()).filter(|who| lives(world, *who)) {
                Some(who) => who,
                None => {
                    let (side, kind) = kinds[number as usize - 1];
                    let Some(who) = bring(world, side, kind, there) else { continue };
                    // This one is found. Nobody of its kind takes the number later.
                    if let Some(open) = self.open.get_mut(&(side, kind)) {
                        open.retain(|n| *n != number);
                    }
                    self.births = world.resource::<Births>().all().len();
                    self.cast[number as usize - 1] = Some(who);
                    who
                }
            };
            if let Some(mut health) = world.get_mut::<Health>(who) {
                health.current = part_of(&health, share);
            }
        }
        // Who should have fallen, and who never was there. Somebody trained a
        // little early may stay.
        let early = |who: &Entity| self.cast.iter().skip(self.known as usize).any(|c| c.as_ref() == Some(who));
        let here: Vec<Entity> = self.then.keys().filter_map(|n| self.who(u64::from(*n))).collect();
        let mut all = world.query_filtered::<(Entity, &Owner), (With<Born>, With<Health>, Without<Dead>)>();
        let extra = all.iter(world).filter(|(who, side)| side.player_id < 2 && !here.contains(who) && !early(who));
        for who in extra.map(|(who, _)| who).collect::<Vec<_>>() {
            if let Some(mut health) = world.get_mut::<Health>(who) {
                health.current = FIXED_ZERO;
            }
        }
        for (purse, then) in world.resource_mut::<PlayerResources>().players.iter_mut().zip(frame.purses) {
            [purse.food, purse.gpu_cores, purse.nfts, purse.supply, purse.supply_cap] = then;
        }
    }

    /// Nobody wins before the one who won then, and not later either.
    fn hold_the_end(&self, world: &mut World, tick: u64) {
        let End { tick: last, won } = self.record.end;
        if *world.resource::<GameState>() != GameState::Playing {
            return;
        }
        let mut houses = world.query_filtered::<(&Building, &Owner, &mut Health), Without<Dead>>();
        for (_, owner, mut health) in houses.iter_mut(world).filter(|(house, ..)| house.kind.is_hq()) {
            let loses = (owner.player_id == 0) != won;
            if tick + 1 >= last && loses {
                health.current = FIXED_ZERO;
            } else {
                health.current = health.current.max(health.max / 10 * 3);
            }
        }
    }
}

/// Somebody the battle had then and has not now.
fn bring(world: &mut World, side: u8, kind: Kind, at: WorldPos) -> Option<Entity> {
    match kind {
        Kind::Unit(kind) => {
            let learnt = world.resource::<PlayerResources>().players.get(side as usize)?.completed_upgrades.clone();
            let who = spawn_unit(&mut world.commands(), kind, side, at.to_grid(), &learnt);
            world.flush();
            world.entity_mut(who).insert(Position { world: at });
            Some(who)
        }
        // It is ready with the next tick, and gets then what such a house has.
        Kind::House(kind) => {
            let health = building_stats(kind).health;
            let house = (
                Position { world: at },
                Velocity::zero(),
                GridCell { pos: at.to_grid() },
                Owner { player_id: side },
                Building { kind },
                Health { current: health, max: health },
                UnderConstruction { remaining_ticks: 1, total_ticks: 1 },
            );
            Some(world.spawn(house).id())
        }
        Kind::Heap => None,
    }
}
