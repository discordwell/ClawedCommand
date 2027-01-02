//! Sentences that would work right now. Each one is read and carried out on
//! the field before it is shown, so a suggestion never fails when clicked.

use cc_core::abilities::AbilityId;
use cc_core::building_stats::building_stats;
use cc_core::components::UnitKind;
use cc_core::unit_stats::base_stats;

use super::act::{Listening, Memory, building_name, carry_out, hero_name, plural};
use super::field::{Field, Unit, center, dist2};
use super::lexicon::buildings_of;
use super::read::{Act, Clause, House, Said, read};
use crate::intent::{RTS_EXAMPLES, unit_word};
use crate::normalize::{closest_phrase, phrase_likeness};

/// The places here by name, the nearest first.
pub fn places(field: &Field) -> Vec<String> {
    let from = center(field.mine.iter().map(|u| u.at)).unwrap_or(field.middle());
    let mut near: Vec<_> = field.places.iter().collect();
    // What the mission has a name for matters more than some wood.
    near.sort_by_key(|p| (p.called.is_empty(), dist2(p.center, from)));
    let mut names: Vec<String> = Vec::new();
    for place in near {
        if !names.contains(&place.name) {
            names.push(place.name.clone());
        }
    }
    names
}

/// How one asks for that trick here, in more than its name.
pub fn tricks_of(id: AbilityId, field: &Field) -> Option<String> {
    let bridge = places(field).iter().any(|p| p.contains("bridge"));
    let line = match id {
        AbilityId::Hairball if bridge => "cough a hairball on the bridge",
        AbilityId::Hairball => "cough a hairball at them",
        AbilityId::BoobyTrap if bridge => "set a trap on the bridge",
        AbilityId::BoobyTrap => "set a trap here",
        AbilityId::Tag => "tag the big one",
        AbilityId::FruitDrop => "drop the fruit on them",
        AbilityId::Override => "hack the big one",
        AbilityId::SonicBarrage => "scream at them",
        _ => return None,
    };
    Some(line.into())
}

/// What somebody here could do that one may not think of.
fn tricks(field: &Field, places: &[String], foes: bool) -> Vec<String> {
    let bridge = places.iter().any(|p| p.contains("bridge"));
    let can = |id: AbilityId| field.mine.iter().any(|u| u.abilities.iter().any(|a| a.1 == id && a.2));
    let workers = field.known_foes().iter().any(|u| u.is_worker());
    [
        (AbilityId::Hairball, bridge, "cough a hairball on the bridge"),
        (AbilityId::BoobyTrap, bridge, "set a trap on the bridge"),
        (AbilityId::Tag, foes, "tag the big one"),
        (AbilityId::FruitDrop, workers, "drop the fruit on their workers"),
        (AbilityId::FruitDrop, foes && !workers, "drop the fruit on them"),
        (AbilityId::Override, foes, "hack the big one"),
        (AbilityId::SonicBarrage, foes, "scream at them"),
        (AbilityId::Hairball, foes && !bridge, "cough a hairball at them"),
    ]
    .into_iter()
    .filter(|(id, now, _)| *now && can(*id))
    .map(|(_, _, line)| line.to_string())
    .collect()
}

