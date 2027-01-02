//! A sentence becomes orders. [`read`] is generous, for typed words;
//! [`read_heard`] is for speech, where a word may be a misheard name.
//!
//! The words are looked up in the tables of [`super::lexicon`], cut into
//! clauses at "and", "then" and the like, and each clause is a verb with
//! phrases around it. What a phrase means depends on the verb: "guard the
//! pond" is a place, "guard Kelpie" a person, "attack the hissers" a foe and
//! "attack with the hissers" my own.

use cc_core::abilities::{AbilityId, Aim, aim_of};
use cc_core::building_stats::building_stats;
use cc_core::components::{AttackType, BuildingKind, Faction, ResourceType, UnitKind, UpgradeType};
use cc_core::unit_stats::base_stats;
use cc_core::coords::GridPos;
use cc_core::hero::HeroId;
use cc_sim::ai::fsm::faction_map;

use super::act::{faction_of, plural};
use super::field::{Field, Side, dist2};
use super::phrases::plainly;
use super::places::PlaceKind;
use super::lexicon::{
    Crowd, EVERYDAY, Foe, Goods, PlaceWord, Prep, Pronoun, Quality, Row, SHORT_HOUSES, Stand, TRICKS, Verb, Word,
    buildings_of, split, static_rows,
};
use super::talk::{self, Question, Talk};
use crate::intent::{BuildingKind as Role, UpgradeCategory, unit_word};
use crate::normalize::{edit_distance, phrase_likeness, stem_candidates};

// ---------------------------------------------------------------------------
// What a sentence can mean
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Orders(Vec<Clause>),
    Ask(Question),
    Talk(Talk),
    /// Somebody was called and nothing asked of them: "hissers!"
    Called(Who),
    Lost {
        /// The word that made no sense, if it was one word.
        word: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub said: Said,
    /// Something was guessed, skipped or filled in. Speech that reads
    /// loosely is not acted on: the odd word may be a misheard name.
    pub loose: bool,
    /// Words nobody knows that did not stand in the way.
    pub skipped: Vec<String>,
}

/// One order.
#[derive(Debug, Clone, PartialEq)]
pub struct Clause {
    /// `None`: nobody was named.
    pub who: Option<Who>,
    pub act: Act,
    pub when: Option<When>,
    /// Starts when the clause before it is done: "take the pond, then hold".
    pub after: bool,
    /// Again and again: "keep training hissers".
    pub always: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Who {
    pub parts: Vec<Part>,
    pub except: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub head: Head,
    pub quals: Vec<Quality>,
    pub count: Option<Count>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Exactly(usize),
    Half,
    Few,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    Everyone,
    Fighters,
    Workers,
    Heroes,
    Scouts,
    Kind(UnitKind),
    Hero(HeroId),
    Animal(Faction),
    /// "group two", or only the hissers in it.
    Group(usize, Option<UnitKind>),
    /// Whoever the last order was for.
    Them,
    /// Everyone the sentence has not named yet.
    Rest,
    /// The hero the player is.
    Me,
    /// Whoever would get an order that names nobody.
    Listeners,
    /// Only the qualities say who: "the hurt ones".
    Anybody,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub prey: Prey,
    pub quals: Vec<Quality>,
    pub side: Option<Side>,
    /// Not one of them but every one.
    pub all: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prey {
    Any,
    Leader,
    Workers,
    Kind(UnitKind),
    Hero(HeroId),
    Animal(Faction),
    House(House),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum House {
    Role(Role),
    Kind(BuildingKind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Spot {
    /// `screen`: the side was said as left, right, top or bottom.
    Place { word: PlaceWord, side: Option<Side>, screen: bool, which: Which },
    /// "In front of our base", "behind the bridge".
    Beside(Beside, Box<Spot>),
    /// One of the field's places by the mission's name for it.
    Named(usize),
    /// Shared out among several of them: "two hissers to each pond".
    Each { places: Vec<usize>, apiece: bool },
    /// The one of them that the goal line speaks of, or the nearest where we
    /// are not yet: "the next heap".
    Next { places: Vec<usize> },
    House { house: House, theirs: bool },
    /// `true`: said as left, right, up or down.
    Side(Side, bool),
    Ahead,
    Back,
    /// A few steps away from who is near.
    Aside,
    Goods(Goods),
    People(Who),
    Foes(Target),
    /// A corner of a way that nobody said.
    Tile(GridPos),
    /// The place the sentence, or the one before it, spoke of.
    It,
}

/// Which of several ponds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Which {
    #[default]
    Nearest,
    /// "The second pond", "the other pond".
    Second,
    Farthest,
    /// The one next to their base.
    Theirs,
}

/// What a lab is to find out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idea {
    Of(UpgradeCategory),
    Named(UpgradeType),
}

impl Spot {
    pub fn at(word: PlaceWord) -> Self {
        Spot::Place { word, side: None, screen: false, which: Which::Nearest }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beside {
    /// Where somebody would come from: the enemy to what is ours, we to all else.
    Front,
    Behind,
    /// On our side of it.
    Near,
    /// On the side where those are not who go: "back over the bridge".
    Across,
}

impl Beside {
    fn of(said: &str) -> Option<Self> {
        match said {
            "in front of" | "ahead of" | "outside" | "outside of" => Some(Beside::Front),
            "behind" | "at the back of" | "beyond" => Some(Beside::Behind),
            s if s.ends_with("the other side of") || s.ends_with("the far side of") => Some(Beside::Behind),
            "toward" | "towards" => Some(Beside::Near),
            s if s.ends_with("this side of") || s.ends_with("our side of") => Some(Beside::Near),
            _ => None,
        }
    }
}

/// From where a group comes at the enemy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    From(Side),
    Front,
    Behind,
    /// Left of those who march there.
    Left,
    Right,
    /// As many groups all around them as we are enough for.
    Round,
}

impl Way {
    /// "Flank left": left and right are theirs who march; north is north.
    pub fn flank(side: Option<Side>) -> Self {
        match side {
            Some(Side::East) => Way::Right,
            Some(Side::West) | None => Way::Left,
            Some(side) => Way::From(side),
        }
    }
}

/// How many there are to be before the training ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpTo {
    pub count: usize,
    /// Of all fighters, and not of that kind alone.
    pub of_all: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Attack(Target),
    /// Fight your way there: "take the pond".
    Take(Spot),
    Go(Option<Spot>),
    Retreat,
    Hold,
    /// Go there, then stand: "guard the pond".
    Guard(Spot),
    /// Stay with someone and fight whoever comes near.
    Protect(Who),
    Follow(Who),
    Stop,
    Spread,
    Regroup(Option<Spot>),
    Scout(Option<Spot>),
    /// An attack from sides of our choice. Who comes from several waits until
    /// all are there.
    Strike { at: Option<Spot>, from: Vec<Way> },
    /// By way of the trees and around everybody who bites: there, or to the arrow.
    Sneak(Option<Spot>),
    /// In front of the others, here and on every way.
    Lead,
    /// Say what is in sight: "climb the ridge and count them".
    Tell,
    Patrol(Option<Spot>),
    Cross(Option<Spot>),
    Hide(Option<Spot>),
    Gather(Goods, Option<Spot>),
    Build { house: House, count: usize, near: Option<Spot> },
    /// `count` 0: an army, as many as we can pay for.
    Train { kind: Option<UnitKind>, scout: bool, count: usize, up_to: Option<UpTo> },
    Research(Option<Idea>),
    /// At a place or at somebody, for those that are aimed.
    Ability { id: AbilityId, at: Option<Target>, spot: Option<Spot> },
    Select,
    Deselect,
    SetGroup(usize),
    CallGroup(usize),
    CancelTraining,
    /// Forget the standing orders.
    Forget,
    Rally(Option<Spot>),
    Heal,
    /// "Everybody rest."
    Rest,
    /// "Fix up the north heap": nobody mends houses here.
    Mend(Option<Spot>),
}

/// What has to happen before a clause starts.
#[derive(Debug, Clone, PartialEq)]
pub enum When {
    Hurt(Option<Who>),
    FoesNear(Option<Spot>),
    Dies(Who),
    /// "When we have ten hissers"; no kind: fighters.
    Have { count: usize, kind: Option<UnitKind> },
    Seconds(usize),
}

// ---------------------------------------------------------------------------
// Words of this field
// ---------------------------------------------------------------------------

/// The names only this field knows: the mission's places and what the units
/// on it can do.
#[derive(Debug, Clone)]
pub struct Names {
    rows: Vec<Row>,
    what: Vec<Name>,
    /// Places with one word in common: the three ponds.
    sets: Vec<Vec<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Name {
    Place(usize),
    /// All places of a set; `true`: each of them, "one on each rock".
    Each(usize, bool),
    Next(usize),
    Ability(AbilityId),
}

impl Names {
    pub(super) fn is_trick(&self, word: &Word) -> bool {
        matches!(word, Word::OfField(n) if matches!(self.what[*n], Name::Ability(_)))
    }

    pub fn of(field: &Field) -> Self {
        let mut names = Names { rows: Vec::new(), what: Vec::new(), sets: Vec::new() };
        for (i, place) in field.places.iter().enumerate() {
            for called in &place.called {
                names.add(split(called), Name::Place(i));
            }
        }
        names.add_sets(field);
        names.add_my_own(field);
        for unit in &field.mine {
            for (_, id, _) in &unit.abilities {
                if names.what.contains(&Name::Ability(*id)) {
                    continue;
                }
                let words = split(&words_of_name(&format!("{id:?}")));
                // The telling word alone will do: "mortar", "zoomies".
                if words.len() > 1 {
                    for word in &words {
                        let known = static_rows().iter().any(|r| r.phrase == [word.as_str()]);
                        if word.len() > 3 && !known && !NOT_TELLING.contains(&word.as_str()) {
                            names.add(vec![word.clone()], Name::Ability(*id));
                        }
                    }
                }
                names.add(words, Name::Ability(*id));
            }
        }
        for (id, called) in TRICKS {
            if names.what.contains(&Name::Ability(*id)) {
                called.iter().for_each(|name| names.add(split(name), Name::Ability(*id)));
            } else {
                // Known, even though nobody here can do it.
                names.add(split(&words_of_name(&format!("{id:?}"))), Name::Ability(*id));
            }
        }
        names
    }

    /// "Scrounger" is a name in two armies, and "nest" a house in more: mine.
    fn add_my_own(&mut self, field: &Field) {
        for kind in crate::scene::faction_roster(field.faction) {
            self.rows.push(Row { phrase: split(unit_word(kind)), word: Word::Kind(kind) });
        }
        let mine = buildings_of(&faction_map(field.faction));
        for upgrade in faction_map(field.faction).research_upgrades {
            self.rows.push(Row { phrase: split(&words_of_name(&format!("{upgrade:?}"))), word: Word::Invention(upgrade) });
        }
        for (house, called) in SHORT_HOUSES.iter().filter(|(house, _)| mine.iter().any(|(_, kind)| kind == house)) {
            for name in called.iter().map(|name| split(name)) {
                if !self.rows.iter().any(|row| row.phrase == name) {
                    self.rows.push(Row { phrase: name, word: Word::Building(*house) });
                }
            }
        }
    }

    /// "The ponds", "each pond", "all three ponds" where the mission names the
    /// North Pond, the East Pond and Lily Pond.
    fn add_sets(&mut self, field: &Field) {
        let mut sets: Vec<(String, Vec<usize>)> = Vec::new();
        for (i, place) in field.places.iter().enumerate() {
            let Some(kind) = place.called.first().and_then(|c| split(c).pop()) else { continue };
            match sets.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, all)) => all.push(i),
                None => sets.push((kind, vec![i])),
            }
        }
        // Three yards that are called a heap, a graveyard and a pit.
        let mut by_the_way: Vec<(String, Vec<usize>)> = Vec::new();
        for (i, place) in field.places.iter().enumerate() {
            for called in place.called.iter().skip(1).map(|c| split(c)).filter(|words| words.len() > 1) {
                let Some(kind) = called.last() else { continue };
                match by_the_way.iter_mut().find(|(k, _)| k == kind) {
                    Some((_, all)) if all.contains(&i) => {}
                    Some((_, all)) => all.push(i),
                    None => by_the_way.push((kind.clone(), vec![i])),
                }
            }
        }
        by_the_way.retain(|(kind, _)| {
            !sets.iter().any(|(k, _)| k == kind) && !self.rows.iter().any(|r| r.phrase == [kind.as_str()])
        });
        sets.extend(by_the_way);
        // "The left door", where the mission has a first, a second and a last one.
        let mut pairs: Vec<(Vec<String>, Vec<usize>)> = Vec::new();
        for (i, place) in field.places.iter().enumerate() {
            let words = place.called.first().map(|c| split(c)).unwrap_or_default();
            let Some(pair) = words.len().checked_sub(2).filter(|n| *n > 0).map(|n| words[n..].to_vec()) else { continue };
            match pairs.iter_mut().find(|(p, _)| *p == pair) {
                Some((_, all)) => all.push(i),
                None => pairs.push((pair, vec![i])),
            }
        }
        for (pair, places) in pairs.into_iter().filter(|(_, places)| places.len() > 1) {
            // They mean the one that is next, and not always the first.
            self.rows.retain(|row| row.phrase != pair);
            let set = self.sets.len();
            self.sets.push(places);
            self.add(pair, Name::Next(set));
        }
        for (kind, places) in sets.into_iter().filter(|(k, p)| p.len() > 1 && k.len() > 2) {
            let set = self.sets.len();
            let many = if kind.ends_with("ch") || kind.ends_with('s') { format!("{kind}es") } else { format!("{kind}s") };
            let n = super::act::number_word(places.len());
            self.sets.push(places);
            for each in ["each", "every", "every single"] {
                self.add(split(&format!("{each} {kind}")), Name::Each(set, true));
            }
            let fewer = super::act::number_word(self.sets[set].len() - 1);
            for next in ["next", "nearest", "closest", "another"] {
                self.add(split(&format!("{next} {kind}")), Name::Next(set));
            }
            // "The wheel", unless the word means something everywhere.
            if !static_rows().iter().any(|r| r.phrase == [kind.as_str()]) {
                self.add(vec![kind.clone()], Name::Next(set));
            }
            self.add(split(&format!("each of the {many}")), Name::Each(set, true));
            self.add(split(&format!("each of the other {fewer} {many}")), Name::Each(set, true));
            for all in [
                String::new(),
                "the".into(),
                "all".into(),
                "all the".into(),
                "all of the".into(),
                "both".into(),
                "both the".into(),
                "the other".into(),
                format!("all {n}"),
                format!("the {n}"),
            ] {
                self.add(split(&format!("{all} {many}")), Name::Each(set, false));
            }
        }
    }

    fn add(&mut self, phrase: Vec<String>, what: Name) {
        self.rows.push(Row { phrase, word: Word::OfField(self.what.len()) });
        self.what.push(what);
    }
}

/// Words in ability names that say nothing on their own.
const NOT_TELLING: &[&str] = &["mode", "aura", "ability", "network", "protocol", "uplink", "lives"];

/// "LoafMode" -> "loaf mode".
pub fn words_of_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

// ---------------------------------------------------------------------------
// Looking the words up
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct Lex {
    word: Word,
    text: String,
}

/// Lower case words with "," and "." kept as words of their own.
pub fn tokens(text: &str) -> Vec<String> {
    let mut spaced = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\'' | '\u{2019}' | '\u{2018}' | '`' => {}
            ',' | ':' => spaced.push_str(" , "),
            '.' | '!' | '?' | ';' | '\n' => spaced.push_str(" . "),
            '&' | '+' => spaced.push_str(" and "),
            c if c.is_alphanumeric() => spaced.extend(c.to_lowercase()),
            _ => spaced.push(' '),
        }
    }
    spaced.split_whitespace().map(str::to_string).collect()
}

/// The rows that fit at the start of `tokens`: how many words long, how many
/// of them only by their stem, and the meaning.
pub(super) fn best_row(tokens: &[String], names: &Names) -> Option<(usize, Word)> {
    let first: Vec<String> = stem_candidates(&tokens[0]);
    let fits = |row: &Row| -> Option<usize> {
        if row.phrase.len() > tokens.len() || !first.contains(&row.phrase[0]) {
            return None;
        }
        let mut stems = 0;
        for (want, have) in row.phrase.iter().zip(tokens) {
            if want != have {
                if have.len() < 4 || !stem_candidates(have).contains(want) {
                    return None;
                }
                stems += 1;
            }
        }
        Some(stems)
    };
    let mut best: Option<(usize, usize, &Word)> = None;
    for row in names.rows.iter().chain(static_rows()) {
        let better = |stems: usize| {
            best.is_none_or(|(len, s, _)| row.phrase.len() > len || (row.phrase.len() == len && stems < s))
        };
        if let Some(stems) = fits(row)
            && better(stems)
        {
            best = Some((row.phrase.len(), stems, &row.word));
        }
    }
    best.map(|(len, _, word)| (len, word.clone()))
}

