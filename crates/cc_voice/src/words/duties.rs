//! Standing orders: what goes on after the words are said. "Take the pond,
//! then hold it", "protect Kelpie", "if anyone is hurt, pull them back",
//! "keep training hissers". Each step looks at the field and says what to
//! order next; the rules are plain functions of the field.

use cc_core::building_stats::building_stats;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{BuildingKind, UnitKind};
use cc_core::coords::GridPos;
use cc_core::unit_stats::base_stats;
use cc_sim::ai::fsm::faction_map;

use super::act::{Cannot, Deed, Did, Lack, Memory, Named, Outcome, Where, carry_out_for, name_units};
use super::field::{Field, Side, Unit, center, dist, dist2};
use super::read::{Act, Clause, Spot, UpTo};
use super::strike::{Move, Strike, Why};
use crate::intent::{unit_name_matches, unit_word};

#[derive(Debug, Clone, PartialEq)]
pub struct Duty {
    /// Whom it binds; empty for the ones a building keeps.
    pub who: Vec<EntityId>,
    pub job: Job,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// One more order, once the gate opens.
    Then { gate: Gate, clause: Clause },
    /// From one foe to the next until none is left.
    Hunt(Quarry),
    Protect { ward: Vec<EntityId> },
    Follow { leader: Vec<EntityId> },
    /// The hurt go home; `away` are those already sent.
    PullBackHurt { away: Vec<EntityId> },
    KeepTraining { kind: UnitKind, up_to: Option<UpTo> },
    /// Ends every [`Job::KeepTraining`]; never kept.
    StopTraining,
    Patrol { ends: [GridPos; 2], to: usize },
    /// Several groups, each on its own way round, who go in together.
    Strike(Strike),
    /// Go and look, and come home with what there was to see.
    Look(Look),
    /// Magpies go from one bag of glitter to the next.
    PickUp { lot: Vec<GridPos> },
}

/// Who was sent to have a look.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// What is to be looked at, and what it is called.
    pub at: GridPos,
    pub name: String,
    pub home: GridPos,
    /// Everybody and everything of theirs that was in sight on the way.
    pub units: Vec<(EntityId, UnitKind)>,
    pub houses: Vec<(EntityId, BuildingKind)>,
    /// How many set out, and how much health they had together.
    pub sent: usize,
    pub health: f32,
    /// On the way home.
    pub done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quarry {
    Anyone,
    Kind(UnitKind),
}

/// What has to be true before a waiting order starts.
#[derive(Debug, Clone, PartialEq)]
pub enum Gate {
    /// The order before is done: they are there, or stand still again.
    Settled { who: Vec<EntityId>, at: Option<GridPos> },
    Hurt(Vec<EntityId>),
    /// A foe comes near `at`, or near anyone of mine.
    FoesNear { at: Option<GridPos> },
    AnyGone(Vec<EntityId>),
    /// Tenths of a second.
    Ticks(u32),
    /// There is enough to pay for it.
    Purse { food: u32, gpu: u32 },
    /// A house of mine of that kind is finished.
    Stands(BuildingKind),
    /// So many are here, of that kind, or of all who fight.
    Have { count: usize, kind: Option<UnitKind> },
}

impl Gate {
    /// "when they get there", for an answer.
    pub fn words(&self, field: &Field) -> String {
        match self {
            Gate::Settled { .. } => "after that".into(),
            Gate::Hurt(who) => {
                let units: Vec<&Unit> = field.mine.iter().filter(|u| who.contains(&u.id)).collect();
                match &units[..] {
                    [one] => format!("when {} is hurt", name_units(&[one], field).name),
                    _ => "when someone is hurt".into(),
                }
            }
            Gate::FoesNear { .. } => "when they come".into(),
            Gate::AnyGone(_) => "when that happens".into(),
            Gate::Purse { food, gpu: 0 } => format!("at {food} food"),
            Gate::Purse { food: 0, gpu } => format!("at {gpu} GPU"),
            Gate::Purse { food, gpu } => format!("at {food} food and {gpu} GPU"),
            Gate::Stands(kind) => format!("when the {} stands", super::act::building_name(*kind)),
            Gate::Have { count, kind } => {
                let whom = kind.map_or("to fight".into(), |k| super::act::plural(unit_word(k)));
                format!("when we have {} {whom}", super::act::number_word(*count))
            }
            Gate::Ticks(t) => match t / 10 {
                1 => "in one second".into(),
                n => format!("in {n} seconds"),
            },
        }
    }
}

