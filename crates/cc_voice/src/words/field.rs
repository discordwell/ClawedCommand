//! The small picture of the field a sentence is read against: who is there,
//! what stands where, what the ground is like. Plain data, filled from the
//! world by [`super::world`] or by hand in a test.

use std::collections::{HashSet, VecDeque};

use cc_core::abilities::AbilityId;
use cc_core::commands::EntityId;
use cc_core::components::{BuildingKind, Faction, Look, ResourceType, UnitKind, UpgradeType};
use cc_core::coords::GridPos;
use cc_core::hero::{HeroId, hero_name};
use cc_core::map::GameMap;
use cc_core::terrain::FactionId;

use super::places::Place;
use crate::intent::unit_word;

/// The local player walks the ground by the rules of the first faction, as the
/// path finder does for player 0.
pub(super) const WALKER: FactionId = FactionId::CatGPT;

#[derive(Debug, Clone)]
pub struct Field {
    pub map: GameMap,
    pub mine: Vec<Unit>,
    pub foes: Vec<Unit>,
    pub houses: Vec<House>,
    /// What my workers are on the way to build.
    pub plans: Vec<BuildingKind>,
    pub deposits: Vec<Deposit>,
    /// Mine who have fallen and lie there until somebody stands by.
    pub down: Vec<Unit>,
    /// Who is only there to be seen, on either side: takes no orders and no
    /// harm, but can be walked up to.
    pub others: Vec<Unit>,
    /// Where a thief's glitter lies.
    pub glitter: Vec<GridPos>,
    /// The mission's own named places first, then what the ground shows.
    pub places: Vec<Place>,
    /// Where the player looks or points: "come here".
    pub here: Option<GridPos>,
    /// Where my side started, for a retreat with no base to go to.
    pub start: Option<GridPos>,
    pub groups: Vec<Vec<EntityId>>,
    /// Whose buildings and units I can make.
    pub faction: Faction,
    pub purse: Purse,
    pub done: HashSet<UpgradeType>,
    pub can_build: bool,
    /// Kinds this mission lets me train; `None` is all.
    pub trainable: Option<Vec<UnitKind>>,
    /// Goals still open, as the mission words them, the next thing to do first.
    pub goals: Vec<String>,
    /// What a skirmish would have a newcomer do next, with the keys for it.
    pub advice: Option<String>,
    /// A mission where nobody wants to be noticed.
    pub sneaks: bool,
    /// Where the next thing to do is.
    pub goal: Option<GridPos>,
    /// What a trick does, in a few words, where somebody has written it down.
    pub explain: Option<fn(AbilityId) -> Option<&'static str>>,
    /// Who of them was seen so far and has not fallen, in sight or not, and how
    /// many seconds ago the last one was.
    pub met: Vec<UnitKind>,
    pub last_look: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Purse {
    pub food: u32,
    pub gpu: u32,
    pub supply: u32,
    pub cap: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub id: EntityId,
    pub kind: UnitKind,
    pub hero: Option<HeroId>,
    /// Dressed up by the mission: the ferals are monkeys.
    pub look: Option<Look>,
    pub at: GridPos,
    pub hp: f32,
    pub max_hp: f32,
    /// A foe under the fog is known only as a rustle: false.
    pub seen: bool,
    pub selected: bool,
    pub busy: bool,
    /// Has somebody to bite.
    pub fights: bool,
    /// On the way to build a house, or at it.
    pub builds: bool,
    /// What it can do now: slot, ability, ready.
    pub abilities: Vec<(u8, AbilityId, bool)>,
}

impl Unit {
    /// What the player would call it: "hisser", "monkey".
    pub fn word(&self) -> &'static str {
        match self.look {
            Some(Look::FeralMonkey) => "monkey",
            Some(Look::FeralBruiser) => "big monkey",
            Some(Look::PackLeader) => "Pack Leader",
            Some(Look::As(kind)) => unit_word(kind),
            Some(Look::Hero(hero)) => hero_name(hero),
            None => unit_word(self.kind),
        }
    }