/// Is it a word for somebody: "scroungers", "Kelpie", "everybody"?
pub fn is_somebody(word: &str) -> bool {
    let stems = stem_candidates(word);
    static_rows().iter().any(|r| {
        matches!(&r.phrase[..], [one] if stems.contains(one))
            && matches!(r.word, Word::Kind(_) | Word::Hero(_) | Word::Crowd(_) | Word::Animal(_))
    })
}

/// Is this one word something to do: "patrol"?
pub fn is_order(word: &str) -> bool {
    static_rows().iter().any(|r| matches!(&r.phrase[..], [one] if one == word) && matches!(r.word, Word::Verb(_)))
}

/// Does this word mean something everywhere, on any field?
pub fn known(word: &str) -> bool {
    let stems = stem_candidates(word);
    static_rows().iter().any(|r| matches!(&r.phrase[..], [one] if stems.contains(one)))
}

/// Does this word stand anywhere in what can be said?
pub fn heard_of(word: &str) -> bool {
    let stems = stem_candidates(word);
    static_rows().iter().any(|r| r.phrase.iter().any(|w| stems.contains(w)))
}

/// The name of the units a word is a slip for: "hissers" for "hisses".
pub fn name_right(word: &str) -> Option<String> {
    let stems = stem_candidates(word);
    let kind = match static_rows().iter().find(|r| matches!(&r.phrase[..], [one] if stems.contains(one))) {
        Some(row) => if let Word::Kind(kind) = row.word { kind } else { return None },
        // "Kissers"
        None if word.len() > 5 && !heard_of(word) => {
            let near = |kind: &UnitKind| edit_distance(word, &plural(unit_word(*kind))) == 1;
            return super::careful::ROSTER.iter().find(|k| near(k)).map(|k| plural(unit_word(*k)));
        }
        None => return None,
    };
    let (one, many) = (unit_word(kind), plural(unit_word(kind)));
    (word != one && word != many && word[..1] == one[..1]).then_some(many)
}

/// A slip of the finger: the one-word row nearest to `token` that begins the
/// same way.
fn nearest_row(token: &str, names: &Names) -> Option<Word> {
    let tolerance = match token.chars().count() {
        0..=3 => return None,
        4..=6 => 1,
        _ => 2,
    };
    if EVERYDAY.contains(&token) {
        return None;
    }
    let stems = stem_candidates(token);
    names
        .rows
        .iter()
        .chain(static_rows())
        .filter(|row| row.phrase.len() == 1 && row.phrase[0].len() > 3)
        .filter(|row| !matches!(row.word, Word::Filler))
        .filter_map(|row| {
            let word = &row.phrase[0];
            let distance = stems.iter().map(|s| edit_distance(s, word)).min()?;
            let swapped = token.as_bytes()[0] == word.as_bytes()[1] && token.as_bytes()[1] == word.as_bytes()[0];
            let begins = token.chars().next() == word.chars().next() || swapped;
            (distance <= tolerance && begins).then_some((distance, &row.word))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, word)| word.clone())
}

fn look_up(tokens: &[String], names: &Names, loose: &mut bool) -> Vec<Lex> {
    let mut out: Vec<Lex> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let text = tokens[i].as_str();
        let (len, word) = match text {
            "," => (1, Word::Comma),
            "." => (1, Word::Stop),
            _ => best_row(&tokens[i..], names)
                .or_else(|| Some((1, Word::Number(text.parse().ok()?))))
                // Two words that are one name: "cat napper", "fish market".
                .or_else(|| {
                    let joined = format!("{text}{}", tokens.get(i + 1)?);
                    match best_row(&[joined], names) {
                        Some((1, word @ (Word::Kind(_) | Word::Hero(_) | Word::Building(_)))) => Some((2, word)),
                        _ => None,
                    }
                })
                .or_else(|| {
                    let word = nearest_row(text, names)?;
                    *loose = true;
                    Some((1, word))
                })
                .unwrap_or_else(|| {
                    // "attack viciously": how, not whom.
                    (1, if text.len() > 4 && text.ends_with("ly") { Word::Filler } else { Word::Unknown })
                }),
        };
        // "A cat tree" is a house and no cat.
        let house = |t: &[String]| {
            matches!(best_row(t, names), Some((n, Word::House(_) | Word::Building(_))) if n >= 2)
        };
        // "The right door" is a door, and not a direction with a door behind it.
        let longer = |t: &[String]| !t.is_empty() && best_row(t, names).is_some_and(|(n, _)| n > 1 && n >= len);
        let (len, word) = match (text, len) {
            ("a" | "an", 2) if house(&tokens[i + 1..]) => (1, Word::The),
            ("the", 2..) if longer(&tokens[i + 1..]) => (1, Word::The),
            _ => (len, word),
        };
        out.push(Lex { word, text: tokens[i..i + len].join(" ") });
        i += len;
    }
    out
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

/// Read a typed sentence.
pub fn read(text: &str, field: &Field) -> Reading {
    read_with(text, field, &Names::of(field))
}

pub fn read_with(text: &str, field: &Field, names: &Names) -> Reading {
    let mut tokens = tokens(text);
    plainly(&mut tokens, field, names);
    let mut loose = false;
    let words: Vec<String> = tokens.iter().filter(|t| *t != "," && *t != ".").cloned().collect();
    // "What now?" is a question, and "what?" is none.
    let puzzled = |talk: &Talk| *talk == Talk::Why && words.len() > 1 && talk::question(&words).is_some();
    if let Some(talk) = talk::whole(&words).filter(|talk| !is_goal(text, field) && !puzzled(talk)) {
        return Reading { said: Said::Talk(talk), loose, skipped: Vec::new() };
    }
    let lexed = whose_base(in_order(look_up(&tokens, names, &mut loose), names), field.faction);
    if let Some(topic) = talk::question(&words) {
        let about = about(&lexed, field, names);
        // "How do I use the hairball?"
        let topic = if about.trick.is_some() && matches!(topic, talk::Topic::CanDo) { talk::Topic::WhatIs } else { topic };
        return Reading { said: Said::Ask(topic.about(about)), loose, skipped: Vec::new() };
    }
    if talk::asks(&words) && !is_goal(text, field) {
        let about = about(&lexed, field, names);
        return Reading { said: Said::Ask(talk::Topic::Dunno.about(about)), loose: true, skipped: Vec::new() };
    }
    let mut reader = Reader { field, names, loose, skipped: Vec::new() };
    let said = match reader.sentence(&lexed) {
        Ok(clauses) if !clauses.is_empty() => Said::Orders(clauses),
        Ok(_) => Said::Lost { word: None },
        Err(said) => said,
    };
    let said = match said {
        // Words with an order in them that made none are no small talk.
        Said::Lost { .. } if !lexed.iter().any(|l| matches!(l.word, Word::Verb(_))) => {
            talk::anywhere(&words).map_or(said, Said::Talk)
        }
        other => other,
    };
    // "And two chonks", "three hissers and a chonk": numbers of kinds and not a
    // word about what they should do are wanted, where there is somebody to train them.
    let said = match said {
        Said::Called(who) if who.except.is_empty() && !is_goal(text, field) => match wanted(&who, field) {
            Some(clauses) => Said::Orders(clauses),
            None => Said::Called(who),
        },
        other => other,
    };
    // "Grab the taser rod" may say nothing to us, but it is what the mission
    // asks for, and we know where that is.
    if matches!(said, Said::Lost { .. } | Said::Called(_)) && is_goal(text, field) {
        let goal = Spot::at(PlaceWord::Goal);
        // "Kelpie, make some noise!" is for Kelpie.
        let told = lexed.first().is_some_and(|l| starts_people(&l.word)).then(|| reader.phrase(&lexed, 0).0).flatten();
        let who = told.and_then(|p| reader.people(&p)).filter(|w| w.parts.iter().all(|p| p.head != Head::Anybody));
        let clause = Clause { who, act: Act::Take(goal), when: None, after: false, always: false };
        return Reading { said: Said::Orders(vec![clause]), loose: true, skipped: Vec::new() };
    }
    Reading { said, loose: reader.loose, skipped: reader.skipped }
}

/// Is there a house of mine that trains them?
fn trains(field: &Field, kind: UnitKind) -> bool {
    field.houses.iter().any(|h| h.mine && h.ready && building_stats(h.kind).can_produce.contains(&kind))
}

/// One order to train for each kind, if all are kinds, one at least has a
/// number, and there is a house that trains it.
fn wanted(who: &Who, field: &Field) -> Option<Vec<Clause>> {
    let trains = |kind: UnitKind| trains(field, kind);
    let counted = who.parts.iter().any(|p| matches!(p.count, Some(Count::Exactly(_))));
    let orders = who.parts.iter().map(|part| {
        let Head::Kind(kind) = part.head else { return None };
        let count = part.count.map_or(1, number);
        let act = Act::Train { kind: Some(kind), scout: false, count, up_to: None };
        (trains(kind) && part.quals.is_empty()).then_some(Clause { who: None, act, when: None, after: false, always: false })
    });
    orders.collect::<Option<Vec<_>>>().filter(|_| counted)
}

/// Who is told so goes there and does not stop to fight.
const RUNS: &[&str] = &["tiptoe", "tip", "creep", "slink", "stalk", "run", "runs", "sprint", "sneak", "slip", "flee", "crawl", "swim", "retreat", "back"];

/// Said beside an order to go: nobody wants to be noticed, or to fight.
const QUIET: &[&str] = &["quiet", "quietly", "silently", "softly", "peacefully", "carefully", "slowly", "stealthily", "discreetly"];

/// "The badger base" is theirs, unless the badgers are mine.
fn whose_base(mut lexed: Vec<Lex>, mine: Faction) -> Vec<Lex> {
    for i in (1..lexed.len()).rev() {
        let side = match lexed[i - 1].word {
            Word::Animal(side) => Some(side),
            Word::Kind(kind) => faction_of(kind),
            _ => None,
        };
        if lexed[i].word == Word::Place(PlaceWord::Base) && side.is_some_and(|s| s != mine) {
            lexed[i].word = Word::Place(PlaceWord::TheirBase);
            lexed.remove(i - 1);
        }
    }
    lexed
}

/// Two ways of speaking, put as the rest expects them.
fn in_order(mut lexed: Vec<Lex>, names: &Names) -> Vec<Lex> {
    // "Up the ridge" goes to the ridge, and not up the screen.
    let place = |l: &Lex| match l.word {
        Word::Place(_) => true,
        Word::OfField(i) => matches!(names.what[i], Name::Place(_) | Name::Next(_)),
        _ => false,
    };
    for i in 2..lexed.len() {
        if matches!(lexed[i - 2].word, Word::Side(_, true)) && lexed[i - 1].word == Word::The && place(&lexed[i]) {
            lexed[i - 2].word = Word::Prep(Prep::To);
        }
    }
    // "The next birds" is no "next, ...".
    for i in 1..lexed.len() {
        if lexed[i].text == "next" && lexed[i - 1].word == Word::The {
            lexed.remove(i);
            break;
        }
    }
    // "Kill those pigs!": whatever they are, they are over there.
    for i in (1..lexed.len()).rev() {
        if lexed[i].word == Word::Unknown && ["those", "these"].contains(&&*lexed[i - 1].text) {
            lexed.remove(i);
        }
    }
    let orders = |ls: &[Lex]| ls.iter().any(|l| matches!(l.word, Word::Verb(_)));
    let house = |l: &Lex| matches!(l.word, Word::House(_) | Word::Building(_));
    // "These five": the ones that are selected.
    for i in 1..lexed.len() {
        if ["these", "those"].contains(&&*lexed[i - 1].text) && matches!(lexed[i].word, Word::Number(_)) {
            lexed[i - 1].word = Word::Quality(Quality::Selected);
            if !lexed.get(i + 1).is_some_and(|l| starts_people(&l.word)) {
                lexed[i].word = Word::Filler;
            }
        }
    }
    // "Help Zip finish that thing": help is the word.
    if let Some(help) = lexed.iter().position(|l| l.text.ends_with("help"))
        && let Some(end) = lexed[help..].iter().position(|l| l.text == "finish")
    {
        lexed.truncate(help + end);
    }
    // "There's a mouse eating the pond, go eat it": the order comes behind.
    // So it does in "we need more beds, build a litter box".
    let says = lexed.first().is_some_and(|l| l.text.starts_with("there"))
        || lexed.iter().take(2).any(|l| l.text.ends_with("need"));
    if says
        && let Some(comma) = lexed.iter().position(|l| matches!(l.word, Word::Comma | Word::Stop))
        && orders(&lexed[comma..])
    {
        lexed.drain(..=comma);
    }
    // "Shut him up before he screams": why, and no order.
    if let Some(before) = lexed.iter().position(|l| l.text == "before")
        && orders(&lexed[..before])
    {
        lexed.truncate(before);
    }
    // "Straight to Kelpie, all of you!": who is told comes first elsewhere.
    if let Some(comma) = lexed.iter().rposition(|l| l.word == Word::Comma)
        && comma > 0
        && comma + 1 < lexed.len()
        && lexed[comma + 1..].iter().all(|l| matches!(l.word, Word::Crowd(Crowd::Everyone) | Word::Filler | Word::The))
        && lexed[..comma].iter().any(|l| l.word == Word::Prep(Prep::To))
        && !starts_people(&lexed[0].word)
    {
        let mut told: Vec<Lex> = lexed.drain(comma..).skip(1).collect();
        told.append(&mut lexed);
        lexed = told;
    }
    // "Fat ones first, then the spitters, over the bridge": all of them go there.
    if !orders(&lexed)
        && let Some(last) = lexed.iter().rposition(|l| matches!(l.word, Word::Comma))
        && lexed.get(last + 1).is_some_and(|l| !starts_people(&l.word) || l.word == Word::The)
        && lexed[last + 1..].iter().any(place)
        && !lexed[..last].iter().any(place)
        && starts_people(&lexed[0].word)
    {
        for l in lexed[..last].iter_mut().filter(|l| matches!(l.word, Word::Comma | Word::Then)) {
            l.word = Word::And;
        }
        lexed.remove(last);
        lexed.retain(|l| l.text != "first");
    }
    // "Hissers behind the chonks"
    if !orders(&lexed)
        && starts_people(&lexed[0].word)
        && let Some(at) = lexed.iter().position(|l| l.word == Word::Prep(Prep::Behind))
        && lexed[at + 1..].iter().any(|l| is_person(&l.word))
    {
        lexed.insert(at, Lex { word: Word::Verb(Verb::Go), text: "go".into() });
    }
    // "My little warriors" are all of them, but "train some big guys" wants big ones.
    let trains = lexed.iter().any(|l| l.word == Word::Verb(Verb::Train));
    for i in (1..lexed.len()).rev().filter(|_| !trains) {
        let fond = matches!(lexed[i - 1].word, Word::Quality(Quality::Small | Quality::Big));
        if fond && matches!(lexed[i].word, Word::Crowd(Crowd::Everyone | Crowd::Fighters)) {
            lexed.remove(i - 1);
        }
    }
    // "Finish those towers" is work and no fight.
    for i in 0..lexed.len() {
        if lexed[i].text == "finish" && lexed[i + 1..].iter().take(3).any(house) {
            lexed[i].word = Word::Verb(Verb::Build);
        }
    }
    // "Build a cat tree, no wait, a litter box!": the last word counts.
    if let Some(at) = lexed.iter().position(|l| l.text == "no wait")
        && at + 1 < lexed.len()
    {
        let after = lexed.split_off(at + 1);
        let verb = lexed.iter().position(|l| matches!(l.word, Word::Verb(_)));
        match verb {
            Some(verb) if !orders(&after) => lexed.truncate(verb + 1),
            Some(verb) if !starts_people(&after[0].word) => lexed.truncate(verb),
            _ => lexed.clear(),
        }
        lexed.extend(after.into_iter().skip_while(|l| matches!(l.word, Word::Comma | Word::Filler | Word::Stop)));
    }
    // "It's a trap! Fight back!": nobody has to know what a trap is.
    while let Some(stop) = lexed.iter().position(|l| l.word == Word::Stop)
        && orders(&lexed[stop..])
        && lexed[..stop].iter().any(|l| l.word == Word::Unknown)
        && !orders(&lexed[..stop])
        && !lexed[..stop].iter().any(|l| starts_people(&l.word) && l.word != Word::The)
    {
        lexed.drain(..=stop);
    }
    // "Box, make more workers!": the house is called, not wanted.
    if lexed.len() > 2 && house(&lexed[0]) && lexed[1].word == Word::Comma && orders(&lexed[2..]) {
        lexed.drain(..2);
    }
    // "We need more room", "I want a cat tree".
    // And "and a server rack", "two litter boxes", which are no places to go.
    let only_houses = lexed.iter().all(|l| {
        house(l) || matches!(l.word, Word::And | Word::Then | Word::The | Word::Filler | Word::Number(_) | Word::Stop | Word::Comma)
    });
    // And "a tower at the bridge", which says what, and then where.
    let first = lexed.iter().position(|l| !matches!(l.word, Word::And | Word::Then | Word::The | Word::Filler | Word::Number(_) | Word::One));
    let what_and_where = first.is_some_and(|at| {
        house(&lexed[at]) && matches!(lexed.get(at + 1), Some(Lex { word: Word::Prep(p), .. }) if *p != Prep::Of)
    });
    if !orders(&lexed)
        && (only_houses || what_and_where || lexed.iter().any(|l| l.text.split(' ').any(|t| ["need", "want", "more", "another"].contains(&t))))
        && let Some(at) = lexed.iter().position(house)
    {
        let counted = |l: &Lex| matches!(l.word, Word::The | Word::Number(_));
        let at = at - lexed[..at].iter().rev().take_while(|l| counted(l)).count();
        lexed.insert(at, Lex { word: Word::Verb(Verb::Build), text: "build".into() });
    }
    // "Chonks, come here, hissers too!" is "Hissers and chonks, come here!"
    let too = lexed.iter().rposition(|l| ["too", "as well", "also"].contains(&&*l.text));
    let comma = too.and_then(|t| lexed[..t].iter().rposition(|l| matches!(l.word, Word::Comma | Word::And)));
    if let (Some(too), Some(comma)) = (too, comma)
        && starts_people(&lexed[0].word)
        && starts_people(&lexed[comma + 1].word)
        && !lexed[comma..too].iter().any(|l| matches!(l.word, Word::Verb(_)))
    {
        let mut more: Vec<Lex> = lexed.drain(comma..=too).skip(1).collect();
        more.pop();
        more.push(Lex { word: Word::And, text: "and".into() });
        more.extend(lexed);
        return more;
    }
    lexed
}