/// How near a foe has to be to count as coming.
const COMING: f32 = 8.0;
/// A foe this near to a ward is fought.
const TOO_CLOSE: f32 = 7.0;
/// Guards and followers stay within this.
const BESIDE: f32 = 4.0;
/// What a scout sees belongs to what it was sent to look at, in tiles.
const IN_VIEW: f32 = 11.0;
/// A scout turns around when somebody who bites is this near.
const TOO_NEAR: f32 = 4.5;
/// An order needs this long before standing still means it is done.
const SETTLE_TICKS: u64 = 15;

#[derive(Debug, Clone)]
struct Kept {
    duty: Duty,
    since: u64,
    /// Where guards or followers were last sent.
    aim: Option<GridPos>,
}

/// The standing orders in force.
#[derive(Debug, Clone, Default)]
pub struct Duties {
    kept: Vec<Kept>,
}

/// Something a standing order did by itself.
#[derive(Debug, Clone)]
pub struct Due {
    pub outcome: Outcome,
    /// Worth a word from Le Chat.
    pub news: Option<Did>,
}

impl Duties {
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    pub fn list(&self) -> impl Iterator<Item = &Duty> {
        self.kept.iter().map(|k| &k.duty)
    }

    pub fn clear(&mut self) {
        self.kept.clear();
    }

    /// Take in what a sentence led to. A new order ends what its people were
    /// at; a rule with an "if" stays.
    pub fn take_in(&mut self, outcome: &Outcome, tick: u64) {
        self.release(&outcome.ordered);
        if let Some(ids) = &outcome.forget {
            self.kept.retain_mut(|k| {
                k.duty.who.retain(|id| !ids.contains(id));
                !k.duty.who.is_empty()
            });
        }
        for duty in &outcome.duties {
            if duty.job == Job::StopTraining {
                let trains = |job: &Job| match job {
                    Job::KeepTraining { .. } => true,
                    Job::Then { clause, .. } => matches!(clause.act, Act::Train { .. }),
                    _ => false,
                };
                self.kept.retain(|k| !trains(&k.duty.job));
            } else {
                // The same rule said twice is one rule, and "until we have 20" is the
                // new word on those one had 12 of in mind.
                let trains = |job: &Job| if let Job::KeepTraining { kind, .. } = job { Some(*kind) } else { None };
                self.kept.retain(|k| !(is_rule(&k.duty.job) && k.duty == *duty));
                self.kept.retain(|k| trains(&k.duty.job).is_none() || trains(&k.duty.job) != trains(&duty.job));
                self.kept.push(Kept { duty: duty.clone(), since: tick, aim: None });
            }
        }
    }

    /// These got another order, by word or by mouse.
    pub fn release(&mut self, ids: &[EntityId]) {
        self.kept.retain_mut(|k| {
            if is_rule(&k.duty.job) {
                return true;
            }
            k.duty.who.retain(|id| !ids.contains(id));
            !k.duty.who.is_empty()
        });
    }

