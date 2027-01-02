//! The careful path, for speech. Whisper and the browser write a word for
//! everything they hear, so an odd word may be a unit name gone wrong, and
//! acting on the rest would send more units than were named. Speech is acted
//! on when every word of it reads cleanly; otherwise the grammar in
//! [`crate::intent`], made for misheard names, has the last word.

use cc_core::components::UnitKind;

use super::field::{Field, Side};
use super::lexicon::{Goods, Quality};
use super::read::{Act, Clause, Head, House, Idea, Part, Prey, Reading, Said, Spot, Target, Way, Who, read};
use crate::intent::{
    AgentAction, CATGPT_ROSTER, DirectionKind, ParsedVoiceCommand, SelectorKind, parse_voice_command,
};

/// The units a misheard name may stand for.
pub fn roster(field: &Field) -> Vec<UnitKind> {
    field.mine.iter().map(|u| u.kind).chain(CATGPT_ROSTER.iter().copied()).collect()
}

/// Read a sentence somebody said.
pub fn read_heard(text: &str, field: &Field) -> Reading {
    let reading = read(text, field);
    let sure = match reading.said {
        Said::Orders(_) => !reading.loose,
        // The careful grammar knows more ways to mishear: "set group to".
        Said::Lost { .. } => false,
        Said::Ask(_) | Said::Talk(_) | Said::Called(_) => true,
    };
    if sure {
        return reading;
    }
    let parsed = parse_voice_command(text, &roster(field));
    let said = match (parsed.unheard_word(), order(&parsed)) {
        (Some(word), _) => Said::Lost { word: Some(word.to_string()) },
        (None, Some(clause)) => Said::Orders(vec![clause]),
        (None, None) => Said::Lost { word: None },
    };
    Reading { said, loose: true, skipped: Vec::new() }
}

/// A command of the careful grammar as a clause.
fn order(parsed: &ParsedVoiceCommand) -> Option<Clause> {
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
