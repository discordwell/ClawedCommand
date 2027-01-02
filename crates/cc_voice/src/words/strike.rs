//! One attack from several sides. Each group goes its own way round, where
//! nobody sees it, and stops a little before the enemy. When all groups are
//! there they go in at the same moment.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::coords::GridPos;
use cc_core::components::UnitKind;
use cc_core::terrain::TerrainType;

use super::field::{Field, Side, Unit, dist, dist2};
use super::read::Way;

/// Groups stop this far from the enemy, in tiles: nobody sees or reaches so far.
const STOP: i32 = 10;
/// Who comes nearer than this on the way round is seen.
const SEEN: i32 = 6;
/// Somebody who bites is so near that nobody can wait any longer.
const TOO_NEAR: f32 = 4.5;
/// They stand before the place where a group was to wait: it waits here then, in
/// tiles.
const IN_SIGHT: f32 = 7.5;
/// A house this near to where it goes belongs to the fight.
const AROUND: i32 = 14;
/// A group is there when most of it stands this near, in tiles.
const THERE: f32 = 3.5;
/// So near to a corner it is told of the next one.
const TURN: f32 = 4.0;
/// Nobody waits longer than this for the others, in ticks.
const PATIENCE: u64 = 450;

#[derive(Debug, Clone, PartialEq)]
pub struct Strike {
    pub goal: GridPos,
    pub groups: Vec<Group>,
    /// Since when the first group waits for the others.
    waits: Option<u64>,
    /// How many they were at the last look, and their health together.
    health: (usize, f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub who: Vec<EntityId>,
    /// The corners of its way that are still ahead; the last one is where it waits.
    pub way: Vec<GridPos>,
    /// "the north".
    pub from: String,
    /// Has met somebody on its way and waits where it is.
    pub stopped: bool,
}

/// What a strike wants done now.
#[derive(Debug, Clone)]
pub enum Move {
    Wait,
    /// Some go on around the next corner.
    On(Vec<GameCommand>),
    /// Everybody at once.
    Charge { commands: Vec<GameCommand>, why: Why },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// All groups are there.
    Ready,
    /// One of them was seen.
    Seen,
    /// Some were waited for long enough.
    Late,
}

impl Strike {
    pub fn new(goal: GridPos, groups: Vec<Group>) -> Self {
        Self { goal, groups, waits: None, health: (0, 0.0) }
    }

    /// The first leg of every group.
    pub fn set_out(&self) -> Vec<GameCommand> {
        self.groups.iter().filter_map(Group::go).collect()
    }

    pub fn step(&mut self, mine: &[&Unit], field: &Field, tick: u64) -> Move {
        for group in &mut self.groups {
            group.who.retain(|id| mine.iter().any(|u| u.id == *id));
        }
        self.groups.retain(|g| !g.who.is_empty());
        let armed = |u: &&Unit| !u.is_worker();
        let met = mine.iter().any(|u| field.seen_foes().filter(armed).any(|foe| dist(foe.at, u.at) < TOO_NEAR));
        let health = (mine.len(), mine.iter().map(|u| u.hp).sum::<f32>());
        let hurt = health.0 < self.health.0 || health.0 == self.health.0 && health.1 < self.health.1;
        self.health = health;
        let seen = met || hurt;
        let mut on = Vec::new();
        for group in &mut self.groups {
            let units: Vec<&&Unit> = mine.iter().filter(|u| group.who.contains(&u.id)).collect();
            while group.way.len() > 1 && units.iter().any(|u| dist(u.at, group.way[0]) <= TURN) {
                group.way.remove(0);
                on.retain(|(who, _): &(Vec<EntityId>, GameCommand)| *who != group.who);
                on.extend(group.go().map(|go| (group.who.clone(), go)));
            }
            let ahead = |u: &&&Unit| field.seen_foes().filter(armed).any(|foe| dist(foe.at, u.at) < IN_SIGHT);
            if !group.stopped && units.iter().any(|u| ahead(&u)) {
                let here: Vec<&Unit> = units.iter().map(|u| **u).collect();
                group.stopped = true;
                group.way = vec![middle_of(&here)];
                on.retain(|(who, _)| *who != group.who);
                on.extend(group.go().map(|go| (group.who.clone(), go)));
            }
        }
        let there = self.groups.iter().filter(|g| g.is_there(mine)).count();
        if there > 0 {
            self.waits.get_or_insert(tick);
        }
        let all = there == self.groups.len();
        let late = self.waits.is_some_and(|since| tick >= since + PATIENCE);
        if all || late || seen {
            let commands = self.groups.iter().map(|g| GameCommand::AttackMove { unit_ids: g.who.clone(), target: self.goal });
            return Move::Charge { commands: commands.collect(), why: if seen { Why::Seen } else if all { Why::Ready } else { Why::Late } };
        }
        if on.is_empty() { Move::Wait } else { Move::On(on.into_iter().map(|(_, go)| go).collect()) }
    }

