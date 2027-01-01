//! Standing orders: what goes on after the words are said. "Take the pond,
//! then hold it", "protect Kelpie", "if anyone is hurt, pull them back",
//! "keep training hissers". Each step looks at the field and says what to
//! order next; the rules are plain functions of the field.

use cc_core::building_stats::building_stats;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::UnitKind;
use cc_core::coords::GridPos;

use super::act::{Cannot, Deed, Did, Lack, Memory, Named, Outcome, carry_out_for, name_units};
use super::field::{Field, Side, Unit, center, dist, dist2};
use super::read::{Act, Clause, UpTo};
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
    /// Magpies go from one bag of glitter to the next.
    PickUp { lot: Vec<GridPos> },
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
                // The same rule said twice is one rule.
                self.kept.retain(|k| !(is_rule(&k.duty.job) && k.duty == *duty));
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
            if !opens(gate, &units, field, tick - kept.since) {
                return (true, None);
            }
            let standing = matches!(gate, Gate::Settled { .. });
            let outcome = carry_out_for(clause, &who, field, memory);
            let news = outcome.results.iter().find_map(|r| r.as_ref().ok()).cloned();
            // A quiet end of a walk ("then hold") needs no words.
            let news = news.filter(|d| !(standing && matches!(clause.act, Act::Hold)) && d.deed != Deed::Later);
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
                let no_chips = |r: &Result<Did, Cannot>| matches!(r, Err(Cannot::Lacks { lack: Lack::Gpu { .. }, .. }));
                if outcome.results.iter().any(no_chips) {
                    kept.since = tick;
                }
                return (true, None);
            }
            kept.since = tick;
            (true, Some(Due { outcome, news: None }))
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

/// The standing orders in words: "the hissers protect Kelpie".
pub fn describe(duty: &Duty, field: &Field) -> String {
    let name = |ids: &[EntityId]| -> Named {
        let units: Vec<&Unit> = field.mine.iter().filter(|u| ids.contains(&u.id)).collect();
        name_units(&units, field)
    };
    let who = name(&duty.who);
    let s = if who.one { "s" } else { "" };
    match &duty.job {
        Job::Then { gate: Gate::Settled { .. }, .. } => format!("{} still on the way", who.name),
        Job::Then { gate: gate @ Gate::Purse { .. }, clause } => match &clause.act {
            Act::Train { kind: Some(k), count, .. } => {
                format!("{} {} {}", super::act::number_word(*count), if *count > 1 { super::act::plural(unit_word(*k)) } else { unit_word(*k).into() }, gate.words(field))
            }
            Act::Build { house, .. } => format!("{} {}", super::act::house_name(*house, field.faction), gate.words(field)),
            Act::Research(_) => format!("an upgrade {}", gate.words(field)),
            _ => gate.words(field),
        },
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
        Job::StopTraining => String::new(),
        Job::Patrol { .. } => format!("{} on patrol", who.name),
    }
}