/// Does the sentence say the next goal in the mission's own words, or point
/// at it ("do it")?
fn is_goal(text: &str, field: &Field) -> bool {
    // Whom one shouts at is no part of it: "..., everybody!"
    let all = ["everybody", "everyone", "all", "guys", "cats"];
    let plain: Vec<String> = tokens(text).into_iter().filter(|t| !all.contains(&&**t) && t != "," && t != ".").collect();
    let text = &*plain.join(" ");
    field.goal.is_some()
        && (field.goals.first().is_some_and(|goal| phrase_likeness(text, goal) > 0.8)
            || ["do it", "do that", "do the goal", "do the objective", "go on", "next"].contains(&text.to_lowercase().trim()))
}

/// Whom or what a question speaks of.
fn about(lexed: &[Lex], field: &Field, names: &Names) -> talk::About {
    let trick = lexed.iter().find_map(|l| match l.word {
        Word::OfField(n) => if let Name::Ability(id) = names.what[n] { Some(id) } else { None },
        _ => None,
    });
    talk::About { trick: trick.or_else(|| trick_called(lexed)), ..about_whom(lexed, field, names) }
}

/// A trick of anybody in the game: one may ask for those nobody has here.
fn trick_called(lexed: &[Lex]) -> Option<AbilityId> {
    let said = lexed.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
    let kinds = super::lexicon::FACTIONS.iter().flat_map(|f| crate::scene::faction_roster(*f));
    let all = kinds.flat_map(|k| cc_core::abilities::unit_abilities(k).iter().copied());
    all.map(|id| (id, words_of_name(&format!("{id:?}"))))
        .filter(|(_, name)| format!(" {said} ").contains(&format!(" {name} ")))
        .max_by_key(|(_, name)| name.len())
        .map(|(id, _)| id)
}

fn about_whom(lexed: &[Lex], field: &Field, names: &Names) -> talk::About {
    let mut reader = Reader { field, names, loose: false, skipped: Vec::new() };
    // "How big is their army" is not about the big ones.
    let mut i = match lexed {
        [how, size, ..] if how.text == "how" && matches!(size.word, Word::Quality(_)) => 2,
        _ => 0,
    };
    // "How many do we have" asks about everyone, "where am I" about me.
    let asker = |l: &Lex| l.word == Word::Pronoun(Pronoun::Me);
    let others = lexed.iter().any(|l| starts_phrase(&l.word) && !asker(l) && l.word != Word::The);
    let have = lexed.iter().any(|l| l.text == "have" || l.text == "got");
    while i < lexed.len() {
        if starts_phrase(&lexed[i].word) && lexed[i].word != Word::The && !(asker(&lexed[i]) && (others || have)) {
            let (phrase, next) = reader.phrase(lexed, i);
            if let Some(phrase) = phrase {
                let theirs = phrase.theirs
                    || phrase.items.iter().any(|p| {
                        matches!(p.head, NounHead::Foe(_) | NounHead::Pronoun(Pronoun::Them | Pronoun::Anyone))
                    });
                let theirs = theirs
                    || phrase.items.iter().any(|p| match p.head {
                        NounHead::Animal(a) => !field.mine.iter().any(|u| faction_of(u.kind) == Some(a)),
                        _ => false,
                    });
                let kind_of = |l: &Lex| if let Word::Kind(k) = l.word { Some(k) } else { None };
                return talk::About {
                    kinds: lexed.iter().filter_map(kind_of).collect(),
                    theirs,
                    trick: None,
                    who: reader.people(&phrase),
                    target: reader.target(&phrase),
                    spot: if theirs { None } else { reader.place_only(&phrase) },
                };
            }
            i = next.max(i + 1);
        } else {
            i += 1;
        }
    }
    talk::About::default()
}

struct Reader<'a> {
    field: &'a Field,
    names: &'a Names,
    loose: bool,
    skipped: Vec<String>,
}

/// How a clause hangs on the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    First,
    /// A new sentence, or a new subject: at the same time.
    Together,
    /// "and hold it": the same people, when they get there.
    And,
    Then,
}