    /// Look at the field and do what is due.
    pub fn step(&mut self, field: &Field, tick: u64, memory: &mut Memory) -> Vec<Due> {
        let mut due = Vec::new();
        let mut waiting: Vec<EntityId> = Vec::new();
        let saves = |k: &Kept| matches!(k.duty.job, Job::Then { gate: Gate::Purse { .. }, .. });
        // One purchase at a look: the next one has to see what is left. And what
        // was asked for once comes before what is trained without end.
        // Who waits for chips that may never come holds up nobody.
        let chips = field.purse.gpu;
        let saving = self.kept.iter().any(|k| matches!(k.duty.job, Job::Then { gate: Gate::Purse { gpu, .. }, .. } if gpu <= chips));
        let mut paid = false;
        // Of several that are trained without end, whoever waited longest is next.
        let trains = |k: &Kept| matches!(k.duty.job, Job::KeepTraining { .. });
        let turn = self.kept.iter().filter(|k| trains(k)).map(|k| k.since).min();
        let mut i = 0;
        while i < self.kept.len() {
            if saves(&self.kept[i]) && paid || trains(&self.kept[i]) && (saving || turn != Some(self.kept[i].since)) {
                i += 1;
                continue;
            }
            let buys = saves(&self.kept[i]);
            let kept = &mut self.kept[i];
            let bound = !kept.duty.who.is_empty();
            kept.duty.who.retain(|id| field.mine.iter().any(|u| u.id == *id));
            if bound && kept.duty.who.is_empty() {
                // Nobody comes home to tell, but they called while they could.
                if let Job::Look(look) = &kept.duty.job
                    && !look.done
                {
                    let news = Some(look.report(field, true));
                    due.push(Due { outcome: Outcome::default(), news });
                }
                self.kept.remove(i);
                continue;
            }
            if let Job::Then { gate: Gate::Settled { .. }, .. } = kept.duty.job {
                // The links of a chain go one after the other.
                if kept.duty.who.iter().any(|id| waiting.contains(id)) {
                    kept.since = tick;
                    i += 1;
                    continue;
                }
                waiting.extend(&kept.duty.who);
            }
            let (keep, done) = step_one(kept, field, tick, memory);
            let mut links = Vec::new();
            if let Some(done) = done {
                paid |= buys;
                links = done.outcome.duties.clone();
                due.push(done);
            }
            if !keep {
                self.kept.remove(i);
            } else {
                i += 1;
            }
            // What a link leads to comes before the links behind it.
            for duty in links.into_iter().rev().filter(|d| d.job != Job::StopTraining) {
                self.kept.insert(i, Kept { duty, since: tick, aim: None });
            }
        }
        due
    }
}

/// Rules with an "if" bind nobody until they come true.
fn is_rule(job: &Job) -> bool {
    match job {
        Job::Then { gate, .. } => !matches!(gate, Gate::Settled { .. }),
        Job::PullBackHurt { .. } | Job::KeepTraining { .. } => true,
        _ => false,
    }
}

fn near_foe(field: &Field, at: GridPos, reach: f32) -> Option<&Unit> {
    field
        .seen_foes()
        .filter(|u| dist(u.at, at) <= reach)
        .min_by_key(|u| dist2(u.at, at))
}

