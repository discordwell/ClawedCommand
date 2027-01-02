//! Orders meet the field: who is meant, where that is, and the
//! [`GameCommand`]s a click would have made. Nothing here changes the world;
//! [`carry_out`] gives back what to queue, what to keep doing
//! ([`super::duties`]) and the plain facts an answer is made of.

use cc_core::abilities::{AbilityId, Aim, ability_def, aim_of, unit_abilities};
use cc_core::building_stats::building_stats;
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::{AttackType, BuildingKind, Faction, Look, ResourceType, UnitKind, UpgradeType};
use cc_core::coords::GridPos;
use cc_core::hero::HeroId;
use cc_core::terrain::TerrainType;
use cc_core::unit_stats::base_stats;
use cc_core::upgrade_stats::upgrade_stats;
use cc_sim::ai::fsm::faction_map;

use super::duties::{self, Duty, Gate, Job, Quarry};
use super::field::{Field, Purse, Side, Unit, Walk, center, dist, dist2};
use super::lexicon::{FACTIONS, Goods, PlaceWord, Quality, Stand, buildings_of};
use super::places::{Place, PlaceKind};
use super::read::{
    Act, Beside, Clause, Count, Head, House, Idea, Part, Prey, Spot, Target, UpTo, Way, When, Which, Who,
    words_of_name,
};
use super::strike::{Ground, Group, Strike, all_round, quiet_way, share};
use crate::intent::{resolve_upgrade, unit_name_matches, unit_word};

/// How far off a scout stands from what it looks at, in tiles.
const EYES: f32 = 7.0;

/// Who has the tricks that are aimed.
const TRICKSTERS: [UnitKind; 6] = [
    UnitKind::Nuisance,
    UnitKind::FlyingFox,
    UnitKind::Mouser,
    UnitKind::FerretSapper,
    UnitKind::MechCommander,
    UnitKind::Shrieker,
];

/// What the last orders were about, for "them" and "it".
#[derive(Debug, Clone, Default)]
pub struct Memory {
    pub who: Vec<EntityId>,
    pub place: Option<Where>,
    /// Who walks in front of the others: "chonks in front".
    pub front: Vec<EntityId>,
    /// Who has a place to keep: "the others" are not these.
    pub tasks: Vec<EntityId>,
}

/// A place an order can go to.
#[derive(Debug, Clone, PartialEq)]
pub struct Where {
    /// The tile to stand on.
    pub at: GridPos,
    /// "the east pond", "north".
    pub name: String,
    pub wet: bool,
}

/// The kind of thing that was ordered, for choosing an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Deed {
    Attack,
    Hunt,
    Focus,
    Take,
    /// What the mission asks for, at its arrow.
    Goal,
    Go,
    Retreat,
    Hold,
    Guard,
    Protect,
    Follow,
    Stop,
    Spread,
    Regroup,
    /// By way of the trees.
    Sneak,
    Scout,
    /// A scout comes home: what it saw, nothing, or only its last words.
    Saw,
    SawNobody,
    ScoutLost,
    /// One group goes round and strikes from there.
    Flank,
    /// Several groups, each from its own side.
    Strike,
    /// All of them are there and go in, or somebody was seen before that.
    Charge,
    ChargeEarly,
    ChargeLate,
    Patrol,
    Cross,
    Hide,
    Gather,
    Build,
    Train,
    KeepTraining,
    Research,
    Ability,
    /// One that is aimed: at `whom`, or at a `place`.
    Trick(AbilityId),
    Select,
    Deselect,
    SetGroup,
    CallGroup,
    CancelTraining,
    Forget,
    Rally,
    Heal,
    /// Sits still until it is well again.
    Rest,
    /// In front of the others from now on.
    Lead,
    /// Says what is in sight.
    Tell,
    /// Something to do once something else has happened.
    Later,
    PullBackHurt,
}

/// One order as it came out: the facts an answer may use.
#[derive(Debug, Clone, PartialEq)]
pub struct Did {
    pub deed: Deed,
    /// Who it went to: "Everyone", "Two hissers".
    pub who: Named,
    /// The foe, the ward, the building or the unit in question.
    pub whom: Option<String>,
    pub place: Option<Where>,
    /// The foe was not in sight, only heard.
    pub blind: bool,
    /// How many foes are known where this goes.
    pub foes: usize,
    /// There are more of them than that, out of sight.
    pub more_foes: bool,
    /// "three", when fewer than asked could be made: asked and done.
    pub short: Option<(usize, usize, Lack)>,
    /// The rest of them follow as soon as they can be paid.
    pub rest_later: bool,
    /// For [`Deed::Later`]: what it waits for, in words.
    pub until: Option<String>,
    /// What came out otherwise than it was asked for, in a sentence.
    pub but: Option<String>,
}

/// Why something could not be done, or not in full.
#[derive(Debug, Clone, PartialEq)]
pub enum Cannot {
    /// Houses are not mended, they are built anew.
    NoMason,
    /// The hero who is told lies there, or stays where the story has them.
    Down { who: String, stays: bool },
    /// Glitter is for magpies.
    OnlyMagpies,
    /// Nobody of mine is what was asked for.
    Nobody { asked: String },
    NobodyThere,
    NoFoes,
    NoSuchFoe { asked: String },
    NoSuchPlace { asked: String },
    /// They may have one, but nobody has seen it.
    UnseenHouse,
    NoBridge,
    NoWorkers,
    /// These are no workers: "hissers gather".
    NotTheirJob { who: String },
    NothingToGather { what: String },
    Lacks { what: String, lack: Lack },
    NobodyTrains { what: String, can: Vec<String> },
    NotYet { what: String, needs: String },
    NoBuilding { what: String },
    NoRoom,
    NoBuildingHere,
    NoUpgrade,
    HaveUpgrade { what: String },
    /// The ability is there, but cooling down.
    NotReady { what: String },
    /// And whose trick it is, where that is known.
    NobodyCan { what: String, takes: Option<&'static str> },
    /// Somebody else here could.
    NotTheirTrick { what: String, whose: &'static str },
    AlreadyThere { place: String },
    /// Nothing to stop or forget.
    NothingToForget,
    NoDoctor,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lack {
    Food { needs: u32, have: u32 },
    Gpu { needs: u32, have: u32 },
    Room { supply: u32, cap: u32 },
    Workers,
}

/// People and what to call them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Named {
    pub ids: Vec<EntityId>,
    /// "the hissers", "Kelpie", "everyone".
    pub name: String,
    /// "holds" or "hold".
    pub one: bool,
}

impl Named {
    /// Next to the one they are for: "everyone else protects Kelpie".
    fn but_them(mut self) -> Self {
        if self.name.starts_with("everyone but ") {
            self.name = "everyone else".into();
        }
        self
    }
}

#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub commands: Vec<GameCommand>,
    pub duties: Vec<Duty>,
    pub results: Vec<Result<Did, Cannot>>,
    /// Where those stand who got an order that shows nowhere else.
    pub rings: Vec<GridPos>,
    /// Units sent to fight: the golden hurry of a yelled attack.
    pub fired_up: Vec<EntityId>,
    /// Everybody who got an order; older standing orders end for them.
    pub ordered: Vec<EntityId>,
    /// Standing orders end for these.
    pub forget: Option<Vec<EntityId>>,
    /// Who walks in front from now on.
    pub front: Option<Vec<EntityId>>,
    /// What this sentence has already spent.
    pub(super) spent: Purse,
    /// What one of the things asked for last costs, food and chips.
    pub(super) price: (u32, u32),
}

/// How a crowd is chosen when nobody was named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listening {
    /// The selected units, or everyone when none are.
    Selected,
    /// Everyone: a voice carries.
    All,
}

/// Turn clauses into commands.
pub fn carry_out(clauses: &[Clause], field: &Field, memory: &mut Memory, listening: Listening) -> Outcome {
    let mut out = Outcome::default();
    let mut named: Vec<EntityId> = Vec::new();
    let mut before: Option<(Vec<EntityId>, Option<GridPos>)> = None;
    // "Chonks from the front, hissers from behind" is one attack.
    let plan = clauses.iter().filter(|c| matches!(c.act, Act::Strike { .. }) && !c.after && c.when.is_none()).count();
    let attacks = |c: &Clause| {
        matches!(c.act, Act::Strike { .. } | Act::Attack(_) | Act::Take(_)) && !c.after && c.when.is_none()
    };
    let joint = plan > 0 && clauses.iter().filter(|c| attacks(c)).count() > 1;
    let first_attack = clauses.iter().position(attacks);
    for (i, clause) in clauses.iter().enumerate() {
        if joint && attacks(clause) && Some(i) != first_attack {
            continue;
        }
        // "They" of an order that failed are nobody, not whoever came before.
        // Nor is "it" of a tower nobody builds somewhere else.
        let it = matches!(&clause.act, Act::Guard(Spot::It) | Act::Go(Some(Spot::It)) | Act::Take(Spot::It));
        if (it || is_them(clause.who.as_ref())) && out.results.last().is_some_and(Result::is_err) {
            continue;
        }
        let mut hand = Hand { field, memory, listening, named: &named, out: &mut out, fixed: None, later: false, act: Some(&clause.act), builds: false };
        let result = if joint && attacks(clause) {
            let parts: Vec<&Clause> = clauses.iter().filter(|c| attacks(c)).collect();
            hand.joint_strike(&parts)
        } else if clause.after && before.is_some() {
            let (ids, at) = before.clone().unwrap_or_default();
            hand.later(clause, Gate::Settled { who: ids, at })
        } else if let Some(when) = &clause.when {
            hand.when(clause, when)
        } else {
            hand.clause(clause)
        };
        if let Ok(did) = &result {
            named.extend(&did.who.ids);
            if !did.who.ids.is_empty() {
                memory.who = did.who.ids.clone();
                memory.tasks.retain(|id| !did.who.ids.contains(id));
                if matches!(clause.act, Act::Guard(_) | Act::Hold | Act::Protect(_) | Act::Patrol(_)) {
                    memory.tasks.extend(&did.who.ids);
                }
            }
            if let Some(place) = &did.place {
                memory.place = Some(place.clone());
            }
            // A chain waits for its last link.
            let at = did.place.as_ref().map(|p| p.at);
            before = Some((did.who.ids.clone(), at));
        }
        out.results.push(result);
        if let Some(front) = &out.front {
            memory.front.clone_from(front);
        }
    }
    out
}

/// A clause whose people are already known: a standing order comes due.
pub fn carry_out_for(clause: &Clause, who: &[EntityId], field: &Field, memory: &mut Memory) -> Outcome {
    let mut out = Outcome::default();
    let fixed = (!who.is_empty()).then(|| who.to_vec());
    let mut hand = Hand { field, memory, listening: Listening::All, named: &[], out: &mut out, fixed, later: true, act: Some(&clause.act), builds: false };
    let result = hand.clause(clause);
    out.results.push(result);
    out
}

struct Hand<'a, 'm> {
    field: &'a Field,
    memory: &'m Memory,
    listening: Listening,
    /// Everyone the sentence has given an order so far.
    named: &'m [EntityId],
    out: &'m mut Outcome,
    fixed: Option<Vec<EntityId>>,
    /// It was said a while ago, and is carried out now.
    later: bool,
    /// What is to be done: who is meant by an order without a name.
    act: Option<&'m Act>,
    /// It is about where a house is to stand.
    builds: bool,
}

/// Work for those who bite. Said while only workers are selected, as one is
/// after it placed a house, it is for the army.
fn is_for_fighters(act: &Act) -> bool {
    matches!(
        act,
        Act::Attack(_) | Act::Take(_) | Act::Strike { .. } | Act::Guard(_) | Act::Protect(_) | Act::Patrol(_)
            | Act::Scout(_) | Act::Regroup(_) | Act::Spread | Act::Follow(_) | Act::Cross(_) | Act::Go(None)
            | Act::Retreat
    )
}

/// How far "north" is.
const STRIDE: f32 = 12.0;
/// Who is this near to a place stands there, in tiles.
const STANDS_THERE: f32 = 7.0;