impl Reader<'_> {
    fn sentence(&mut self, lexed: &[Lex]) -> Result<Vec<Clause>, Said> {
        if let Some((seconds, rest)) = delay(lexed) {
            let mut clauses = self.sentence(&rest)?;
            if let Some(first) = clauses.first_mut() {
                first.when = Some(When::Seconds(seconds));
            }
            return Ok(clauses);
        }
        if let Some((up_to, rest, next)) = until_we_have(lexed)
            && let Ok(mut clauses) = self.sentence(&rest)
            && clauses.iter().any(|c| matches!(c.act, Act::Train { .. }))
        {
            let several = clauses.iter().filter(|c| matches!(c.act, Act::Train { .. })).count() > 1;
            for clause in &mut clauses {
                if let Act::Train { count, up_to: limit, .. } = &mut clause.act {
                    *limit = Some(UpTo { of_all: up_to.of_all || several, ..up_to });
                    (*count, clause.always) = (1, true);
                }
            }
            // "..., and then rookclaws": once those are there.
            if !next.is_empty() {
                let kind = clauses.iter().find_map(|c| if let Act::Train { kind, .. } = c.act { kind } else { None });
                let gate = When::Have { count: up_to.count, kind: kind.filter(|_| !(up_to.of_all || several)) };
                let mut then = next.clone();
                let counted = has(&next, |w| matches!(w, Word::Number(_) | Word::Few | Word::The));
                if !has(&next, |w| matches!(w, Word::Verb(_))) {
                    then.insert(0, Lex { word: Word::Verb(Verb::Train), text: "train".into() });
                }
                for mut clause in self.sentence(&then)? {
                    clause.always |= matches!(clause.act, Act::Train { .. }) && !counted;
                    clause.when = clause.when.or(Some(gate.clone()));
                    clause.after = false;
                    clauses.push(clause);
                }
            }
            return Ok(clauses);
        }
        if let Some(clauses) = self.shifts(lexed) {
            return Ok(clauses);
        }
        if let Some((when, rest)) = self.condition(lexed) {
            let mut clauses = self.sentence(&rest)?;
            if let Some(first) = clauses.first_mut() {
                first.when = Some(when);
            }
            return Ok(clauses);
        }
        let mut clauses: Vec<Clause> = Vec::new();
        let mut verb: Option<Verb> = None;
        let cuts = cut(lexed);
        let text = lexed.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
        let on_the_way = ["the way", "your way", "our way", "you meet", "we meet", "they meet", "you see", "you find"]
            .iter()
            .any(|w| text.contains(w));
        let several = cuts.len() > 1;
        let mut lost = None;
        let whole = cuts.len();
        let mut nth = 0;
        for (link, spoken, words) in cuts {
            // "Smash the tunnel, don't chase the mice", "over the bridge, stay
            // together": how, and no order of its own.
            let how = words.iter().find(|l| matches!(l.word, Word::Verb(_))).is_some_and(|l| {
                let told_not_to = l.word == Word::Verb(Verb::Hold)
                    && ["dont ", "do not ", "never "].iter().any(|n| l.text.starts_with(n));
                // "Along the path, keep away from the yellow"
                let keeps_off = l.word == Word::Verb(Verb::Retreat)
                    && ["keep", "stay", "avoid"].iter().any(|n| l.text.starts_with(n));
                told_not_to
                    || keeps_off
                    || matches!(l.word, Word::Verb(Verb::Regroup)) && l.text.ends_with(" together")
            });
            if how && link != Link::Then && !clauses.is_empty() {
                continue;
            }
            nth += 1;
            let (mut clause, said_verb) = match self.clause(words, verb) {
                Ok(done) => done,
                // "It's a trap! Fight back!"
                Err(said) if clauses.is_empty()
                    && nth < whole
                    && lexed.iter().any(|l| l.word == Word::Stop)
                    && !words.iter().any(|l| matches!(l.word, Word::Verb(_))) =>
                {
                    self.loose = true;
                    lost = lost.or(Some(said));
                    continue;
                }
                // "take the pond, you beautiful idiots": the order stands.
                Err(Said::Lost { .. }) if !clauses.is_empty() => {
                    self.loose = true;
                    // Say which part went past us, not only one word of it.
                    let part: Vec<&str> = words.iter().map(|l| &*l.text).filter(|t| *t != ",").collect();
                    self.skipped.insert(0, part.join(" "));
                    continue;
                }
                Err(Said::Called(_)) if !clauses.is_empty() => {
                    self.loose = true;
                    continue;
                }
                Err(said) => return Err(said),
            };
            // "To the bridge, move it!", "back to the pond, go go go!"
            if clause.who.is_none() && clause.act == Act::Go(None) && link != Link::Then && !clauses.is_empty() {
                continue;
            }
            // "Make me two titans and three wreckers"
            verb = if matches!(clause.act, Act::Train { .. }) { Some(Verb::Train) } else { said_verb.or(verb) };
            // "Hold. Let's gather." and "Select, pull, visit.": orders to
            // nobody with only a pause between them are misheard names.
            if several && !spoken && clause.who.is_none() {
                self.loose = true;
            }
            let same_people = clause.who.is_none()
                || clause.who.as_ref().is_some_and(|w| {
                    w.except.is_empty() && matches!(&w.parts[..], [p] if p.head == Head::Them)
                });
            if let Some(before) = clauses.last() {
                clause.after = match link {
                    Link::Then => true,
                    Link::And => same_people && takes_time(&before.act) && names_nobody_else(&clause.act),
                    Link::Together | Link::First => false,
                };
                if clause.who.is_none() && names_nobody_else(&clause.act) {
                    // "Two hissers go there and hold it": the same two.
                    let picked = |w: &Who| w.parts.iter().any(|p| p.count.is_some() || p.head == Head::Rest);
                    clause.who = match &before.who {
                        Some(who) if picked(who) => Some(Who::of(Head::Them)),
                        who => who.clone(),
                    };
                }
            }
            // "..., the rest follow": those who go, and not Kelpie.
            let me = words.iter().any(|l| matches!(l.word, Word::Pronoun(Pronoun::Me)));
            if let Act::Follow(leader) = &mut clause.act
                && matches!(&leader.parts[..], [p] if p.head == Head::Me || p.head == Head::Them)
                && !me
                && !clauses.is_empty()
            {
                *leader = Who::of(Head::Them);
            }
            // "Kelpie, run up and peek at them"
            if matches!(clauses.last(), Some(Clause { act: Act::Go(None), .. })) && link == Link::And && same_people {
                let told = clauses.pop().and_then(|c| c.who);
                clause.who = told.or(clause.who);
                clause.after = false;
            }
            // "Stay in the ruins and fight the monkeys": who stays fights whoever comes.
            let crowd = matches!(&clause.act, Act::Attack(t) if matches!(t.prey, Prey::Any | Prey::Animal(_)) && t.quals.is_empty());
            let stays = matches!(clauses.last(), Some(Clause { act: Act::Guard(_) | Act::Hold, .. }));
            if stays && crowd && link == Link::And && same_people {
                continue;
            }
            // "Follow the highway, attack anything on the way": one march, claws out.
            if on_the_way
                && crowd
                && same_people
                && let Some(Clause { act: act @ Act::Go(Some(_)), .. }) = clauses.last_mut()
                && let Act::Go(Some(place)) = act
            {
                *act = Act::Take(place.clone());
                continue;
            }
            // "RUN! Everybody run home!"
            if matches!(clauses.last(), Some(Clause { who: None, act: Act::Go(None), .. })) && clause.who.is_some() {
                clauses.pop();
                clause.after = false;
            }
            // "Hurry back and defend the pond" is one way, not home first.
            let onward = matches!(
                clause.act,
                Act::Guard(_) | Act::Take(_) | Act::Go(Some(_)) | Act::Protect(_) | Act::Follow(_) | Act::Attack(_)
            );
            if onward && same_people && matches!(clauses.last(), Some(Clause { act: Act::Retreat, .. })) {
                clauses.pop();
                clause.after = false;
            }
            // "Go back and heal" is one walk.
            if clause.act == Act::Heal && same_people && matches!(clauses.last(), Some(Clause { act: Act::Retreat | Act::Go(_), .. })) {
                continue;
            }
            // "Stick together, Kelpie in the middle"
            if matches!(clause.act, Act::Protect(_)) && matches!(clauses.last(), Some(Clause { act: Act::Regroup(None) | Act::Hold, .. })) {
                clauses.pop();
                clause.after = false;
            }
            // "Climb the ridge and count the mice": from up there.
            let looks = matches!(clause.act, Act::Scout(None | Some(Spot::Foes(_) | Spot::It)));
            if looks && link != Link::Together && matches!(clauses.last(), Some(Clause { act: Act::Go(Some(_)) | Act::Take(_), .. })) {
                clause.act = Act::Tell;
                clause.who = None;
                clause.after = true;
            }
            // "Split up and attack from both sides" is one plan.
            let splits = matches!(clause.act, Act::Strike { .. });
            if splits && same_people && matches!(clauses.last(), Some(Clause { act: Act::Spread, .. })) {
                clauses.pop();
                clause.after = false;
            }
            // "Charge! Attack everything!"
            let charge = matches!(clauses.last(), Some(Clause { act: Act::Attack(any), when: None, .. }) if *any == ANY);
            if charge && same_people && !clause.after && matches!(clause.act, Act::Attack(_) | Act::Take(_)) {
                clauses.pop();
            }
            // "CHARGE! Attack!"
            if clauses.last().is_some_and(|c| c.who == clause.who && c.act == clause.act) {
                continue;
            }
            clauses.push(clause);
        }
        // "Hissers and nuisances nonstop": both of them.
        let trains = |c: &Clause| matches!(c.act, Act::Train { count: 1, .. });
        if clauses.iter().any(|c| trains(c) && c.always) {
            clauses.iter_mut().filter(|c| trains(c)).for_each(|c| c.always = true);
        }
        match lost {
            Some(said) if clauses.is_empty() => Err(said),
            _ => Ok(clauses),
        }
    }

    /// "One worker on the chips, two on the berries": who fetches what.
    fn shifts(&self, lexed: &[Lex]) -> Option<Vec<Clause>> {
        let mut clauses = Vec::new();
        let (mut count, mut others) = (None, false);
        for l in lexed {
            match l.word {
                Word::Number(n) => count = Some(Count::Exactly(n)),
                Word::One if count.is_none() => count = Some(Count::Exactly(1)),
                Word::Half => count = Some(Count::Half),
                Word::Rest => others = true,
                Word::Goods(Goods::Glitter) => return None,
                Word::Goods(goods) if count.is_some() || others => {
                    let who = Who { parts: vec![Part { head: Head::Workers, quals: if others { vec![Quality::Other] } else { Vec::new() }, count: count.take() }], except: Vec::new() };
                    clauses.push(Clause { who: Some(who), act: Act::Gather(goods, None), when: None, after: false, always: false });
                    others = false;
                }
                Word::Verb(Verb::Go | Verb::Send | Verb::Gather | Verb::Have) => {}
                Word::Kind(kind) if kind.is_worker() => {}
                Word::Crowd(Crowd::Workers) | Word::Prep(_) | Word::The | Word::Filler | Word::Comma | Word::And | Word::Mine => {}
                _ => return None,
            }
        }
        (clauses.len() > 1 && count.is_none() && !others).then_some(clauses)
    }

    /// "if anyone is hurt, pull them back" and "attack when they come": the
    /// condition, and the rest of the sentence.
    fn condition(&mut self, lexed: &[Lex]) -> Option<(When, Vec<Lex>)> {
        let at = lexed.iter().position(|l| matches!(l.word, Word::If | Word::Until))?;
        let (before, after) = (&lexed[..at], &lexed[at + 1..]);
        let has_verb = |ls: &[Lex]| ls.iter().any(|l| matches!(l.word, Word::Verb(_)));
        let between = |l: &Lex| matches!(l.word, Word::Comma | Word::Then | Word::And | Word::Stop | Word::Filler);
        if lexed[at].word == Word::Until {
            // "Hold until they come" holds; what follows is left to them. But
            // "wait until we have ten, then attack" says what follows.
            let waits = before.iter().all(|l| !matches!(l.word, Word::Verb(v) if !matches!(v, Verb::Wait | Verb::Hold)));
            let end = after.iter().position(|l| between(l) && l.word != Word::Filler)?;
            let then = end + after[end..].iter().position(|l| !between(l))?;
            if !waits || !has_verb(&after[then..]) {
                return None;
            }
            return Some((self.happens(&after[..end])?, after[then..].to_vec()));
        }
        if has_verb(before) {
            let when = self.happens(after)?;
            return Some((when, before.to_vec()));
        }
        let split_at = |i: usize| {
            let rest = after[i..].iter().position(|l| {
                !matches!(l.word, Word::Comma | Word::Then | Word::Filler | Word::And | Word::Stop)
            })?;
            Some(i + rest)
        };
        if let Some(comma) = after.iter().position(|l| matches!(l.word, Word::Comma | Word::Then))
            && let Some(when) = self.happens(&after[..comma])
            && let Some(rest) = split_at(comma)
        {
            return Some((when, after[rest..].to_vec()));
        }
        // "When we have ten hissers, attack": the hissers are the ten.
        let counted = |i: usize| matches!((&after[i - 1].word, &after[i].word), (Word::Number(_), Word::Kind(_) | Word::Crowd(_)));
        (1..after.len()).filter(|i| !counted(*i)).find_map(|i| {
            let starts = matches!(after[i].word, Word::Verb(_) | Word::Not)
                || matches!(after[i].word, Word::Crowd(_) | Word::Kind(_) | Word::Hero(_))
                    && has_verb(&after[i..]);
            let when = starts.then(|| self.happens(&after[..i])).flatten()?;
            has_verb(&after[i..]).then(|| (when, after[i..].to_vec()))
        })
    }

    fn happens(&mut self, lexed: &[Lex]) -> Option<When> {
        let says = |words: &[&str]| {
            lexed.iter().any(|l| l.text.split(' ').any(|t| words.contains(&t)))
        };
        let phrases: Vec<Phrase> = {
            let mut found = Vec::new();
            let mut i = 0;
            while i < lexed.len() {
                let (phrase, next) = self.phrase(lexed, i);
                found.extend(phrase);
                i = next.max(i + 1);
            }
            found
        };
        let who = phrases.iter().find_map(|p| {
            let anyone = p.items.iter().all(|i| i.head == NounHead::Pronoun(Pronoun::Anyone));
            (!anyone && !p.theirs).then(|| self.people(p)).flatten()
        });
        // "When we have ten", "once there are six hissers"
        let many = lexed.iter().find_map(|l| if let Word::Number(n) = l.word { Some(n) } else { None });
        let food = lexed.iter().any(|l| matches!(l.word, Word::Goods(_)));
        if let Some(count) = many.filter(|_| !food && (says(&["have", "got", "there", "are", "reach"]) || lexed.len() < 3)) {
            let kind = lexed.iter().find_map(|l| match l.word {
                Word::Kind(kind) => Some(kind),
                Word::Crowd(Crowd::Workers) => Some(faction_map(self.field.faction).worker),
                _ => None,
            });
            return Some(When::Have { count, kind });
        }
        if says(&["dies", "dead", "die", "died", "falls", "killed", "lost"]) {
            return who.map(When::Dies);
        }
        // "Retreat when we are losing": from then on who is hurt goes.
        if says(&["lose", "losing", "badly", "bad", "wrong"]) {
            return Some(When::Hurt(None));
        }
        if lexed.iter().any(|l| l.word == Word::Quality(Quality::Hurt)) {
            return Some(When::Hurt(who));
        }
        let foes = lexed.iter().any(|l| {
            matches!(l.word, Word::Foe(_) | Word::Animal(_) | Word::Pronoun(Pronoun::Them) | Word::Theirs)
        });
        let coming = says(&[
            "come", "comes", "coming", "attack", "attacks", "attacked", "arrive", "arrives", "close", "near",
            "closer", "approach", "approaches", "see", "sees", "spot", "show", "shows", "appear", "appears", "here", "reach",
            "reaches", "cross", "enter", "charge", "move", "range", "visible", "sight", "attacking", "shoot", "nearby",
        ]);
        if coming && (foes || says(&["attacked", "see", "attacks"])) {
            let spot = phrases.iter().find_map(|p| self.place_only(p));
            return Some(When::FoesNear(spot));
        }
        None
    }

    // --- phrases -----------------------------------------------------------

    /// The noun phrase at `i`, and where it ends.
    fn phrase(&mut self, lexed: &[Lex], start: usize) -> (Option<Phrase>, usize) {
        let mut phrase = Phrase::default();
        let mut i = start;
        while let Some((item, theirs, side, far, next)) = self.item(lexed, i) {
            phrase.theirs |= theirs;
            phrase.side = phrase.side.or(side.map(|(side, _)| side));
            phrase.screen |= side.is_some_and(|(_, screen)| screen);
            if far != Which::Nearest {
                phrase.which = far;
            }
            // "Group two, hissers attack": the hissers of group two.
            match (phrase.items.last_mut(), item.head) {
                (Some(group), NounHead::Kind(_)) if group.head == NounHead::Group => group.head = item.head,
                _ => phrase.items.push(item),
            }
            i = next;
            // "the hissers and the chonks", "hissers, chonks and Kelpie".
            let mut j = i;
            while matches!(lexed.get(j).map(|l| &l.word), Some(Word::And | Word::Comma)) {
                j += 1;
            }
            let more = j > i
                && lexed.get(j).is_some_and(|l| starts_people(&l.word))
                && phrase.items.iter().all(|p| p.head.is_people());
            if !more {
                break;
            }
            i = j;
        }
        if phrase.items.is_empty() {
            return (None, start);
        }
        // "everyone except the hissers"; also "all but two".
        while matches!(lexed.get(i).map(|l| &l.word), Some(Word::Except | Word::Not))
            && lexed.get(i + 1).is_some_and(|l| starts_people(&l.word) || l.word == Word::Unknown)
        {
            let mut j = i + 1;
            if lexed[j].word == Word::Unknown {
                phrase.lost_exception = Some(lexed[j].text.clone());
                i = j + 1;
                break;
            }
            while let Some((item, .., next)) = self.item(lexed, j) {
                phrase.except.push(item);
                j = next;
                if !matches!(lexed.get(j).map(|l| &l.word), Some(Word::And | Word::Comma))
                    || !lexed.get(j + 1).is_some_and(|l| starts_people(&l.word))
                {
                    break;
                }
                j += 1;
            }
            if j == i + 1 {
                break;
            }
            i = j;
        }
        (Some(phrase), i)
    }

    #[allow(clippy::type_complexity)]
    fn item(&mut self, lexed: &[Lex], start: usize) -> Option<(Noun, bool, Option<(Side, bool)>, Which, usize)> {
        let word = |i: usize| lexed.get(i).map(|l| &l.word);
        let mut noun = Noun { head: NounHead::None, quals: Vec::new(), count: None, all: false, group: None, definite: false };
        let (mut theirs, mut side, mut far) = (false, None, Which::Nearest);
        let mut touched = false;
        let mut i = start;
        loop {
            match word(i)? {
                Word::The => noun.definite |= lexed[i].text.starts_with("the"),
                // "The two new guys"
                Word::Filler
                    if touched
                        && word(i + 1).is_some_and(|w| is_person(w) || *w == Word::One) => {}
                Word::Mine => theirs = false,
                Word::Theirs => theirs = true,
                Word::Number(n) => {
                    noun.count = Some(Count::Exactly(*n));
                    touched = true;
                }
                Word::Half => {
                    noun.count = Some(Count::Half);
                    touched = true;
                }
                Word::Few => {
                    noun.count = Some(Count::Few);
                    touched = true;
                }
                Word::Prep(Prep::Of) if touched => {}
                Word::Quality(q) => {
                    match q {
                        Quality::Far => far = Which::Farthest,
                        Quality::Second => far = Which::Second,
                        _ => {}
                    }
                    noun.quals.push(*q);
                    touched = true;
                }
                Word::One if matches!(word(i + 1), Some(w) if starts_people(w) || *w == Word::Prep(Prep::Of)) => {
                    noun.count = Some(Count::Exactly(1));
                    touched = true;
                }
                Word::Crowd(Crowd::Everyone)
                    if lexed[i].text == "all" || lexed[i].text == "both" =>
                {
                    noun.all = true;
                    let more = matches!(word(i + 1), Some(w) if starts_people(w) && !matches!(w, Word::Side(..)));
                    if !more {
                        noun.head = NounHead::Crowd(Crowd::Everyone);
                        i += 1;
                        break;
                    }
                    touched = true;
                }
                Word::Rest => {
                    noun.head = NounHead::Rest;
                    i += 1;
                    // "the other hissers", "the other two hissers", "the rest of the army"
                    let some = match (word(i), word(i + 1)) {
                        (Some(Word::Number(n)), Some(Word::Kind(_))) => Some(*n),
                        _ => None,
                    };
                    i += usize::from(some.is_some());
                    if let Some(Word::Kind(k)) = word(i) {
                        noun.head = NounHead::Kind(*k);
                        noun.count = some.map(Count::Exactly).or(noun.count);
                        noun.quals.push(Quality::Other);
                        noun.group = None;
                        i += 1;
                    } else if matches!(word(i), Some(Word::Crowd(_) | Word::One)) {
                        i += 1;
                    }
                    break;
                }
                Word::Side(s, screen)
                    if matches!(
                        word(i + 1),
                        Some(
                            Word::Place(_) | Word::House(_) | Word::Building(_) | Word::Foe(_) | Word::One
                                | Word::Kind(_) | Word::OfField(_) | Word::Quality(_) | Word::Goods(_)
                        )
                    ) =>
                {
                    side = Some((*s, *screen));
                    touched = true;
                }
                Word::Foe(Foe::Any)
                    if matches!(
                        word(i + 1),
                        Some(
                            Word::Place(_) | Word::House(_) | Word::Building(_) | Word::Kind(_)
                                | Word::Quality(_) | Word::Foe(_) | Word::Hero(_)
                                | Word::Crowd(Crowd::Workers | Crowd::Fighters | Crowd::Heroes) | Word::One
                                | Word::ScoutKind
                        )
                    ) =>
                {
                    theirs = true;
                    touched = true;
                }
                Word::Crowd(Crowd::Group) => {
                    let Some(Word::Number(n)) = word(i + 1) else { return None };
                    noun.group = Some(*n);
                    i += 2;
                    match word(i) {
                        Some(Word::Kind(k)) => {
                            noun.head = NounHead::Kind(*k);
                            i += 1;
                        }
                        _ => noun.head = NounHead::Group,
                    }
                    break;
                }
                // "Send the wounded home": home is where they go.
                Word::Place(_)
                    if noun.quals.iter().any(|q| matches!(q, Quality::Hurt | Quality::Healthy | Quality::Idle | Quality::Selected)) =>
                {
                    break;
                }
                head => {
                    noun.head = match head {
                        Word::Kind(k) => NounHead::Kind(*k),
                        Word::ScoutKind => {
                            if lexed[i].text.starts_with("a ") && noun.count.is_none() {
                                noun.count = Some(Count::Exactly(1));
                            }
                            NounHead::Scouts
                        }
                        Word::Hero(h) => NounHead::Hero(*h),
                        Word::Crowd(c) => NounHead::Crowd(*c),
                        Word::Foe(f) => NounHead::Foe(*f),
                        Word::Animal(a) => NounHead::Animal(*a),
                        Word::Place(p) => NounHead::Place(*p),
                        Word::Side(s, screen) => NounHead::Side(*s, *screen),
                        Word::House(r) => NounHead::House(House::Role(*r)),
                        Word::Building(b) => NounHead::House(House::Kind(*b)),
                        Word::Goods(g) => NounHead::Goods(*g),
                        Word::Upgrade(u) => NounHead::Upgrade(Idea::Of(*u)),
                        Word::Invention(u) => NounHead::Upgrade(Idea::Named(*u)),
                        Word::Pronoun(p) => NounHead::Pronoun(*p),
                        Word::OfField(n) => match self.names.what[*n] {
                            Name::Place(p) => NounHead::Named(p),
                            Name::Each(set, apiece) => NounHead::Each(set, apiece),
                            Name::Next(set) => NounHead::Next(set),
                            Name::Ability(a) => NounHead::Ability(a),
                        },
                        Word::One if touched || side.is_some() => {
                            // "The fat ones" are all of them.
                            noun.all |= lexed[i].text == "ones" && noun.count.is_none();
                            NounHead::One
                        }
                        // "two go left", "the hurt retreat"
                        _ if touched => NounHead::None,
                        _ => return None,
                    };
                    if noun.head != NounHead::None {
                        i += 1;
                    }
                    break;
                }
            }
            i += 1;
            if i >= lexed.len() {
                if touched {
                    break;
                }
                return None;
            }
        }
        // "kill them all"
        if noun.head == NounHead::Pronoun(Pronoun::Them) && matches!(word(i), Some(Word::Crowd(Crowd::Everyone))) {
            noun.all = true;
            i += 1;
        }
        // "the pond in the north", "hissers that are hurt"
        loop {
            let mut j = i;
            while matches!(word(j), Some(Word::Filler)) {
                j += 1;
            }
            if noun.head.is_people()
                && let Some(Word::Quality(q)) = word(j)
            {
                noun.quals.push(*q);
                i = j + 1;
                continue;
            }
            let place = matches!(
                noun.head,
                NounHead::Place(_) | NounHead::Foe(_) | NounHead::House(_) | NounHead::Kind(_) | NounHead::One
            );
            if place && side.is_none() && matches!(word(j), Some(Word::Prep(Prep::At))) {
                let mut k = j + 1;
                while matches!(word(k), Some(Word::The)) {
                    k += 1;
                }
                if let Some(Word::Side(s, screen)) = word(k)
                    && !matches!(word(k + 1), Some(Word::Place(_)))
                {
                    side = Some((*s, *screen));
                    i = k + 1;
                    continue;
                }
            }
            break;
        }
        Some((noun, theirs, side, far, i))
    }

    // --- what a phrase can be ---------------------------------------------

    /// The phrase as people of mine.
    fn people(&mut self, phrase: &Phrase) -> Option<Who> {
        if phrase.theirs {
            return None;
        }
        let part = |noun: &Noun| -> Option<Part> {
            let head = match noun.head {
                NounHead::Kind(k) => noun.group.map_or(Head::Kind(k), |n| Head::Group(n, Some(k))),
                NounHead::Group => Head::Group(noun.group?, None),
                NounHead::Scouts => Head::Scouts,
                NounHead::Hero(h) => Head::Hero(h),
                NounHead::Animal(a) => Head::Animal(a),
                NounHead::Crowd(Crowd::Everyone) => Head::Everyone,
                NounHead::Crowd(Crowd::Fighters) => Head::Fighters,
                NounHead::Crowd(Crowd::Workers) => Head::Workers,
                NounHead::Crowd(Crowd::Heroes) => Head::Heroes,
                NounHead::Pronoun(Pronoun::Me) => Head::Me,
                NounHead::Pronoun(Pronoun::You) => Head::Listeners,
                NounHead::Pronoun(Pronoun::Them | Pronoun::It) => Head::Them,
                NounHead::Pronoun(Pronoun::Anyone) => Head::Listeners,
                NounHead::Rest => Head::Rest,
                NounHead::None | NounHead::One => Head::Anybody,
                _ => return None,
            };
            let quals = noun.quals.clone();
            let count = match (noun.count, noun.head) {
                (None, NounHead::Pronoun(Pronoun::Anyone)) => Some(Count::Exactly(1)),
                (None, NounHead::One) if !noun.all => Some(Count::Exactly(1)),
                (count, _) => count,
            };
            Some(Part { head, quals, count })
        };
        // "the hurt ones" is plural, "the big one" is one.
        let parts: Vec<Part> = phrase.items.iter().map(part).collect::<Option<_>>()?;
        let except: Vec<Part> = phrase.except.iter().map(part).collect::<Option<_>>()?;
        Some(Who { parts, except })
    }

    /// The phrase as someone to fight.
    fn target(&mut self, phrase: &Phrase) -> Option<Target> {
        let noun = phrase.items.first()?;
        let prey = match noun.head {
            NounHead::Foe(Foe::Any) => Prey::Any,
            NounHead::Foe(Foe::Leader) => Prey::Leader,
            NounHead::Kind(k) => Prey::Kind(k),
            NounHead::Hero(h) => Prey::Hero(h),
            NounHead::Animal(a) => Prey::Animal(a),
            NounHead::House(h) => Prey::House(h),
            NounHead::Crowd(Crowd::Workers) => Prey::Workers,
            NounHead::Crowd(Crowd::Heroes) => Prey::Leader,
            NounHead::Crowd(_) => Prey::Any,
            NounHead::Pronoun(Pronoun::Them | Pronoun::It | Pronoun::Anyone) => Prey::Any,
            NounHead::None | NounHead::One => Prey::Any,
            _ => return None,
        };
        let everyone = matches!(noun.head, NounHead::Crowd(Crowd::Everyone | Crowd::Fighters));
        Some(Target { prey, quals: noun.quals.clone(), side: phrase.side, all: noun.all || everyone })
    }

    /// The phrase as a place, people included: "to Kelpie".
    fn spot(&mut self, phrase: &Phrase) -> Option<Spot> {
        self.place_only(phrase).or_else(|| {
            let noun = phrase.items.first()?;
            match noun.head {
                NounHead::Foe(_) => self.target(phrase).map(Spot::Foes),
                NounHead::Kind(k) if phrase.theirs || !self.field.mine.iter().any(|u| u.kind == k) => {
                    self.target(phrase).map(Spot::Foes)
                }
                NounHead::Pronoun(Pronoun::It | Pronoun::Them) => Some(Spot::It),
                _ => self.people(phrase).map(Spot::People),
            }
        })
    }

    /// Are enemies in sight where that is?
    fn foes_at(&self, spot: &Spot) -> bool {
        let at = match spot {
            Spot::Named(i) => self.field.places.get(*i).map(|p| p.center),
            Spot::Place { word: PlaceWord::Goal, .. } => self.field.goal,
            _ => None,
        };
        // A door that is shut has to be broken.
        let shut = |at: GridPos| self.field.houses.iter().any(|h| h.bars && !h.mine && dist2(h.at, at) <= 25);
        let doors = match spot {
            Spot::Next { places } => places.iter().any(|i| shut(self.field.places[*i].center)),
            _ => at.is_some_and(shut),
        };
        doors || !self.field.sneaks && at.is_some_and(|at| self.field.seen_foes().any(|u| dist2(u.at, at) <= 36))
    }

    fn place_only(&mut self, phrase: &Phrase) -> Option<Spot> {
        let noun = phrase.items.first()?;
        let spot = match noun.head {
            NounHead::Place(PlaceWord::Base) if phrase.theirs => Spot::at(PlaceWord::TheirBase),
            NounHead::Place(word) => {
                let which = if phrase.theirs { Which::Theirs } else { phrase.which };
                Spot::Place { word, side: phrase.side, screen: phrase.screen, which }
            }
            NounHead::Named(i) => Spot::Named(i),
            NounHead::Next(set) => Spot::Next { places: self.names.sets[set].clone() },
            NounHead::Each(set, apiece) => Spot::Each { places: self.names.sets[set].clone(), apiece },
            NounHead::House(house) => Spot::House { house, theirs: phrase.theirs },
            NounHead::Side(side, screen) => Spot::Side(side, screen),
            NounHead::Goods(goods) => Spot::Goods(goods),
            _ => return None,
        };
        // "In front of here" is here.
        let plain = matches!(spot, Spot::Side(..) | Spot::Each { .. } | Spot::Place { word: PlaceWord::Here, .. });
        Some(match phrase.beside {
            Some(beside) if !plain => Spot::Beside(beside, Box::new(spot)),
            _ => spot,
        })
    }

    // --- clauses -----------------------------------------------------------

    /// One clause. `verb` is the verb of the clause before it, for "hissers
    /// left, chonks right". Gives back the verb it used.
    fn clause(&mut self, lexed: &[Lex], before: Option<Verb>) -> Result<(Clause, Option<Verb>), Said> {
        let mut parts = Parts::default();
        let mut i = 0;
        let mut prep = None;
        let mut beside = None;
        let mut passes = false;
        let mut comma = false;
        while i < lexed.len() {
            let lex = &lexed[i];
            match &lex.word {
                Word::Comma | Word::Stop => comma = true,
                Word::Filler => {
                    parts.runs |= QUIET.contains(&&*lex.text);
                    parts.trees |= ["trees", "shadows", "out of sight"].iter().any(|w| lex.text.ends_with(w));
                    // "Now let's move east": in speech these may be a name.
                    if parts.verbs.is_empty() && !LEAD_INS.contains(&lex.text.as_str()) {
                        self.loose = true;
                    }
                }
                // "everyone attack except the hissers"
                Word::Except | Word::Not if !parts.verbs.is_empty() && except_people(&lexed[i + 1..]) => {
                    if lexed[i + 1..].iter().find(|l| l.word != Word::The).is_some_and(|l| l.word == Word::Unknown) {
                        let word = lexed[i + 1..].iter().find(|l| l.word == Word::Unknown).map(|l| l.text.clone());
                        return Err(Said::Lost { word });
                    }
                    let (phrase, next) = self.phrase(lexed, i + 1);
                    if let Some(who) = phrase.and_then(|p| self.people(&p)) {
                        parts.except.extend(who.parts);
                    }
                    i = next.max(i + 1);
                    continue;
                }
                Word::And | Word::Then | Word::If | Word::Until | Word::Except => self.loose = true,
                Word::Always => parts.always = true,
                Word::Not => {
                    parts.negated = true;
                    self.loose = true;
                }
                Word::Prep(p) => {
                    prep = Some(*p);
                    beside = Beside::of(&lex.text);
                    passes = ["past", "through", "via", "by way of", "under"].contains(&&*lex.text);
                    parts.from |= *p == Prep::From;
                }
                Word::From(ways) => parts.ways.extend(*ways),
                Word::Ahead(forward) => {
                    parts.ahead = Some(*forward);
                    parts.leads |= ["in front", "up front", "to the front"].contains(&&*lex.text);
                    // "Back over the bridge" is a way home and no attack.
                    parts.runs |= !forward;
                }
                Word::Verb(verb) => {
                    parts.verbs.push((*verb, parts.phrases.len()));
                    parts.put |= ["put", "place"].contains(&&*lex.text);
                    parts.chips |= lex.text.ends_with("gpu") || lex.text.ends_with("chips");
                    parts.avoids |= *verb == Verb::Retreat
                        && ["away", "clear", "out", "avoid"].iter().any(|w| lex.text.ends_with(w))
                        && ["stay", "keep", "get away", "avoid"].iter().any(|w| lex.text.starts_with(w));
                    parts.expands |= lex.text.starts_with("expand");
                    parts.gathers |= lex.text.starts_with("gather");
                    parts.runs |= lex.text.split(' ').any(|w| RUNS.contains(&w));
                    if *verb == Verb::Flank {
                        let has = |words: &[&str]| words.iter().any(|w| lex.text.contains(w));
                        if has(&["surround", "encircl", "hem"]) {
                            parts.ways.push(Way::Round);
                        } else if has(&["behind"]) {
                            parts.ways.push(Way::Behind);
                        } else if has(&["pincer"]) {
                            parts.ways.extend([Way::Left, Way::Right]);
                        }
                    }
                    parts.along |= ["take", "bring", "lead", "guide"].contains(&&*lex.text);
                    prep = None;
                }
                Word::Unknown => {
                    // "All hisons" may be a name misheard, and is not all.
                    let beside_all = i > 0 && lexed[..i].iter().rev().find(|l| l.word != Word::The).is_some_and(|l| {
                        matches!(l.word, Word::Crowd(Crowd::Everyone)) || l.text == "every"
                    });
                    parts.all_who |= beside_all;
                    parts.unknown.push((lex.text.clone(), parts.verbs.is_empty()));
                    prep = None;
                }
                _ => {
                    let (phrase, next) = self.phrase(lexed, i);
                    match phrase {
                        Some(mut phrase) => {
                            if let Some(word) = phrase.lost_exception.take() {
                                return Err(Said::Lost { word: Some(word) });
                            }
                            phrase.prep = prep.take();
                            phrase.beside = beside.take();
                            phrase.passes = std::mem::take(&mut passes);
                            phrase.called = comma && !parts.verbs.is_empty() && phrase.prep.is_none();
                            parts.phrases.push(phrase);
                            comma = false;
                            i = next;
                            continue;
                        }
                        // "the", "your" with no name after it.
                        None => self.loose = true,
                    }
                }
            }
            i += 1;
        }
        self.frame(parts, before)
    }

    /// Give each phrase its role.
    fn frame(&mut self, mut parts: Parts, before: Option<Verb>) -> Result<(Clause, Option<Verb>), Said> {
        let mut who: Option<Who> = None;
        let lost_name = parts.unknown.first().map(|(word, _)| word.clone());

        // The verb that says what to do: "tell the hissers to hold" is hold,
        // "go kill the leader" is kill.
        let mut verb = parts.verbs.first().copied();
        for next in parts.verbs.iter().skip(1) {
            let Some((v, at)) = verb else { break };
            match (v, next.0) {
                (Verb::Stop, Verb::Train | Verb::Build | Verb::Research) => {
                    verb = Some((Verb::Cancel, at));
                    parts.phrases.clear();
                }
                (
                    Verb::Have | Verb::Go | Verb::Come | Verb::Send | Verb::Take | Verb::Use | Verb::Guard
                    | Verb::Follow,
                    _,
                ) => {
                    verb = Some(*next);
                }
                // "train more hissers"
                (Verb::Train | Verb::Build, Verb::Train) => verb = Some((Verb::Train, at)),
                (a, b) if a == b => {}
                _ => self.loose = true,
            }
        }

        // Who is told: named in front of the verb, called after a comma, or
        // said with "with".
        let verb_at = verb.map_or(usize::MAX, |(_, at)| at);
        let mut rest: Vec<Phrase> = Vec::new();
        // "Everybody at the monkeys" has no verb; who comes first is told.
        let several = parts.phrases.len() > 1;
        // "The cats at the north pond go to Lily Pond": who stands there, if
        // anybody does.
        if verb.is_some()
            && let [people, place, ..] = &parts.phrases[..]
            && verb_at >= 2
            && people.prep.is_none()
            && matches!(place.prep, Some(Prep::At | Prep::Near))
            && let Some(stand) = match place.items[0].head {
                NounHead::Named(i) => Some(Stand::Named(i)),
                NounHead::Place(word) => Some(Stand::Place(word)),
                _ => None,
            }
            && let Some(mut named) = self.people(&people.clone())
        {
            named.parts.iter_mut().for_each(|p| p.quals.push(Quality::By(stand)));
            let there = super::act::members(&named, self.field).len();
            named.parts.iter_mut().for_each(|p| {
                p.quals.pop();
            });
            if there > 0 && there < super::act::members(&named, self.field).len() {
                parts.phrases.remove(1);
                parts.phrases[0].items.iter_mut().for_each(|n| n.quals.push(Quality::By(stand)));
                verb = verb.map(|(v, at)| (v, at - 1));
            }
        }
        let verb_at = verb.map_or(usize::MAX, |(_, at)| at);
        for (i, phrase) in std::mem::take(&mut parts.phrases).into_iter().enumerate() {
            let first = i == 0 && several && phrase.prep.is_none();
            let early = if verb.is_some() { i < verb_at } else { first };
            let as_people = (early && phrase.prep != Some(Prep::To) || phrase.prep == Some(Prep::With) || phrase.called)
                .then(|| self.people(&phrase))
                .flatten();
            match as_people {
                Some(named) if who.is_none() => {
                    // "Hissers hold the bridge, everybody else attack": the others are those not named before.
                    let vague = |p: &Part| matches!(p.head, Head::Them | Head::Me | Head::Listeners)
                        || p.head == Head::Rest && before.is_none();
                    if named.parts.iter().any(vague) {
                        self.loose = true;
                    }
                    if phrase.items.iter().any(|n| n.head == NounHead::None && n.quals.is_empty()) {
                        self.loose = true;
                    }
                    who = Some(named);
                }
                _ => {
                    if early {
                        self.loose = true;
                    }
                    rest.push(phrase);
                }
            }
        }
        // A name nobody knows in front of the verb must not become everyone.
        if who.is_none()
            && let Some((word, true)) = parts.unknown.first().filter(|_| verb.is_some())
        {
            return Err(Said::Lost { word: Some(word.clone()) });
        }

        let Some((verb, _)) = verb.or_else(|| {
            self.loose |= parts.ways.is_empty();
            self.verb_for(&rest, &parts, before).map(|v| (v, 0))
        }) else {
            if let Some(word) = lost_name {
                return Err(Said::Lost { word: Some(word) });
            }
            let called = rest.iter().find_map(|p| self.people(p));
            return Err(called.map_or(Said::Lost { word: None }, |who| {
                match who.parts[..] {
                    [Part { head: Head::Group(n, None), .. }] => Said::Orders(vec![Clause {
                        who: None,
                        act: Act::CallGroup(n),
                        when: None,
                        after: false,
                        always: false,
                    }]),
                    _ => Said::Called(who),
                }
            }));
        };

        let act = self.act(verb, &mut who, &mut rest, &parts)?;
        if !parts.except.is_empty() {
            who.get_or_insert_with(|| Who::of(Head::Listeners)).except.append(&mut parts.except);
        }
        if !rest.is_empty() {
            self.loose = true;
        }
        let act = match act {
            // "They are attacking our base": nobody attacks his own.
            Act::Take(spot @ Spot::Place { word: PlaceWord::Base, .. }) => Act::Guard(spot),
            // "Send a scout"
            Act::Go(None) if who.as_ref().is_some_and(|w| matches!(w.parts[..], [Part { head: Head::Scouts, .. }])) => {
                Act::Scout(None)
            }
            act => act,
        };
        let act = if parts.negated { refrain(act) } else { Some(act) };
        let Some(act) = act else { return Err(Said::Lost { word: None }) };
        if let Some(word) = lost_name {
            self.loose = true;
            // "attack the zebras": not just anyone.
            let vague = match &act {
                Act::Attack(t) => t.prey == Prey::Any && t.quals.is_empty() && !t.all,
                Act::Go(None) | Act::Scout(None) | Act::Hold | Act::Patrol(None) | Act::Train { kind: None, .. } => true,
                _ => false,
            };
            // "select all hisons": not all of them.
            let all = parts.all_who && who.as_ref().is_some_and(|w| w.parts.iter().any(|p| p.head == Head::Everyone));
            if vague || all {
                return Err(Said::Lost { word: Some(word) });
            }
            self.skipped.extend(parts.unknown.drain(..).map(|(w, _)| w));
        }
        Ok((Clause { who, act, when: None, after: false, always: parts.always }, Some(verb)))
    }

    /// No verb was said: "hissers to the pond", "north!".
    fn verb_for(&mut self, rest: &[Phrase], parts: &Parts, before: Option<Verb>) -> Option<Verb> {
        let is = |test: fn(&NounHead) -> bool| rest.iter().any(|p| p.items.iter().any(|n| test(&n.head)));
        if is(|h| matches!(h, NounHead::Ability(_))) {
            return Some(Verb::Use);
        }
        // "Bandits to group one"
        if rest.iter().any(|p| p.items[0].head == NounHead::Group && matches!(p.prep, Some(Prep::To | Prep::At))) {
            return Some(Verb::SetGroup);
        }
        // "Chonks from the front, hissers from behind"
        if !parts.ways.is_empty() {
            return Some(Verb::Attack);
        }
        // "..., hissers behind them"
        if rest.iter().any(|p| p.prep == Some(Prep::Behind) && beside(p)) {
            return Some(Verb::Go);
        }
        if let Some(verb) = before
            && !rest.is_empty()
        {
            return Some(verb);
        }
        // "At them!", "everybody at the monkeys"
        let at_foe = |p: &Phrase| {
            matches!(p.prep, Some(Prep::At | Prep::To))
                && (p.theirs
                    || p.items[0].head == NounHead::One && p.items[0].quals.iter().any(|q| matches!(q, Quality::Big | Quality::Small | Quality::Near))
                    || matches!(p.items[0].head, NounHead::Foe(_) | NounHead::Pronoun(Pronoun::Them)))
        };
        if rest.iter().any(at_foe) {
            return Some(Verb::Attack);
        }
        if rest.iter().any(|p| self.place_only(p).is_some()) || parts.ahead.is_some() {
            return Some(Verb::Go);
        }
        // "Everyone to Kelpie!"
        if rest.iter().any(|p| p.prep == Some(Prep::To) && self.people(p).is_some()) {
            return Some(Verb::Go);
        }
        None
    }

    fn act(&mut self, verb: Verb, who: &mut Option<Who>, rest: &mut Vec<Phrase>, parts: &Parts) -> Result<Act, Said> {
        // "Set a trap", "block the bridge with a hairball": the trick says what is meant.
        let trick = |p: &Phrase| matches!(p.items[0].head, NounHead::Ability(id) if aim_of(id) != Aim::Here);
        let verb = if rest.iter().any(trick) { Verb::Use } else { verb };
        // "From the north and the south", "from behind": where it comes from.
        let comes = matches!(verb, Verb::Attack | Verb::Take | Verb::Flank | Verb::Go | Verb::Come | Verb::Send | Verb::Have);
        let side = |p: &Phrase| matches!(p.items[0].head, NounHead::Side(..)) && p.prep != Some(Prep::To);
        // "Sneak past the patrols through the trees", "follow the arrow but keep to the trees"
        let woods = |p: &Phrase| p.passes && matches!(p.items[0].head, NounHead::Place(PlaceWord::Woods));
        let by_trees = rest.iter().any(woods) && (parts.runs || self.field.sneaks) || parts.trees;
        let past_them = parts.runs && rest.iter().any(|p| p.passes && self.is_foe(p));
        if matches!(verb, Verb::Go | Verb::Follow | Verb::Take | Verb::Send) && (by_trees || past_them) {
            rest.retain(|p| !p.passes);
            let to = rest.iter().position(|p| self.place_only(p).is_some()).map(|at| rest.remove(at));
            return Ok(Act::Sneak(to.and_then(|p| self.place_only(&p))));
        }
        // "Chonks in front", "keep the chonks in front"
        if parts.leads && !rest.iter().any(|p| self.place_only(p).is_some()) {
            if who.is_none()
                && let Some(at) = rest.iter().position(|p| !p.theirs && self.people(p).is_some())
            {
                *who = self.people(&rest.remove(at));
            }
            let some = |p: &Part| !matches!(p.head, Head::Everyone | Head::Fighters | Head::Listeners) || p.count.is_some();
            if who.as_ref().is_some_and(|w| w.parts.iter().all(some)) {
                return Ok(Act::Lead);
            }
        }
        // "Kelpie in the middle" of them all, and not of the map.
        let middle = |p: &Phrase| {
            matches!(p.items[0].head, NounHead::Place(PlaceWord::Middle)) && p.prep == Some(Prep::At) && p.side.is_none()
        };
        if parts.verbs.iter().all(|(v, _)| matches!(v, Verb::Have | Verb::Send | Verb::Hold))
            && rest.iter().any(middle)
            && let Some([Part { head: Head::Hero(_), .. }]) = who.as_ref().map(|w| &w.parts[..])
        {
            rest.clear();
            let ward = who.take().unwrap_or_default();
            *who = Some(Who { parts: vec![Part::of(Head::Everyone)], except: Vec::new() });
            return Ok(Act::Protect(ward));
        }
        // "Back over the bridge": to the other bank, and nobody stops to fight.
        let bank = |this: &Self, p: &Phrase| {
            matches!(p.prep, Some(Prep::At)) && match p.items[0].head {
                NounHead::Named(i) => this.crosses(i),
                NounHead::Place(word) => matches!(word, PlaceWord::Bridge | PlaceWord::Ford | PlaceWord::River),
                _ => false,
            }
        };
        if parts.runs
            && matches!(verb, Verb::Go | Verb::Come | Verb::Retreat | Verb::Cross | Verb::Send)
            && let Some(at) = rest.iter().position(|p| bank(self, p) || verb == Verb::Cross && self.place_only(p).is_some())
        {
            let place = self.place_only(&rest.remove(at)).ok_or(Said::Lost { word: None })?;
            return Ok(Act::Go(Some(Spot::Beside(Beside::Across, Box::new(place)))));
        }
        // "Go behind the ford" is a walk.
        if verb == Verb::Flank
            && parts.ways == [Way::Behind]
            && let Some(at) = rest.iter().position(|p| !p.theirs && self.place_only(p).is_some())
        {
            let place = self.place_only(&rest.remove(at)).ok_or(Said::Lost { word: None })?;
            let theirs = matches!(place, Spot::Place { word: PlaceWord::TheirBase | PlaceWord::Camp | PlaceWord::Front, .. });
            let beside = if theirs { None } else { Some(Act::Go(Some(Spot::Beside(Beside::Behind, Box::new(place.clone()))))) };
            return Ok(beside.unwrap_or(Act::Strike { at: Some(place), from: vec![Way::Behind] }));
        }
        // "Bandits to group one"
        if let Some(at) = rest.iter().position(|p| p.items[0].head == NounHead::Group && matches!(p.prep, Some(Prep::To | Prep::At)))
            && let Some(n) = rest[at].items[0].group
            && (who.is_some() || rest.len() > 1)
            && self.field.groups.get(n).is_none_or(Vec::is_empty)
        {
            rest.remove(at);
            if who.is_none() && !rest.is_empty() {
                *who = self.people(&rest.remove(0));
            }
            rest.clear();
            return Ok(Act::SetGroup(n));
        }
        if comes && (!parts.ways.is_empty() || parts.from && rest.iter().any(side)) {
            return Ok(self.strike(verb, who, rest, parts));
        }
        // "hold the hissers back": people named as the object of a verb that
        // takes none are the ones told.
        let objects_are_people = matches!(
            verb,
            Verb::Go | Verb::Come | Verb::Send | Verb::Retreat | Verb::Hold | Verb::Stop | Verb::Spread
                | Verb::Regroup | Verb::Flank | Verb::Cross | Verb::Hide | Verb::Patrol | Verb::Select
                | Verb::Gather | Verb::Take | Verb::SetGroup | Verb::Scout | Verb::Have
        );
        if objects_are_people && who.is_none() {
            let at = rest.iter().position(|p| {
                p.prep.is_none()
                    && !p.theirs
                    && p.items.iter().all(|n| n.head.is_people())
                    && !(matches!(verb, Verb::Take | Verb::Have | Verb::Scout) && self.only_theirs(p))
                    && !(verb == Verb::SetGroup && p.items[0].head == NounHead::Group)
                    && !(verb == Verb::Select && p.items[0].head == NounHead::Group)
            });
            if let Some(at) = at {
                let phrase = rest.remove(at);
                // "stop it", "hold it" speak of nobody.
                let it = phrase.items.iter().all(|n| n.head == NounHead::Pronoun(Pronoun::It));
                if !it {
                    *who = self.people(&phrase);
                }
            }
        }
        let spot = |this: &mut Self, rest: &mut Vec<Phrase>| -> Option<Spot> {
            // "Through the trees to the arrow" goes to the arrow.
            let end = rest.iter().rposition(|p| p.prep == Some(Prep::To) && this.place_only(p).is_some());
            // "Everybody in the middle attacks at the east post": where they are
            // comes first, where they go comes last.
            let at = |p: &Phrase| matches!(p.prep, Some(Prep::At));
            let last = rest.iter().rposition(|p| at(p) && this.place_only(p).is_some());
            let place =
                end.or(last).or_else(|| rest.iter().position(|p| this.place_only(p).is_some()));
            let at = place.or_else(|| {
                rest.iter().position(|p| p.prep.is_some_and(|p| !matches!(p, Prep::With | Prep::From | Prep::For)))
            });
            let found = at.and_then(|at| {
                let phrase = rest.remove(at);
                this.spot(&phrase)
            });
            // "The wheel at the shell hall"
            let beside = rest.iter().position(|p| {
                matches!(p.prep, Some(Prep::At | Prep::Near)) && matches!(p.items[0].head, NounHead::Named(_))
            });
            let found = match (found, beside) {
                (Some(Spot::Next { places }), Some(at)) => {
                    let NounHead::Named(there) = rest.remove(at).items[0].head else { unreachable!() };
                    let center = |i: usize| this.field.places[i].center;
                    places.into_iter().min_by_key(|i| dist2(center(*i), center(there))).map(Spot::Named)
                }
                (found, _) => found,
            };
            found.or(match parts.ahead {
                Some(true) => Some(Spot::Ahead),
                Some(false) => Some(Spot::Back),
                None => None,
            })
        };

        Ok(match verb {
            // "Clear the glitter", "send the magpies to the glitter"
            Verb::Attack | Verb::Take | Verb::Go | Verb::Send | Verb::Have
                if let Some(at) = rest.iter().position(|p| p.items[0].head == NounHead::Goods(Goods::Glitter)) =>
            {
                rest.remove(at);
                Act::Gather(Goods::Glitter, spot(self, rest))
            }
            Verb::Attack => {
                // "Hissers, attack the chonk": theirs, even if only I have one.
                let named = who.is_some();
                let foe = rest.iter().position(|p| {
                    let kind = matches!(p.items[0].head, NounHead::Kind(_)) && p.prep != Some(Prep::With);
                    self.is_foe(p) || kind && (named || p.items[0].definite)
                });
                if let Some(at) = foe {
                    let phrase = rest.remove(at);
                    let target = self.target(&phrase).ok_or(Said::Lost { word: None })?;
                    let crowd = matches!(target.prey, Prey::Any | Prey::Animal(_) | Prey::Kind(_));
                    // "Attack the mice at the lily pond": there, not the
                    // nearest mouse somewhere else.
                    match spot(self, rest) {
                        Some(Spot::Place { word: PlaceWord::Here, .. }) => Act::Attack(target),
                        // "Kill the workers at the pond" are not at ours.
                        Some(Spot::Place { word: PlaceWord::Pond | PlaceWord::Lake, .. })
                            if matches!(target.prey, Prey::Workers) || matches!(target.prey, Prey::Kind(k) if k.is_worker()) =>
                        {
                            Act::Attack(target)
                        }
                        // "Smash the barricade at the south gate"
                        Some(place @ Spot::Named(_)) if matches!(target.prey, Prey::House(_)) => Act::Take(place),
                        Some(place @ (Spot::Named(_) | Spot::Place { .. })) if crowd => Act::Take(place),
                        _ => Act::Attack(target),
                    }
                } else if let Some(place) = spot(self, rest) {
                    match place {
                        Spot::Ahead => Act::Attack(ANY),
                        Spot::Place { word: PlaceWord::Front, .. } => Act::Attack(ANY),
                        Spot::It | Spot::People(_) => Act::Attack(ANY),
                        Spot::Foes(target) => Act::Attack(target),
                        place => Act::Take(place),
                    }
                } else {
                    // "attack hissers!": mine, for they have none.
                    if who.is_none()
                        && let Some(at) = rest.iter().position(|p| self.people(p).is_some())
                    {
                        let phrase = rest.remove(at);
                        *who = self.people(&phrase);
                        self.loose = true;
                    }
                    Act::Attack(ANY)
                }
            }
            // "Patches, take the rest to Lily Pond", "Kelpie, bring the hissers"
            Verb::Take | Verb::Send
                if who.is_some()
                    && parts.along
                    && let Some(at) = rest.iter().position(|p| {
                        p.prep.is_none() && !p.theirs && p.items.iter().all(|n| n.head.is_people() && n.head != NounHead::None)
                    })
                    && let Some(more) = self.people(&rest[at].clone())
                    && (rest[at].items[0].count.is_some() || !self.only_theirs(&rest[at].clone())) =>
            {
                rest.remove(at);
                let leader = who.clone();
                if let Some(who) = who.as_mut() {
                    who.parts.extend(more.parts);
                }
                // "Take half of them, and ...": they come along.
                match (spot(self, rest), leader) {
                    (None, Some(leader)) => Act::Follow(leader),
                    (place, _) => Act::Go(place),
                }
            }
            // "Hissers behind the chonks"
            Verb::Go | Verb::Send
                if who.is_some()
                    && rest.iter().any(|p| beside(p)) =>
            {
                let at = rest.iter().position(|p| beside(p)).unwrap_or(0);
                let phrase = rest.remove(at);
                self.people(&phrase).map(Act::Follow).ok_or(Said::Lost { word: None })?
            }
            // "Send the scroungers for scrap"
            Verb::Go | Verb::Send | Verb::Come
                if let Some(at) = rest.iter().position(|p| {
                    p.prep == Some(Prep::For) && matches!(p.items[0].head, NounHead::Goods(_))
                }) =>
            {
                let NounHead::Goods(goods) = rest.remove(at).items[0].head else { unreachable!() };
                Act::Gather(goods, spot(self, rest))
            }
            // "Put another tower up north"
            Verb::Send
                if let Some(at) = rest.iter().position(|p| p.prep.is_none() && matches!(p.items[0].head, NounHead::House(_)))
                    && parts.put =>
            {
                let phrase = rest.remove(at);
                let NounHead::House(house) = phrase.items[0].head else { unreachable!() };
                Act::Build { house, count: phrase.items[0].count.map_or(1, number), near: spot(self, rest) }
            }
            Verb::Go | Verb::Come | Verb::Send => match spot(self, rest) {
                Some(Spot::Back) => Act::Retreat,
                Some(Spot::Foes(target)) => Act::Attack(target),
                Some(Spot::It) if verb != Verb::Come => Act::Go(Some(Spot::It)),
                // "Everybody into the canyon", where the mice are.
                Some(place) if !parts.runs && self.foes_at(&place) => Act::Take(place),
                Some(place) => Act::Go(Some(place)),
                None if verb == Verb::Come => {
                    Act::Go(Some(Spot::at(PlaceWord::Here)))
                }
                None => {
                    // "go Kelpie": no place, but someone to go to.
                    if let Some(at) = rest.iter().position(|p| self.is_foe(p)) {
                        let phrase = rest.remove(at);
                        return self.target(&phrase).map(Act::Attack).ok_or(Said::Lost { word: None });
                    }
                    // "Send" and "pull" want someone or somewhere.
                    if verb == Verb::Send && who.is_none() {
                        return Err(Said::Lost { word: parts.unknown.first().map(|(w, _)| w.clone()) });
                    }
                    Act::Go(None)
                }
            },
            // "Everybody take the ruins" is no walk, "take the hissers to the ruins" is.
            Verb::Take if rest.iter().any(|p| p.prep.is_none() && self.place_only(p).is_some()) => {
                Act::Take(spot(self, rest).ok_or(Said::Lost { word: None })?)
            }
            Verb::Take => match spot(self, rest) {
                Some(place) if who.is_some() => Act::Go(Some(place)),
                Some(place) => Act::Take(place),
                None => {
                    let at = rest.iter().position(|p| self.is_foe(p));
                    match at.map(|at| rest.remove(at)).and_then(|p| self.target(&p)) {
                        Some(target) => Act::Attack(target),
                        None => return Err(Said::Lost { word: None }),
                    }
                }
            },
            Verb::Have if rest.iter().any(|p| p.items[0].group.is_some()) => {
                // "make the hissers group one"
                let group = rest.iter().find_map(|p| p.items[0].group);
                rest.clear();
                Act::SetGroup(group.ok_or(Said::Lost { word: None })?)
            }
            Verb::Have => {
                // "get the leader", "make a hisser", "I want a cat tree"
                let Some(phrase) = (!rest.is_empty()).then(|| rest.remove(0)) else {
                    // The people were taken for the ones told.
                    let worker = faction_map(self.field.faction).worker;
                    let works = |w: &Who| matches!(w.parts[..], [Part { head: Head::Workers, .. }]).then_some(worker);
                    if let Some(kind) = who.as_ref().and_then(|w| one_kind(w).or(works(w))) {
                        let count = who.take().map_or(1, |w| count_of(&w));
                        return Ok(Act::Train { kind: Some(kind), scout: false, count, up_to: None });
                    }
                    return Err(who.take().map_or(Said::Lost { word: None }, |w| {
                        if w.parts.iter().any(|p| p.head == Head::Them) {
                            Said::Orders(vec![Clause {
                                who: None,
                                act: Act::Attack(ANY),
                                when: None,
                                after: false,
                                always: false,
                            }])
                        } else {
                            Said::Called(w)
                        }
                    }));
                };
                let noun = &phrase.items[0];
                match noun.head {
                    NounHead::House(house) if !phrase.theirs => {
                        let count = noun.count.map_or(1, number);
                        let near = spot(self, rest);
                        Act::Build { house, count, near }
                    }
                    NounHead::Goods(goods) => Act::Gather(goods, None),
                    NounHead::Upgrade(idea) => Act::Research(Some(idea)),
                    // "Get a nuisance" is mine to train, whoever has one too.
                    NounHead::Kind(kind) if !self.is_foe(&phrase) || !phrase.theirs && !noun.definite && self.trains(kind) => {
                        Act::Train { kind: Some(kind), scout: false, count: noun.count.map_or(1, number), up_to: None }
                    }
                    _ if self.place_only(&phrase).is_some() => {
                        rest.insert(0, phrase);
                        Act::Go(spot(self, rest))
                    }
                    _ => self.target(&phrase).map(Act::Attack).ok_or(Said::Lost { word: None })?,
                }
            }
            Verb::Retreat if parts.avoids => {
                rest.clear();
                Act::Retreat
            }
            Verb::Retreat | Verb::StepBack => {
                // "Retreat from the bridge" does not go there.
                rest.retain(|p| p.prep != Some(Prep::From));
                match spot(self, rest) {
                    None if verb == Verb::StepBack => Act::Go(Some(Spot::Aside)),
                    Some(Spot::Back | Spot::It) | None => Act::Retreat,
                    Some(Spot::Place { word: PlaceWord::Base | PlaceWord::Start, .. }) => Act::Retreat,
                    // "pull back from the enemy"
                    Some(Spot::Foes(_)) => Act::Retreat,
                    Some(place) => Act::Go(Some(place)),
                }
            }
            Verb::Hold => match spot(self, rest) {
                Some(Spot::Place { word: PlaceWord::Here, .. } | Spot::Back | Spot::Ahead | Spot::It) => Act::Hold,
                Some(Spot::People(ward)) => Act::Protect(ward),
                Some(Spot::Foes(_)) | None => {
                    // "hold off the monkeys"
                    rest.retain(|p| !self.is_foe(p));
                    Act::Hold
                }
                Some(place) => Act::Guard(place),
            },
            Verb::Guard => {
                let people = rest.iter().position(|p| {
                    p.prep.is_none_or(|p| p == Prep::Of || p == Prep::Near)
                        && !p.theirs
                        && p.items.iter().all(|n| n.head.is_people() && n.head != NounHead::Pronoun(Pronoun::It))
                });
                if let Some(at) = people {
                    let phrase = rest.remove(at);
                    match self.people(&phrase) {
                        Some(ward) => Act::Protect(ward),
                        None => Act::Hold,
                    }
                } else {
                    match spot(self, rest) {
                        // "Everyone back to defend!"
                        Some(Spot::Back) if self.field.my_base().is_some() => Act::Guard(Spot::at(PlaceWord::Base)),
                        Some(Spot::Place { word: PlaceWord::Here, .. } | Spot::Ahead | Spot::Back) => Act::Hold,
                        Some(place) => Act::Guard(place),
                        None => {
                            let base = self.field.my_base().is_some();
                            let it = rest.iter().position(|p| p.items[0].head == NounHead::Pronoun(Pronoun::It));
                            match it {
                                Some(at) => {
                                    rest.remove(at);
                                    Act::Guard(Spot::It)
                                }
                                // "Defend!" is for what we have to lose.
                                None if base => Act::Guard(Spot::at(PlaceWord::Base)),
                                None => Act::Hold,
                            }
                        }
                    }
                }
            }
            // "Follow the trail"
            Verb::Follow if rest.iter().any(|p| self.place_only(p).is_some()) => Act::Go(spot(self, rest)),
            Verb::Follow => {
                let at = rest.iter().position(|p| self.people(p).is_some());
                match at.map(|at| rest.remove(at)).and_then(|p| self.people(&p)) {
                    Some(leader) => Act::Follow(leader),
                    // Whoever was told last, or else Kelpie.
                    None => Act::Follow(Who::of(Head::Them)),
                }
            }
            Verb::Stop => Act::Stop,
            // "Spread out over the ponds"
            Verb::Spread if rest.iter().any(|p| matches!(p.items.first().map(|n| n.head), Some(NounHead::Each(..)))) => {
                let at = rest.iter().position(|p| matches!(p.items[0].head, NounHead::Each(..))).unwrap_or(0);
                let phrase = rest.remove(at);
                self.place_only(&phrase).map(Act::Guard).ok_or(Said::Lost { word: None })?
            }
            Verb::Spread => {
                rest.clear();
                Act::Spread
            }
            Verb::Regroup => Act::Regroup(spot(self, rest)),
            Verb::Scout => match spot(self, rest) {
                Some(place) => Act::Scout(Some(place)),
                None => match rest.iter().position(|p| self.is_foe(p)) {
                    Some(at) => {
                        let phrase = rest.remove(at);
                        Act::Scout(self.target(&phrase).map(Spot::Foes))
                    }
                    None => Act::Scout(None),
                },
            },
            // "Surround Jinx": not an order to Jinx.
            Verb::Flank
                if let Some([Part { head: Head::Hero(h), .. }]) = who.as_ref().map(|w| &w.parts[..])
                    && !self.field.mine.iter().any(|u| u.goes_by(*h)) =>
            {
                let hero = Target { prey: Prey::Hero(*h), ..ANY };
                *who = None;
                Act::Strike { at: Some(Spot::Foes(hero)), from: vec![Way::Left] }
            }
            Verb::Flank => match rest.iter().position(|p| matches!(p.items[0].head, NounHead::Side(..))) {
                Some(at) => {
                    let NounHead::Side(side, _) = rest.remove(at).items[0].head else { unreachable!() };
                    Act::Strike { at: self.struck(who, rest), from: vec![Way::flank(Some(side))] }
                }
                None => Act::Strike { at: self.struck(who, rest), from: vec![Way::flank(None)] },
            },
            Verb::Patrol => Act::Patrol(spot(self, rest)),
            Verb::Cross => Act::Cross(spot(self, rest)),
            Verb::Hide => Act::Hide(spot(self, rest)),
            // "Somebody fetch Kelpie"
            Verb::Gather
                if let Some(at) = rest.iter().position(|p| matches!(p.items[0].head, NounHead::Hero(_)) && p.prep.is_none()) =>
            {
                let phrase = rest.remove(at);
                self.people(&phrase).map(Act::Protect).ok_or(Said::Lost { word: None })?
            }
            Verb::Gather => {
                let goods = rest.iter().rposition(|p| matches!(p.items[0].head, NounHead::Goods(_)));
                // "Steal their food"
                let theirs = goods.is_some_and(|at| rest[at].theirs);
                let goods = goods.map(|at| rest.remove(at).items[0].head);
                // "Gather the army at the caves": soldiers gather, workers fetch.
                let fighters = who.as_ref().is_some_and(|w| {
                    w.parts.iter().all(|p| match p.head {
                        Head::Everyone | Head::Fighters => true,
                        Head::Kind(kind) => !kind.is_worker(),
                        _ => false,
                    })
                });
                // "Gather in front of our base!": whoever is meant, there is nothing to eat.
                let meet = parts.gathers
                    && who.is_none()
                    && rest.iter().any(|p| self.place_only(p).is_some_and(|spot| !self.feeds(&spot)));
                if goods.is_none() && !parts.chips && (fighters || meet) {
                    let there = spot(self, rest);
                    if there.is_some() || parts.gathers {
                        return Ok(Act::Regroup(there));
                    }
                }
                let goods = match goods {
                    Some(NounHead::Goods(g)) => g,
                    _ if parts.chips => Goods::Only(ResourceType::GpuCores),
                    _ => Goods::Any,
                };
                let near = spot(self, rest);
                // "Pick up the stick", which is no food.
                if goods == Goods::Any
                    && let Some(there @ Spot::Named(_)) = &near
                    && !self.feeds(there)
                    && !self.field.mine.iter().any(|u| u.is_worker())
                {
                    return Ok(Act::Take(there.clone()));
                }
                Act::Gather(goods, if theirs { near.or(Some(Spot::at(PlaceWord::TheirBase))) } else { near })
            }
            Verb::Build => {
                let house = rest.iter().position(|p| matches!(p.items[0].head, NounHead::House(_)));
                match house {
                    Some(at) => {
                        let phrase = rest.remove(at);
                        let NounHead::House(house) = phrase.items[0].head else { unreachable!() };
                        let count = phrase.items[0].count.map_or(1, number);
                        Act::Build { house, count, near: spot(self, rest) }
                    }
                    // "Expand to the other pond": a house for what is fetched there.
                    None if parts.expands => {
                        let pond = || Spot::Place { word: PlaceWord::Pond, side: None, screen: false, which: Which::Second };
                        let near = spot(self, rest).unwrap_or_else(pond);
                        rest.clear();
                        Act::Build { house: House::Role(Role::Refinery), count: 1, near: Some(near) }
                    }
                    None => {
                        // "build a hisser", "build a base"
                        let kind = who.as_ref().and_then(one_kind).or_else(|| {
                            let at = rest.iter().position(|p| matches!(p.items[0].head, NounHead::Kind(_)))?;
                            self.people(&rest.remove(at)).as_ref().and_then(one_kind)
                        });
                        let army = |p: &Phrase| matches!(p.items[0].head, NounHead::Crowd(Crowd::Fighters | Crowd::Everyone));
                        if kind.is_none()
                            && let Some(at) = rest.iter().position(army)
                        {
                            let count = rest.remove(at).items[0].count.map_or(0, number);
                            return Ok(Act::Train { kind: None, scout: false, count, up_to: None });
                        }
                        match kind {
                            Some(kind) => Act::Train { kind: Some(kind), scout: false, count: 1, up_to: None },
                            None => {
                                let word = parts.unknown.first().map(|(w, _)| w.clone());
                                return Err(Said::Lost { word });
                            }
                        }
                    }
                }
            }
            Verb::Train => {
                // "Two more builders": the number stands by itself.
                let bare = |p: &Phrase| p.items[0].head == NounHead::None && p.items[0].quals.is_empty();
                let number_alone = (rest.len() > 1)
                    .then(|| rest.iter().position(|p| bare(p) && p.items[0].count.is_some()))
                    .flatten()
                    .map(|at| rest.remove(at).items[0].count)
                    .flatten();
                let at = rest.iter().position(|p| {
                    p.prep != Some(Prep::At)
                        && matches!(p.items[0].head, NounHead::Kind(_) | NounHead::Scouts | NounHead::Crowd(_) | NounHead::None | NounHead::One | NounHead::Animal(_) | NounHead::House(_) | NounHead::Goods(_) | NounHead::Pronoun(_))
                });
                let phrase = at.map(|at| rest.remove(at));
                let noun = phrase.as_ref().map(|p| &p.items[0]);
                // "Two more scroungers"
                let before = match who.as_ref().map(|w| &w.parts[..]) {
                    Some([Part { head: Head::Anybody, quals, count }]) if quals.is_empty() => *count,
                    _ => None,
                };
                let count = noun.and_then(|n| n.count).or(number_alone).or(before).map_or(1, number);
                match noun.map(|n| n.head) {
                    // "more barracks", "more food"
                    Some(NounHead::House(house)) => Act::Build { house, count, near: spot(self, rest) },
                    Some(NounHead::Goods(goods)) => Act::Gather(goods, None),
                    Some(NounHead::Kind(kind)) => Act::Train { kind: Some(kind), scout: false, count, up_to: None },
                    Some(NounHead::Scouts) => Act::Train { kind: None, scout: true, count, up_to: None },
                    // "Something big", "flying units"
                    _ if noun.is_some_and(|n| self.kind_with(&n.quals).is_some()) => {
                        let many = noun.is_some_and(|n| n.head.is_people() && n.head != NounHead::One && n.count.is_none());
                        let kind = noun.and_then(|n| self.kind_with(&n.quals));
                        Act::Train { kind, scout: false, count: if many { 3 } else { count }, up_to: None }
                    }
                    // "Make an army", "more fighters": as many as we can pay for.
                    Some(NounHead::Crowd(Crowd::Fighters | Crowd::Everyone))
                        if !matches!(noun.and_then(|n| n.count), Some(Count::Exactly(_))) =>
                    {
                        Act::Train { kind: None, scout: false, count: 0, up_to: None }
                    }
                    Some(NounHead::Crowd(Crowd::Workers)) => {
                        let worker = faction_map(self.field.faction).worker;
                        Act::Train { kind: Some(worker), scout: false, count, up_to: None }
                    }
                    _ => Act::Train { kind: None, scout: false, count, up_to: None },
                }
            }
            Verb::Research => {
                let at = rest.iter().position(|p| matches!(p.items[0].head, NounHead::Upgrade(_)));
                match at.map(|at| rest.remove(at).items[0].head) {
                    Some(NounHead::Upgrade(idea)) => Act::Research(Some(idea)),
                    _ => {
                        rest.clear();
                        Act::Research(None)
                    }
                }
            }
            Verb::Use => {
                let at = rest.iter().position(|p| matches!(p.items[0].head, NounHead::Ability(_)));
                let Some(NounHead::Ability(id)) = at.map(|at| rest.remove(at).items[0].head) else {
                    return Err(Said::Lost { word: parts.unknown.first().map(|(w, _)| w.clone()) });
                };
                let foe = rest.iter().position(|p| self.is_foe(p)).map(|at| rest.remove(at));
                let at = foe.and_then(|p| self.target(&p));
                let place = if aim_of(id) == Aim::Spot { spot(self, rest) } else { None };
                if who.is_none()
                    && let Some(at) = rest.iter().position(|p| self.people(p).is_some())
                {
                    let phrase = rest.remove(at);
                    *who = self.people(&phrase);
                }
                Act::Ability { id, at, spot: place }
            }
            Verb::Select => match rest.iter().find_map(|p| p.items[0].group) {
                Some(n) if who.is_none() => {
                    rest.clear();
                    Act::CallGroup(n)
                }
                // "Select" alone names nobody.
                _ if who.is_none() => return Err(Said::Lost { word: parts.unknown.first().map(|(w, _)| w.clone()) }),
                _ => Act::Select,
            },
            Verb::Deselect => {
                rest.clear();
                Act::Deselect
            }
            Verb::SetGroup => {
                let number = |noun: &Noun| noun.group.or(match noun.count {
                    Some(Count::Exactly(n)) => Some(n),
                    _ => None,
                });
                let group = rest.iter().find_map(|p| number(&p.items[0]));
                // "make group one hissers": the one is the group.
                let one = who.as_mut().and_then(|w| w.parts.first_mut()).and_then(|p| match p.count.take() {
                    Some(Count::Exactly(n)) => Some(n),
                    _ => None,
                });
                rest.clear();
                Act::SetGroup(group.or(one).ok_or(Said::Lost { word: None })?)
            }
            Verb::Cancel => {
                let training = parts.verbs.iter().any(|(v, _)| matches!(v, Verb::Train | Verb::Build | Verb::Stop));
                rest.clear();
                if training { Act::CancelTraining } else { Act::Forget }
            }
            // "New ones to the front" is not among the enemy.
            Verb::Rally => match spot(self, rest) {
                Some(Spot::Place { word: PlaceWord::Front, .. } | Spot::Ahead) => {
                    Act::Rally(Some(Spot::Beside(Beside::Front, Box::new(Spot::at(PlaceWord::Base)))))
                }
                place => Act::Rally(place),
            },
            // "Fix up the north heap": what fell has to be built anew.
            Verb::Heal if rest.iter().any(|p| matches!(self.place_only(p), Some(s) if !matches!(s, Spot::Side(..)))) => {
                let near = spot(self, rest);
                rest.clear();
                Act::Mend(near)
            }
            Verb::Heal => {
                rest.clear();
                Act::Heal
            }
            Verb::Rest => {
                rest.clear();
                Act::Rest
            }
            // "Wait in front of the ford"
            Verb::Wait => match spot(self, rest) {
                Some(place) if !matches!(place, Spot::Place { word: PlaceWord::Here, .. } | Spot::It | Spot::People(_) | Spot::Foes(_)) => {
                    rest.clear();
                    Act::Guard(place)
                }
                _ => {
                    rest.clear();
                    Act::Hold
                }
            },
        })
    }

    /// An attack from the sides that were said.
    fn strike(&mut self, verb: Verb, who: &mut Option<Who>, rest: &mut Vec<Phrase>, parts: &Parts) -> Act {
        let mut from = parts.ways.clone();
        rest.retain(|p| match p.items[0].head {
            NounHead::Side(side, screen) => {
                from.push(if verb == Verb::Flank && screen { Way::flank(Some(side)) } else { Way::From(side) });
                false
            }
            _ => true,
        });
        // "Surround them from all sides" says it twice.
        from.sort_by_key(|way| format!("{way:?}"));
        from.dedup();
        Act::Strike { at: self.struck(who, rest), from }
    }

    /// Whom or what an attack goes for; and who goes, when that was said behind
    /// the verb: "surround them with the nuisances".
    fn struck(&mut self, who: &mut Option<Who>, rest: &mut Vec<Phrase>) -> Option<Spot> {
        if let Some(at) = rest.iter().position(|p| self.place_only(p).is_some()) {
            let phrase = rest.remove(at);
            rest.clear();
            return self.place_only(&phrase);
        }
        if who.is_none()
            && let Some(at) = rest.iter().position(|p| p.prep.is_none() && !self.is_foe(p) && self.people(p).is_some())
        {
            let phrase = rest.remove(at);
            *who = self.people(&phrase);
        }
        let foe = rest.iter().position(|p| self.is_foe(p)).map(|at| rest.remove(at));
        rest.clear();
        let target = foe.and_then(|p| self.target(&p))?;
        (target.prey != Prey::Any || !target.quals.is_empty()).then_some(Spot::Foes(target))
    }

    /// Does this phrase speak of the other side? "The hissers" may be mine or
    /// theirs: theirs, if they have some.
    fn is_foe(&mut self, phrase: &Phrase) -> bool {
        if phrase.theirs {
            return true;
        }
        let noun = &phrase.items[0];
        let has = |test: &dyn Fn(&super::field::Unit) -> bool| self.field.foes.iter().any(test);
        match noun.head {
            NounHead::Foe(_) => true,
            NounHead::Kind(k) => {
                has(&|u| crate::intent::unit_name_matches(k, u.kind) && u.hero.is_none())
                    || !self.field.mine.iter().any(|u| u.kind == k)
            }
            NounHead::Hero(h) => has(&|u| u.goes_by(h)) && !self.field.mine.iter().any(|u| u.goes_by(h)),
            NounHead::Animal(a) => {
                a != Faction::CatGpt || !self.field.mine.iter().any(|u| super::field_faction(u.kind) == Some(a))
            }
            NounHead::Pronoun(Pronoun::Them | Pronoun::It | Pronoun::Anyone) => true,
            NounHead::Crowd(Crowd::Everyone) => noun.all || phrase.prep.is_none() && !phrase.called,
            NounHead::None | NounHead::One => !noun.quals.is_empty() && !noun.quals.contains(&Quality::Selected),
            _ => false,
        }
    }

    fn trains(&self, kind: UnitKind) -> bool {
        trains(self.field, kind)
    }

    fn crosses(&self, place: usize) -> bool {
        let place = &self.field.places[place];
        matches!(place.kind, PlaceKind::Bridge | PlaceKind::Ford) || place.called.iter().any(|c| c.contains("bridge") || c.contains("ford"))
    }

    /// Whom of those I can train one means by "big", "that shoots" or "flying".
    fn kind_with(&self, quals: &[Quality]) -> Option<UnitKind> {
        let houses = self.field.houses.iter().filter(|h| h.mine && h.ready);
        let can: Vec<UnitKind> =
            houses.flat_map(|h| building_stats(h.kind).can_produce.iter().copied()).filter(|k| !k.is_worker()).collect();
        let ranged = |k: &UnitKind| base_stats(*k).attack_type == AttackType::Ranged;
        let can = || can.iter().copied();
        match quals.first()? {
            Quality::Big => can().max_by_key(|k| base_stats(*k).health),
            Quality::Small => can().min_by_key(|k| base_stats(*k).health),
            Quality::Fast => can().max_by_key(|k| base_stats(*k).speed),
            Quality::Ranged => can().find(ranged),
            Quality::Melee => can().find(|k| !ranged(k)),
            // Where nobody flies, a bat is what we have not.
            Quality::Flying => can().find(|k| super::act::FLYERS.contains(k)).or(Some(UnitKind::FlyingFox)),
            _ => None,
        }
    }

    /// Is there something to gather at that place?
    fn feeds(&self, spot: &Spot) -> bool {
        match spot {
            Spot::Goods(_) => true,
            Spot::Place { word, .. } => {
                matches!(word, PlaceWord::Pond | PlaceWord::Lake | PlaceWord::River | PlaceWord::Shore)
            }
            Spot::Named(i) => {
                let at = self.field.places[*i].center;
                self.field.deposits.iter().any(|d| dist2(d.at, at) <= 36)
            }
            Spot::Beside(_, spot) => self.feeds(spot),
            _ => false,
        }
    }

    /// Kinds only they have, or words only used for them.
    fn only_theirs(&mut self, phrase: &Phrase) -> bool {
        match phrase.items[0].head {
            NounHead::Kind(k) => !self.field.mine.iter().any(|u| u.kind == k) && self.is_foe(phrase),
            NounHead::Pronoun(Pronoun::Them) => phrase.prep.is_none(),
            // "Check out those birds", when none of mine is one.
            NounHead::Animal(a) => {
                !self.field.mine.iter().any(|u| super::field_faction(u.kind) == Some(a)) && self.is_foe(phrase)
            }
            _ => false,
        }
    }
}