fn step_one(kept: &mut Kept, field: &Field, tick: u64, memory: &mut Memory) -> (bool, Option<Due>) {
    let who = kept.duty.who.clone();
    let units: Vec<&Unit> = field.mine.iter().filter(|u| who.contains(&u.id)).collect();
    let quiet = |commands: Vec<GameCommand>| {
        (!commands.is_empty()).then(|| Due { outcome: Outcome { commands, ..Outcome::default() }, news: None })
    };
    match &mut kept.duty.job {
        Job::Then { gate, clause } => {
            // Who sneaks by does not stop at a corner because somebody is near.
            let passes = matches!((&*gate, &clause.act), (Gate::Settled { at: Some(at), .. }, Act::Go(Some(Spot::Tile(_))))
                if units.iter().filter(|u| dist(u.at, *at) <= 3.0).count() * 2 > units.len());
            if !passes && !opens(gate, &units, field, tick - kept.since) {
                return (true, None);
            }
            let standing = matches!(gate, Gate::Settled { .. });
            let outcome = carry_out_for(clause, &who, field, memory);
            let news = outcome.results.iter().find_map(|r| r.as_ref().ok()).cloned();
            // A quiet end of a walk ("then hold") needs no words.
            let silent = standing && matches!(clause.act, Act::Hold | Act::Go(Some(Spot::Tile(_))));
            let news = news.filter(|d| !silent && d.deed != Deed::Later);
            (false, Some(Due { outcome, news }))
        }
        Job::Hunt(quarry) => {
            let fits = |u: &&Unit| match *quarry {
                Quarry::Anyone => true,
                Quarry::Kind(kind) => unit_name_matches(kind, u.kind),
            };
            let prey: Vec<&Unit> = {
                let seen: Vec<&Unit> = field.seen_foes().filter(fits).collect();
                if seen.is_empty() { field.foes.iter().filter(fits).collect() } else { seen }
            };
            if prey.is_empty() {
                return (tick - kept.since < SETTLE_TICKS, None);
            }
            if tick - kept.since < SETTLE_TICKS {
                return (true, None);
            }
            let idle: Vec<&Unit> = units.iter().copied().filter(|u| !u.busy).collect();
            let Some(from) = center(idle.iter().map(|u| u.at)) else { return (true, None) };
            kept.since = tick;
            let next = prey.into_iter().min_by_key(|u| dist2(u.at, from)).map(|u| u.at).unwrap_or(from);
            let target = field.walk_from(idle[0].at).nearest_to(next);
            let unit_ids = idle.iter().map(|u| u.id).collect();
            (true, quiet(vec![GameCommand::AttackMove { unit_ids, target }]))
        }
        Job::Protect { ward } => {
            let Some(at) = center(field.mine.iter().filter(|u| ward.contains(&u.id)).map(|u| u.at)) else {
                return (false, None);
            };
            if let Some(foe) = near_foe(field, at, TOO_CLOSE) {
                let free: Vec<EntityId> = units
                    .iter()
                    .filter(|u| !u.busy || kept.aim.is_some())
                    .map(|u| u.id)
                    .collect();
                kept.aim = None;
                let attack = GameCommand::Attack { unit_ids: free.clone(), target: foe.id };
                return (true, if free.is_empty() { None } else { quiet(vec![attack]) });
            }
            (true, quiet(keep_beside(&units, at, field, &mut kept.aim)))
        }
        Job::Follow { leader } => {
            let Some(at) = center(field.mine.iter().filter(|u| leader.contains(&u.id)).map(|u| u.at)) else {
                return (false, None);
            };
            (true, quiet(keep_beside(&units, at, field, &mut kept.aim)))
        }
        Job::PullBackHurt { away } => {
            away.retain(|id| field.unit(*id).is_some_and(|u| u.health() < 0.8));
            let hurt: Vec<&Unit> = units
                .iter()
                .copied()
                .filter(|u| u.is_hurt() && !away.contains(&u.id) && near_foe(field, u.at, 12.0).is_some())
                .collect();
            if hurt.is_empty() {
                return (true, None);
            }
            away.extend(hurt.iter().map(|u| u.id));
            let retreat = Clause { who: None, act: Act::Retreat, when: None, after: false, always: false };
            let ids: Vec<EntityId> = hurt.iter().map(|u| u.id).collect();
            let outcome = carry_out_for(&retreat, &ids, field, memory);
            let news = outcome.results.iter().find_map(|r| r.as_ref().ok()).cloned();
            let news = news.map(|d| Did { deed: Deed::PullBackHurt, until: Some("now".into()), ..d });
            (true, Some(Due { outcome, news }))
        }
        Job::KeepTraining { kind, up_to } => {
            let kind = *kind;
            if let Some(up_to) = up_to {
                let counts = |u: &&Unit| u.kind == kind || up_to.of_all && !u.is_worker();
                if field.mine.iter().filter(counts).count() >= up_to.count {
                    return (false, None);
                }
            }
            let makers = field
                .houses
                .iter()
                .filter(|h| h.mine && h.ready && building_stats(h.kind).can_produce.contains(&kind));
            if makers.clone().next().is_none() {
                return (false, None);
            }
            if makers.map(|h| h.queued).all(|waiting| waiting > 0) || tick - kept.since < 5 {
                return (true, None);
            }
            let act = Act::Train { kind: Some(kind), scout: false, count: 1, up_to: None };
            let train = Clause { who: None, act, when: None, after: false, always: false };
            let mut outcome = carry_out_for(&train, &[], field, memory);
            outcome.rings.clear();
            // What cannot be paid yet is no order of its own here.
            outcome.duties.clear();
            if outcome.commands.is_empty() {
                // For food one waits, or the dear ones would never have their turn.
                // Chips may not come at all: the next kind, then.
                // Nor may beds: a small one fits where a big one does not.
                let blocked = |r: &Result<Did, Cannot>| matches!(r, Err(Cannot::Lacks { lack: Lack::Gpu { .. } | Lack::Room { .. }, .. }));
                if outcome.results.iter().any(blocked) {
                    kept.since = tick;
                }
                return (true, None);
            }
            kept.since = tick;
            (true, Some(Due { outcome, news: None }))
        }
        Job::Strike(strike) => match strike.step(&units, field, tick) {
            Move::Wait => (true, None),
            Move::On(commands) => (true, quiet(commands)),
            Move::Charge { commands, why } => {
                let who = name_units(&units, field);
                let deed = match why {
                    Why::Ready => Deed::Charge,
                    Why::Seen => Deed::ChargeEarly,
                    Why::Late => Deed::ChargeLate,
                };
                let outcome = Outcome { commands, fired_up: who.ids.clone(), ..Outcome::default() };
                (false, Some(Due { outcome, news: Some(Did::new(deed, who)) }))
            }
        },
        Job::Look(look) => {
            let Some(from) = center(units.iter().map(|u| u.at)) else { return (false, None) };
            if look.done {
                // Whoever fights on the way home goes on running.
                let stopped: Vec<EntityId> = units.iter().filter(|u| !u.busy && dist(u.at, look.home) > 4.0).map(|u| u.id).collect();
                let on = GameCommand::Move { unit_ids: stopped.clone(), target: look.home };
                return (units.iter().any(|u| dist(u.at, look.home) > 4.0), if stopped.is_empty() { None } else { quiet(vec![on]) });
            }
            let close = |at: GridPos| dist(at, look.at) <= IN_VIEW || dist(at, from) <= IN_VIEW;
            for foe in field.seen_foes().filter(|u| close(u.at)) {
                if !look.units.iter().any(|(id, _)| *id == foe.id) {
                    look.units.push((foe.id, foe.kind));
                }
            }
            for house in field.houses.iter().filter(|h| !h.mine && h.seen && !h.bars && close(h.at)) {
                if !look.houses.iter().any(|(id, _)| *id == house.id) {
                    look.houses.push((house.id, house.kind));
                }
            }
            let health: f32 = units.iter().map(|u| u.hp).sum();
            let bitten = units.len() < look.sent || health < look.health;
            let stand = units.iter().all(|u| !u.busy) && tick - kept.since >= SETTLE_TICKS;
            let caught = units.iter().any(|u| field.seen_foes().filter(|f| !f.is_worker()).any(|f| dist(f.at, u.at) < TOO_NEAR));
            if !(bitten || stand || caught) {
                return (true, None);
            }
            look.done = true;
            let back = GameCommand::Move { unit_ids: who, target: look.home };
            let outcome = Outcome { commands: vec![back], ..Outcome::default() };
            let news = Some(Did { who: name_units(&units, field), ..look.report(field, false) });
            (true, Some(Due { outcome, news }))
        }
        Job::PickUp { lot } => {
            lot.retain(|g| field.glitter.contains(g));
            if lot.is_empty() {
                return (false, None);
            }
            let idle: Vec<&Unit> = units.iter().copied().filter(|u| !u.busy).collect();
            (true, quiet(to_the_next_bag(&idle, lot, field)))
        }
        Job::StopTraining => (false, None),
        Job::Patrol { ends, to } => {
            let Some(at) = center(units.iter().map(|u| u.at)) else { return (false, None) };
            let settled = units.iter().all(|u| !u.busy) && tick - kept.since >= SETTLE_TICKS;
            if !settled || near_foe(field, at, TOO_CLOSE).is_some() {
                return (true, None);
            }
            *to = 1 - *to;
            kept.since = tick;
            (true, quiet(vec![GameCommand::AttackMove { unit_ids: who, target: ends[*to] }]))
        }
    }
}