    /// "the north 2 of 5, the south 5 of 5": who is where he waits for the others.
    pub fn count(&self, mine: &[&Unit]) -> String {
        let of = |g: &Group| format!("{} of {} in {}", g.there(mine), g.who.len(), g.from);
        self.groups.iter().map(of).collect::<Vec<_>>().join(", ")
    }
}

impl Group {
    fn go(&self) -> Option<GameCommand> {
        Some(GameCommand::Move { unit_ids: self.who.clone(), target: *self.way.first()? })
    }

    fn there(&self, mine: &[&Unit]) -> usize {
        let Some(last) = self.way.last().filter(|_| self.way.len() == 1) else { return 0 };
        mine.iter().filter(|u| self.who.contains(&u.id) && dist(u.at, *last) <= THERE).count()
    }

    fn is_there(&self, mine: &[&Unit]) -> bool {
        self.way.len() == 1 && self.there(mine) * 4 >= self.who.len() * 3
    }
}

/// The ground as somebody sees it who does not want to be seen.
pub struct Ground<'a> {
    field: &'a Field,
    goal: GridPos,
    /// For each tile how near the enemy is, in tiles.
    near: Vec<i32>,
    /// How far each tile is to walk from the goal.
    from_goal: super::field::Walk,
    /// Open ground costs more steps than the trees.
    in_trees: bool,
}

impl<'a> Ground<'a> {
    pub fn around(goal: GridPos, field: &'a Field) -> Self {
        let apart = |a: GridPos, b: GridPos| (a.x - b.x).abs().max((a.y - b.y).abs());
        let houses = field.houses.iter().filter(|h| !h.mine && (h.seen || h.kind.is_hq()) && apart(h.at, goal) <= AROUND);
        let foes = field.seen_foes().filter(|u| !u.is_worker());
        let dangers: Vec<GridPos> = houses.map(|h| h.at).chain(foes.map(|u| u.at)).chain([goal]).collect();
        let (w, h) = (field.map.width as i32, field.map.height as i32);
        let near = (0..w * h)
            .map(|i| GridPos::new(i % w, i / w))
            .map(|t| dangers.iter().map(|d| apart(*d, t)).min().unwrap_or(99))
            .collect();
        Self { field, goal, near, from_goal: field.walk_from(goal), in_trees: false }
    }

    fn index(&self, at: GridPos) -> usize {
        (at.y * self.field.map.width as i32 + at.x) as usize
    }

    /// The cheapest ways from `from` to everywhere: near the enemy each step
    /// costs as much as many steps elsewhere.
    fn ways(&self, from: GridPos) -> (Vec<u32>, Vec<Option<GridPos>>) {
        let map = &self.field.map;
        let mut cost = vec![u32::MAX; self.near.len()];
        let mut before = vec![None; self.near.len()];
        let mut open = BinaryHeap::from([Reverse((0, from.x, from.y))]);
        cost[self.index(from)] = 0;
        while let Some(Reverse((so_far, x, y))) = open.pop() {
            let at = GridPos::new(x, y);
            if so_far > cost[self.index(at)] {
                continue;
            }
            for next in map.neighbors_for_faction(at, super::field::WALKER) {
                if !map.can_move_between(at, next) {
                    continue;
                }
                let i = self.index(next);
                let step = if at.x != next.x && at.y != next.y { 14 } else { 10 };
                let fear = (STOP - self.near[i]).max(0) as u32 * 40;
                let bare = self.in_trees && !matches!(map.terrain_at(next), Some(TerrainType::Forest));
                let now = so_far + if bare { step * 3 } else { step } + fear;
                if now < cost[i] {
                    cost[i] = now;
                    before[i] = Some(at);
                    open.push(Reverse((now, next.x, next.y)));
                }
            }
        }
        (cost, before)
    }

    /// The corners of a way to a place on that side of the enemy, out of their
    /// sight as far as it goes. `None`: there is none.
    pub fn way_round(&self, from: GridPos, to: (f32, f32)) -> Option<Vec<GridPos>> {
        let (cost, before) = self.ways(from);
        let straight = |t: GridPos| {
            let (x, y) = ((t.x - self.goal.x) as f32, (t.y - self.goal.y) as f32);
            (x * to.0 + y * to.1) / (x * x + y * y).sqrt().max(0.1)
        };
        // Exactly there if there is room, or else a little to the side.
        let place = [(0.9, STOP..=STOP + 3), (0.72, SEEN + 1..=STOP + 5)].into_iter().find_map(|(least, ring)| {
            self.field
                .walk_from(from)
                .tiles()
                .map(|(t, _)| t)
                .filter(|t| ring.contains(&self.near[self.index(*t)]) && straight(*t) >= least)
                .filter_map(|t| Some((self.from_goal.steps_to(t)?, t)))
                // Nobody wants to stand under a wall of rock with the enemy on top of it.
                .filter(|(steps, _)| *steps <= 26)
                .min_by_key(|(steps, t)| {
                    let aside = ((1.0 - straight(*t)) * 1500.0) as u32;
                    (cost[self.index(*t)] + steps * 20 + aside, t.x, t.y)
                })
                .map(|(_, t)| t)
        })?;
        let mut way = vec![place];
        while let Some(at) = before[self.index(way[way.len() - 1])] {
            way.push(at);
        }
        way.reverse();
        let at_risk = self.near[self.index(from)].min(SEEN);
        if way.iter().any(|t| self.near[self.index(*t)] < at_risk) {
            return None;
        }
        Some(self.corners(&way))
    }