    /// "Ironjaw", or else what they are.
    pub fn word_or_name(&self) -> &'static str {
        self.known_as().map_or_else(|| self.word(), hero_name)
    }

    /// One that gives the orders over there.
    pub fn is_leader(&self) -> bool {
        self.hero.is_some()
            || matches!(self.look, Some(Look::PackLeader | Look::Hero(_)))
            || matches!(
                self.kind,
                UnitKind::MechCommander
                    | UnitKind::WarrenMarshal
                    | UnitKind::CorvusRex
                    | UnitKind::JunkyardKing
                    | UnitKind::Wardenmother
                    | UnitKind::MurkCommander
            )
    }

    pub fn health(&self) -> f32 {
        if self.max_hp > 0.0 { self.hp / self.max_hp } else { 1.0 }
    }

    /// The hero it is, or plays the part of.
    pub fn known_as(&self) -> Option<HeroId> {
        match self.look {
            Some(Look::Hero(hero)) => Some(hero),
            _ => self.hero,
        }
    }

    pub fn goes_by(&self, hero: HeroId) -> bool {
        self.hero == Some(hero) || self.known_as() == Some(hero)
    }

    /// Glitter does not daze a magpie.
    pub fn is_magpie(&self) -> bool {
        matches!(self.kind, UnitKind::Magpike | UnitKind::Magpyre) || self.hero == Some(HeroId::Jinx)
    }

    pub fn is_hurt(&self) -> bool {
        self.health() < HURT_BELOW
    }

    pub fn is_worker(&self) -> bool {
        self.hero.is_none() && self.kind.is_worker()
    }
}