impl Look {
    /// "Nine crows, a nest box and one who carries lunch."
    fn report(&self, field: &Field, lost: bool) -> Did {
        let fighters: Vec<UnitKind> = self.units.iter().map(|u| u.1).filter(|k| !k.is_worker()).collect();
        let workers = self.units.len() - fighters.len();
        let mut parts = count_kinds(&fighters, 3);
        let mut houses: Vec<BuildingKind> = self.houses.iter().map(|h| h.1).collect();
        houses.sort_by_key(|k| !k.is_hq());
        for kind in houses.iter().take(3) {
            let word = super::act::building_name(*kind);
            parts.push(if kind.is_hq() { format!("their {word}") } else { super::act::article(&word) });
        }
        if houses.len() > 3 {
            parts.push(format!("{} more houses", super::act::number_word(houses.len() - 3)));
        }
        match workers {
            0 => {}
            1 => parts.push("one who carries lunch".into()),
            n => parts.push(format!("{} who carry lunch", super::act::number_word(n))),
        }
        let deed = match (lost, parts.is_empty()) {
            (true, _) => Deed::ScoutLost,
            (_, true) => Deed::SawNobody,
            _ => Deed::Saw,
        };
        let whom = if parts.is_empty() { "nothing".into() } else { super::answer::join(&parts) };
        let place = Where { at: self.at, name: self.name.clone(), wet: false };
        Did { whom: Some(whom), place: Some(place), foes: fighters.len(), ..Did::new(deed, name_units(&[], field)) }
    }
}