impl<'a> Hand<'a, '_> {
    // --- who ---------------------------------------------------------------

    fn listeners(&self) -> Vec<&'a Unit> {
        if let Some(ids) = &self.fixed {
            return self.field.mine.iter().filter(|u| ids.contains(&u.id)).collect();
        }
        let selected: Vec<&Unit> = self.field.mine.iter().filter(|u| u.selected).collect();
        if self.listening == Listening::Selected && !selected.is_empty() {
            let army = self.field.mine.iter().any(|u| !u.is_worker());
            if !army || !self.act.is_some_and(is_for_fighters) {
                return selected;
            }
            let fighters: Vec<&Unit> = selected.iter().copied().filter(|u| !u.is_worker()).collect();
            if !fighters.is_empty() {
                return fighters;
            }
            // "Retreat!" saves the army, and the one who is selected as well.
            if matches!(self.act, Some(Act::Retreat)) {
                return self.field.mine.iter().filter(|u| u.selected || !u.is_worker()).collect();
            }
        }
        // The workers go on working unless they are all there is.
        let fighters: Vec<&Unit> = self.field.mine.iter().filter(|u| !u.is_worker()).collect();
        if fighters.is_empty() { self.field.mine.iter().collect() } else { fighters }
    }

    fn members(&self, part: &Part) -> Vec<&'a Unit> {
        let mine = || self.field.mine.iter();
        let base: Vec<&Unit> = match part.head {
            // The workers go on working, unless they are all there is.
            Head::Everyone => {
                let works = !self.field.deposits.is_empty() && mine().any(|u| !u.is_worker());
                mine().filter(|u| !works || !u.is_worker()).collect()
            }
            Head::Fighters => mine().filter(|u| !u.is_worker()).collect(),
            Head::Workers => mine().filter(|u| u.is_worker()).collect(),
            Head::Heroes => mine().filter(|u| u.hero.is_some()).collect(),
            Head::Scouts => {
                let scouts: Vec<&Unit> = mine().filter(|u| u.hero.is_none() && is_scout(u.kind)).collect();
                // Not every army has some: whoever is quick.
                let quick = || pick(mine().filter(|u| u.hero.is_none() && !u.is_worker()).collect(), Quality::Fast, false, self.field);
                if scouts.is_empty() { quick() } else { scouts }
            }
            // Kelpie fights like a nuisance and is none.
            Head::Kind(kind) => {
                let plain: Vec<&Unit> =
                    mine().filter(|u| unit_name_matches(kind, u.kind) && u.hero.is_none()).collect();
                if plain.is_empty() {
                    mine().filter(|u| unit_name_matches(kind, u.kind)).collect()
                } else {
                    plain
                }
            }
            Head::Hero(hero) => mine().filter(|u| u.goes_by(hero)).collect(),
            Head::Animal(faction) => {
                let kin: Vec<&Unit> =
                    mine().filter(|u| u.hero.is_none() && faction_of(u.kind) == Some(faction)).collect();
                // "Cats, attack!" calls everyone, the otter too.
                // But "Kelpie stay here, cats attack" has told Kelpie already.
                if faction == Faction::CatGpt && !kin.is_empty() {
                    mine().filter(|u| !u.is_worker() && !self.named.contains(&u.id)).collect()
                } else {
                    kin
                }
            }
            Head::Group(n, kind) => {
                let ids = self.field.groups.get(n).map_or(&[][..], Vec::as_slice);
                let fits = |u: &&Unit| kind.is_none_or(|k| unit_name_matches(k, u.kind));
                mine().filter(|u| ids.contains(&u.id)).filter(fits).collect()
            }
            Head::Them => {
                let them: Vec<&Unit> = match &self.fixed {
                    Some(_) => self.listeners(),
                    None => mine().filter(|u| self.memory.who.contains(&u.id)).collect(),
                };
                // "Kelpie and half of them": half of the others, not of Kelpie.
                let several = !matches!(part.count, None | Some(Count::Exactly(1)));
                if several && them.len() < 2 {
                    return mine().filter(|u| !u.is_worker() && !self.memory.who.contains(&u.id)).collect();
                }
                if them.is_empty() { self.listeners() } else { them }
            }
            // "The rest": not those this sentence told already, or the one
            // before it, or not those selected.
            Head::Rest => {
                let but = |told: &dyn Fn(&Unit) -> bool| -> Vec<&'a Unit> {
                    mine().filter(|u| !told(u) && !u.is_worker()).collect()
                };
                if !self.named.is_empty() {
                    return but(&|u| self.named.contains(&u.id));
                }
                // "Kelpie and the others", while some guard a pond: not the guards.
                let free = but(&|u| self.memory.tasks.contains(&u.id));
                if !self.memory.tasks.is_empty() && !free.is_empty() {
                    return free;
                }
                let others = but(&|u| self.memory.who.contains(&u.id));
                if self.memory.who.is_empty() || others.is_empty() { but(&|u| u.selected) } else { others }
            }
            Head::Me => self.me().into_iter().collect(),
            Head::Listeners => self.listeners(),
            Head::Anybody if part.quals.contains(&Quality::Selected) => mine().collect(),
            Head::Anybody => mine().filter(|u| !u.is_worker()).collect(),
        };
        part.quals.iter().fold(base, |units, q| match q {
            Quality::Other => {
                let told = if self.named.is_empty() { self.memory.who.as_slice() } else { self.named };
                let others: Vec<&Unit> = units.iter().copied().filter(|u| !told.contains(&u.id)).collect();
                if others.is_empty() { units } else { others }
            }
            Quality::By(stand) => {
                let from = center(units.iter().map(|u| u.at)).unwrap_or(self.field.middle());
                let spot = match *stand {
                    Stand::Named(i) => Spot::Named(i),
                    Stand::Place(word) => Spot::at(word),
                };
                let walk = self.field.walk_from(from);
                let Ok(at) = self.spot(&spot, from, &walk, false).map(|w| w.at) else { return Vec::new() };
                units.into_iter().filter(|u| dist(u.at, at) <= STANDS_THERE).collect()
            }
            q => pick(units, *q, part.count == Some(Count::Exactly(1)), self.field),
        })
    }

    /// The hero the player is.
    fn me(&self) -> Option<&'a Unit> {
        let heroes = || self.field.mine.iter().filter(|u| u.hero.is_some());
        heroes().find(|u| u.hero == Some(HeroId::Kelpie)).or_else(|| heroes().next())
    }

    /// Everyone `who` names. `aim` decides who goes when only some are asked.
    fn crowd(&self, who: Option<&Who>, aim: Option<GridPos>) -> Result<Vec<&'a Unit>, Cannot> {
        let Some(who) = who else {
            let all = self.listeners();
            return if all.is_empty() { Err(Cannot::NobodyThere) } else { Ok(all) };
        };
        let out: Vec<EntityId> = who.except.iter().flat_map(|p| self.counted(p, None)).map(|u| u.id).collect();
        // "everyone except the zebras" names nobody to leave behind.
        if let Some(nobody) = who.except.iter().find(|p| self.members(p).is_empty()) {
            return Err(Cannot::Nobody { asked: self.asked(nobody) });
        }
        let mut all: Vec<&Unit> = Vec::new();
        for part in &who.parts {
            let members: Vec<&Unit> =
                self.members(part).into_iter().filter(|u| !out.contains(&u.id)).collect();
            if members.is_empty() {
                // "Kelpie and the frogs": the frogs, while Kelpie lies there.
                let alone = Who { parts: vec![part.clone()], except: Vec::new() };
                match self.fallen(&alone) {
                    Some(_) if who.parts.len() > 1 => continue,
                    Some(one) => {
                        let stays = self.field.others.iter().any(|u| u.id == one.id);
                        return Err(Cannot::Down { who: one.word_or_name().into(), stays });
                    }
                    // "Mech and chonks", when the mech has fallen: the chonks.
                    None if who.parts.iter().any(|p| !self.members(p).is_empty()) => continue,
                    None => return Err(Cannot::Nobody { asked: self.asked(part) }),
                }
            }
            for unit in take(members, part.count, aim.or_else(|| self.nearest_foe_spot())) {
                if !all.iter().any(|u| u.id == unit.id) {
                    all.push(unit);
                }
            }
        }
        if all.is_empty() { Err(Cannot::NobodyThere) } else { Ok(all) }
    }

    fn counted(&self, part: &Part, aim: Option<GridPos>) -> Vec<&'a Unit> {
        take(self.members(part), part.count, aim)
    }

    fn nearest_foe_spot(&self) -> Option<GridPos> {
        let here = center(self.field.mine.iter().map(|u| u.at))?;
        self.field.known_foes().into_iter().min_by_key(|u| dist2(u.at, here)).map(|u| u.at)
    }

    /// The people in the player's words, for "no chonks here".
    fn asked(&self, part: &Part) -> String {
        let noun = match part.head {
            Head::Kind(kind) => plural(unit_word(kind)),
            Head::Hero(hero) => return hero_name(hero).to_string(),
            Head::Workers => "workers".into(),
            Head::Heroes => "heroes".into(),
            Head::Scouts => "scouts".into(),
            Head::Animal(faction) => animal_word(faction).into(),
            Head::Group(n, _) => return format!("group {}", number_word(n)),
            Head::Me => "hero".into(),
            Head::Rest => return "anyone else".into(),
            _ => "one".into(),
        };
        match part.quals.first().map(|q| quality_word(*q)) {
            Some(q) if noun == "one" => format!("{q} ones"),
            Some(q) => format!("{q} {noun}"),
            None => noun,
        }
    }

    /// What to call these people: exactly who they are, not what was asked.
    fn name(&self, units: &[&Unit]) -> Named {
        name_units(units, self.field)
    }

    // --- where -------------------------------------------------------------

    fn spot(&self, spot: &Spot, from: GridPos, walk: &Walk, guarding: bool) -> Result<Where, Cannot> {
        let there = |at: GridPos, name: &str| Where { at: walk.nearest_to(at), name: name.into(), wet: false };
        match spot {
            Spot::Side(side, screen) => {
                let name = if *screen { side.on_screen() } else { side.word() };
                Ok(Where { at: walk.toward(*side, STRIDE), name: name.into(), wet: false })
            }
            Spot::Ahead => match self.nearest_foe_spot() {
                Some(at) => Ok(there(at, "forward")),
                None => Ok(there(self.field.middle(), "forward")),
            },
            Spot::Back => self.home(from, walk),
            Spot::Aside => {
                let foe = self.field.known_foes().into_iter().min_by_key(|u| dist2(u.at, from));
                let side = foe.and_then(|foe| Side::of(foe.at, from)).unwrap_or(Side::West);
                Ok(Where { at: walk.toward(side, 6.0), name: "back".into(), wet: false })
            }
            Spot::Tile(at) => Ok(there(*at, "there")),
            Spot::It => self.memory.place.clone().map_or_else(
                || self.here(from, walk),
                |place| Ok(Where { at: walk.nearest_to(place.at), ..place }),
            ),
            Spot::Named(i) => {
                let place = self.field.places.get(*i).ok_or(Cannot::NoSuchPlace { asked: "that".into() })?;
                Ok(self.stand_at(place, walk, guarding))
            }
            Spot::Next { places } => {
                let all = places.iter().filter_map(|i| self.field.places.get(*i).map(|p| (*i, p.center)));
                let meant = |at: GridPos| self.field.goal.is_some_and(|g| dist2(g, at) <= 16);
                // A door that is still shut is the next one, also when we stand before it.
                let shut = |at: GridPos| self.field.houses.iter().any(|h| h.bars && !h.mine && dist2(h.at, at) <= 25);
                let here = |at: GridPos| dist2(from, at) <= 16;
                let next = all.min_by_key(|(_, at)| {
                    // And behind another shut door it is not the next one, however near.
                    let steps = walk.steps_to(walk.nearest_to(*at)).filter(|_| dist2(walk.nearest_to(*at), *at) <= 9);
                    (!shut(*at), !shut(*at) && !meant(*at), !shut(*at) && here(*at), steps.unwrap_or(u32::MAX), dist2(from, *at))
                });
                let next = next.ok_or(Cannot::NoSuchPlace { asked: "that".into() })?.0;
                self.spot(&Spot::Named(next), from, walk, guarding)
            }
            // Somebody must go to all of them: to the first.
            Spot::Each { places, .. } => {
                let first = Spot::Named(places.first().copied().unwrap_or_default());
                self.spot(&first, from, walk, guarding)
            }
            Spot::House { house, theirs } => {
                let fits = |h: &&super::field::House| is_house(h, *house) && h.mine != *theirs;
                let found = self
                    .field
                    .houses
                    .iter()
                    .filter(fits)
                    .min_by_key(|h| dist2(h.at, from))
                    // But nobody builds next to the enemy's because he has none himself.
                    .or_else(|| {
                        let any = self.field.houses.iter().filter(|h| is_house(h, *house));
                        any.filter(|_| !self.builds).min_by_key(|h| dist2(h.at, from))
                    })
                    // "Next to the box", said by badgers: what does its work for them.
                    .or_else(|| {
                        let kin = my_building(*house, self.field.faction);
                        self.field.houses.iter().find(|h| !theirs && h.mine && h.kind == kin)
                    });
                let name = house_name(*house, self.field.faction);
                match found {
                    Some(h) => {
                        let whose = if h.mine { "our" } else { "their" };
                        Ok(there(h.at, &format!("{whose} {}", name_of(h))))
                    }
                    None => Err(Cannot::NoSuchPlace { asked: name }),
                }
            }
            Spot::Goods(goods) => {
                let deposit = self.deposit(*goods, from)?;
                Ok(there(deposit.at, &format!("the {}", goods_word(deposit.what))))
            }
            Spot::People(who) => {
                if let Some(fallen) = self.fallen(who) {
                    return Ok(there(fallen.at, fallen.word_or_name()));
                }
                if let Some(hero) = self.theirs(who) {
                    return self.spot(&Spot::Foes(hero), from, walk, guarding);
                }
                if self.me().is_none() && matches!(who.parts[..], [Part { head: Head::Me, .. }]) {
                    return self.here(from, walk);
                }
                let people = self.crowd(Some(who), None)?;
                let at = center(people.iter().map(|u| u.at)).unwrap_or(from);
                Ok(there(at, &self.name(&people).name))
            }
            Spot::Foes(target) => {
                let foe = self.foe(target, from)?;
                Ok(there(foe.at, &self.foe_name(target, foe)))
            }
            Spot::Place { word, side, screen, which } => {
                let side = side.map(|side| (side, *screen));
                self.place(*word, side, *which, from, walk, guarding)
            }
            Spot::Beside(how, spot) => self.beside(*how, spot, from, walk),
        }
    }

    fn here(&self, from: GridPos, walk: &Walk) -> Result<Where, Cannot> {
        let at = self.field.here.unwrap_or(from);
        Ok(Where { at: walk.nearest_to(at), name: "here".into(), wet: false })
    }

    fn place(
        &self,
        word: PlaceWord,
        side: Option<(Side, bool)>,
        which: Which,
        from: GridPos,
        walk: &Walk,
        guarding: bool,
    ) -> Result<Where, Cannot> {
        let there = |at: GridPos, name: &str| Where { at: walk.nearest_to(at), name: name.into(), wet: false };
        let missing = |asked: &str| Cannot::NoSuchPlace { asked: asked.into() };
        // What the word means, then what a player may have taken it for.
        let kinds: &[PlaceKind] = match word {
            PlaceWord::Pond => &[PlaceKind::Pond, PlaceKind::Lake],
            PlaceWord::Lake => &[PlaceKind::Lake, PlaceKind::Pond, PlaceKind::River],
            PlaceWord::River => &[PlaceKind::River, PlaceKind::Lake],
            PlaceWord::Shore => &[PlaceKind::River, PlaceKind::Lake, PlaceKind::Pond],
            PlaceWord::Ruins => &[PlaceKind::Ruins],
            PlaceWord::Woods => &[PlaceKind::Woods],
            PlaceWord::Bridge => &[PlaceKind::Bridge, PlaceKind::Ford],
            PlaceWord::Ford => &[PlaceKind::Ford, PlaceKind::Bridge],
            PlaceWord::Hill => &[PlaceKind::Hill, PlaceKind::Ramp],
            PlaceWord::Ramp => &[PlaceKind::Ramp, PlaceKind::Hill],
            PlaceWord::Here => return self.here(from, walk),
            PlaceWord::Base => return self.home(from, walk),
            PlaceWord::Start => {
                let at = self.field.start.ok_or(missing("start"))?;
                return Ok(there(at, "where we started"));
            }
            PlaceWord::Middle => return Ok(there(self.field.middle(), "the middle")),
            PlaceWord::Corner => {
                let side = side.map(|s| s.0).or_else(|| Side::of(self.field.middle(), from)).unwrap_or(Side::North);
                let at = walk.toward(side, 200.0);
                return Ok(Where { at, name: format!("the {} edge", side.word()), wet: false });
            }
            PlaceWord::Road => {
                let roads: Vec<GridPos> = tiles_of(self.field, TerrainType::Road);
                // No road on the ground: the trail the mission speaks of, or the
                // way the arrow shows.
                let way = |p: &&Place| {
                    let last = |c: &String| c.rsplit(' ').next().is_some_and(|w| ["trail", "path", "road", "track", "way"].contains(&w));
                    p.called.iter().any(last)
                };
                return match (walk.nearest_of(&roads), self.field.places.iter().find(way), self.field.goal) {
                    (Some(at), ..) => Ok(there(at, "the road")),
                    (_, Some(place), _) => Ok(self.stand_at(place, walk, guarding)),
                    (.., Some(goal)) => Ok(there(goal, "the arrow")),
                    _ => Err(missing("road")),
                };
            }
            PlaceWord::TheirBase => {
                if let Some(base) = self.field.their_base() {
                    return Ok(there(base.at, "their base"));
                }
                return self.camp(from, walk);
            }
            PlaceWord::Goal if self.field.goal.is_some() => {
                return Ok(there(self.field.goal.unwrap_or(from), "the arrow"));
            }
            // Nobody sneaks into their arms because there is no arrow just now.
            PlaceWord::Goal if self.field.sneaks => return Err(missing("arrow")),
            PlaceWord::Camp | PlaceWord::Front | PlaceWord::Goal => return self.camp(from, walk),
        };
        for kind in kinds {
            let mut found: Vec<Place> =
                self.field.places.iter().filter(|p| p.kind == *kind).cloned().collect();
            // A fish pond may be a deposit and not on the ground at all.
            if *kind == PlaceKind::Pond {
                found.extend(self.field.deposits.iter().filter(|d| d.what == ResourceType::Food && !d.berries).map(|d| Place {
                    kind: PlaceKind::Pond,
                    name: "the fish pond".into(),
                    called: Vec::new(),
                    center: d.at,
                    tiles: vec![d.at],
                }));
            }
            let steps = |p: &Place| walk.nearest_of(&shore(p, self.field)).and_then(|t| walk.steps_to(t));
            let best = match side {
                Some((side, screen)) => {
                    let (dx, dy) = side.step();
                    let along = |p: &Place, from: GridPos| (p.center.x - from.x) * dx + (p.center.y - from.y) * dy;
                    // "The bottom ramp" is one of those on the screen. And nobody builds
                    // at the enemy's ramp while there is one of ours.
                    let near = self.within_view(&found, screen || *kind == PlaceKind::Ramp);
                    let of_ours = |p: &&Place| near.is_none_or(|(at, reach)| dist(p.center, at) <= reach && along(p, at) > 0);
                    let middle = center(found.iter().map(|p| p.center)).unwrap_or(from);
                    let best = found.iter().filter(of_ours).max_by_key(|p| along(p, near.map_or(middle, |n| n.0)));
                    best.or_else(|| found.iter().max_by_key(|p| along(p, middle)))
                }
                None if which == Which::Theirs => {
                    let base = self.field.their_base().map_or(from, |h| h.at);
                    found.iter().min_by_key(|p| dist2(p.center, base))
                }
                None if which == Which::Farthest => found.iter().max_by_key(|p| steps(p).unwrap_or(0)),
                // Second from home, wherever they are now: the next one to eat from.
                None if which == Which::Second => {
                    let home = self.ours(from);
                    let mut near: Vec<&Place> = found.iter().collect();
                    near.sort_by_key(|p| dist2(p.center, home));
                    near.get(1).or(near.first()).copied()
                }
                None => found.iter().min_by_key(|p| steps(p).unwrap_or(u32::MAX)),
            };
            if let Some(place) = best {
                let at = self.stand_at(place, walk, guarding);
                // "The bottom ramp" is the bottom one in the answer too.
                return Ok(match side {
                    Some((side, screen)) if place.called.is_empty() => {
                        let which = if screen { side.edge() } else { side.word() };
                        Where { name: format!("the {which} {}", kind.word()), ..at }
                    }
                    _ => at,
                });
            }
        }
        // The mission calls it by another word: "the ridge" is a hill.
        let kin: &[&str] = match word {
            PlaceWord::Hill => &["ridge", "heights", "hilltop", "cliff", "slope", "peak", "pass"],
            PlaceWord::River | PlaceWord::Shore | PlaceWord::Lake | PlaceWord::Pond => {
                &["stream", "creek", "river", "ford", "water", "pool", "pond", "shore"]
            }
            PlaceWord::Woods => &["grove", "thicket", "forest", "trees", "wood"],
            PlaceWord::Bridge | PlaceWord::Ford => &["crossing", "bridge", "ford", "stream"],
            _ => &[],
        };
        let called = |p: &&Place| p.called.iter().any(|c| c.rsplit(' ').next().is_some_and(|w| kin.contains(&w)));
        if let Some(place) = self.field.places.iter().find(called) {
            return Ok(self.stand_at(place, walk, guarding));
        }
        Err(missing(kinds[0].word()))
    }

    /// Where somebody looks who says "the left one", and how far, if one of
    /// these places is there.
    fn within_view(&self, places: &[Place], look: bool) -> Option<(GridPos, f32)> {
        /// From the middle of the screen to its edge, in tiles.
        const SCREEN: f32 = 15.0;
        let home = self.field.my_base().filter(|_| self.builds).map(|h| h.at);
        let at = home.or(self.field.here).filter(|_| look || self.builds)?;
        places.iter().any(|p| dist(p.center, at) <= SCREEN).then_some((at, SCREEN))
    }

    /// In front of a place, behind it, or on our side of it. The enemy comes to
    /// what is ours, and we come to all else.
    fn beside(&self, how: Beside, spot: &Spot, from: GridPos, walk: &Walk) -> Result<Where, Cannot> {
        /// Steps from the middle of a house to a place in front of it.
        const DOORSTEP: usize = 6;
        /// Steps from the edge of a bridge or a wood to a place before it.
        const SHORT_OF: usize = 3;
        let home = self.field.my_base().filter(|_| matches!(spot, Spot::Place { word: PlaceWord::Base, .. }));
        let place = match home {
            Some(base) => Where { at: walk.nearest_to(base.at), name: "home".into(), wet: false },
            None => self.spot(spot, from, walk, false)?,
        };
        let house = match spot {
            Spot::Place { word: PlaceWord::Base, .. } => home,
            Spot::Place { word: PlaceWord::TheirBase, .. } => self.field.their_base(),
            Spot::House { .. } => self.field.houses.iter().filter(|h| !h.bars).min_by_key(|h| dist2(h.at, place.at)),
            _ => None,
        };
        let middle = house.map_or(place.at, |h| walk.nearest_to(h.at));
        let ours = house.is_some_and(|h| h.mine);
        let them = || self.field.their_base().map(|h| h.at).or_else(|| self.nearest_foe_spot());
        let who_comes = match how {
            Beside::Across => from,
            _ if ours => them().unwrap_or(self.field.middle()),
            _ => self.ours(from),
        };
        let way = self.field.way(middle, self.field.walk_from(middle).nearest_to(who_comes));
        // The place itself may be wide: to its edge, and a few steps more.
        let holds = |p: &&Place| p.tiles.iter().any(|t| dist2(*t, place.at) <= 2);
        let named = self.field.places.iter().find(|p| p.name == place.name);
        let tiles = named.or_else(|| self.field.places.iter().find(holds)).map(|p| &p.tiles[..]);
        let inside = |t: &GridPos| tiles.is_some_and(|tiles| tiles.iter().any(|p| dist2(*p, *t) <= 2));
        let steps = match house {
            Some(h) if !ours && h.kind.is_hq() => EYES as usize + 3,
            Some(_) => DOORSTEP,
            None => way.iter().rposition(inside).unwrap_or(0) + SHORT_OF,
        };
        let before = way.get(steps.min(way.len().saturating_sub(1))).copied().unwrap_or(middle);
        let name = if place.name == "home" { "our base" } else { &place.name };
        let (at, name) = match how {
            Beside::Front => (before, format!("in front of {name}")),
            Beside::Near => (before, format!("this side of {name}")),
            Beside::Behind => (GridPos::new(2 * middle.x - before.x, 2 * middle.y - before.y), format!("behind {name}")),
            Beside::Across => (GridPos::new(2 * middle.x - before.x, 2 * middle.y - before.y), format!("over {name}")),
        };
        Ok(Where { at: walk.nearest_to(at), name, wet: false })
    }

    /// Where we come from: home, or else where those are who go.
    fn ours(&self, from: GridPos) -> GridPos {
        self.field.my_base().map_or(from, |h| h.at)
    }

    /// Where to stand at a place: dry feet beside water, inside anything
    /// else. A guard stands on the side the enemy comes from.
    fn stand_at(&self, place: &Place, walk: &Walk, guarding: bool) -> Where {
        let wet = place.kind.is_water() || self.field.map.get(place.center).is_some_and(|t| t.terrain.is_water());
        let spots = shore(place, self.field);
        let at = match (guarding, self.nearest_foe_spot()) {
            (true, Some(foe)) => spots
                .iter()
                .filter(|t| walk.steps_to(**t).is_some())
                .min_by_key(|t| dist2(**t, foe))
                .copied(),
            _ if wet || place.kind == PlaceKind::Woods => walk.nearest_of(&spots),
            _ => None,
        };
        Where { at: at.unwrap_or_else(|| walk.nearest_to(place.center)), name: place.name.clone(), wet }
    }

    /// Where most of the enemy is.
    fn camp(&self, _from: GridPos, walk: &Walk) -> Result<Where, Cannot> {
        let foes = self.field.known_foes();
        let crowd = |at: GridPos| foes.iter().filter(|u| dist2(u.at, at) <= 36).count();
        let at = foes.iter().max_by_key(|u| crowd(u.at)).map(|u| u.at).ok_or(Cannot::NoFoes)?;
        Ok(Where { at: walk.nearest_to(at), name: "their camp".into(), wet: false })
    }

    /// Home: the base, else where everything began.
    fn home(&self, from: GridPos, walk: &Walk) -> Result<Where, Cannot> {
        if let Some(base) = self.field.my_base() {
            // In front of the house: on top of it they hide it, and are clicked for it.
            let door = self.beside(Beside::Front, &Spot::at(PlaceWord::Base), from, walk).ok().filter(|_| !self.builds);
            return Ok(Where { at: door.map_or_else(|| walk.nearest_to(base.at), |d| d.at), name: "home".into(), wet: false });
        }
        // A fish market by some pond is no home while there is a start.
        let house = self.field.houses.iter().filter(|h| h.mine).min_by_key(|h| dist2(h.at, from));
        if let (Some(house), None) = (house, self.field.start) {
            return Ok(Where { at: walk.nearest_to(house.at), name: "home".into(), wet: false });
        }
        match self.field.start {
            Some(start) if dist(start, from) > 5.0 => {
                Ok(Where { at: walk.nearest_to(start), name: "where we started".into(), wet: false })
            }
            // Already as far back as it goes: away from whoever is near.
            _ => {
                let side = self.nearest_foe_spot().and_then(|foe| Side::of(foe, from)).unwrap_or(Side::West);
                Ok(Where { at: walk.toward(side, 10.0), name: "back".into(), wet: false })
            }
        }
    }

    fn deposit(&self, goods: Goods, from: GridPos) -> Result<&'a super::field::Deposit, Cannot> {
        // Nothing named: food, or chips where there is food enough.
        let rich = self.field.purse.food > 400 && self.field.purse.gpu < 100;
        let needed = if rich { ResourceType::GpuCores } else { ResourceType::Food };
        let goods = match goods {
            Goods::Any if self.field.deposits.iter().any(|d| d.what == needed) => Goods::Only(needed),
            goods => goods,
        };
        let fits = |d: &&super::field::Deposit| match goods {
            Goods::Any => true,
            Goods::Only(what) => d.what == what,
            // Where there are none, any food will do.
            Goods::Berries | Goods::Fish => {
                let wanted = |d: &super::field::Deposit| d.berries == (goods == Goods::Berries);
                let food = |d: &super::field::Deposit| d.what == ResourceType::Food;
                food(d) && (wanted(d) || !self.field.deposits.iter().any(|d| food(d) && wanted(d)))
            }
            Goods::Glitter => false,
        };
        self.field.deposits.iter().filter(fits).min_by_key(|d| dist2(d.at, from)).ok_or_else(|| {
            let what = match goods {
                Goods::Any => "anything to gather".into(),
                Goods::Only(what) => goods_word(what).to_string(),
                Goods::Berries => "berries".into(),
                Goods::Fish => "fish".into(),
                Goods::Glitter => "any glitter".into(),
            };
            Cannot::NothingToGather { what }
        })
    }

    // --- whom --------------------------------------------------------------

    /// One who lies there, or only stands there to be seen: hears no orders.
    fn fallen(&self, who: &Who) -> Option<&'a Unit> {
        let [Part { head: Head::Hero(hero), .. }] = who.parts[..] else { return None };
        self.field.down.iter().chain(&self.field.others).find(|u| u.goes_by(hero))
    }

    /// Those of them who lie there, the nearest first: "save Kelpie and Patches".
    fn lying(&self, who: &Who) -> Vec<HeroId> {
        let heroes = who.parts.iter().filter_map(|p| if let Head::Hero(hero) = p.head { Some(hero) } else { None });
        let mut lying: Vec<(i32, HeroId)> = heroes
            .filter_map(|hero| self.field.down.iter().find(|u| u.goes_by(hero)).map(|u| (u.at, hero)))
            .map(|(at, hero)| (self.field.mine.iter().map(|u| dist2(u.at, at)).min().unwrap_or(0), hero))
            .collect();
        lying.sort_by_key(|(far, _)| *far);
        lying.into_iter().map(|(_, hero)| hero).collect()
    }

    /// "Jinx", who is not with me yet: the one over there who goes by that name.
    fn theirs(&self, who: &Who) -> Option<Target> {
        let [Part { head: Head::Hero(hero), .. }] = who.parts[..] else { return None };
        let there = |units: &[Unit]| units.iter().any(|u| u.goes_by(hero));
        (!there(&self.field.mine) && there(&self.field.foes))
            .then(|| Target { prey: Prey::Hero(hero), quals: Vec::new(), side: None, all: false })
    }

    /// The one foe an order means: the nearest that fits.
    fn foe(&self, target: &Target, from: GridPos) -> Result<&'a Unit, Cannot> {
        let known = self.field.known_foes();
        if known.is_empty() {
            return Err(Cannot::NoFoes);
        }
        let fits = |u: &&&Unit| match target.prey {
            Prey::Any | Prey::Leader | Prey::House(_) => true,
            Prey::Workers => u.is_worker(),
            Prey::Kind(kind) => unit_name_matches(kind, u.kind) && u.hero.is_none(),
            Prey::Hero(hero) => u.goes_by(hero),
            Prey::Animal(faction) => faction_of(u.kind) == Some(faction),
        };
        let mut foes: Vec<&Unit> = known.iter().filter(fits).copied().collect();
        // The one the goal line speaks of may still stand in the dark.
        let big = target.quals.first() == Some(&Quality::Big);
        let alike = known.iter().all(|u| u.max_hp == known[0].max_hp);
        if (foes.is_empty() || big && alike)
            && let Some(goal) = self.field.goal
        {
            let hidden = self.field.foes.iter().filter(|u| !u.seen && dist2(u.at, goal) <= 9);
            let hidden = hidden.filter(|u| fits(&u) && (!big || u.max_hp > known[0].max_hp));
            if let Some(meant) = hidden.max_by(|a, b| a.max_hp.total_cmp(&b.max_hp)) {
                return Ok(meant);
            }
        }
        // "Get the marshal": whoever leads them, whatever he is called.
        if foes.is_empty()
            && matches!(target.prey, Prey::Kind(UnitKind::WarrenMarshal | UnitKind::CorvusRex | UnitKind::JunkyardKing))
        {
            foes = known.iter().copied().filter(|u| u.is_leader()).collect();
        }
        if foes.is_empty() {
            // The mice of the story may be drawn from another army's units.
            if matches!(target.prey, Prey::Animal(_)) {
                foes = known.clone();
            } else {
                return Err(Cannot::NoSuchFoe { asked: prey_word(target.prey) });
            }
        }
        if target.prey == Prey::Leader {
            let hero = foes.iter().filter(|u| u.is_leader()).min_by_key(|u| dist2(u.at, from)).copied();
            let biggest = foes.iter().copied().max_by(|a: &&Unit, b: &&Unit| {
                a.max_hp.total_cmp(&b.max_hp).then(dist2(b.at, from).cmp(&dist2(a.at, from)))
            });
            return hero.or(biggest).ok_or(Cannot::NoFoes);
        }
        for q in &target.quals {
            let kept = pick(foes.clone(), *q, true, self.field);
            if !kept.is_empty() {
                foes = kept;
            }
        }
        if let Some(side) = target.side {
            let middle = center(known.iter().map(|u| u.at)).unwrap_or(from);
            let (dx, dy) = side.step();
            return foes
                .into_iter()
                .max_by_key(|u| (u.at.x - middle.x) * dx + (u.at.y - middle.y) * dy)
                .ok_or(Cannot::NoFoes);
        }
        foes.into_iter().min_by_key(|u| dist2(u.at, from)).ok_or(Cannot::NoFoes)
    }

    fn foe_name(&self, target: &Target, foe: &Unit) -> String {
        if let Some(hero) = foe.hero {
            return hero_name(hero).to_string();
        }
        if let Some(Look::Hero(hero)) = foe.look {
            return hero_name(hero).to_string();
        }
        let word = foe.word();
        // One that stands out, or just the nearest of many alike.
        let known = self.field.known_foes();
        let alike = known.iter().all(|u| u.max_hp == foe.max_hp);
        match target.prey {
            _ if foe.look == Some(Look::PackLeader) => format!("the {word}"),
            Prey::Leader if !foe.is_leader() && alike => format!("whichever {word} looks most in charge"),
            Prey::Leader => "their leader".into(),
            Prey::Kind(_) if target.quals.is_empty() => format!("the {word}"),
            _ if alike && matches!(target.quals[..], [Quality::Big | Quality::Small, ..]) => {
                format!("the nearest {word}")
            }
            _ => match target.quals.first() {
                Some(q) if !word.starts_with(quality_word(*q)) => format!("the {} {word}", quality_word(*q)),
                Some(_) => format!("the {word}"),
                None => format!("the nearest {word}"),
            },
        }
    }

    // --- orders ------------------------------------------------------------

    /// An order for later: who is meant is settled now.
    fn later(&mut self, clause: &Clause, gate: Gate) -> Result<Did, Cannot> {
        let units = match &gate {
            Gate::Settled { who, .. } if clause.who.is_none() || is_them(clause.who.as_ref()) => {
                self.field.mine.iter().filter(|u| who.contains(&u.id)).collect()
            }
            _ => self.crowd(clause.who.as_ref(), None)?,
        };
        let mut who = self.name(&units);
        if matches!(clause.act, Act::Build { .. } | Act::Train { .. } | Act::Research(_) | Act::Rally(_)) {
            // Nobody is told by name to build a house.
            who.name.clear();
        }
        let until = gate.words(self.field);
        let rest = Clause { who: None, when: None, after: false, ..clause.clone() };
        // Say what it will be, without doing it.
        let mut trial = Outcome::default();
        let plan = Hand {
            field: self.field,
            memory: self.memory,
            listening: self.listening,
            named: self.named,
            out: &mut trial,
            fixed: Some(who.ids.clone()),
            later: self.later,
            act: Some(&rest.act),
            builds: false,
        }
        .clause(&rest);
        self.out.duties.push(Duty { who: who.ids.clone(), job: Job::Then { gate, clause: rest } });
        let did = Did { until: Some(until), ..Did::new(Deed::Later, who) };
        Ok(match plan {
            Ok(plan) => Did { deed: plan.deed, place: plan.place, whom: plan.whom, ..did },
            Err(_) => did,
        })
    }

    /// What cannot be paid now waits until it can, as long as somebody works.
    /// Nobody wants to say "two chonks" every few seconds.
    fn or_when_we_can(&mut self, clause: &Clause, done: Result<Did, Cannot>) -> Result<Did, Cannot> {
        let works = self.field.mine.iter().any(|u| u.is_worker()) && !self.field.deposits.is_empty();
        let (food, gpu) = self.out.price;
        let kept = self.fixed.is_some();
        let costs = |lack: &Lack| works && matches!(lack, Lack::Food { .. } | Lack::Gpu { .. });
        // So many are still to come, and what they are called.
        let (left, what) = match &done {
            Err(Cannot::Lacks { what, lack }) if costs(lack) && !clause.always => (None, what.clone()),
            Ok(Did { short: Some((asked, made, lack)), .. }) if costs(lack) => (Some(asked - made), String::new()),
            _ => return done,
        };
        let mut rest = Clause { who: None, when: None, after: false, ..clause.clone() };
        let mut asked = 1;
        if let Act::Build { count, .. } | Act::Train { count, .. } = &mut rest.act {
            *count = left.unwrap_or(*count);
            asked = *count;
        }
        let gate = Gate::Purse { food, gpu };
        let until = gate.words(self.field);
        self.out.duties.push(Duty { who: Vec::new(), job: Job::Then { gate, clause: rest } });
        match done {
            // Said once is enough.
            done if kept => done.map(|d| Did { short: None, ..d }),
            Ok(did) => Ok(Did { rest_later: true, ..did }),
            Err(_) => {
                let deed = match clause.act {
                    Act::Build { .. } => Deed::Build,
                    Act::Research(_) => Deed::Research,
                    _ => Deed::Train,
                };
                let bare = what.trim_start_matches("a ").trim_start_matches("an ");
                let whom = if deed == Deed::Research {
                    what.clone()
                } else if asked > 1 { format!("{} {}", number_word(asked), plural(bare)) } else { article(bare) };
                Ok(Did { whom: Some(whom), until: Some(until), ..Did::new(deed, Named::default()) })
            }
        }
    }

    fn when(&mut self, clause: &Clause, when: &When) -> Result<Did, Cannot> {
        match when {
            When::Hurt(whom) if matches!(clause.act, Act::Retreat | Act::Go(Some(Spot::Back)) | Act::Heal | Act::Hide(_)) => {
                let units = self.crowd(whom.as_ref().or(clause.who.as_ref()).filter(|w| !is_them(Some(w))), None)?;
                let who = self.name(&units);
                self.out.duties.push(Duty { who: who.ids.clone(), job: Job::PullBackHurt { away: Vec::new() } });
                Ok(Did::new(Deed::PullBackHurt, who))
            }
            When::Hurt(whom) => {
                let watched = self.crowd(whom.as_ref(), None)?.iter().map(|u| u.id).collect();
                self.later(clause, Gate::Hurt(watched))
            }
            When::FoesNear(spot) => {
                let at = match spot {
                    Some(spot) => {
                        let from = center(self.listeners().iter().map(|u| u.at)).ok_or(Cannot::NobodyThere)?;
                        let walk = self.field.walk_from(from);
                        Some(self.spot(spot, from, &walk, false)?.at)
                    }
                    None => None,
                };
                self.later(clause, Gate::FoesNear { at })
            }
            When::Dies(who) => {
                // Theirs, when they have such a one: "when the chonk dies".
                let theirs = match who.parts[..] {
                    [Part { head: Head::Kind(kind), .. }] => {
                        self.field.foes.iter().filter(|u| u.kind == kind).map(|u| u.id).collect()
                    }
                    [Part { head: Head::Hero(hero), .. }] => {
                        self.field.foes.iter().filter(|u| u.goes_by(hero)).map(|u| u.id).collect()
                    }
                    _ => Vec::new(),
                };
                let ids = if theirs.is_empty() {
                    self.crowd(Some(who), None)?.iter().map(|u| u.id).collect()
                } else {
                    theirs
                };
                self.later(clause, Gate::AnyGone(ids))
            }
            // Whoever is here by then, and not only who is here now.
            When::Have { count, kind } => {
                let gate = Gate::Have { count: *count, kind: *kind };
                let until = gate.words(self.field);
                let did = self.later(clause, gate)?;
                if let Some(duty) = self.out.duties.last_mut().filter(|_| !clause.who.as_ref().is_some_and(names_some)) {
                    duty.who.clear();
                }
                Ok(Did { until: Some(until), ..did })
            }
            When::Seconds(n) => self.later(clause, Gate::Ticks(*n as u32 * 10)),
        }
    }

    fn clause(&mut self, clause: &Clause) -> Result<Did, Cannot> {
        let who = clause.who.as_ref();
        match &clause.act {
            Act::Gather(goods, near) => return self.gather(who, *goods, near.as_ref()),
            // "Put three workers on the berries"
            // and "we need chips".
            Act::Go(Some(Spot::Goods(goods)))
                if *goods != Goods::Glitter
                    && (who.is_none() && self.field.mine.iter().any(Unit::is_worker)
                        || self.crowd(who, None).is_ok_and(|all| all.iter().all(|u| u.is_worker()))) =>
            {
                return self.gather(who, *goods, None);
            }
            // "Two workers to the second pond": nobody goes there to look at it.
            Act::Go(Some(spot @ (Spot::Place { .. } | Spot::Named(_)))) if self.feeds(who, spot) => {
                return self.gather(who, Goods::Only(ResourceType::Food), Some(spot));
            }
            Act::Build { house, count, near } => {
                let done = self.build(*house, *count, near.as_ref());
                return self.or_when_we_can(clause, done);
            }
            Act::Train { kind, scout, count, up_to } => {
                if let Some(waits) = self.when_it_stands(clause, *kind, *count, *scout) {
                    return Ok(waits);
                }
                let done = self.train(*kind, *scout, *count, clause.always, *up_to);
                return self.or_when_we_can(clause, done);
            }
            Act::Research(category) => {
                let done = self.research(*category);
                return self.or_when_we_can(clause, done);
            }
            Act::CancelTraining => return self.cancel_training(),
            Act::Mend(_) => return Err(Cannot::NoMason),
            Act::Deselect => {
                self.out.commands.push(GameCommand::Deselect);
                return Ok(Did::new(Deed::Deselect, Named::default()));
            }
            Act::CallGroup(n) => {
                let units = self.crowd(Some(&Who::of(Head::Group(*n, None))), None)?;
                self.out.commands.push(GameCommand::RecallControlGroup { group: *n as u8 });
                return Ok(Did { whom: Some(number_word(*n)), ..Did::new(Deed::CallGroup, self.name(&units)) });
            }
            Act::Rally(spot) => return self.rally(spot.as_ref()),
            Act::Scout(_) if who.is_none() && self.fixed.is_none() => {
                // One pair of eyes is enough: the fastest, and not a hero.
                let all = self.listeners();
                let plain: Vec<&Unit> = all.iter().copied().filter(|u| u.hero.is_none()).collect();
                let pool = if plain.is_empty() { all } else { plain };
                let scout = pool
                    .into_iter()
                    .max_by(|a, b| speed(a).total_cmp(&speed(b)).then(b.id.0.cmp(&a.id.0)))
                    .ok_or(Cannot::NobodyThere)?;
                return self.move_crowd(clause, vec![scout]);
            }
            // Who lies there gets up when somebody stands by.
            // "Pick her up!": the one who lies there.
            // Several of them: to one after the other.
            Act::Protect(ward) | Act::Follow(ward) if ward.parts.len() > 1 && !self.lying(ward).is_empty() => {
                let to = |hero: HeroId| Act::Go(Some(Spot::People(Who::of(Head::Hero(hero)))));
                let lying = self.lying(ward);
                let mut did = self.clause(&Clause { act: to(lying[0]), ..clause.clone() })?;
                let mut names = vec![hero_name(lying[0]).to_string()];
                for hero in &lying[1..] {
                    let gate = Gate::Settled { who: did.who.ids.clone(), at: None };
                    let next = Clause { who: None, act: to(*hero), when: None, after: false, always: false };
                    self.out.duties.push(Duty { who: did.who.ids.clone(), job: Job::Then { gate, clause: next } });
                    names.push(hero_name(*hero).to_string());
                }
                if let Some(place) = &mut did.place {
                    place.name = names.join(", and then ");
                }
                return Ok(did);
            }
            Act::Protect(who) | Act::Follow(who)
                if is_them(Some(who)) && self.field.down.iter().any(|u| u.hero.is_some()) =>
            {
                let hero = self.field.down.iter().find_map(|u| u.hero).unwrap_or(HeroId::Kelpie);
                let act = Act::Go(Some(Spot::People(Who::of(Head::Hero(hero)))));
                return self.clause(&Clause { act, ..clause.clone() });
            }
            Act::Protect(who) | Act::Follow(who) if self.fallen(who).is_some() => {
                let act = Act::Go(Some(Spot::People(who.clone())));
                return self.clause(&Clause { act, ..clause.clone() });
            }
            Act::Protect(ward) => {
                let ward_units = self.crowd(Some(ward), None)?;
                let ward_name = self.name(&ward_units);
                let guards: Vec<&Unit> = self
                    .crowd(who, None)?
                    .into_iter()
                    .filter(|u| !ward_name.ids.contains(&u.id))
                    .collect();
                if guards.is_empty() {
                    // Kelpie alone can only look after Kelpie.
                    let ids = ward_name.ids.clone();
                    self.order(&ids, GameCommand::HoldPosition { unit_ids: ids.clone() });
                    return Ok(Did::new(Deed::Hold, ward_name));
                }
                let who = self.name(&guards);
                let at = center(ward_units.iter().map(|u| u.at)).unwrap_or(guards[0].at);
                self.close_up(&guards, at, 3.0);
                self.out.rings.push(at);
                self.out.ordered.extend(&who.ids);
                self.out.duties.push(Duty { who: who.ids.clone(), job: Job::Protect { ward: ward_name.ids } });
                return Ok(Did { whom: Some(ward_name.name), ..Did::new(Deed::Protect, who.but_them()) });
            }
            // Nobody leads in a skirmish. "Follow me" is to where I look, and who
            // follows them is after them.
            Act::Follow(leader)
                if self.listening == Listening::Selected
                    && self.me().is_none()
                    && self.named.is_empty()
                    && matches!(leader.parts[..], [Part { head: Head::Me | Head::Them, .. }]) =>
            {
                let act = if is_them(Some(leader)) {
                    Act::Attack(Target { prey: Prey::Any, quals: vec![], side: None, all: false })
                } else {
                    Act::Go(Some(Spot::at(PlaceWord::Here)))
                };
                return self.clause(&Clause { act, ..clause.clone() });
            }
            // After one who is not with us is a chase.
            Act::Follow(leader) if self.theirs(leader).is_some() => {
                let act = self.theirs(leader).map_or(Act::Hold, Act::Attack);
                return self.clause(&Clause { act, ..clause.clone() });
            }
            Act::Follow(leader) => {
                // "Everybody follow!": those who were told last, if they are not
                // everybody, and else Kelpie.
                let told = &self.memory.who;
                let some = self.field.mine.iter().filter(|u| told.contains(&u.id)).count();
                let me = Who::of(Head::Me);
                let nobody_leads = some == 0 || some * 2 > self.field.mine.len();
                let leader = if is_them(Some(leader)) && self.named.is_empty() && nobody_leads { &me } else { leader };
                let leaders = self.crowd(Some(leader), None)?;
                let leader = self.name(&leaders);
                let led = leader.ids.clone();
                let asked = self.crowd(who, None)?;
                let with_leader = who.is_some_and(|w| w.parts.len() > 1) && asked.iter().any(|u| led.contains(&u.id));
                let who: Vec<&Unit> = asked.into_iter().filter(|u| !led.contains(&u.id)).collect();
                if who.is_empty() {
                    return Err(Cannot::NobodyThere);
                }
                let named = self.name(&who);
                let at = center(leaders.iter().map(|u| u.at)).unwrap_or(who[0].at);
                self.close_up(&who, at, 3.0);
                self.out.rings.push(at);
                self.out.ordered.extend(&named.ids);
                self.out.duties.push(Duty { who: named.ids.clone(), job: Job::Follow { leader: leader.ids } });
                // Who takes the others along is with them for what comes next.
                let mut told = named.but_them();
                if with_leader {
                    told.ids.extend(led);
                }
                return Ok(Did { whom: Some(leader.name), ..Did::new(Deed::Follow, told) });
            }
            _ => {}
        }
        if let Act::Go(Some(Spot::Each { places, apiece }))
        | Act::Take(Spot::Each { places, apiece })
        | Act::Guard(Spot::Each { places, apiece }) = &clause.act
        {
            return self.share_out(clause, places, *apiece);
        }
        // Where it goes decides who goes, when only two are asked.
        let all = self.crowd(who, None)?;
        let some = who.is_some_and(|w| w.parts.iter().any(|p| p.count.is_some()));
        let crowd = match (some, center(all.iter().map(|u| u.at))) {
            (true, Some(from)) => {
                let aim = self.aim(&clause.act, from);
                self.crowd(who, aim)?
            }
            _ => all,
        };
        // "Ten bandits" where there are two.
        let asked = who.and_then(|w| match w.parts[..] {
            [Part { count: Some(Count::Exactly(n)), .. }] if w.except.is_empty() => Some(n),
            _ => None,
        });
        let few = asked.filter(|n| *n > crowd.len()).map(|n| format!("You said {}; I found {}.", number_word(n), number_word(crowd.len())));
        self.move_crowd(clause, crowd).map(|did| Did { but: did.but.or(few), ..did })
    }

    /// "Everybody to the ponds": some to each, the nearest. "Two hissers to
    /// each pond": two to each, as far as they go.
    fn share_out(&mut self, clause: &Clause, places: &[usize], apiece: bool) -> Result<Did, Cannot> {
        // "One chonk and two hissers to each pond": so many of these, so many
        // of those. Without numbers all of them in even shares.
        let parts = clause.who.as_ref().map_or(&[][..], |w| &w.parts[..]);
        let counted = |p: &Part| matches!(p.count, Some(Count::Exactly(_)));
        let mut groups: Vec<(Vec<&Unit>, Option<usize>)> = Vec::new();
        if apiece && !parts.is_empty() && parts.iter().all(counted) {
            for part in parts {
                let all = Who { parts: vec![Part { count: None, ..part.clone() }], except: Vec::new() };
                let Some(Count::Exactly(n)) = part.count else { continue };
                groups.push((self.crowd(Some(&all), None)?, Some(n)));
            }
        } else {
            groups.push((self.crowd(clause.who.as_ref(), None)?, None));
        }
        let mut sent: Vec<&Unit> = Vec::new();
        let mut done = None;
        let mut names = Vec::new();
        for (k, &i) in places.iter().enumerate() {
            let Some(place) = self.field.places.get(i) else { continue };
            let mut some: Vec<&Unit> = Vec::new();
            for (free, each) in &mut groups {
                let n = each.unwrap_or(free.len().div_ceil(places.len() - k)).min(free.len());
                free.sort_by_key(|u| (dist2(u.at, place.center), u.id.0));
                some.extend(free.drain(..n));
            }
            if some.is_empty() {
                break;
            }
            sent.extend(&some);
            let spot = Spot::Named(i);
            let act = match clause.act {
                Act::Take(_) => Act::Take(spot),
                Act::Guard(_) => Act::Guard(spot),
                _ => Act::Go(Some(spot)),
            };
            done = Some(self.move_crowd(&Clause { act, ..clause.clone() }, some)?);
            names.push(place.name.clone());
        }
        let done = done.ok_or(Cannot::NobodyThere)?;
        let last = names.pop().unwrap_or_default();
        let name = if names.is_empty() { last } else { format!("{} and {last}", names.join(", ")) };
        let place = done.place.clone().map(|p| Where { name, ..p });
        Ok(Did { who: self.name(&sent), place, ..done })
    }

    fn aim(&self, act: &Act, from: GridPos) -> Option<GridPos> {
        let walk = self.field.walk_from(from);
        match act {
            Act::Go(Some(spot)) | Act::Take(spot) | Act::Guard(spot) | Act::Scout(Some(spot)) => {
                self.spot(spot, from, &walk, false).ok().map(|w| w.at)
            }
            Act::Attack(target) => self.foe(target, from).ok().map(|u| u.at),
            _ => None,
        }
    }

    fn order(&mut self, ids: &[EntityId], command: GameCommand) {
        self.out.ordered.extend(ids);
        self.out.commands.push(command);
    }

    /// Those too far from `at` come nearer.
    fn close_up(&mut self, units: &[&Unit], at: GridPos, near: f32) {
        let far: Vec<EntityId> = units.iter().filter(|u| dist(u.at, at) > near).map(|u| u.id).collect();
        if !far.is_empty() {
            let walk = self.field.walk_from(at);
            let beside = walk.toward(Side::of(at, units[0].at).unwrap_or(Side::South), 1.5);
            self.out.commands.push(GameCommand::Move { unit_ids: far, target: beside });
        }
    }

    /// The orders that are for people who stand somewhere and can move.
    fn move_crowd(&mut self, clause: &Clause, crowd: Vec<&'a Unit>) -> Result<Did, Cannot> {
        let who = self.name(&crowd);
        let ids = who.ids.clone();
        let from = middle_unit(&crowd);
        let walk = self.field.walk_from(from);
        let go = |at: GridPos| GameCommand::Move { unit_ids: ids.clone(), target: at };
        let fight_to = |at: GridPos| GameCommand::AttackMove { unit_ids: ids.clone(), target: at };
        let done = |deed: Deed| Did::new(deed, who.clone());
        match &clause.act {
            Act::Attack(target) => {
                if let Prey::House(house) = target.prey {
                    let found = self
                        .field
                        .houses
                        .iter()
                        .filter(|h| !h.mine && is_house(h, house))
                        .min_by_key(|h| dist2(h.at, from))
                        .ok_or(Cannot::UnseenHouse)?;
                    self.order(&ids, GameCommand::Attack { unit_ids: ids.clone(), target: found.id });
                    self.out.fired_up.extend(&ids);
                    return Ok(Did { whom: Some(format!("their {}", name_of(found))), ..done(Deed::Focus) });
                }
                let foe = match self.foe(target, from) {
                    // Nobody left to fight, but their house stands.
                    Err(Cannot::NoFoes) if self.field.their_base().is_some() => {
                        let spot = Spot::at(PlaceWord::TheirBase);
                        return self.move_crowd(&Clause { act: Act::Take(spot), ..clause.clone() }, crowd);
                    }
                    found => found?,
                };
                self.out.fired_up.extend(&ids);
                let alike = self.field.known_foes().iter().filter(|u| u.kind == foe.kind).count();
                let every = target.all || clause.always;
                let picked = target.prey != Prey::Any || !target.quals.is_empty() || target.side.is_some();
                let foes = self.field.known_foes().len();
                let more_foes = self.field.foes.len() > foes;
                let mut did = Did { blind: !foe.seen, foes, more_foes, ..done(Deed::Attack) };
                if foe.seen && picked && !every {
                    self.order(&ids, GameCommand::Attack { unit_ids: ids.clone(), target: foe.id });
                    did.deed = Deed::Focus;
                    did.whom = Some(match target.prey {
                        Prey::Kind(kind) if alike > 1 && target.quals.is_empty() => {
                            self.out.duties.push(Duty { who: ids, job: Job::Hunt(Quarry::Kind(kind)) });
                            did.deed = Deed::Hunt;
                            format!("the {}", plural(unit_word(kind)))
                        }
                        _ => self.foe_name(target, foe),
                    });
                    return Ok(did);
                }
                self.order(&ids, fight_to(walk.nearest_to(foe.at)));
                if every {
                    let quarry = match target.prey {
                        Prey::Kind(kind) => Quarry::Kind(kind),
                        _ => Quarry::Anyone,
                    };
                    did.whom = Some(match quarry {
                        Quarry::Kind(kind) => format!("the {}", plural(unit_word(kind))),
                        Quarry::Anyone => "all of them".into(),
                    });
                    self.out.duties.push(Duty { who: ids, job: Job::Hunt(quarry) });
                    did.deed = Deed::Hunt;
                } else {
                    did.whom = Some(self.foe_name(target, foe));
                }
                did.place = Side::of(from, foe.at)
                    .map(|side| Where { at: foe.at, name: side.word().into(), wet: false });
                Ok(did)
            }
            Act::Take(spot) => {
                // Nobody attacks a house of his own, whoever's it is called.
                let seen = |house: House| self.field.houses.iter().any(|h| !h.mine && is_house(h, house));
                let place = match spot {
                    Spot::House { house, .. } if !seen(*house) => return Err(Cannot::UnseenHouse),
                    Spot::House { house, .. } => {
                        self.spot(&Spot::House { house: *house, theirs: true }, from, &walk, false)?
                    }
                    _ => self.spot(spot, from, &walk, false)?,
                };
                // "Smash the first tunnel" is a building that has to fall.
                // So is a barricade that shuts the gate.
                let near = |h: &&super::field::House| dist2(h.at, place.at) <= if h.bars { 9 } else { 2 };
                let theirs = self.field.houses.iter().filter(|h| !h.mine).filter(near);
                let house = theirs.min_by_key(|h| dist2(h.at, place.at));
                match house {
                    // Aimed at the main house alone, they would run past all who defend it.
                    Some(house) if house.kind.is_hq() => self.order(&ids, fight_to(walk.nearest_to(house.at))),
                    Some(house) => self.order(&ids, GameCommand::Attack { unit_ids: ids.clone(), target: house.id }),
                    None => self.order(&ids, fight_to(place.at)),
                }
                self.out.fired_up.extend(&ids);
                // The rod that lies there is fetched, and not fought for.
                let calm = !self.field.foes.iter().any(|u| dist2(u.at, place.at) <= 64);
                let marked = self.field.goal.is_some_and(|goal| dist2(goal, place.at) <= 2) && calm && house.is_none();
                let goal = marked || matches!(spot, Spot::Place { word: PlaceWord::Goal, .. });
                let thing = self.field.places.iter().any(|p| p.name == place.name && p.kind == PlaceKind::Named && p.tiles.len() == 1);
                let deed = match goal {
                    true => Deed::Goal,
                    false if calm && thing && house.is_none() => Deed::Go,
                    false => Deed::Take,
                };
                Ok(Did { place: Some(place), ..done(deed) })
            }
            Act::Go(None) => {
                // "Go!" is forward, with claws out.
                let at = match self.nearest_foe_spot() {
                    Some(at) => walk.nearest_to(at),
                    None => walk.nearest_to(self.field.middle()),
                };
                self.order(&ids, fight_to(at));
                Ok(Did { place: Some(Where { at, name: "forward".into(), wet: false }), ..done(Deed::Go) })
            }
            Act::Go(Some(spot)) => {
                let place = self.spot(spot, from, &walk, false)?;
                if crowd.iter().all(|u| dist2(u.at, place.at) <= 2) {
                    return Err(Cannot::AlreadyThere { place: place.name });
                }
                // Who was told to walk in front does, and the others come behind. An army
                // that attacks has its thick ones in front by itself.
                let (front, others): (Vec<&Unit>, Vec<&Unit>) =
                    crowd.iter().copied().partition(|u| self.memory.front.contains(&u.id));
                if !front.is_empty() && !others.is_empty() {
                    let lead: Vec<EntityId> = front.iter().map(|u| u.id).collect();
                    self.order(&lead, GameCommand::Move { unit_ids: lead.clone(), target: place.at });
                    self.close_up(&others, center(front.iter().map(|u| u.at)).unwrap_or(from), 3.0);
                    self.walk_behind(&others, &lead);
                    return Ok(Did { place: Some(place), ..done(Deed::Go) });
                }
                let command = if *spot == Spot::Ahead { fight_to(place.at) } else { go(place.at) };
                self.order(&ids, command);
                let deed = if *spot == Spot::Aside { Deed::Retreat } else { Deed::Go };
                Ok(Did { place: Some(place), ..done(deed) })
            }
            Act::Retreat => {
                let place = self.home(from, &walk)?;
                self.order(&ids, go(place.at));
                Ok(Did { place: Some(place), ..done(Deed::Retreat) })
            }
            Act::Hold => {
                self.order(&ids, GameCommand::HoldPosition { unit_ids: ids.clone() });
                self.out.rings.push(from);
                Ok(done(Deed::Hold))
            }
            Act::Stop => {
                self.order(&ids, GameCommand::Stop { unit_ids: ids.clone() });
                self.out.rings.push(from);
                Ok(done(Deed::Stop))
            }
            Act::Guard(spot) => {
                let place = self.spot(spot, from, &walk, true)?;
                // Nobody is told to hold: they would stand beside the hut and watch
                // it being eaten. Idle ones go for who comes near, and come back.
                self.order(&ids, fight_to(place.at));
                Ok(Did { place: Some(place), ..done(Deed::Guard) })
            }
            Act::Spread => {
                for (unit, at) in scattered(&crowd, from, &walk) {
                    self.order(&[unit], GameCommand::Move { unit_ids: vec![unit], target: at });
                }
                self.out.rings.push(from);
                Ok(done(Deed::Spread))
            }
            Act::Regroup(spot) => {
                let place = match spot {
                    Some(spot) => self.spot(spot, from, &walk, false)?,
                    None => match self.me().filter(|me| ids.contains(&me.id)) {
                        Some(me) => Where { at: walk.nearest_to(me.at), name: self.name(&[me]).name, wet: false },
                        None => Where { at: from, name: "the middle of the pack".into(), wet: false },
                    },
                };
                self.order(&ids, go(place.at));
                Ok(Did { place: Some(place), ..done(Deed::Regroup) })
            }
            Act::Scout(spot) => {
                let place = match spot {
                    Some(spot) => self.spot(spot, from, &walk, false)?,
                    None => {
                        let foes = &self.field.foes;
                        let unseen = foes.iter().filter(|u| !u.seen).min_by_key(|u| dist2(u.at, from));
                        let at = unseen.map_or(self.field.middle(), |u| u.at);
                        let side = Side::of(from, at).unwrap_or(Side::East);
                        Where { at: walk.nearest_to(at), name: side.word().into(), wet: false }
                    }
                };
                // Eyes stop where they see it, and not among them.
                let ahead = |u: &&Unit| dist(u.at, place.at) < 6.0;
                let away = dist(from, place.at);
                let theirs = self.field.houses.iter().any(|h| !h.mine && dist(h.at, place.at) < 6.0);
                let short = if (theirs || self.field.foes.iter().any(|u| ahead(&u))) && away > EYES {
                    let t = (away - EYES) / away;
                    let on = |a: i32, b: i32| a + ((b - a) as f32 * t) as i32;
                    walk.nearest_to(GridPos::new(on(from.x, place.at.x), on(from.y, place.at.y)))
                } else {
                    place.at
                };
                self.order(&ids, go(short));
                let base = self.field.my_base().map(|_| self.home(from, &walk)).transpose()?;
                let look = duties::Look {
                    at: place.at,
                    name: place.name.clone(),
                    home: base.map_or(from, |b| b.at),
                    units: Vec::new(),
                    houses: Vec::new(),
                    sent: crowd.len(),
                    health: crowd.iter().map(|u| u.hp).sum(),
                    done: false,
                };
                self.out.duties.push(Duty { who: ids, job: Job::Look(look) });
                Ok(Did { place: Some(place), ..done(Deed::Scout) })
            }
            Act::Sneak(to) => {
                // To the arrow, and where there is none only among the trees.
                let (goal, woods) = (Spot::at(PlaceWord::Goal), Spot::at(PlaceWord::Woods));
                let to = to.as_ref().unwrap_or(if self.field.goal.is_some() { &goal } else { &woods });
                let place = self.spot(to, from, &walk, false)?;
                let way = quiet_way(self.field, from, place.at);
                self.order(&ids, go(way[0]));
                for leg in way.windows(2) {
                    let gate = Gate::Settled { who: ids.clone(), at: Some(leg[0]) };
                    let act = Act::Go(Some(Spot::Tile(leg[1])));
                    let clause = Clause { who: None, act, when: None, after: false, always: false };
                    self.out.duties.push(Duty { who: ids.clone(), job: Job::Then { gate, clause } });
                }
                Ok(Did { place: Some(place), ..done(Deed::Sneak) })
            }
            Act::Rest => {
                self.order(&ids, GameCommand::Stop { unit_ids: ids.clone() });
                self.out.rings.push(from);
                Ok(done(Deed::Rest))
            }
            Act::Lead => self.lead(&crowd, from, &walk),
            Act::Tell => {
                let seen: Vec<UnitKind> = self.field.seen_foes().map(|u| u.kind).collect();
                let whom = super::answer::join(&duties::count_kinds(&seen, 4));
                let whom = if seen.is_empty() { None } else { Some(whom) };
                Ok(Did { whom, foes: seen.len(), ..done(Deed::Tell) })
            }
            Act::Strike { at, from: ways } => self.strike(vec![(crowd, ways.clone())], at.as_ref()),
            Act::Patrol(spot) => {
                let place = match spot {
                    Some(spot) => self.spot(spot, from, &walk, false)?,
                    None => {
                        let side = self.nearest_foe_spot().and_then(|f| Side::of(from, f)).unwrap_or(Side::East);
                        Where { at: walk.toward(side.turned(2), 8.0), name: "up and down".into(), wet: false }
                    }
                };
                self.order(&ids, fight_to(place.at));
                self.out.duties.push(Duty { who: ids, job: Job::Patrol { ends: [from, place.at], to: 1 } });
                Ok(Did { place: Some(place), ..done(Deed::Patrol) })
            }
            Act::Cross(spot) => {
                let crosses = |p: &&Place| {
                    matches!(p.kind, PlaceKind::Bridge | PlaceKind::Ford)
                        || p.called.iter().any(|c| c.contains("bridge") || c.contains("ford"))
                };
                let said = match spot {
                    Some(Spot::Named(i)) => self.field.places.get(*i),
                    _ => None,
                };
                // "Cross the clearing" has no bridge: it is a way to go.
                if let Some(place) = said.filter(|p| !crosses(p) && !p.kind.is_water()) {
                    let there = self.stand_at(place, &walk, false);
                    self.order(&ids, go(there.at));
                    return Ok(Did { place: Some(there), ..done(Deed::Go) });
                }
                let nearest = || {
                    let steps = |p: &&Place| walk.steps_to(walk.nearest_to(p.center)).unwrap_or(u32::MAX);
                    self.field.places.iter().filter(crosses).min_by_key(steps)
                };
                let bridge = said.filter(crosses).or_else(nearest).ok_or(Cannot::NoBridge)?;
                // The other bank lies as far behind the bridge as this one
                // lies in front of it.
                let deep = |t: GridPos| self.field.map.get(t).is_some_and(|t| t.terrain.is_water());
                let along_x = (1..=8).any(|i| {
                    self.field.map.get(GridPos::new(bridge.center.x, bridge.center.y + i)).is_some_and(|t| t.terrain == TerrainType::Water)
                });
                let dir = if along_x { (bridge.center.x - from.x).signum() } else { (bridge.center.y - from.y).signum() };
                let dir = if dir == 0 { 1 } else { dir };
                let step = |i: i32| {
                    if along_x {
                        GridPos::new(bridge.center.x + dir * i, bridge.center.y)
                    } else {
                        GridPos::new(bridge.center.x, bridge.center.y + dir * i)
                    }
                };
                let dry = (1..12).find(|i| !deep(step(*i)) && !bridge.tiles.contains(&step(*i))).unwrap_or(4);
                let at = walk.nearest_to(step(dry + 2));
                self.order(&ids, fight_to(at));
                Ok(Did { place: Some(Where { at, name: bridge.name.clone(), wet: true }), ..done(Deed::Cross) })
            }
            Act::Hide(Some(spot)) => {
                let place = self.spot(spot, from, &walk, false)?;
                self.order(&ids, go(place.at));
                Ok(Did { place: Some(place), ..done(Deed::Hide) })
            }
            Act::Hide(None) => {
                let cover: Vec<&Place> = self
                    .field
                    .places
                    .iter()
                    .filter(|p| matches!(p.kind, PlaceKind::Woods | PlaceKind::Ruins))
                    .collect();
                let steps = |p: &&&Place| walk.nearest_of(&p.tiles).and_then(|t| walk.steps_to(t)).unwrap_or(u32::MAX);
                let place = cover.iter().min_by_key(steps).ok_or(Cannot::NoSuchPlace { asked: "hiding place".into() })?;
                let place = self.stand_at(place, &walk, false);
                self.order(&ids, go(place.at));
                Ok(Did { place: Some(place), ..done(Deed::Hide) })
            }
            Act::Ability { id, at, spot } if aim_of(*id) != Aim::Here => {
                self.trick(*id, at.as_ref(), spot.as_ref(), &crowd, from, clause.who.as_ref())
            }
            Act::Ability { id, at, .. } => self.ability(*id, at.as_ref(), &crowd, from, clause.who.is_some()),
            Act::Select => {
                self.out.commands.push(GameCommand::Deselect);
                self.out.commands.push(GameCommand::Select { unit_ids: ids });
                Ok(done(Deed::Select))
            }
            Act::SetGroup(n) => {
                let n = (*n).min(9);
                self.out.commands.push(GameCommand::SetControlGroup { group: n as u8, unit_ids: ids });
                Ok(Did { whom: Some(number_word(n)), ..done(Deed::SetGroup) })
            }
            Act::Forget => {
                self.out.forget = Some(ids.clone());
                self.order(&ids, GameCommand::Stop { unit_ids: ids.clone() });
                Ok(done(Deed::Forget))
            }
            Act::Heal => {
                let hurt: Vec<&Unit> = crowd.iter().copied().filter(|u| u.is_hurt()).collect();
                if hurt.is_empty() {
                    return Err(Cannot::NoDoctor);
                }
                let named = self.name(&hurt);
                // Who is left alone gets well where he stands.
                let bitten = |u: &&Unit| self.field.seen_foes().any(|foe| dist(foe.at, u.at) < 10.0);
                if !hurt.iter().any(bitten) {
                    self.order(&named.ids, GameCommand::Stop { unit_ids: named.ids.clone() });
                    self.out.rings.push(middle_unit(&hurt));
                    return Ok(Did::new(Deed::Rest, named));
                }
                let place = self.home(middle_unit(&hurt), &walk)?;
                self.order(&named.ids, GameCommand::Move { unit_ids: named.ids.clone(), target: place.at });
                Ok(Did { place: Some(place), ..Did::new(Deed::Heal, named) })
            }
            _ => Err(Cannot::NobodyThere),
        }
    }

    /// "Chonks in front": a few steps ahead of the others, and ahead of them on
    /// the way they are on, and on every way after that.
    fn lead(&mut self, front: &[&'a Unit], from: GridPos, walk: &Walk) -> Result<Did, Cannot> {
        /// The front walks this many tiles ahead.
        const AHEAD: f32 = 3.0;
        let who = self.name(front);
        let others: Vec<&Unit> = self.field.mine.iter().filter(|u| !u.is_worker() && !who.ids.contains(&u.id)).collect();
        let Some(middle) = center(others.iter().map(|u| u.at)) else {
            return Err(Cannot::NobodyThere);
        };
        let marches = others.iter().filter(|u| u.busy).count() * 2 > others.len();
        let goal = self.memory.place.as_ref().filter(|_| marches).map(|p| p.at);
        if let Some(goal) = goal {
            let ids = who.ids.clone();
            self.order(&ids, GameCommand::AttackMove { unit_ids: ids.clone(), target: walk.nearest_to(goal) });
            self.walk_behind(&others, &ids);
        } else {
            let to = self.nearest_foe_spot().or(self.field.goal).unwrap_or(self.field.middle());
            let away = dist(middle, to).max(1.0);
            let step = |a: i32, b: i32| a + ((b - a) as f32 * AHEAD / away).round() as i32;
            let at = walk.nearest_to(GridPos::new(step(middle.x, to.x), step(middle.y, to.y)));
            let ids = who.ids.clone();
            self.order(&ids, GameCommand::Move { unit_ids: ids.clone(), target: at });
        }
        self.out.rings.push(from);
        self.out.front = Some(who.ids.clone());
        Ok(Did::new(Deed::Lead, who))
    }

    /// Behind those, wherever they go.
    fn walk_behind(&mut self, others: &[&Unit], front: &[EntityId]) {
        let ids: Vec<EntityId> = others.iter().map(|u| u.id).collect();
        self.out.ordered.extend(&ids);
        self.out.duties.push(Duty { who: ids, job: Job::Follow { leader: front.to_vec() } });
    }

    /// Everything in a sentence that is one attack: each clause is a group, and
    /// who is named later is not with those who were named before.
    fn joint_strike(&mut self, parts: &[&Clause]) -> Result<Did, Cannot> {
        let mut groups: Vec<(Vec<&Unit>, Vec<Way>)> = Vec::new();
        let mut at = None;
        for clause in parts {
            let (ways, spot) = match &clause.act {
                Act::Strike { at, from } => (from.clone(), at.clone()),
                Act::Take(spot) => (vec![Way::Front], Some(spot.clone())),
                Act::Attack(target) => {
                    let one = target.prey != Prey::Any || !target.quals.is_empty();
                    (vec![Way::Front], one.then(|| Spot::Foes(target.clone())))
                }
                _ => continue,
            };
            let told: Vec<EntityId> = groups.iter().flat_map(|(g, _)| g.iter().map(|u| u.id)).collect();
            let rest = clause.who.as_ref().is_some_and(|w| w.parts.iter().any(|p| p.head == Head::Rest));
            let units: Vec<&Unit> = if rest {
                self.field.mine.iter().filter(|u| !u.is_worker() && !told.contains(&u.id)).collect()
            } else {
                self.crowd(clause.who.as_ref(), None)?
            };
            // "Half from the front, half from behind" are two halves.
            let half = clause.who.as_ref().is_some_and(|w| w.parts.iter().all(|p| p.count == Some(Count::Half)));
            let others: Vec<&Unit> =
                self.field.mine.iter().filter(|u| !u.is_worker() && !told.contains(&u.id)).collect();
            let same = half && !others.is_empty() && units.iter().all(|u| told.contains(&u.id));
            let units = if same { others } else { units };
            for (group, _) in &mut groups {
                group.retain(|u| !units.iter().any(|m| m.id == u.id));
            }
            at = at.or(spot);
            groups.push((units, ways));
        }
        groups.retain(|(units, _)| !units.is_empty());
        if groups.is_empty() {
            return Err(Cannot::NobodyThere);
        }
        self.strike(groups, at.as_ref())
    }

    /// Each group goes round to its side, and they strike together. Who has
    /// several sides is shared out among them.
    fn strike(&mut self, groups: Vec<(Vec<&'a Unit>, Vec<Way>)>, at: Option<&Spot>) -> Result<Did, Cannot> {
        let all: Vec<&Unit> = groups.iter().flat_map(|(units, _)| units.iter().copied()).collect();
        let from = middle_unit(&all);
        let walk = self.field.walk_from(from);
        let any = Target { prey: Prey::Any, quals: vec![], side: None, all: false };
        let (goal, whom, blind) = match at {
            Some(Spot::Foes(target)) => {
                let foe = self.foe(target, from)?;
                (foe.at, self.foe_name(target, foe), !foe.seen)
            }
            Some(spot) => {
                let place = self.spot(spot, from, &walk, false)?;
                (place.at, place.name, false)
            }
            // Who is in sight, or else where they live.
            None => match (self.foe(&any, from), self.field.their_base()) {
                (Ok(foe), _) if foe.seen => (foe.at, self.foe_name(&any, foe), false),
                (_, Some(base)) => (base.at, "their base".into(), false),
                (Ok(foe), None) => (foe.at, "them".into(), true),
                (Err(no), None) => return Err(no),
            },
        };
        let goal = walk.nearest_to(goal);
        let ground = Ground::around(goal, self.field);
        let mut asked: Vec<(Vec<&Unit>, Way)> = Vec::new();
        for (units, ways) in groups {
            let ways = if ways.contains(&Way::Round) { all_round(units.len()) } else { ways };
            let ways = if ways.is_empty() { vec![Way::Front] } else { ways };
            let ways: Vec<Way> = ways.into_iter().take(units.len()).collect();
            asked.extend(share(&units, ways.len()).into_iter().zip(ways));
        }
        let (mut ways, mut shut) = (Vec::<Group>::new(), Vec::new());
        let mut open: Vec<(f32, f32)> = Vec::new();
        let front = ground.direction(Way::Front, from);
        let dot = |a: (f32, f32), b: (f32, f32)| a.0 * b.0 + a.1 * b.1;
        // First those who get what was asked for, and then the others take the
        // next best side where nobody is yet.
        let (found, lost): (Vec<_>, Vec<_>) = asked
            .into_iter()
            .map(|(units, way)| {
                let side = ground.direction(way, from);
                (ground.way_round(middle_unit(&units), side), units, side, way)
            })
            .partition(|(round, ..)| round.is_some());
        for (round, units, wanted, way) in found.into_iter().chain(lost) {
            let others = || {
                let mut sides = Side::ALL.map(|side| ground.direction(Way::From(side), from));
                sides.sort_by(|a, b| dot(*b, wanted).total_cmp(&dot(*a, wanted)));
                let free = |side: &(f32, f32)| {
                    open.iter().all(|o| dot(*o, *side) < 0.6) && (way == Way::Front || dot(front, *side) < 0.6)
                };
                sides.into_iter().filter(free).find_map(|side| Some((ground.way_round(middle_unit(&units), side)?, side)))
            };
            let instead = round.is_none();
            let Some((round, side)) = round.map(|round| (round, wanted)).or_else(others) else {
                // Nothing left: with the smallest group.
                if let Some(group) = ways.iter_mut().min_by_key(|g| g.who.len()) {
                    group.who.extend(units.iter().map(|u| u.id));
                }
                shut.push((ground.side_to(wanted).word(), None));
                continue;
            };
            let name = ground.side_of(round[round.len() - 1]).word();
            if instead {
                shut.push((ground.side_to(wanted).word(), Some(name)));
            }
            open.push(side);
            let ids = units.iter().map(|u| u.id);
            match ways.iter_mut().find(|g| g.from == format!("the {name}")) {
                Some(group) => group.who.extend(ids),
                None => ways.push(Group { who: ids.collect(), way: round, from: format!("the {name}"), stopped: false }),
            }
        }
        let who = self.name(&all);
        let ids = who.ids.clone();
        let but = shut.first().map(|(side, instead)| match instead {
            Some(other) => format!("No way in from the {side}, so it's the {other}."),
            None => format!("No way in from the {side}. Rock, water or teeth."),
        });
        if ways.is_empty() {
            self.order(&ids, GameCommand::AttackMove { unit_ids: ids.clone(), target: goal });
            self.out.fired_up.extend(&ids);
            let side = Side::of(from, goal).unwrap_or(Side::East).word();
            let place = Where { at: goal, name: side.into(), wet: false };
            return Ok(Did { whom: Some(whom), place: Some(place), blind, but, ..Did::new(Deed::Attack, who) });
        }
        let strike = Strike::new(goal, ways);
        for go in strike.set_out() {
            let ids = go.unit_ids().cloned().unwrap_or_default();
            self.order(&ids, go);
        }
        let names: Vec<String> = match &strike.groups[..] {
            [one] => vec![one.from.trim_start_matches("the ").to_string()],
            many => many.iter().map(|g| format!("{} from {}", number_word(g.who.len()), g.from)).collect(),
        };
        let deed = if strike.groups.len() > 1 { Deed::Strike } else { Deed::Flank };
        let place = Where { at: goal, name: super::answer::join(&names), wet: false };
        self.out.duties.push(Duty { who: ids, job: Job::Strike(strike) });
        Ok(Did { whom: Some(whom), place: Some(place), blind, but, ..Did::new(deed, who) })
    }

    fn ability(
        &mut self,
        id: AbilityId,
        at: Option<&Target>,
        crowd: &[&Unit],
        from: GridPos,
        named: bool,
    ) -> Result<Did, Cannot> {
        let what = words_of_name(&format!("{id:?}")).replace(" ability", "");
        let everyone: Vec<&Unit> = self.field.mine.iter().collect();
        let pool = if named { crowd } else { &everyone[..] };
        let able: Vec<(&Unit, u8, bool)> = pool
            .iter()
            .filter_map(|u| u.abilities.iter().find(|a| a.1 == id).map(|a| (*u, a.0, a.2)))
            .collect();
        if able.is_empty() {
            return Err(Cannot::NobodyCan { what, takes: None });
        }
        let ready: Vec<(&Unit, u8)> = able.iter().filter(|a| a.2).map(|a| (a.0, a.1)).collect();
        if ready.is_empty() {
            return Err(Cannot::NotReady { what });
        }
        let ranged = ability_def(id).range > cc_core::math::Fixed::ZERO;
        let foe = match at {
            Some(target) => Some(self.foe(target, from)?),
            None if ranged => self.foe(&Target { prey: Prey::Any, quals: vec![], side: None, all: false }, from).ok(),
            None => None,
        };
        for (unit, slot) in &ready {
            let target = match foe {
                Some(foe) if ranged => AbilityTarget::Entity(foe.id),
                _ => AbilityTarget::SelfCast,
            };
            self.out.commands.push(GameCommand::ActivateAbility { unit_id: unit.id, slot: *slot, target });
        }
        let units: Vec<&Unit> = ready.iter().map(|r| r.0).collect();
        let who = self.name(&units);
        self.out.rings.push(middle_unit(&units));
        Ok(Did { whom: Some(what), ..Did::new(Deed::Ability, who) })
    }

    /// A trick that wants a place or an enemy. One does it, the nearest who is
    /// ready; all of them where many melons or screams help, or when more were
    /// named: "both nuisances, hairball the bridge".
    fn trick(
        &mut self,
        id: AbilityId,
        at: Option<&Target>,
        spot: Option<&Spot>,
        crowd: &[&Unit],
        from: GridPos,
        who: Option<&Who>,
    ) -> Result<Did, Cannot> {
        let what = words_of_name(&format!("{id:?}"));
        let able = |units: &[&'a Unit]| -> Vec<(&'a Unit, u8, bool)> {
            units.iter().filter_map(|u| u.abilities.iter().find(|a| a.1 == id).map(|a| (*u, a.0, a.2))).collect()
        };
        let everyone: Vec<&'a Unit> = self.field.mine.iter().collect();
        let told: Vec<&'a Unit> = everyone.iter().copied().filter(|u| crowd.iter().any(|c| c.id == u.id)).collect();
        // Who listens comes first, and then whoever can: "everybody" is no list of names.
        let mut can = able(&told);
        let named = who.is_some_and(|w| w.parts.iter().all(|p| matches!(p.head, Head::Kind(_) | Head::Hero(_))));
        if !named && !can.iter().any(|c| c.2) {
            can = able(&everyone);
        }
        if can.is_empty() {
            let whose = TRICKSTERS.iter().find(|kind| unit_abilities(**kind).contains(&id)).map(|kind| unit_word(*kind));
            return Err(match whose {
                Some(whose) if !able(&everyone).is_empty() => Cannot::NotTheirTrick { what, whose },
                takes => Cannot::NobodyCan { what, takes },
            });
        }
        let mut ready: Vec<(&Unit, u8)> = can.iter().filter(|a| a.2).map(|a| (a.0, a.1)).collect();
        if ready.is_empty() {
            return Err(Cannot::NotReady { what });
        }
        let gpu = self.purse().gpu;
        let price = ability_def(id).gpu_cost;
        let paid = if price == 0 { usize::MAX } else { (gpu / price) as usize };
        if paid == 0 {
            return Err(Cannot::Lacks { what: article(&what), lack: Lack::Gpu { needs: price, have: gpu } });
        }
        let any = Target { prey: Prey::Any, quals: vec![], side: None, all: false };
        let foe_there = spot.is_none() || matches!(spot, Some(Spot::Foes(_)));
        let (target, goal, whom, place) = if aim_of(id) == Aim::Foe {
            // "Hack one of them": the one it is worth it for.
            let big = Target { quals: vec![Quality::Big], ..any };
            let target = at.unwrap_or(&big);
            let foe = self.foe(target, from)?;
            (AbilityTarget::Entity(foe.id), foe.at, Some(self.foe_name(target, foe)), None)
        } else {
            let walk = self.field.walk_from(from);
            let place = match (spot, at) {
                (Some(spot), _) => self.spot(spot, from, &walk, false)?,
                (None, Some(target)) => self.spot(&Spot::Foes(target.clone()), from, &walk, false)?,
                // One buries it where one stands.
                (None, None) if id == AbilityId::BoobyTrap => {
                    Where { at: ready[0].0.at, name: "here".into(), wet: false }
                }
                (None, None) => {
                    let foe = self.foe(&any, from)?;
                    // Fur belongs between us and them.
                    let halfway = GridPos::new((from.x + foe.at.x) / 2, (from.y + foe.at.y) / 2);
                    let (at, name) = match id {
                        AbilityId::Hairball => (halfway, format!("between us and the {}", foe.word())),
                        _ => (foe.at, self.foe_name(&any, foe)),
                    };
                    Where { at, name, wet: false }
                }
            };
            let on_foe = foe_there && place.name != "here" && !place.name.starts_with("between");
            (AbilityTarget::Position(place.at), place.at, on_foe.then(|| place.name.clone()), Some(place))
        };
        ready.sort_by_key(|(u, _)| (dist2(u.at, goal), u.id.0));
        let many = named && told.len() > 1 && aim_of(id) == Aim::Spot;
        let together = many || matches!(id, AbilityId::FruitDrop | AbilityId::SonicBarrage);
        ready.truncate(if together { paid } else { 1 });
        for (unit, slot) in &ready {
            self.out.commands.push(GameCommand::ActivateAbility { unit_id: unit.id, slot: *slot, target });
        }
        self.spend(0, price * ready.len() as u32, 0);
        let units: Vec<&Unit> = ready.iter().map(|r| r.0).collect();
        self.out.rings.push(goal);
        Ok(Did { whom, place, ..Did::new(Deed::Trick(id), self.name(&units)) })
    }

    fn gather(&mut self, who: Option<&Who>, goods: Goods, near: Option<&Spot>) -> Result<Did, Cannot> {
        if goods == Goods::Glitter {
            return self.pick_up_glitter(who, near);
        }
        // "Two cats fetch berries": two of those who can.
        let plain = |w: &&Who| {
            let head = |h: &Head| matches!(h, Head::Animal(_) | Head::Anybody | Head::Everyone | Head::Listeners);
            w.except.is_empty() && w.parts.iter().all(|p| head(&p.head) && p.quals.iter().all(|q| *q == Quality::Idle))
        };
        let workers;
        let who = match who.filter(plain) {
            Some(w) => {
                let as_workers = |p: &Part| Part { head: Head::Workers, quals: Vec::new(), ..p.clone() };
                workers = Who { parts: w.parts.iter().map(as_workers).collect(), except: Vec::new() };
                Some(&workers)
            }
            None => who,
        };
        let asked = match who {
            Some(who) => self.crowd(Some(who), None)?,
            None => self.field.mine.iter().filter(|u| u.is_worker()).collect(),
        };
        let mut workers: Vec<&Unit> = asked.iter().copied().filter(|u| u.is_worker()).collect();
        // Who builds a tower goes on building it.
        if workers.iter().any(|u| !u.builds) {
            workers.retain(|u| !u.builds);
        }
        if workers.is_empty() {
            return Err(if who.is_some() && !asked.is_empty() {
                Cannot::NotTheirJob { who: self.name(&asked).name }
            } else {
                Cannot::NoWorkers
            });
        }
        let mut from = middle_unit(&workers);
        if let Some(spot) = near {
            let walk = self.field.walk_from(from);
            from = self.spot(spot, from, &walk, false)?.at;
        }
        // "Gather at the second pond" is what lies there, and not what we need most.
        let there = |d: &&super::field::Deposit| goods == Goods::Any && near.is_some() && dist2(d.at, from) <= 49;
        let deposit = match self.field.deposits.iter().filter(there).min_by_key(|d| dist2(d.at, from)) {
            Some(deposit) => deposit,
            None => self.deposit(goods, from)?,
        };
        let who = self.name(&workers);
        let ids = who.ids.clone();
        self.order(&ids, GameCommand::GatherResource { unit_ids: ids.clone(), deposit: deposit.id });
        let what = match (goods, deposit.berries) {
            (Goods::Berries, true) => "berries",
            (Goods::Fish, false) => "fish",
            _ => goods_word(deposit.what),
        };
        Ok(Did { whom: Some(what.into()), ..Did::new(Deed::Gather, who) })
    }

    /// Is it a place with food, and do only workers go there?
    fn feeds(&self, who: Option<&Who>, spot: &Spot) -> bool {
        let Ok(crowd) = self.crowd(who, None) else { return false };
        if crowd.iter().any(|u| !u.is_worker()) || crowd.iter().all(|u| u.busy && u.fights) {
            return false;
        }
        let from = middle_unit(&crowd);
        let food = || self.field.deposits.iter().filter(|d| d.what == ResourceType::Food);
        self.spot(spot, from, &self.field.walk_from(from), false).is_ok_and(|at| food().any(|d| dist2(d.at, at.at) <= 9))
    }

    /// The bags that lie together, one after the other: magpies only, the
    /// others would be dazed.
    fn pick_up_glitter(&mut self, who: Option<&Who>, near: Option<&Spot>) -> Result<Did, Cannot> {
        /// Tiles between bags of one lot.
        const LOT: i32 = 10;
        let asked = match who {
            Some(who) => self.crowd(Some(who), None)?,
            None => self.field.mine.iter().collect(),
        };
        let magpies: Vec<&Unit> = asked.iter().copied().filter(|u| u.is_magpie()).collect();
        if magpies.is_empty() {
            return Err(Cannot::OnlyMagpies);
        }
        let mut from = middle_unit(&magpies);
        if let Some(spot) = near {
            let walk = self.field.walk_from(from);
            from = self.spot(spot, from, &walk, false)?.at;
        }
        let first = self.field.glitter.iter().copied().min_by_key(|g| dist2(*g, from));
        let first = first.ok_or(Cannot::NothingToGather { what: "any glitter".into() })?;
        let lot: Vec<GridPos> = self.field.glitter.iter().copied().filter(|g| dist2(*g, first) <= LOT * LOT).collect();
        let who = self.name(&magpies);
        self.out.rings.push(first);
        self.out.ordered.extend(&who.ids);
        self.out.commands.extend(super::duties::to_the_next_bag(&magpies, &lot, self.field));
        self.out.duties.push(Duty { who: who.ids.clone(), job: Job::PickUp { lot } });
        Ok(Did { whom: Some("the glitter".into()), ..Did::new(Deed::Gather, who) })
    }

    /// What is left after the orders before this one.
    fn purse(&self) -> Purse {
        let (have, spent) = (self.field.purse, self.out.spent);
        Purse {
            food: have.food.saturating_sub(spent.food),
            gpu: have.gpu.saturating_sub(spent.gpu),
            supply: have.supply + spent.supply,
            cap: have.cap,
        }
    }

    fn spend(&mut self, food: u32, gpu: u32, supply: u32) {
        self.out.spent.food += food;
        self.out.spent.gpu += gpu;
        self.out.spent.supply += supply;
    }

    fn build(&mut self, house: House, count: usize, near: Option<&Spot>) -> Result<Did, Cannot> {
        if !self.field.can_build {
            return Err(Cannot::NoBuildingHere);
        }
        let kind = my_building(house, self.field.faction);
        let what = building_name(kind);
        let mut workers: Vec<&Unit> = self.field.mine.iter().filter(|u| u.is_worker()).collect();
        if workers.is_empty() {
            return Err(Cannot::NoWorkers);
        }
        // The one who builds the barracks does not build the tower as well.
        if workers.iter().any(|u| !self.out.ordered.contains(&u.id)) {
            workers.retain(|u| !self.out.ordered.contains(&u.id));
        }
        let stats = building_stats(kind);
        let purse = self.purse();
        self.out.price = (stats.food_cost, stats.gpu_cost);
        let (mut food, mut gpu) = (purse.food, purse.gpu);
        let base = self.field.my_base().map(|b| b.at).unwrap_or(workers[0].at);
        let walk = self.field.walk_from(middle_unit(&workers));
        self.builds = true;
        let crossing = |w: &Where| {
            let way = |p: &&Place| matches!(p.kind, PlaceKind::Bridge | PlaceKind::Ford | PlaceKind::Ramp);
            self.field.places.iter().filter(way).any(|p| p.tiles.iter().any(|t| dist2(*t, w.at) <= 2))
        };
        let mut but = None;
        let wish = match near {
            // A tower in the middle of the ford is in our own way.
            Some(spot) => match self.spot(spot, base, &walk, false) {
                Ok(there) if crossing(&there) && matches!(spot, Spot::Place { .. } | Spot::Named(_)) => {
                    self.beside(Beside::Near, spot, base, &walk)?
                }
                Ok(there) => there,
                // "Next to the nest", where there is no nest yet.
                Err(Cannot::NoSuchPlace { asked }) if matches!(spot, Spot::House { .. }) => {
                    but = Some(format!("There's no {asked} yet, so it goes next to the house."));
                    Where { at: walk.nearest_to(base), name: "home".into(), wet: false }
                }
                Err(no) => return Err(no),
            },
            // Who talks points with the mouse; who types has it on the line. And what had to wait
            // is built at home, wherever the player looks by then.
            None => {
                let talks = self.listening == Listening::All && !self.later;
                let at = self.field.here.filter(|_| talks).unwrap_or(base);
                Where { at: walk.nearest_to(at), name: "home".into(), wet: false }
            }
        };
        let planned = self.out.commands.iter().filter_map(|c| match c {
            GameCommand::Build { position, .. } => Some(*position),
            _ => None,
        });
        let mut taken: Vec<GridPos> = self
            .field
            .houses
            .iter()
            .map(|h| h.at)
            .chain(planned)
            .collect();
        let ponds: Vec<GridPos> = self.field.deposits.iter().map(|d| d.at).collect();
        let mut builders = Vec::new();
        let mut lack = None;
        for _ in 0..count {
            if food < stats.food_cost {
                lack = Some(Lack::Food { needs: stats.food_cost, have: food });
                break;
            }
            if gpu < stats.gpu_cost {
                lack = Some(Lack::Gpu { needs: stats.gpu_cost, have: gpu });
                break;
            }
            let Some(site) = building_site(wish.at, &taken, &ponds, &walk) else {
                return Err(Cannot::NoRoom);
            };
            // Who is off to build another house already stays at it.
            workers.sort_by_key(|u| (u.builds, u.busy, dist2(u.at, site)));
            let Some(builder) = workers.iter().position(|_| true).map(|i| workers.remove(i)) else {
                lack = Some(Lack::Workers);
                break;
            };
            (food, gpu) = (food - stats.food_cost, gpu - stats.gpu_cost);
            self.spend(stats.food_cost, stats.gpu_cost, 0);
            taken.push(site);
            self.order(&[builder.id], GameCommand::Build { builder: builder.id, building_kind: kind, position: site });
            builders.push(builder);
        }
        if builders.is_empty() {
            return Err(Cannot::Lacks { what, lack: lack.unwrap_or(Lack::Workers) });
        }
        let made = builders.len();
        let name = if made > 1 { format!("{} {}", number_word(made), plural(&what)) } else { article(&what) };
        Ok(Did {
            whom: Some(name),
            place: Some(wish),
            short: lack.map(|l| (count, made, l)),
            but,
            ..Did::new(Deed::Build, self.name(&builders))
        })
    }

    /// Whoever trains in a house that does not stand yet is trained as soon as
    /// it does: nobody wants to say it again then.
    fn when_it_stands(&mut self, clause: &Clause, kind: Option<UnitKind>, count: usize, scout: bool) -> Option<Did> {
        let map = faction_map(self.field.faction);
        let any = count == 0 || scout;
        let trains = |house: BuildingKind| {
            let can = building_stats(house).can_produce;
            kind.map_or(any && house == map.barracks, |k| can.iter().any(|c| unit_name_matches(k, *c)))
        };
        let house = buildings_of(&map).into_iter().map(|(_, house)| house).find(|house| trains(*house))?;
        let mine = || self.field.houses.iter().filter(|h| h.mine && trains(h.kind));
        let works = self.field.can_build && self.field.mine.iter().any(Unit::is_worker);
        if mine().any(|h| h.ready) || !works || self.fixed.is_some() {
            return None;
        }
        if let Some(allowed) = &self.field.trainable
            && !kind.is_none_or(|k| allowed.contains(&k))
        {
            return None;
        }
        let ordered = self.out.commands.iter().any(|c| matches!(c, GameCommand::Build { building_kind, .. } if *building_kind == house));
        let comes = ordered || mine().next().is_some() || self.field.plans.contains(&house);
        let name = building_name(house);
        let but = (!comes).then(|| format!("Try \"build a {name}\"."));
        let whom = match (kind, count) {
            (None, _) => "an army".into(),
            (Some(k), n) if clause.always || n != 1 => {
                let many = plural(unit_word(k));
                if clause.always { many } else { format!("{} {many}", number_word(n)) }
            }
            (Some(k), _) => article(unit_word(k)),
        };
        let deed = if clause.always || count == 0 { Deed::KeepTraining } else { Deed::Train };
        let gate = Gate::Stands(house);
        let until = Some(gate.words(self.field));
        let rest = Clause { who: None, when: None, after: false, ..clause.clone() };
        self.out.duties.push(Duty { who: Vec::new(), job: Job::Then { gate, clause: rest } });
        Some(Did { whom: Some(whom), until, but, ..Did::new(deed, Named::default()) })
    }

    fn train(
        &mut self,
        kind: Option<UnitKind>,
        scout: bool,
        count: usize,
        always: bool,
        up_to: Option<UpTo>,
    ) -> Result<Did, Cannot> {
        let field = self.field;
        let makers = || field.houses.iter().filter(|h| h.mine && h.ready);
        let allowed = |k: UnitKind| field.trainable.as_ref().is_none_or(|t| t.contains(&k));
        let makes = |k: UnitKind| makers().any(|h| building_stats(h.kind).can_produce.contains(&k));
        let can: Vec<UnitKind> = makers()
            .flat_map(|h| building_stats(h.kind).can_produce.iter().copied())
            .filter(|k| allowed(*k))
            .collect();
        if makers().next().is_none() {
            let what = kind.map_or("anyone".into(), |k| article(unit_word(k)));
            return Err(Cannot::NobodyTrains { what, can: Vec::new() });
        }
        let quickest = || {
            let fighters = can.iter().copied().filter(|k| !k.is_worker());
            fighters.max_by(|a, b| base_stats(*a).speed.cmp(&base_stats(*b).speed))
        };
        if kind.is_none() && count == 0 {
            return self.train_an_army(&can, up_to);
        }
        let kind = match kind {
            Some(kind) => {
                // "scrounger" names a unit in two armies.
                can.iter().copied().find(|k| unit_name_matches(kind, *k)).unwrap_or(kind)
            }
            None if scout => can.iter().copied().find(|k| is_scout(*k)).or_else(quickest).ok_or(Cannot::NobodyTrains {
                what: "a scout".into(),
                can: can.iter().map(|k| plural(unit_word(*k))).collect(),
            })?,
            // "More!": a fighter if we can, a worker if not.
            None => can
                .iter()
                .copied()
                .filter(|k| !k.is_worker())
                .find(|k| base_stats(*k).food_cost <= field.purse.food && base_stats(*k).gpu_cost <= field.purse.gpu)
                .or_else(|| can.first().copied())
                .ok_or(Cannot::NobodyTrains { what: "anyone".into(), can: Vec::new() })?,
        };
        let word = unit_word(kind);
        if !makes(kind) || !allowed(kind) {
            return Err(Cannot::NobodyTrains {
                what: article(word),
                can: can.iter().map(|k| plural(unit_word(*k))).collect(),
            });
        }
        let needs = match kind {
            UnitKind::Catnapper => Some(UpgradeType::SiegeTraining),
            UnitKind::MechCommander => Some(UpgradeType::MechPrototype),
            _ => None,
        };
        if let Some(needs) = needs.filter(|n| !field.done.contains(n)) {
            return Err(Cannot::NotYet { what: plural(word), needs: words_of_name(&format!("{needs:?}")) });
        }
        let stats = base_stats(kind);
        self.out.price = (stats.food_cost, stats.gpu_cost);
        let mut purse = self.purse();
        let mut queues: Vec<(usize, EntityId, GridPos)> = makers()
            .filter(|h| building_stats(h.kind).can_produce.contains(&kind))
            .map(|h| (h.queued, h.id, h.at))
            .collect();
        let mut made = 0;
        let mut lack = None;
        for _ in 0..count {
            lack = if purse.food < stats.food_cost {
                Some(Lack::Food { needs: stats.food_cost, have: purse.food })
            } else if purse.gpu < stats.gpu_cost {
                Some(Lack::Gpu { needs: stats.gpu_cost, have: purse.gpu })
            } else if purse.supply + stats.supply_cost > purse.cap {
                Some(Lack::Room { supply: purse.supply, cap: purse.cap })
            } else {
                None
            };
            if lack.is_some() {
                break;
            }
            purse.food -= stats.food_cost;
            purse.gpu -= stats.gpu_cost;
            purse.supply += stats.supply_cost;
            self.spend(stats.food_cost, stats.gpu_cost, stats.supply_cost);
            queues.sort_by_key(|q| q.0);
            queues[0].0 += 1;
            let (_, building, at) = queues[0];
            self.out.commands.push(GameCommand::TrainUnit { building, unit_kind: kind });
            if made == 0 {
                self.out.rings.push(at);
            }
            made += 1;
        }
        if always {
            self.out.duties.push(Duty { who: Vec::new(), job: Job::KeepTraining { kind, up_to } });
            let until = up_to.map(|u| format!("until we have {}", number_word(u.count)));
            return Ok(Did { whom: Some(plural(word)), until, ..Did::new(Deed::KeepTraining, Named::default()) });
        }
        if made == 0 {
            return Err(Cannot::Lacks { what: article(word), lack: lack.unwrap_or(Lack::Workers) });
        }
        let name = if made > 1 { format!("{} {}", number_word(made), plural(word)) } else { article(word) };
        Ok(Did {
            whom: Some(name),
            short: lack.map(|l| (count, made, l)),
            ..Did::new(Deed::Train, Named::default())
        })
    }

    /// One kind that bites and one that spits, in turns, as long as there is
    /// food: those we can pay with the chips we have.
    fn train_an_army(&mut self, can: &[UnitKind], up_to: Option<UpTo>) -> Result<Did, Cannot> {
        let none = || Cannot::NoBuilding { what: article(&building_name(faction_map(self.field.faction).barracks)) };
        let fighters: Vec<UnitKind> = can.iter().copied().filter(|k| !k.is_worker()).collect();
        let cheap = |k: &&UnitKind| base_stats(**k).gpu_cost <= self.field.purse.gpu;
        let of = |kind: AttackType| {
            let all = || fighters.iter().filter(move |k| base_stats(**k).attack_type == kind);
            all().filter(cheap).min_by_key(|k| base_stats(**k).gpu_cost).copied()
        };
        let kinds: Vec<UnitKind> = [of(AttackType::Melee), of(AttackType::Ranged)].into_iter().flatten().collect();
        let first = *kinds.first().ok_or_else(none)?;
        let mut did = self.train(Some(first), false, 1, true, up_to)?;
        for kind in &kinds[1..] {
            self.train(Some(*kind), false, 1, true, up_to)?;
        }
        did.whom = Some(kinds.iter().map(|k| plural(unit_word(*k))).collect::<Vec<_>>().join(" and "));
        Ok(did)
    }

    fn research(&mut self, idea: Option<Idea>) -> Result<Did, Cannot> {
        let field = self.field;
        let map = faction_map(field.faction);
        let lab = field.houses.iter().find(|h| h.mine && h.ready && h.kind == map.research);
        let lab = lab.ok_or_else(|| Cannot::NoBuilding { what: article(&building_name(map.research)) })?;
        let upgrade = match idea {
            Some(Idea::Named(upgrade)) => upgrade,
            Some(Idea::Of(category)) => resolve_upgrade(field.faction, category).ok_or(Cannot::NoUpgrade)?,
            None => map
                .research_upgrades
                .iter()
                .copied()
                .find(|u| !field.done.contains(u))
                .ok_or(Cannot::NoUpgrade)?,
        };
        let what = words_of_name(&format!("{upgrade:?}"));
        if field.done.contains(&upgrade) {
            return Err(Cannot::HaveUpgrade { what });
        }
        let cost = upgrade_stats(upgrade);
        self.out.price = (cost.food_cost, cost.gpu_cost);
        if field.purse.food < cost.food_cost {
            return Err(Cannot::Lacks { what, lack: Lack::Food { needs: cost.food_cost, have: field.purse.food } });
        }
        if field.purse.gpu < cost.gpu_cost {
            return Err(Cannot::Lacks { what, lack: Lack::Gpu { needs: cost.gpu_cost, have: field.purse.gpu } });
        }
        self.out.commands.push(GameCommand::Research { building: lab.id, upgrade });
        self.out.rings.push(lab.at);
        Ok(Did { whom: Some(what), ..Did::new(Deed::Research, Named::default()) })
    }

    fn cancel_training(&mut self) -> Result<Did, Cannot> {
        let trains = |h: &&super::field::House| h.mine && !building_stats(h.kind).can_produce.is_empty();
        let house = self.field.houses.iter().filter(trains).max_by_key(|h| h.queued);
        let house = house.ok_or(Cannot::NothingToForget)?;
        self.out.commands.push(GameCommand::CancelQueue { building: house.id });
        self.out.duties.push(Duty { who: Vec::new(), job: Job::StopTraining });
        Ok(Did::new(Deed::CancelTraining, Named::default()))
    }

    fn rally(&mut self, spot: Option<&Spot>) -> Result<Did, Cannot> {
        let house = self
            .field
            .houses
            .iter()
            .filter(|h| h.mine && !building_stats(h.kind).can_produce.is_empty())
            .max_by_key(|h| building_stats(h.kind).can_produce.len());
        let Some(house) = house else {
            // Nothing trains here, so it is the people who rally.
            let act = Act::Regroup(spot.cloned());
            return self.clause(&Clause { who: None, act, when: None, after: false, always: false });
        };
        let walk = self.field.walk_from(house.at);
        let place = match spot {
            Some(spot) => self.spot(spot, house.at, &walk, false)?,
            None => self.here(house.at, &walk)?,
        };
        self.out.commands.push(GameCommand::SetRallyPoint { building: house.id, target: place.at });
        Ok(Did { place: Some(place), ..Did::new(Deed::Rally, Named::default()) })
    }
}

/// Everyone of mine a phrase names, for questions.
pub fn members<'a>(who: &Who, field: &'a Field) -> Vec<&'a Unit> {
    let (memory, mut out) = (Memory::default(), Outcome::default());
    let hand = Hand { field, memory: &memory, listening: Listening::All, named: &[], out: &mut out, fixed: None, later: false, act: None, builds: false };
    hand.crowd(Some(who), None).unwrap_or_default()
}

