//! Two people who walk a way together and talk meanwhile
//! ([`TriggerAction::WalkTogether`](crate::mission::TriggerAction::WalkTogether)).
//!
//! What they say and where they are is kept together from both sides. Each line
//! has a stretch of the way, and they walk it in the time one needs to read the
//! line. Where they are to stand, the line before waits until they are there.
//! Who presses on gets the next line at once, and the two hurry after it.
//!
//! Nothing here knows the screen or the clock of the simulation: the client asks
//! every picture where the two are.

use crate::coords::GridPos;
use crate::mission::{Side, Stretch};

/// A place or a direction on the map, in tiles.
pub type Spot = [f32; 2];

/// Tiles a second nobody falls below on the way, and nobody exceeds.
const SLOWEST: f32 = 0.6;
const FASTEST: f32 = 2.4;
/// Tiles a second more or less within a second.
const PUSH: f32 = 2.2;
/// So far before and after a corner they already turn, in tiles.
const ROUND: f32 = 0.9;
/// Who stood goes on when the other is so many tiles ahead.
const A_STEP: f32 = 0.55;
/// Once all is said, whoever is not there yet walks as fast as in play.
const LATE: f32 = 3.5;

/// One of the two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walker {
    /// How far along the way, in tiles.
    along: f32,
    /// Tiles a second.
    pub speed: f32,
}

/// The walk as it is at one moment.
#[derive(Debug, Clone)]
pub struct Stroll {
    corners: Vec<Spot>,
    /// How far along the way each corner is.
    marks: Vec<f32>,
    /// Where each stretch ends, and how the two stand there, if they do.
    ends: Vec<f32>,
    stretches: Vec<Stretch>,
    /// How long each line stays, in seconds.
    seconds: Vec<f32>,
    /// 1 when the other walks at the left hand of the hero, -1 at the right.
    side: f32,
    now: usize,
    since: f32,
    pace: f32,
    pub hero: Walker,
    pub other: Walker,
    /// The other stands until the hero has gone on.
    waits: bool,
    over: bool,
}

impl Stroll {
    /// `seconds`: how long the line of each stretch stays.
    pub fn new(from: GridPos, side: Side, stretches: Vec<Stretch>, seconds: Vec<f32>) -> Self {
        let spot = |p: GridPos| [p.x as f32, p.y as f32];
        let (mut corners, mut marks) = (vec![spot(from)], vec![0.0]);
        let mut ends = Vec::new();
        for stretch in &stretches {
            for to in &stretch.to {
                let (last, to) = (corners[corners.len() - 1], spot(*to));
                marks.push(marks[marks.len() - 1] + length(minus(to, last)));
                corners.push(to);
            }
            ends.push(marks[marks.len() - 1]);
        }
        let still = Walker { along: 0.0, speed: 0.0 };
        let side = if side == Side::Left { 1.0 } else { -1.0 };
        let mut walk = Self {
            corners,
            marks,
            ends,
            stretches,
            seconds,
            side,
            now: 0,
            since: 0.0,
            pace: 0.0,
            hero: still,
            other: still,
            waits: false,
            over: false,
        };
        walk.say(0);
        // They are on their way already when one sees them first.
        if !walk.stands(0) && walk.stretches.first().is_some_and(|s| s.after <= 0.0) {
            (walk.hero.speed, walk.other.speed) = (walk.pace, walk.pace);
        }
        walk
    }

    /// The line of this stretch begins.
    pub fn say(&mut self, stretch: usize) {
        self.now = stretch.min(self.stretches.len().saturating_sub(1));
        self.since = 0.0;
        let (Some(end), Some(s)) = (self.ends.get(self.now), self.stretches.get(self.now)) else {
            return;
        };
        let time = (self.seconds.get(self.now).copied().unwrap_or(0.0) - s.after).max(0.5);
        self.pace = ((end - self.hero.along) / time).clamp(SLOWEST, FASTEST);
        if self.stands(self.now) {
            self.waits = true;
        }
    }

    /// Which stretch they are on.
    pub fn now(&self) -> usize {
        self.now
    }

    /// Everything is said.
    pub fn all_said(&mut self) {
        self.over = true;
    }

    /// They are where the way ends.
    pub fn is_there(&self) -> bool {
        self.length() - self.hero.along < 0.02
    }

    /// Put both at the end of the way.
    pub fn finish(&mut self) {
        self.now = self.stretches.len().saturating_sub(1);
        self.over = true;
        self.hero = Walker { along: self.length(), speed: 0.0 };
        self.other = Walker { along: self.length() + self.ahead(self.now), speed: 0.0 };
    }

    fn length(&self) -> f32 {
        self.marks[self.marks.len() - 1]
    }

    fn stands(&self, stretch: usize) -> bool {
        self.stretches.get(stretch).is_some_and(|s| s.to.is_empty())
    }

    fn ahead(&self, stretch: usize) -> f32 {
        self.stretches.get(stretch).filter(|s| s.to.is_empty()).map_or(0.0, |s| s.ahead)
    }

    /// The stretch they stand on next, this one included.
    fn next_stand(&self) -> Option<usize> {
        (self.now..self.stretches.len()).find(|&i| self.stands(i))
    }

