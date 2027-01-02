//! The careful path, for speech. Whisper and the browser write a word for
//! everything they hear, so an odd word may be a unit name gone wrong, and
//! acting on the rest would send more units than were named. Speech is acted
//! on when every word of it reads cleanly; otherwise the grammar in
//! [`crate::intent`], made for misheard names, has the last word.

use cc_core::components::UnitKind;

use super::field::{Field, Side};
use super::lexicon::{Goods, Quality};
use super::mishear::mend;
use super::read::{Act, Clause, Head, House, Idea, Part, Prey, Reading, Said, Spot, Target, Way, Who, is_somebody, read, tokens};
use super::talk::{self, Question, Talk};
use crate::normalize::is_negation;
use crate::intent::{
    AgentAction, CATGPT_ROSTER, DirectionKind, ParsedVoiceCommand, SelectorKind, parse_voice_command,
};

/// Names that are in every army's mouth.
pub(super) const ROSTER: &[UnitKind] = CATGPT_ROSTER;

/// The units a misheard name may stand for.
pub fn roster(field: &Field) -> Vec<UnitKind> {
    field.mine.iter().map(|u| u.kind).chain(CATGPT_ROSTER.iter().copied()).collect()
}

/// What was made of a sentence somebody said.
pub struct Caught {
    pub reading: Reading,
    /// The words it was taken for, where they are not the ones that were heard.
    pub meant: Option<String>,
}

/// Is every word of it understood, and nothing guessed?
pub(super) fn sure(reading: &Reading) -> bool {
    match reading.said {
        Said::Orders(_) => !reading.loose,
        // The careful grammar knows more ways to mishear: "set group to".
        Said::Lost { .. } => false,
        Said::Ask(Question::Dunno) => false,
        // A word of small talk somewhere in it: "no no no combat".
        Said::Talk(_) => !reading.loose,
        Said::Ask(_) | Said::Called(_) => true,
    }
}

/// The sentence as an order without a guess in it, and how it was read: as it
/// stands, or with the breath a speaker takes between two orders, which a
/// browser does not write down ("hissers hold the bridge, everybody else attack").
pub(super) fn order(text: &str, field: &Field) -> Option<(String, Reading)> {
    let good = |text: String| {
        let reading = read(&text, field);
        (matches!(reading.said, Said::Orders(_)) && !reading.loose).then_some((text, reading))
    };
    let words: Vec<String> = tokens(text).into_iter().filter(|w| w != "." && w != ",").collect();
    good(text.to_string()).or_else(|| {
        (2..words.len().saturating_sub(1))
            .filter(|i| names_people(&words[*i..]))
            .find_map(|i| good(format!("{}, {}", words[..i].join(" "), words[i..].join(" "))))
    })
}

/// Do these words begin with somebody: "the hissers", "everybody else"?
fn names_people(words: &[String]) -> bool {
    words.iter().find(|w| *w != "the").is_some_and(|w| is_somebody(w) || ["rest", "others"].contains(&w.as_str()))
}

/// What one calls out before the order: "oh my god, run", "no no no come back".
/// "Let's" and "now" are also what a microphone makes of yowlers and pawdlers.
fn called_out(words: &[String], field: &Field) -> Option<usize> {
    let lers = field.mine.iter().any(|u| matches!(u.kind, UnitKind::Yowler | UnitKind::Pawdler));
    use Talk::*;
    let calls = |talk| matches!(talk, Swear | No | Yes | Hurry | Alarm | Praise | Hello | Laugh | Sorry | Dead);
    let said = (1..words.len()).rev().find(|n| !words[..*n].iter().any(|w| w != "no" && is_negation(w)) && talk::whole(&words[..*n]).is_some_and(calls)).unwrap_or(0);
    let more = words[said..words.len() - 1].iter().take_while(|w| !lers && ["lets", "now", "just", "so", "and", "then"].contains(&w.as_str())).count();
    Some(said + more).filter(|n| *n > 0)
}

/// Read a sentence somebody said. A recogniser has more than one idea of what
/// it heard, the likeliest first: the first that is an order through and
/// through is the one. When none is, the careful grammar tries, and then the
/// names that were taken for other words are put back.
pub fn catch(heard: &[String], field: &Field) -> Caught {
    let plain = |reading| Caught { reading, meant: None };
    let Some(first) = heard.first() else {
        return plain(Reading { said: Said::Lost { word: None }, loose: true, skipped: Vec::new() });
    };
    let reading = read(first, field);
    if sure(&reading) && !matches!(reading.said, Said::Called(_)) {
        return plain(reading);
    }
    let words: Vec<String> = tokens(first).into_iter().filter(|w| w != "," && w != ".").collect();
    let rest = called_out(&words, field).map(|n| words[n..].join(" "));
    if let Some((_, reading)) = order(first, field).or_else(|| order(rest.as_ref()?, field)) {
        return plain(reading);
    }
    if let Some((meant, reading)) = heard[1..].iter().find_map(|other| order(other, field)) {
        return Caught { reading, meant: Some(meant) };
    }
    let careful = by_the_narrow_grammar(first, field);
    if matches!(careful.said, Said::Orders(_)) {
        return plain(careful);
    }
    let mended = match &rest {
        // "Great one!" says nothing of running.
        Some(rest) => Some(rest).filter(|r| *r != "one").and_then(|r| mend(r, field)),
        None => heard.iter().take(3).find_map(|h| mend(h, field)),
    };
    if let Some((meant, reading)) = mended {
        return Caught { reading, meant: Some(meant) };
    }
    plain(if matches!(reading.said, Said::Ask(_) | Said::Talk(_) | Said::Called(_)) { reading } else { careful })
}