const ANY: Target = Target { prey: Prey::Any, quals: Vec::new(), side: None, all: false };

impl Part {
    pub fn of(head: Head) -> Self {
        Self { head, quals: Vec::new(), count: None }
    }
}

impl Who {
    pub fn of(head: Head) -> Self {
        Self { parts: vec![Part::of(head)], except: Vec::new() }
    }
}

fn number(count: Count) -> usize {
    match count {
        Count::Exactly(n) => n.clamp(1, 50),
        Count::Few => 3,
        Count::Half => 1,
    }
}

fn one_kind(who: &Who) -> Option<UnitKind> {
    match who.parts[..] {
        [Part { head: Head::Kind(kind), .. }] => Some(kind),
        _ => None,
    }
}

fn count_of(who: &Who) -> usize {
    who.parts.first().and_then(|p| p.count).map_or(1, number)
}

/// "Don't attack" is an order too; "don't build" asks for nothing.
fn refrain(act: Act) -> Option<Act> {
    match act {
        Act::Attack(_) | Act::Take(_) | Act::Go(_) | Act::Retreat | Act::Follow(_) | Act::Strike { .. } => Some(Act::Hold),
        Act::Hold | Act::Stop | Act::Guard(_) => None,
        Act::Train { .. } | Act::Build { .. } => Some(Act::CancelTraining),
        _ => None,
    }
}