/// "The hurt ones" are below this share of their health.
pub const HURT_BELOW: f32 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct House {
    pub id: EntityId,
    pub kind: BuildingKind,
    /// Shuts the way: a barricade, whatever it is made of.
    pub bars: bool,
    pub at: GridPos,
    pub mine: bool,
    pub ready: bool,
    pub seen: bool,
    /// Units waiting in its queue.
    pub queued: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Deposit {
    pub id: EntityId,
    pub what: ResourceType,
    /// Food from a bush, and not from a pond.
    pub berries: bool,
    pub at: GridPos,
}

impl Field {
    /// An empty field on `map`, to fill in.
    pub fn new(map: GameMap) -> Self {
        Self {
            map,
            mine: Vec::new(),
            foes: Vec::new(),
            houses: Vec::new(),
            plans: Vec::new(),
            deposits: Vec::new(),
            down: Vec::new(),
            others: Vec::new(),
            glitter: Vec::new(),
            places: Vec::new(),
            here: None,
            start: None,
            groups: vec![Vec::new(); 10],
            faction: Faction::CatGpt,
            purse: Purse::default(),
            done: HashSet::new(),
            can_build: true,
            trainable: None,
            goals: Vec::new(),
            advice: None,
            sneaks: false,
            goal: None,
            explain: None,
            met: Vec::new(),
            last_look: None,
        }
    }

    pub fn unit(&self, id: EntityId) -> Option<&Unit> {
        self.mine.iter().chain(&self.foes).find(|u| u.id == id)
    }

    pub fn open(&self, at: GridPos) -> bool {
        self.map.is_passable_for(at, WALKER)
    }

    pub fn middle(&self) -> GridPos {
        GridPos::new(self.map.width as i32 / 2, self.map.height as i32 / 2)
    }

    pub fn seen_foes(&self) -> impl Iterator<Item = &Unit> {
        self.foes.iter().filter(|u| u.seen)
    }

    /// The foes an order may speak of: those in sight, and when there are
    /// none, the rustling Le Chat's sensors pick up.
    pub fn known_foes(&self) -> Vec<&Unit> {
        let seen: Vec<&Unit> = self.seen_foes().collect();
        if seen.is_empty() { self.foes.iter().collect() } else { seen }
    }

    /// My headquarters, where there is one.
    pub fn my_base(&self) -> Option<&House> {
        self.houses.iter().find(|h| h.mine && h.kind.is_hq())
    }

    pub fn their_base(&self) -> Option<&House> {
        let theirs = || self.houses.iter().filter(|h| !h.mine);
        theirs().find(|h| h.kind.is_hq()).or_else(|| theirs().next())
    }

    /// The tiles one walks over from `from` to `to`, both of them too. Empty
    /// where there is no way.
    pub fn way(&self, from: GridPos, to: GridPos) -> Vec<GridPos> {
        let back = self.walk_from(to);
        let mut way = vec![from];
        while let Some(steps) = back.steps_to(way[way.len() - 1]).filter(|steps| *steps > 0) {
            let at = way[way.len() - 1];
            let nearer = |t: &GridPos| back.steps_to(*t).is_some_and(|s| s < steps) && self.map.can_move_between(at, *t);
            let next = self.map.neighbors_for_faction(at, WALKER).into_iter().filter(nearer);
            let Some(next) = next.min_by_key(|t| (back.steps_to(*t), dist2(*t, to))) else { return Vec::new() };
            way.push(next);
        }
        if way.last() == Some(&to) { way } else { Vec::new() }
    }

    /// How far each tile is on foot from `from`.
    pub fn walk_from(&self, from: GridPos) -> Walk {
        let (w, h) = (self.map.width as i32, self.map.height as i32);
        let mut steps = vec![u32::MAX; (w * h) as usize];
        let mut queue = VecDeque::new();
        if self.map.in_bounds(from) {
            steps[(from.y * w + from.x) as usize] = 0;
            queue.push_back(from);
        }
        while let Some(at) = queue.pop_front() {
            let d = steps[(at.y * w + at.x) as usize];
            for next in self.map.neighbors_for_faction(at, WALKER) {
                let i = (next.y * w + next.x) as usize;
                if steps[i] == u32::MAX && self.map.can_move_between(at, next) {
                    steps[i] = d + 1;
                    queue.push_back(next);
                }
            }
        }
        Walk { from, width: w, height: h, steps }
    }
}

/// Every tile that can be reached on foot from one spot, and how far it is.
#[derive(Debug, Clone)]
pub struct Walk {
    pub from: GridPos,
    width: i32,
    height: i32,
    steps: Vec<u32>,
}

impl Walk {
    pub fn steps_to(&self, at: GridPos) -> Option<u32> {
        if at.x < 0 || at.y < 0 || at.x >= self.width || at.y >= self.height {
            return None;
        }
        let d = self.steps[(at.y * self.width + at.x) as usize];
        (d != u32::MAX).then_some(d)
    }

    pub fn tiles(&self) -> impl Iterator<Item = (GridPos, u32)> + '_ {
        self.steps.iter().enumerate().filter(|(_, d)| **d != u32::MAX).map(|(i, d)| {
            (GridPos::new(i as i32 % self.width, i as i32 / self.width), *d)
        })
    }

    /// The tile one can stand on that is nearest to `spot`; among equals the
    /// one with the shorter walk.
    pub fn nearest_to(&self, spot: GridPos) -> GridPos {
        self.tiles()
            .min_by_key(|(t, d)| (dist2(*t, spot), *d))
            .map_or(self.from, |(t, _)| t)
    }

    /// The tile of `tiles` with the shortest walk.
    pub fn nearest_of(&self, tiles: &[GridPos]) -> Option<GridPos> {
        tiles
            .iter()
            .filter_map(|t| self.steps_to(*t).map(|d| (d, *t)))
            .min_by_key(|(d, t)| (*d, dist2(*t, self.from)))
            .map(|(_, t)| t)
    }

    /// The farthest a walk of about `reach` tiles gets toward `side`. A wall
    /// in the way is walked along, so "north" from under a cliff still leads
    /// somewhere north.
    pub fn toward(&self, side: Side, reach: f32) -> GridPos {
        let (dx, dy) = side.step();
        let len = ((dx * dx + dy * dy) as f32).sqrt();
        let score = |t: GridPos| {
            let (x, y) = ((t.x - self.from.x) as f32, (t.y - self.from.y) as f32);
            let ahead = (x * dx as f32 + y * dy as f32) / len;
            let aside = (x * dy as f32 - y * dx as f32).abs() / len;
            ahead.min(reach) - 0.35 * aside - 0.5 * (ahead - reach).max(0.0)
        };
        self.tiles()
            .map(|(t, _)| (score(t), t))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(self.from, |(_, t)| t)
    }
}