/// What fits this moment, the most fitting first, in groups that do much the
/// same: only one of a group is shown at a time.
fn ideas(field: &Field) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let fighters: Vec<&Unit> = field.mine.iter().filter(|u| !u.is_worker()).collect();
    let workers = field.mine.iter().any(Unit::is_worker);
    let seen: Vec<&Unit> = field.seen_foes().collect();
    let hero = fighters.iter().find_map(|u| u.hero).map(hero_name);
    let mut kinds: Vec<UnitKind> = Vec::new();
    for u in fighters.iter().filter(|u| u.hero.is_none()) {
        if !kinds.contains(&u.kind) {
            kinds.push(u.kind);
        }
    }
    let many = |k: UnitKind| plural(unit_word(k));
    let shooter = kinds.iter().copied().find(|k| base_stats(*k).range > cc_core::math::Fixed::from_num(1.5));
    let bruiser = kinds.iter().copied().filter(|k| Some(*k) != shooter).max_by_key(|k| base_stats(*k).health);
    let places = places(field);
    // What the mission asks for, in its words: `Tell them: "take the ruins"`.
    if let Some(goal) = field.goals.first() {
        let goal = goal.split('"').nth(1).unwrap_or(goal).trim_end_matches('.').to_lowercase();
        if goal.split(' ').count() < 9 {
            out.push(vec![goal]);
        }
    }
    let hurt = fighters.iter().filter(|u| u.is_hurt()).count();
    let army = fighters.len() > 1;

    if hurt > 0 && army {
        out.push(vec!["hurt ones pull back".into(), "if anyone is hurt, pull them back".into()]);
    }
    if !seen.is_empty() {
        let mut fight: Vec<String> = Vec::new();
        if let (Some(a), Some(b)) = (shooter, bruiser) {
            fight.push(format!("{} attack, {} hold", many(b), many(a)));
        }
        fight.push(if army { "everyone attack!".into() } else { "attack the nearest one".into() });
        fight.push("kill the big one".into());
        if let Some(k) = shooter {
            fight.push(format!("{} attack the {}", many(k), seen[0].word()));
        }
        out.push(fight);
        out.push(vec!["fall back!".into(), "spread out".into()]);
    } else if !field.foes.is_empty() {
        out.push(if army {
            vec!["attack!".into(), "scout ahead".into(), "go hunt them all".into()]
        } else {
            vec!["attack!".into(), "where are they?".into()]
        });
    }
    let tricks = tricks(field, &places, !seen.is_empty());
    if !tricks.is_empty() {
        out.push(tricks);
    }
    if let Some(place) = places.first() {
        let far = places.get(1).unwrap_or(place);
        let mut go = Vec::new();
        if let Some(k) = kinds.first() {
            go.push(format!("{} go to {place}", many(*k)));
            go.push(format!("two {} guard {far}", many(*k)));
        }
        if let Some(hero) = hero {
            go.push(format!("{hero}, go to {place}"));
        }
        go.push(format!("take {far}, then hold it"));
        if places.iter().any(|p| p.contains("bridge") || p.contains("ford")) {
            go.push("cross the river".into());
        }
        out.push(go);
    }
    if let (Some(hero), true) = (hero, army) {
        out.push(vec![format!("protect {hero}"), format!("follow {hero}")]);
    }
    if army {
        out.push(vec!["if anyone is hurt, pull them back".into(), "spread out".into(), "flank left".into()]);
    }
    if workers && !field.deposits.is_empty() {
        out.insert(0, vec!["workers gather food".into(), "workers gather GPU".into()]);
    }
    let map = cc_sim::ai::fsm::faction_map(field.faction);
    let makes: Vec<UnitKind> = field
        .houses
        .iter()
        .filter(|h| h.mine && h.ready)
        .flat_map(|h| building_stats(h.kind).can_produce.iter().copied())
        .collect();
    // Nobody talks of training where there is nothing to train with.
    if !makes.is_empty() && field.purse.food > 0 {
        let fighter = makes.iter().copied().find(|k| !k.is_worker());
        out.insert(0, match fighter {
            Some(k) => vec![format!("keep training {}", many(k)), format!("train two {}", many(k))],
            None => vec![format!("train a {}", unit_word(makes[0]))],
        });
    }
    if workers && field.can_build {
        let near = if field.deposits.is_empty() { "" } else { " near the food" };
        out.insert(0, vec![
            format!("build a {}", building_name(map.barracks)),
            format!("build a {}{near}", building_name(map.resource_depot)),
            format!("build a {}", building_name(map.defense_tower)),
        ]);
    }
    out.push(vec!["what should I do?".into(), "how many are they?".into(), "what can you do?".into()]);
    out
}

/// Would this sentence do something, all of it, right now?
pub fn works(sentence: &str, field: &Field) -> bool {
    match read(sentence, field).said {
        Said::Orders(clauses) => {
            let outcome = carry_out(&clauses, field, &mut Memory::default(), Listening::All);
            !outcome.results.is_empty() && outcome.results.iter().all(Result::is_ok)
        }
        Said::Ask(_) => true,
        _ => false,
    }
}

/// "Build a cat tree" builds a rookery where crows are told so, but that is no
/// way to talk to crows.
fn speaks_of_mine(sentence: &str, field: &Field) -> bool {
    let mine = buildings_of(&cc_sim::ai::fsm::faction_map(field.faction));
    let others = |clause: &Clause| match clause.act {
        Act::Build { house: House::Kind(kind), .. } => !mine.iter().any(|(_, k)| *k == kind),
        _ => false,
    };
    !matches!(read(sentence, field).said, Said::Orders(clauses) if clauses.iter().any(others))
}

/// Sentences for this moment, best first. `turn` moves them along, so that
/// the next time shows others.
pub fn suggest(field: &Field, turn: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for group in ideas(field) {
        let n = group.len();
        let pick = (0..n).map(|i| &group[(turn + i) % n]).find(|s| !out.contains(s) && works(s, field));
        out.extend(pick.cloned());
    }
    out
}

/// The sentence that works and is most like what was said.
pub fn closest(said: &str, field: &Field, turn: usize) -> Option<String> {
    // One of the plain commands, nearly said: "full bag" is "fall back".
    let plain = RTS_EXAMPLES.iter().copied().filter(|s| speaks_of_mine(s, field) && works(s, field));
    if let Some(near) = closest_phrase(said, plain) {
        return Some(near.to_string());
    }
    let all: Vec<String> =
        ideas(field).into_iter().flatten().filter(|s| !s.ends_with('?')).filter(|s| works(s, field)).collect();
    let best = all
        .iter()
        .map(|s| (phrase_likeness(said, s), s))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|(likeness, _)| *likeness > 0.35);
    match best {
        Some((_, s)) => Some(s.clone()),
        None if all.is_empty() => None,
        None => Some(all[turn % all.len()].clone()),
    }
}