/// Acts that end somewhere, so the next one can wait for it.
fn takes_time(act: &Act) -> bool {
    matches!(
        act,
        Act::Attack(_) | Act::Take(_) | Act::Go(_) | Act::Retreat | Act::Regroup(_) | Act::Scout(_)
            | Act::Strike { .. } | Act::Sneak(_) | Act::Cross(_) | Act::Hide(_) | Act::Guard(_) | Act::Build { .. }
    )
}

/// Acts whose people need no name: the ones just spoken of do them.
fn names_nobody_else(act: &Act) -> bool {
    !matches!(
        act,
        Act::Build { .. } | Act::Train { .. } | Act::Research(_) | Act::Gather(..) | Act::CancelTraining
            | Act::Rally(_) | Act::Deselect | Act::CallGroup(_)
    )
}

/// Words that may open a spoken order without naming anyone; everything else
/// in front of the verb may be a misheard name (VOICE.md, "Safety rule").
const LEAD_INS: &[&str] = &[
    "hey", "okay", "ok", "alright", "all right", "please", "uh", "um", "oh", "quick", "quickly", "come on",
    "le chat", "lechat", "can you", "could you", "would you", "will you",
];

/// "in ten seconds, attack" and "wait five seconds then charge": how long,
/// and what is left to do.
/// "Keep training hissers until we have 12": how many, and the rest of the sentence.
/// And what is to come after that.
fn until_we_have(lexed: &[Lex]) -> Option<(UpTo, Vec<Lex>, Vec<Lex>)> {
    let at = lexed.iter().position(|l| l.word == Word::Until)?;
    let after = &lexed[at + 1..];
    let end = after.iter().position(|l| matches!(l.word, Word::Comma | Word::Then | Word::Stop)).unwrap_or(after.len());
    let count = after[..end].iter().find_map(|l| if let Word::Number(n) = l.word { Some(n) } else { None })?;
    let of_all = after[..end].iter().any(|l| matches!(l.word, Word::Crowd(Crowd::Fighters | Crowd::Everyone)));
    let between = |l: &&Lex| matches!(l.word, Word::Comma | Word::And | Word::Then | Word::Stop | Word::Filler);
    let links = after[end..].iter().take_while(between).count();
    let next = after[end + links..].to_vec();
    Some((UpTo { count, of_all }, lexed[..at].to_vec(), next))
}