/// Where a place is, for questions.
pub fn find_spot(spot: &Spot, field: &Field) -> Option<Where> {
    let (memory, mut out) = (Memory::default(), Outcome::default());
    let hand = Hand { field, memory: &memory, listening: Listening::All, named: &[], out: &mut out, fixed: None, later: false, act: None, builds: false };
    let from = middle_unit(&hand.listeners());
    hand.spot(spot, from, &field.walk_from(from), false).ok()
}

impl Did {
    /// Somebody was called and nothing asked of them.
    pub fn called(who: Named) -> Self {
        Self::new(Deed::Hold, who)
    }

    pub(super) fn new(deed: Deed, who: Named) -> Self {
        Self {
            deed,
            who,
            whom: None,
            place: None,
            blind: false,
            foes: 0,
            more_foes: false,
            short: None,
            rest_later: false,
            until: None,
            but: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Small questions about units and words
// ---------------------------------------------------------------------------

/// Not just everybody: "the hissers", "two of you".
fn names_some(who: &Who) -> bool {
    let all = |p: &Part| matches!(p.head, Head::Everyone | Head::Fighters | Head::Listeners) && p.count.is_none() && p.quals.is_empty();
    !who.except.is_empty() || !who.parts.iter().all(all)
}

fn is_them(who: Option<&Who>) -> bool {
    who.is_some_and(|w| matches!(w.parts[..], [Part { head: Head::Them, count: None, .. }]))
}

fn speed(unit: &Unit) -> f32 {
    base_stats(unit.kind).speed.to_num()
}

pub fn is_scout(kind: UnitKind) -> bool {
    matches!(kind, UnitKind::Mouser | UnitKind::Sentinel | UnitKind::Dustclaw | UnitKind::DeadDropUnit)
}

pub const FLYERS: &[UnitKind] = &[
    UnitKind::FlyingFox,
    UnitKind::Sentinel,
    UnitKind::Rookclaw,
    UnitKind::Magpike,
    UnitKind::Magpyre,
    UnitKind::Jaycaller,
    UnitKind::Jayflicker,
    UnitKind::Hootseer,
    UnitKind::CorvusRex,
];

/// The units of `units` with a quality. `one`: "the big one", not "big ones".
fn pick<'a>(units: Vec<&'a Unit>, quality: Quality, one: bool, field: &Field) -> Vec<&'a Unit> {
    let most = |units: Vec<&'a Unit>, score: &dyn Fn(&Unit) -> f32| -> Vec<&'a Unit> {
        let Some(top) = units.iter().map(|u| score(u)).max_by(f32::total_cmp) else { return units };
        if one {
            return units.into_iter().max_by(|a, b| score(a).total_cmp(&score(b))).into_iter().collect();
        }
        let kept = if top < 0.0 { top * 1.25 } else { top * 0.8 };
        units.into_iter().filter(|u| score(u) >= kept).collect()
    };
    match quality {
        Quality::Hurt if one => {
            let hurt: Vec<&Unit> = units.into_iter().filter(|u| u.health() < 1.0).collect();
            most(hurt, &|u| 1.0 - u.health())
        }
        Quality::Hurt => units.into_iter().filter(|u| u.is_hurt()).collect(),
        Quality::Healthy => units.into_iter().filter(|u| u.health() > 0.9).collect(),
        Quality::Idle => units.into_iter().filter(|u| !u.busy).collect(),
        Quality::Selected => units.into_iter().filter(|u| u.selected).collect(),
        // Who was told something is for `members` to know.
        Quality::Other | Quality::By(_) => units,
        Quality::Big => most(units, &|u| u.max_hp),
        Quality::Small => most(units, &|u| -u.max_hp),
        Quality::Fast => most(units, &speed),
        Quality::Slow => most(units, &|u| -speed(u)),
        Quality::Ranged => {
            units.into_iter().filter(|u| base_stats(u.kind).attack_type == AttackType::Ranged).collect()
        }
        Quality::Melee => {
            units.into_iter().filter(|u| base_stats(u.kind).attack_type == AttackType::Melee).collect()
        }
        Quality::Flying => units.into_iter().filter(|u| FLYERS.contains(&u.kind)).collect(),
        Quality::Near => match field.here.filter(|_| !one) {
            // "Nearby": ten tiles around where the player points.
            Some(here) => units
                .into_iter()
                .filter(|u| (u.at.x - here.x).abs().max((u.at.y - here.y).abs()) <= 10)
                .collect(),
            None => units,
        },
        Quality::Far | Quality::Second => units,
    }
}

fn take(mut units: Vec<&Unit>, count: Option<Count>, aim: Option<GridPos>) -> Vec<&Unit> {
    let n = match count {
        None => return units,
        Some(Count::Exactly(n)) => n,
        Some(Count::Half) => units.len().div_ceil(2),
        Some(Count::Few) => 3.min(units.len().div_ceil(2)).max(1),
    };
    // Heroes stay unless they are asked for by name, and who is off to build goes on.
    units.sort_by_key(|u| (u.hero.is_some(), u.builds, aim.map_or(0, |at| dist2(u.at, at)), u.id.0));
    units.truncate(n);
    units
}

/// The tile of the unit nearest to the middle of them all.
fn middle_unit(units: &[&Unit]) -> GridPos {
    let middle = center(units.iter().map(|u| u.at)).unwrap_or(GridPos::new(0, 0));
    units.iter().map(|u| u.at).min_by_key(|at| dist2(*at, middle)).unwrap_or(middle)
}

/// A place for each unit, two tiles from the next, around where they stand.
fn scattered(units: &[&Unit], around: GridPos, walk: &Walk) -> Vec<(EntityId, GridPos)> {
    let mut free: Vec<GridPos> = (0..units.len() as i32 * 3 + 8)
        .map(|i| {
            // Sunflower seeds: even spacing at any number.
            let (r, a) = (2.2 * (i as f32 + 0.3).sqrt(), i as f32 * 2.399_963);
            GridPos::new(around.x + (r * a.cos()).round() as i32, around.y + (r * a.sin()).round() as i32)
        })
        .filter(|t| walk.steps_to(*t).is_some())
        .take(units.len())
        .collect();
    units
        .iter()
        .filter_map(|u| {
            let i = free.iter().enumerate().min_by_key(|(_, t)| dist2(**t, u.at)).map(|(i, _)| i)?;
            Some((u.id, free.swap_remove(i)))
        })
        .collect()
}

/// Tiles to stand on at a place: the dry ones around water, else its own.
fn shore(place: &Place, field: &Field) -> Vec<GridPos> {
    let wet = place.kind.is_water() || place.tiles.iter().any(|t| !field.open(*t));
    if !wet {
        return place.tiles.clone();
    }
    let mut out: Vec<GridPos> = Vec::new();
    for t in &place.tiles {
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
            let p = GridPos::new(t.x + dx, t.y + dy);
            let dry = field.map.get(p).is_some_and(|t| !t.terrain.is_water());
            if dry && field.open(p) && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

fn tiles_of(field: &Field, terrain: TerrainType) -> Vec<GridPos> {
    let w = field.map.width as i32;
    field
        .map
        .tiles()
        .iter()
        .enumerate()
        .filter(|(_, t)| t.terrain == terrain)
        .map(|(i, _)| GridPos::new(i as i32 % w, i as i32 / w))
        .collect()
}

/// A free tile near `wish`. A house is about three tiles wide, so four from the
/// next one leave a way between; before a house is better than behind it.
fn building_site(wish: GridPos, houses: &[GridPos], ponds: &[GridPos], walk: &Walk) -> Option<GridPos> {
    let clear = |t: &GridPos, of: &[GridPos], apart: i32| {
        of.iter().all(|h| (h.x - t.x).abs().max((h.y - t.y).abs()) >= apart)
    };
    let site = |apart: i32| {
        walk.tiles()
            .map(|(t, _)| t)
            .filter(|t| dist2(*t, wish) <= 144)
            .filter(|t| clear(t, houses, apart) && clear(t, ponds, 2))
            .min_by_key(|t| (dist2(*t, wish), -(t.x + t.y), t.x))
    };
    site(4).or_else(|| site(2))
}

/// What one calls that building: a barricade is made of anything.
fn name_of(house: &super::field::House) -> String {
    if house.bars { "barricade".into() } else { building_name(house.kind) }
}

fn is_house(house: &super::field::House, wanted: House) -> bool {
    let kind = house.kind;
    match wanted {
        House::Kind(BuildingKind::ThornHedge) if house.bars => true,
        House::Kind(k) => k == kind,
        House::Role(role) => FACTIONS
            .iter()
            .any(|f| buildings_of(&faction_map(*f)).contains(&(role_of(role), kind))),
    }
}

/// "tree" and "barracks" are one job.
fn role_of(role: crate::intent::BuildingKind) -> crate::intent::BuildingKind {
    use crate::intent::BuildingKind as Role;
    match role {
        Role::Tree => Role::Barracks,
        Role::Market => Role::Refinery,
        role => role,
    }
}

/// The building of my own army that does the job of `house`.
pub fn my_building(house: House, faction: Faction) -> BuildingKind {
    let mine = buildings_of(&faction_map(faction));
    let role = match house {
        House::Role(role) => Some(role_of(role)),
        House::Kind(kind) if mine.iter().any(|(_, k)| *k == kind) => return kind,
        House::Kind(kind) => FACTIONS
            .iter()
            .flat_map(|f| buildings_of(&faction_map(*f)))
            .find(|(_, k)| *k == kind)
            .map(|(role, _)| role),
    };
    mine.iter().find(|(r, _)| Some(*r) == role).map_or(mine[0].1, |(_, k)| *k)
}

pub fn house_name(house: House, faction: Faction) -> String {
    match house {
        House::Kind(kind) => building_name(kind),
        House::Role(_) => building_name(my_building(house, faction)),
    }
}

/// "cat tree", "box".
pub fn building_name(kind: BuildingKind) -> String {
    kind.display_name().trim_start_matches("The ").to_lowercase()
}

pub fn goods_word(what: ResourceType) -> &'static str {
    match what {
        ResourceType::Food => "food",
        ResourceType::GpuCores => "GPU cores",
        ResourceType::Nft => "monkey pictures",
    }
}

pub fn animal_word(faction: Faction) -> &'static str {
    match faction {
        Faction::CatGpt | Faction::Neutral => "cats",
        Faction::TheClawed => "mice",
        Faction::SeekersOfTheDeep => "badgers",
        Faction::TheMurder => "crows",
        Faction::Llama => "raccoons",
        Faction::Croak => "axolotls",
    }
}

/// Which army a kind belongs to.
pub fn faction_of(kind: UnitKind) -> Option<Faction> {
    FACTIONS.into_iter().find(|f| crate::scene::faction_roster(*f).contains(&kind))
}

fn prey_word(prey: Prey) -> String {
    match prey {
        Prey::Any => "enemy".into(),
        Prey::Leader => "leader".into(),
        Prey::Workers => "workers".into(),
        Prey::Kind(kind) => plural(unit_word(kind)),
        Prey::Hero(hero) => hero_name(hero).into(),
        Prey::Animal(faction) => animal_word(faction).into(),
        Prey::House(_) => "building".into(),
    }
}

fn quality_word(q: Quality) -> &'static str {
    match q {
        Quality::Other => "other",
        Quality::By(_) => "nearby",
        Quality::Hurt => "hurt",
        Quality::Healthy => "healthy",
        Quality::Idle => "idle",
        Quality::Selected => "selected",
        Quality::Big => "big",
        Quality::Small => "small",
        Quality::Fast => "fast",
        Quality::Slow => "slow",
        Quality::Ranged => "ranged",
        Quality::Melee => "melee",
        Quality::Flying => "flying",
        Quality::Near => "nearest",
        Quality::Far => "farthest",
        Quality::Second => "second",
    }
}