    /// The few tiles of a way one has to name so that who takes the shortest
    /// road from each to the next stays away from the enemy.
    fn corners(&self, way: &[GridPos]) -> Vec<GridPos> {
        let least = |tiles: &[GridPos]| tiles.iter().map(|t| self.near[self.index(*t)]).min().unwrap_or(99);
        let mut corners = Vec::new();
        let mut at = 0;
        while at + 1 < way.len() {
            let fits = |to: &usize| {
                let road = cc_sim::pathfinding::find_way(&self.field.map, way[at], way[*to], super::field::WALKER);
                road.is_some_and(|road| least(&road) >= least(&way[at..=*to]).min(SEEN + 1))
            };
            let far = (at + 1..way.len()).rev().step_by(4).find(fits).unwrap_or((at + 6).min(way.len() - 1));
            corners.push(way[far]);
            at = far;
        }
        if corners.is_empty() { way.to_vec() } else { corners }
    }

    /// Where that is, seen from the enemy, if we come from `from`.
    pub fn direction(&self, way: Way, from: GridPos) -> (f32, f32) {
        let unit = |(x, y): (f32, f32)| {
            let length = (x * x + y * y).sqrt().max(0.1);
            (x / length, y / length)
        };
        let (x, y) = unit(((from.x - self.goal.x) as f32, (from.y - self.goal.y) as f32));
        match way {
            Way::From(side) => unit((side.step().0 as f32, side.step().1 as f32)),
            Way::Front | Way::Round => (x, y),
            Way::Behind => (-x, -y),
            // The grid is drawn like the screen, only turned: clockwise is clockwise.
            Way::Left => (-y, x),
            Way::Right => (y, -x),
        }
    }

    pub fn side_to(&self, direction: (f32, f32)) -> Side {
        let far = |at: i32, by: f32| at + (by * 10.0).round() as i32;
        self.side_of(GridPos::new(far(self.goal.x, direction.0), far(self.goal.y, direction.1)))
    }

    /// What one calls the side a group waits on.
    pub fn side_of(&self, at: GridPos) -> Side {
        Side::of(self.goal, at).unwrap_or(Side::North)
    }
}

/// The corners of a way to `to` that keeps to the trees and away from whoever
/// is seen there and bites.
pub fn quiet_way(field: &Field, from: GridPos, to: GridPos) -> Vec<GridPos> {
    let mut ground = Ground::around(to, field);
    let apart = |a: GridPos, b: GridPos| (a.x - b.x).abs().max((a.y - b.y).abs());
    let foes: Vec<GridPos> = field.seen_foes().filter(|u| !u.is_worker()).map(|u| u.at).collect();
    let width = field.map.width as i32;
    for (i, near) in ground.near.iter_mut().enumerate() {
        let tile = GridPos::new(i as i32 % width, i as i32 / width);
        // Where one is sent one has to go, whoever stands there.
        *near = foes.iter().map(|foe| apart(*foe, tile)).min().unwrap_or(99);
    }
    ground.in_trees = true;
    let (cost, before) = ground.ways(from);
    if cost[ground.index(to)] == u32::MAX {
        return vec![to];
    }
    let mut way = vec![to];
    while let Some(at) = before[ground.index(way[way.len() - 1])] {
        way.push(at);
    }
    way.reverse();
    // Every few steps, or the shortest road would lead out of the trees again.
    let mut corners: Vec<GridPos> = way.iter().copied().skip(6).step_by(6).collect();
    if corners.last() != Some(&to) {
        corners.pop();
        corners.push(to);
    }
    corners
}

/// All around them, as many groups as we are enough for.
pub fn all_round(many: usize) -> Vec<Way> {
    match many {
        0..9 => vec![Way::Front, Way::Behind],
        9..16 => vec![Way::Left, Way::Right, Way::Behind],
        _ => vec![Way::Front, Way::Left, Way::Right, Way::Behind],
    }
}

/// So many groups of about the same strength: some of every kind in each.
pub fn share<'a>(units: &[&'a Unit], groups: usize) -> Vec<Vec<&'a Unit>> {
    let mut sorted = units.to_vec();
    let kind = |u: &Unit| -> (bool, UnitKind) { (u.hero.is_none(), u.kind) };
    sorted.sort_by(|a, b| format!("{:?}", kind(a)).cmp(&format!("{:?}", kind(b))).then(a.id.0.cmp(&b.id.0)));
    let mut out = vec![Vec::new(); groups.max(1)];
    for (i, unit) in sorted.into_iter().enumerate() {
        out[i % groups.max(1)].push(unit);
    }
    out
}

/// The tile of the group nearest to its middle.
pub fn middle_of(units: &[&Unit]) -> GridPos {
    let middle = super::field::center(units.iter().map(|u| u.at)).unwrap_or(GridPos::new(0, 0));
    units.iter().map(|u| u.at).min_by_key(|at| dist2(*at, middle)).unwrap_or(middle)
}