fn delay(lexed: &[Lex]) -> Option<(usize, Vec<Lex>)> {
    let unit = |l: &Lex| match l.text.as_str() {
        "second" | "seconds" | "secs" => Some(1),
        "minute" | "minutes" => Some(60),
        _ => None,
    };
    let at = lexed.iter().position(|l| unit(l).is_some())?;
    let Word::Number(n) = lexed.get(at.checked_sub(1)?)?.word else { return None };
    let mut start = at - 1;
    while start > 0
        && (matches!(lexed[start - 1].word, Word::Prep(_) | Word::Verb(Verb::Wait) | Word::If)
            || matches!(lexed[start - 1].text.as_str(), "wait" | "after"))
    {
        start -= 1;
    }
    let mut end = at + 1;
    while lexed.get(end).is_some_and(|l| matches!(l.word, Word::Comma | Word::Then | Word::And | Word::Filler | Word::Stop)) {
        end += 1;
    }
    let mut rest = lexed[..start].to_vec();
    rest.extend_from_slice(&lexed[end..]);
    let orders = rest.iter().any(|l| matches!(l.word, Word::Verb(_)));
    orders.then_some((n * unit(&lexed[at])?, rest))
}

/// Cut a sentence into clauses: how each hangs on the one before, whether a
/// word said so ("and") or only a pause, and its words.
fn cut(lexed: &[Lex]) -> Vec<(Link, bool, &[Lex])> {
    let mut out = Vec::new();
    let (mut start, mut link, mut spoken, mut makes) = (0, Link::First, false, false);
    let mut i = 0;
    while i < lexed.len() {
        let here = &lexed[i].word;
        if matches!(here, Word::And | Word::Comma | Word::Stop | Word::Then | Word::Except) {
            // ", and then": one cut, the strongest word of them.
            let mut end = i;
            let mut next = Link::Together;
            while let Some(lex) = lexed.get(end) {
                next = match (&lex.word, next) {
                    (Word::Then, _) => Link::Then,
                    (Word::And | Word::Comma, Link::Together) if *here != Word::Stop && *here != Word::Except => Link::And,
                    (Word::And | Word::Comma | Word::Stop, now) => now,
                    (Word::Except, now) if end == i => now,
                    _ => break,
                };
                end += 1;
            }
            let left = &lexed[start..i];
            let right = &lexed[end..];
            // "Build a shop, then a tower, then train two": the tower is one of them.
            let goes_on = makes && has(left, |w| matches!(w, Word::House(_) | Word::Building(_) | Word::Kind(_)));
            // "Back to lily! Get the marshal!"
            let goes_there = *here == Word::Stop
                && has(left, is_somewhere)
                && has(left, |w| matches!(w, Word::Ahead(_) | Word::Prep(Prep::To)))
                && has(right, |w| matches!(w, Word::Verb(_)));
            // "First the bridge, then the tunnel"
            let legs = next == Link::Then
                && !has(lexed, |w| matches!(w, Word::Verb(_)))
                && has(left, |w| matches!(w, Word::Place(_) | Word::OfField(_)))
                && has(right, |w| matches!(w, Word::Place(_) | Word::OfField(_)));
            if (stands_alone(left) || goes_on || goes_there || legs) && follows_alone(left, right, here, makes) {
                makes |= has(left, |w| matches!(w, Word::Verb(Verb::Build | Verb::Train)));
                out.push((link, spoken, left));
                spoken = has(&lexed[i..end], |w| matches!(w, Word::And | Word::Then));
                (start, link) = (end, next);
                i = end;
                continue;
            }
        }
        i += 1;
    }
    if start < lexed.len() {
        out.push((link, spoken, &lexed[start..]));
    }
    out
}