pub fn dist2(a: GridPos, b: GridPos) -> i32 {
    (a.x - b.x).pow(2) + (a.y - b.y).pow(2)
}

pub fn dist(a: GridPos, b: GridPos) -> f32 {
    (dist2(a, b) as f32).sqrt()
}

/// The middle of some spots.
pub fn center(spots: impl IntoIterator<Item = GridPos>) -> Option<GridPos> {
    let (mut x, mut y, mut n) = (0i64, 0i64, 0i64);
    for p in spots {
        x += p.x as i64;
        y += p.y as i64;
        n += 1;
    }
    (n > 0).then(|| GridPos::new((x / n) as i32, (y / n) as i32))
}

/// A direction as the player sees it on the screen: north is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Side {
    /// Clockwise from north.
    pub const ALL: [Side; 8] = [
        Side::North,
        Side::NorthEast,
        Side::East,
        Side::SouthEast,
        Side::South,
        Side::SouthWest,
        Side::West,
        Side::NorthWest,
    ];

    /// One step that way on the grid. The map is drawn turned by 45 degrees:
    /// up on the screen is toward smaller x and smaller y.
    pub fn step(self) -> (i32, i32) {
        match self {
            Side::North => (-1, -1),
            Side::NorthEast => (0, -1),
            Side::East => (1, -1),
            Side::SouthEast => (1, 0),
            Side::South => (1, 1),
            Side::SouthWest => (0, 1),
            Side::West => (-1, 1),
            Side::NorthWest => (-1, 0),
        }
    }

    pub fn turned(self, eighths: i32) -> Side {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as i32;
        Self::ALL[(i + eighths).rem_euclid(8) as usize]
    }

    /// Where `to` lies seen from `from`; `None` when they are the same tile.
    pub fn of(from: GridPos, to: GridPos) -> Option<Side> {
        let (x, y) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
        if x == 0.0 && y == 0.0 {
            return None;
        }
        Self::ALL.into_iter().max_by(|a, b| {
            let dot = |s: &Side| {
                let (dx, dy) = s.step();
                (x * dx as f32 + y * dy as f32) / ((dx * dx + dy * dy) as f32).sqrt()
            };
            dot(a).total_cmp(&dot(b))
        })
    }

    /// As one points on the screen: "up", "left".
    pub fn on_screen(self) -> &'static str {
        match self {
            Side::North => "up",
            Side::NorthEast => "up and right",
            Side::East => "right",
            Side::SouthEast => "down and right",
            Side::South => "down",
            Side::SouthWest => "down and left",
            Side::West => "left",
            Side::NorthWest => "up and left",
        }
    }

    /// The edge of the screen that lies there: "the top ramp".
    pub fn edge(self) -> &'static str {
        match self {
            Side::North => "top",
            Side::NorthEast => "top right",
            Side::East => "right",
            Side::SouthEast => "bottom right",
            Side::South => "bottom",
            Side::SouthWest => "bottom left",
            Side::West => "left",
            Side::NorthWest => "top left",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Side::North => "north",
            Side::NorthEast => "north-east",
            Side::East => "east",
            Side::SouthEast => "south-east",
            Side::South => "south",
            Side::SouthWest => "south-west",
            Side::West => "west",
            Side::NorthWest => "north-west",
        }
    }
}