/// "six rookclaws", "three magpikes": `most` kinds by name, the others as a number.
pub fn count_kinds(all: &[UnitKind], most: usize) -> Vec<String> {
    let mut kinds: Vec<(UnitKind, usize)> = Vec::new();
    for kind in all {
        match kinds.iter_mut().find(|(k, _)| k == kind) {
            Some((_, n)) => *n += 1,
            None => kinds.push((*kind, 1)),
        }
    }
    kinds.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let named = |(kind, n): &(UnitKind, usize)| {
        let word = unit_word(*kind);
        format!("{} {}", super::act::number_word(*n), if *n == 1 { word.to_string() } else { super::act::plural(word) })
    };
    let mut parts: Vec<String> = kinds.iter().take(most).map(named).collect();
    let others: usize = kinds.iter().skip(most).map(|(_, n)| n).sum();
    if others > 0 {
        parts.push(format!("{} more", super::act::number_word(others)));
    }
    parts
}

fn opens(gate: &Gate, units: &[&Unit], field: &Field, waited: u64) -> bool {
    match gate {
        Gate::Settled { who, at } => {
            let before: Vec<&Unit> = field.mine.iter().filter(|u| who.contains(&u.id)).collect();
            if before.is_empty() {
                return true;
            }
            let fighting = before.iter().any(|u| near_foe(field, u.at, 6.0).is_some());
            let still = waited >= SETTLE_TICKS && before.iter().all(|u| !u.busy);
            let there = at.is_some_and(|at| {
                before.iter().filter(|u| dist(u.at, at) <= 3.0).count() * 2 > before.len()
            });
            (there || still) && !fighting
        }
        Gate::Hurt(who) => field.mine.iter().any(|u| who.contains(&u.id) && u.is_hurt()),
        Gate::FoesNear { at: Some(at) } => near_foe(field, *at, COMING).is_some(),
        Gate::FoesNear { at: None } => units.iter().any(|u| near_foe(field, u.at, COMING).is_some()),
        Gate::AnyGone(ids) => ids.iter().any(|id| field.unit(*id).is_none()),
        Gate::Stands(kind) => field.houses.iter().any(|h| h.mine && h.ready && h.kind == *kind),
        Gate::Have { count, kind } => {
            let counts = |u: &&Unit| kind.map_or(!u.is_worker(), |k| unit_name_matches(k, u.kind));
            field.mine.iter().filter(counts).count() >= *count
        }
        Gate::Ticks(n) => waited >= u64::from(*n),
        Gate::Purse { food, gpu } => field.purse.food >= *food && field.purse.gpu >= *gpu,
    }
}