fn has(words: &[Lex], test: impl Fn(&Word) -> bool) -> bool {
    words.iter().any(|l| test(&l.word))
}

fn is_person(w: &Word) -> bool {
    matches!(w, Word::Kind(_) | Word::Hero(_) | Word::Crowd(_) | Word::Rest | Word::Quality(_) | Word::Half | Word::Animal(_))
}

fn is_somewhere(w: &Word) -> bool {
    matches!(w, Word::Place(_) | Word::Side(..) | Word::Ahead(_) | Word::OfField(_) | Word::From(_))
}

fn stands_alone(words: &[Lex]) -> bool {
    has(words, |w| matches!(w, Word::Verb(_))) || has(words, is_person) && has(words, is_somewhere)
}

/// Is what follows a separator an order of its own, up to the next one?
fn follows_alone(left: &[Lex], right: &[Lex], separator: &Word, makes: bool) -> bool {
    let end = right
        .iter()
        .position(|l| matches!(l.word, Word::And | Word::Comma | Word::Stop | Word::Then | Word::Except | Word::If))
        .unwrap_or(right.len());
    let next = &right[..end];
    if next.is_empty() {
        return *separator == Word::Stop || *separator == Word::Then;
    }
    let verb = has(next, |w| matches!(w, Word::Verb(_)));
    if verb || matches!(separator, Word::Stop) {
        return true;
    }
    if *separator == Word::Except {
        return false;
    }
    // ", two hissers and Kelpie hold the pond": they belong to what follows.
    if *separator == Word::Comma && people_up_to_a_verb(right) {
        return true;
    }
    // "hissers left and chonks right"
    let behind = has(next, |w| *w == Word::Prep(Prep::Behind));
    if has(next, is_person) && (has(next, is_somewhere) || behind) {
        return true;
    }
    // "three hissers and two chonks" to train, two buildings to build
    let making = makes || has(left, |w| matches!(w, Word::Verb(Verb::Build | Verb::Train | Verb::Research)));
    // "Make me two titans and three wreckers"
    let making = making
        || has(left, |w| *w == Word::Verb(Verb::Have))
            && matches!(next.first(), Some(Lex { word: Word::Number(_), .. }))
            && !has(right, |w| matches!(w, Word::Verb(_)));
    making && has(next, |w| matches!(w, Word::House(_) | Word::Building(_) | Word::Kind(_) | Word::Upgrade(_) | Word::Invention(_)))
        || *separator == Word::Then
}

/// "Two hissers and Kelpie hold": only people, and then what they do.
fn people_up_to_a_verb(mut words: &[Lex]) -> bool {
    let people = |part: &[Lex]| has(part, is_person) && !has(part, is_somewhere);
    loop {
        let end = words
            .iter()
            .position(|l| matches!(l.word, Word::And | Word::Comma | Word::Stop | Word::Then | Word::Except | Word::If))
            .unwrap_or(words.len());
        let part = &words[..end];
        match part.iter().position(|l| matches!(l.word, Word::Verb(_))) {
            Some(verb) => return people(&part[..verb]),
            None if !people(part) => return false,
            None => {}
        }
        match words.get(end).map(|l| &l.word) {
            Some(Word::And | Word::Comma) => words = &words[end + 1..],
            _ => return false,
        }
    }
}

/// Is what follows "except" people, or a word that may have been some?
fn except_people(next: &[Lex]) -> bool {
    next.iter().find(|l| l.word != Word::The).is_some_and(|l| starts_people(&l.word) || l.word == Word::Unknown)
}

fn starts_people(w: &Word) -> bool {
    matches!(
        w,
        Word::Kind(_) | Word::ScoutKind | Word::Hero(_) | Word::Crowd(_) | Word::Quality(_) | Word::Animal(_)
            | Word::Number(_) | Word::Half | Word::Few | Word::Rest | Word::The | Word::Mine | Word::Foe(_)
            | Word::Theirs | Word::Pronoun(_) | Word::One | Word::Prep(Prep::Of)
    )
}

fn starts_phrase(w: &Word) -> bool {
    starts_people(w)
        || matches!(
            w,
            Word::Place(_) | Word::Side(..) | Word::House(_) | Word::Building(_) | Word::Goods(_)
                | Word::Upgrade(_) | Word::Invention(_) | Word::OfField(_)
        )
}

/// The verbs and phrases of one clause.
#[derive(Debug, Default)]
struct Parts {
    /// Each verb with how many phrases came before it.
    verbs: Vec<(Verb, usize)>,
    phrases: Vec<Phrase>,
    /// Words nobody knows, and whether they came before the verb.
    unknown: Vec<(String, bool)>,
    ahead: Option<bool>,
    /// Said behind the verb: "everyone attack except the hissers".
    except: Vec<Part>,
    negated: bool,
    always: bool,
    /// "Put a tower there" sends nobody: it builds one.
    put: bool,
    /// "Get gpu" is one word to us.
    chips: bool,
    /// "Stay away from there" is not about going there.
    avoids: bool,
    /// "Keep to the trees."
    trees: bool,
    /// "Expand": a second place to fetch food from.
    expands: bool,
    /// "In front": they lead, and the others walk behind them.
    leads: bool,
    /// "Gather", which armies do as well.
    gathers: bool,
    /// Said so that nobody stops to fight: "run", "sneak".
    runs: bool,
    /// "Patches, take the rest along": Patches goes too.
    along: bool,
    /// An unknown word stands right behind "all".
    all_who: bool,
    /// "From behind", "surround": where an attack comes from.
    ways: Vec<Way>,
    /// Somewhere there is a "from".
    from: bool,
}

/// "the two hurt hissers and Kelpie", "to the east pond".
#[derive(Debug, Clone, Default)]
struct Phrase {
    prep: Option<Prep>,
    items: Vec<Noun>,
    except: Vec<Noun>,
    theirs: bool,
    side: Option<Side>,
    /// The side is one of the screen: "the bottom ramp".
    screen: bool,
    which: Which,
    /// "In front of", "behind".
    beside: Option<Beside>,
    /// "Past the patrols", "through the trees": the way there, and not the end of it.
    passes: bool,
    /// Said after a comma behind the verb: "attack, hissers!"
    called: bool,
    /// "everyone except the" and a word nobody knows.
    lost_exception: Option<String>,
}

#[derive(Debug, Clone)]
struct Noun {
    head: NounHead,
    quals: Vec<Quality>,
    count: Option<Count>,
    all: bool,
    group: Option<usize>,
    /// "the hisser", not "hissers".
    definite: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum NounHead {
    None,
    One,
    Kind(UnitKind),
    Scouts,
    Hero(HeroId),
    Crowd(Crowd),
    Group,
    Foe(Foe),
    Animal(Faction),
    Pronoun(Pronoun),
    Rest,
    Place(PlaceWord),
    Named(usize),
    Each(usize, bool),
    Next(usize),
    House(House),
    Side(Side, bool),
    Goods(Goods),
    Upgrade(Idea),
    Ability(AbilityId),
}

/// "Behind the chonks", "beside them": with them, wherever they go.
fn beside(phrase: &Phrase) -> bool {
    let people = phrase.items.iter().all(|n| n.head.is_people()) && !phrase.theirs;
    let them = phrase.items.iter().all(|n| n.head == NounHead::Pronoun(Pronoun::Them));
    people && (phrase.prep == Some(Prep::Behind) || phrase.prep == Some(Prep::Near) && them)
}

impl NounHead {
    fn is_people(&self) -> bool {
        matches!(
            self,
            NounHead::None | NounHead::One | NounHead::Kind(_) | NounHead::Scouts | NounHead::Hero(_)
                | NounHead::Crowd(_) | NounHead::Group | NounHead::Animal(_) | NounHead::Pronoun(_) | NounHead::Rest
        )
    }
}