    /// A line that has been read may make room for the next one: not before the
    /// two stand where the next one is said, and not before the end of the way
    /// after the last one.
    pub fn may_go_on(&self) -> bool {
        let last = self.now + 1 >= self.stretches.len();
        if self.stretches.get(self.now).is_some_and(|s| self.since < s.stays) {
            return false;
        }
        let halts = last || self.stands(self.now) || self.stands(self.now + 1);
        !halts || (self.ends[self.now] - self.hero.along < 0.05 && self.other.speed < 0.3)
    }

    /// Where the hero looks when he stands, if not at the other.
    pub fn look(&self) -> Option<Spot> {
        self.stretches.get(self.now)?.look.map(|p| [p.x as f32, p.y as f32])
    }

    pub fn step(&mut self, seconds: f32) {
        self.since += seconds;
        let stand = if self.over { None } else { self.next_stand() };
        let halt = stand.map_or(self.length(), |i| self.ends[i]);
        let waiting = self.stretches.get(self.now).is_some_and(|s| !self.over && self.since < s.after);
        let pace = match waiting {
            true => 0.0,
            false if self.over => LATE,
            false => self.pace,
        };
        self.hero.walk(pace, halt, seconds);

        // The other keeps beside the hero. Where they stand he may be a little
        // before or behind, and sets out only when he sees the hero go.
        let arrives = stand.filter(|_| halt - self.hero.along < 2.5).map_or(0.0, |i| self.ahead(i));
        if self.waits && !self.stands(self.now) && self.hero.along - self.other.along > A_STEP {
            self.waits = false;
        }
        if !self.waits || self.stands(self.now) {
            let goal = self.hero.along + arrives;
            let behind = goal - self.other.along;
            let pace = (self.hero.speed + 1.6 * behind).clamp(0.0, FASTEST.max(self.hero.speed) + 0.4);
            let pace = if behind.abs() < 0.03 && self.hero.speed == 0.0 { 0.0 } else { pace };
            self.other.walk(pace, self.length().max(halt) + arrives.max(0.0), seconds);
        } else {
            self.other.walk(0.0, f32::MAX, seconds);
        }
    }

    /// Where the way is so far along, round at its corners.
    fn middle(&self, along: f32) -> (Spot, Spot) {
        // The mean of a stretch of it, and its slope the line from end to end.
        let (a, b) = (along - ROUND, along + ROUND);
        const PARTS: usize = 12;
        let mut sum = [0.0; 2];
        for i in 0..PARTS {
            let p = self.point(a + (b - a) * (i as f32 + 0.5) / PARTS as f32);
            sum = [sum[0] + p[0], sum[1] + p[1]];
        }
        let way = minus(self.point(b), self.point(a));
        let long = length(way).max(1e-3);
        ([sum[0] / PARTS as f32, sum[1] / PARTS as f32], [way[0] / long, way[1] / long])
    }

    /// The corner line itself, and on straight past both ends.
    fn point(&self, along: f32) -> Spot {
        let n = self.corners.len();
        if n < 2 {
            return self.corners[0];
        }
        let i = (1..n - 1).find(|&i| along < self.marks[i]).unwrap_or(n - 1);
        let (a, b) = (self.corners[i - 1], self.corners[i]);
        let long = (self.marks[i] - self.marks[i - 1]).max(1e-3);
        let t = (along - self.marks[i - 1]) / long;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    /// Where the hero is and which way he goes.
    pub fn hero_at(&self) -> (Spot, Spot) {
        self.middle(self.hero.along)
    }

    /// Where the other is, a tile to the side, and which way he goes.
    pub fn other_at(&self) -> (Spot, Spot) {
        self.beside(self.other.along)
    }

    fn beside(&self, along: f32) -> (Spot, Spot) {
        let (at, way) = self.middle(along);
        // With y down the left hand of (-1, 0) is (0, 1).
        ([at[0] + way[1] * self.side, at[1] - way[0] * self.side], way)
    }

    /// Every tile one of them steps on, for the checks of a scene.
    pub fn tiles(&self) -> Vec<GridPos> {
        // Where the other stands at the end, before or behind the hero.
        let last = self.length() + self.ahead(self.stretches.len().saturating_sub(1));
        let steps = (self.length().max(last) * 8.0) as usize;
        let tile = |s: Spot| GridPos::new(s[0].round() as i32, s[1].round() as i32);
        let mut all: Vec<GridPos> = (0..=steps)
            .map(|i| i as f32 / 8.0)
            .flat_map(|along| [(along <= self.length()).then(|| self.middle(along).0), (along <= last).then(|| self.beside(along).0)])
            .flatten()
            .map(tile)
            .collect();
        all.sort_by_key(|p| (p.x, p.y));
        all.dedup();
        all
    }
}

impl Walker {
    /// Go at a pace, and come to a stand at `halt`.
    fn walk(&mut self, pace: f32, halt: f32, seconds: f32) {
        let left = (halt - self.along).max(0.0);
        // No faster than one can still stop.
        let goal = pace.min((2.0 * PUSH * left).sqrt());
        self.speed += (goal - self.speed).clamp(-3.0 * PUSH * seconds, PUSH * seconds);
        self.speed = self.speed.max(0.0);
        let step = self.speed * seconds;
        if step >= left || left < 0.01 && pace > 0.0 {
            self.along = self.along.max(halt.min(self.along + step.max(0.01)));
            self.speed = 0.0;
        } else {
            self.along += step;
        }
    }
}

fn minus(a: Spot, b: Spot) -> Spot {
    [a[0] - b[0], a[1] - b[1]]
}

fn length(a: Spot) -> f32 {
    a[0].hypot(a[1])
}