pub fn hero_name(hero: HeroId) -> &'static str {
    match hero {
        HeroId::Kelpie => "Kelpie",
        HeroId::FelixNine => "Felix",
        HeroId::Thimble => "Thimble",
        HeroId::MotherGranite => "Mother Granite",
        HeroId::RexSolstice => "Rex",
        HeroId::KingRingtail => "King Ringtail",
        HeroId::TheEternal => "The Eternal",
        HeroId::Patches => "Patches",
        HeroId::Ironjaw => "Ironjaw",
        HeroId::Jinx => "Jinx",
        HeroId::KellFisher => "Kell",
        HeroId::RexHarmon => "Rex Harmon",
        HeroId::Lorraine => "Lorraine",
    }
}

pub fn number_word(n: usize) -> String {
    const WORDS: [&str; 13] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    ];
    WORDS.get(n).map_or_else(|| n.to_string(), |w| (*w).to_string())
}

/// Houses whose name is many already: "the claw marks".
fn many_by_name(word: &str) -> bool {
    ["pools", "stones", "marks"].iter().any(|many| word.ends_with(many))
}

pub fn plural(word: &str) -> String {
    match word {
        w if many_by_name(w) => w.into(),
        "mech" => "mechs".into(),
        "junkyard" => "junkyard kings".into(),
        "sparks" => "sparks".into(),
        "murk" => "murk commanders".into(),
        w if w.ends_with('y') && !w.ends_with("ay") && !w.ends_with("ey") => format!("{}ies", &w[..w.len() - 1]),
        w if w.ends_with('s') || w.ends_with('x') || w.ends_with("ch") || w.ends_with("sh") => format!("{w}es"),
        w => format!("{w}s"),
    }
}