/// Each magpie to the bag next to it, no two to the same while there are more.
pub fn to_the_next_bag(magpies: &[&Unit], lot: &[GridPos], field: &Field) -> Vec<GameCommand> {
    let mut left = lot.to_vec();
    let mut moves = Vec::new();
    for magpie in magpies {
        let Some(next) = (0..left.len()).min_by_key(|i| dist2(left[*i], magpie.at)) else { break };
        let target = field.walk_from(magpie.at).nearest_to(left.swap_remove(next));
        moves.push(GameCommand::Move { unit_ids: vec![magpie.id], target });
    }
    moves
}

/// Call back those who have fallen behind, without telling them twice.
fn keep_beside(units: &[&Unit], at: GridPos, field: &Field, aim: &mut Option<GridPos>) -> Vec<GameCommand> {
    let moved_on = aim.is_none_or(|a| dist(a, at) > 2.0);
    let behind: Vec<&&Unit> =
        units.iter().filter(|u| dist(u.at, at) > BESIDE && (moved_on || !u.busy)).collect();
    let Some(first) = behind.first() else { return Vec::new() };
    *aim = Some(at);
    let side = Side::of(at, first.at).unwrap_or(Side::South);
    let target = field.walk_from(at).toward(side, 1.5);
    vec![GameCommand::Move { unit_ids: behind.iter().map(|u| u.id).collect(), target }]
}

/// What was asked for and is not there yet, and what each thing waits for:
/// "Waiting for beds, 38 of 40: more chonks. Build a litter box."
pub fn waiting<'a>(duties: impl Iterator<Item = &'a Duty>, field: &Field) -> String {
    let purse = field.purse;
    let (mut beds, mut food, mut chips, mut made, mut all) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut sort = |what: String, needs: (u32, u32, u32)| {
        if purse.supply + needs.2 > purse.cap {
            beds.push(what);
        } else if purse.food < needs.0 {
            food.push(format!("{what} at {}", needs.0));
        } else if purse.gpu < needs.1 {
            chips.push(format!("{what} at {}", needs.1));
        } else {
            made.push(what);
        }
    };
    let price = |kind: UnitKind| {
        let stats = base_stats(kind);
        (stats.food_cost, stats.gpu_cost, stats.supply_cost)
    };
    for duty in duties {
        match &duty.job {
            Job::KeepTraining { kind, up_to } => {
                let now = || field.mine.iter().filter(|u| u.kind == *kind || up_to.is_some_and(|u| u.of_all) && !u.is_worker()).count();
                let so_far = up_to.map_or(String::new(), |_| format!(" ({} now)", super::act::number_word(now())));
                sort(format!("{}{so_far}", describe(duty, field)), price(*kind));
            }
            Job::Then { gate: Gate::Purse { food, gpu }, clause } => {
                let (what, beds) = match &clause.act {
                    Act::Train { kind: Some(k), count, .. } => {
                        let word = unit_word(*k);
                        let word = if *count > 1 { super::act::plural(word) } else { word.into() };
                        (format!("{} {word}", super::act::number_word(*count)), price(*k).2)
                    }
                    Act::Build { house, .. } => (super::act::article(&super::act::house_name(*house, field.faction)), 0),
                    Act::Research(_) => ("an upgrade".into(), 0),
                    _ => ("the next thing".into(), 0),
                };
                sort(what, (*food, *gpu, beds));
            }
            Job::Then { gate: Gate::Stands(house), .. } => {
                let text = format!("Waiting for {} to train in.", super::act::article(&super::act::building_name(*house)));
                if !all.contains(&text) {
                    all.push(text);
                }
            }
            Job::Then { gate: gate @ Gate::Have { kind, .. }, .. } => {
                let now = field.mine.iter().filter(|u| kind.map_or(!u.is_worker(), |k| unit_name_matches(k, u.kind))).count();
                all.push(format!("Waiting to go {} ({} now).", gate.words(field), super::act::number_word(now)));
            }
            Job::Strike(strike) => {
                let units: Vec<&Unit> = field.mine.iter().filter(|u| duty.who.contains(&u.id)).collect();
                all.push(format!("Waiting for each other: {}.", strike.count(&units)));
            }
            _ => {}
        }
    }
    let few = |list: &[String]| {
        let more = if list.len() > 3 { format!(" and {} more", list.len() - 3) } else { String::new() };
        format!("{}{more}", list[..list.len().min(3)].join(", "))
    };
    if !beds.is_empty() {
        let supply = faction_map(field.faction).supply;
        let rises = field.houses.iter().any(|h| h.mine && !h.ready && h.kind == supply);
        let word = super::act::building_name(supply);
        let help = if rises { format!("A {word} is on its way.") } else { format!("Build a {word}.") };
        all.push(format!("Waiting for beds, {} of {} taken: {}. {help}", purse.supply, purse.cap, few(&beds)));
    }
    if !food.is_empty() {
        all.push(format!("Waiting for food, we have {}: {}.", purse.food, few(&food)));
    }
    if !chips.is_empty() {
        all.push(format!("Waiting for GPU, we have {}: {}.", purse.gpu, few(&chips)));
    }
    if !made.is_empty() {
        all.push(format!("In the making: {}.", few(&made)));
    }
    all.join(" ")
}