/// Read a sentence somebody said, heard in one way only.
pub fn read_heard(text: &str, field: &Field) -> Reading {
    catch(&[text.to_string()], field).reading
}

fn by_the_narrow_grammar(text: &str, field: &Field) -> Reading {
    let parsed = parse_voice_command(text, &roster(field));
    let said = match (parsed.unheard_word(), as_clause(&parsed)) {
        (Some(word), _) => Said::Lost { word: Some(word.to_string()) },
        (None, Some(clause)) => Said::Orders(vec![clause]),
        (None, None) => Said::Lost { word: None },
    };
    Reading { said, loose: true, skipped: Vec::new() }
}

/// A command of the careful grammar as a clause.
fn as_clause(parsed: &ParsedVoiceCommand) -> Option<Clause> {
    let side = parsed.direction.map(|d| match d {
        DirectionKind::North => Side::North,
        DirectionKind::South => Side::South,
        DirectionKind::East => Side::East,
        DirectionKind::West => Side::West,
    });
    let any = || Target { prey: Prey::Any, quals: Vec::new(), side: None, all: false };
    let group = parsed.group_number.map(usize::from);
    if parsed.is_group_recall() {
        return Some(clause(None, Act::CallGroup(group?)));
    }
    // "Group, stop": which one? Not everyone.
    if parsed.selects_control_group() && group.is_none() {
        return None;
    }
    let act = match parsed.action? {
        AgentAction::Attack | AgentAction::Siege => Act::Attack(any()),
        AgentAction::Charge => side.map_or(Act::Attack(any()), |s| Act::Take(Spot::Side(s, false))),
        AgentAction::Retreat => Act::Retreat,
        AgentAction::Move | AgentAction::Patrol => Act::Go(side.map(|s| Spot::Side(s, false))),
        AgentAction::Scout => Act::Scout(side.map(|s| Spot::Side(s, false))),
        AgentAction::Flank => Act::Strike { at: None, from: vec![Way::flank(side)] },
        AgentAction::Hold | AgentAction::Defend | AgentAction::Guard => Act::Hold,
        AgentAction::Stop => Act::Stop,
        AgentAction::Rally => Act::Rally(side.map(|s| Spot::Side(s, false))),
        AgentAction::Build => Act::Build { house: House::Role(parsed.building?), count: 1, near: None },
        AgentAction::Train => Act::Train { kind: parsed.unit_filter, scout: false, count: 1, up_to: None },
        AgentAction::UseAbility => Act::Ability { id: parsed.ability?, at: None, spot: None },
        AgentAction::Gather => Act::Gather(Goods::Any, None),
        AgentAction::Cancel => Act::CancelTraining,
        AgentAction::Research => Act::Research(Some(Idea::Of(parsed.upgrade?))),
        AgentAction::Select => Act::Select,
        AgentAction::Deselect => Act::Deselect,
        AgentAction::SetGroup => Act::SetGroup(group?),
        AgentAction::Follow | AgentAction::Heal => return None,
    };
    // These speak of a building or a unit to make, not of who does it.
    let nobody = matches!(
        act,
        Act::Build { .. } | Act::Train { .. } | Act::Research(_) | Act::CancelTraining | Act::Rally(_) | Act::Gather(..)
    );
    let who = if nobody { None } else { who(parsed) };
    Some(clause(who, act))
}

fn clause(who: Option<Who>, act: Act) -> Clause {
    Clause { who, act, when: None, after: false, always: false }
}

fn who(parsed: &ParsedVoiceCommand) -> Option<Who> {
    let kind = parsed.unit_filter.map(Head::Kind);
    let with = |quality: Quality| Part {
        head: kind.unwrap_or(Head::Anybody),
        quals: vec![quality],
        count: None,
    };
    let part = match parsed.selector {
        Some(SelectorKind::Group) if parsed.selects_control_group() => {
            Part::of(Head::Group(usize::from(parsed.group_number?), parsed.unit_filter))
        }
        Some(SelectorKind::Selected) => Part { head: Head::Anybody, ..with(Quality::Selected) },
        Some(SelectorKind::Workers) => Part::of(Head::Workers),
        Some(SelectorKind::Army) => Part::of(Head::Fighters),
        Some(SelectorKind::Nearby) => with(Quality::Near),
        Some(SelectorKind::Idle) => with(Quality::Idle),
        Some(SelectorKind::All | SelectorKind::Screen) => Part::of(kind.unwrap_or(Head::Everyone)),
        _ => Part::of(kind?),
    };
    Some(Who { parts: vec![part], except: Vec::new() })
}