pub fn article(word: &str) -> String {
    if many_by_name(word) {
        return format!("the {word}");
    }
    let vowel = word.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {word}", if vowel { "an" } else { "a" })
}

/// What to call these units: "everyone", "Kelpie", "two hissers", "Kelpie
/// and the chonks", or how many they are.
pub fn name_units(units: &[&Unit], field: &Field) -> Named {
    let ids: Vec<EntityId> = units.iter().map(|u| u.id).collect();
    let one = units.len() == 1;
    let fighters = field.mine.iter().filter(|u| !u.is_worker()).count();
    let all = units.len() == field.mine.len() || (units.iter().all(|u| !u.is_worker()) && units.len() == fighters);
    if all && units.len() > 2 {
        return Named { ids, name: "everyone".into(), one: true };
    }
    // All but one: "everyone but Kelpie".
    let missing: Vec<&Unit> =
        field.mine.iter().filter(|u| !u.is_worker() && !units.iter().any(|m| m.id == u.id)).collect();
    if let [Unit { hero: Some(hero), .. }] = missing[..]
        && units.len() > 2
        && units.iter().all(|u| !u.is_worker())
    {
        return Named { ids, name: format!("everyone but {}", hero_name(*hero)), one: true };
    }
    let mut names: Vec<String> = units.iter().filter_map(|u| u.known_as()).map(|h| hero_name(h).to_string()).collect();
    let mut kinds: Vec<UnitKind> = Vec::new();
    for u in units.iter().filter(|u| u.known_as().is_none()) {
        if !kinds.contains(&u.kind) {
            kinds.push(u.kind);
        }
    }
    for kind in &kinds {
        let n = units.iter().filter(|u| u.known_as().is_none() && u.kind == *kind).count();
        let of = field.mine.iter().filter(|u| u.known_as().is_none() && u.kind == *kind).count();
        let word = unit_word(*kind);
        names.push(match (n, n == of) {
            (1, true) => format!("the {word}"),
            (1, false) => format!("one {word}"),
            (_, true) => format!("the {}", plural(word)),
            (n, false) => format!("{} {}", number_word(n), plural(word)),
        });
    }
    let name = match &names[..] {
        [] => "nobody".into(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        _ => format!("{} of you", number_word(units.len())),
    };
    Named { ids, name, one }
}