/// The standing orders in words: "the hissers protect Kelpie".
pub fn describe(duty: &Duty, field: &Field) -> String {
    let name = |ids: &[EntityId]| -> Named {
        let units: Vec<&Unit> = field.mine.iter().filter(|u| ids.contains(&u.id)).collect();
        name_units(&units, field)
    };
    let who = name(&duty.who);
    let s = if who.one { "s" } else { "" };
    match &duty.job {
        Job::Then { gate: Gate::Settled { .. }, clause: Clause { act: Act::Go(Some(Spot::Tile(at))), .. } } => {
            format!("{} then past {},{}", who.name, at.x, at.y)
        }
        Job::Then { gate: Gate::Settled { .. }, .. } => format!("{} still on the way", who.name),
        Job::Then { gate: gate @ Gate::Purse { .. }, clause } => match &clause.act {
            Act::Train { kind: Some(k), count, .. } => {
                format!("{} {} {}", super::act::number_word(*count), if *count > 1 { super::act::plural(unit_word(*k)) } else { unit_word(*k).into() }, gate.words(field))
            }
            Act::Build { house, .. } => format!("{} {}", super::act::house_name(*house, field.faction), gate.words(field)),
            Act::Research(_) => format!("an upgrade {}", gate.words(field)),
            _ => gate.words(field),
        },
        Job::Then { gate: gate @ (Gate::Have { .. } | Gate::Stands(_)), .. } => format!("an order {}", gate.words(field)),
        Job::Then { gate, .. } => format!("{} waiting: {}", who.name, gate.words(field)),
        Job::Hunt(Quarry::Anyone) => format!("{} hunt{s} everything", who.name),
        Job::Hunt(Quarry::Kind(k)) => format!("{} hunt{s} {}", who.name, super::act::plural(unit_word(*k))),
        Job::Protect { ward } => format!("{} protect{s} {}", who.name, name(ward).name),
        Job::Follow { leader } => format!("{} follow{s} {}", who.name, name(leader).name),
        Job::PullBackHurt { .. } => "the hurt go home".into(),
        Job::KeepTraining { kind, up_to } => {
            let more = format!("more {}", super::act::plural(unit_word(*kind)));
            up_to.map_or(more.clone(), |u| format!("{more} until we have {}", super::act::number_word(u.count)))
        }
        Job::PickUp { .. } => format!("{} pick{s} up glitter", who.name),
        Job::Strike(strike) => {
            let units: Vec<&Unit> = field.mine.iter().filter(|u| duty.who.contains(&u.id)).collect();
            format!("{} go{} round: {}", who.name, if who.one { "es" } else { "" }, strike.count(&units))
        }
        Job::Look(look) if look.done => format!("{} come{s} home from scouting", who.name),
        Job::Look(look) => format!("{} {} having a look {}", who.name, if who.one { "is" } else { "are" }, super::answer::at(&look.name)),
        Job::StopTraining => String::new(),
        Job::Patrol { .. } => format!("{} on patrol", who.name),
    }
}
