//! What a lieutenant is doing now, in a few words made from its orders of the
//! last seconds: "attacks Swarmer, 9 cats", "trains a Hisser", "waits".

use std::collections::VecDeque;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::abilities::unit_abilities;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    Building, BuildingKind, Faction, HeroIdentity, Look, ResourceDeposit, ResourceType, UnitKind, UnitType,
};
use cc_sim::resources::sent_by;
use cc_voice::words::act::{animal_word, faction_of, goods_word, plural};

use crate::input::orders::{called, spaced};
use crate::who::Who;

/// Orders older than this are over, in ticks. The ready ones say the same again
/// after 25.
const LOOKS_BACK: u64 = 40;
/// Words stand for so long before others take their place, in ticks.
const STANDS: u64 = 15;

/// What an order is about. Orders about the same are one thing.
#[derive(Clone, Debug, PartialEq)]
enum What {
    Attacks(String),
    Advances,
    Does(String),
    Trains(UnitKind),
    Builds(BuildingKind),
    Learns(String),
    Moves,
    Gathers(ResourceType),
    Holds,
    Stops,
    MovesTheFlag,
}

#[derive(Clone, Debug)]
struct Deed {
    tick: u64,
    what: What,
    who: Vec<EntityId>,
    faction: Faction,
}

/// To tell who and what the ids of an order are.
#[derive(SystemParam)]
pub struct Names<'w, 's> {
    units: Query<'w, 's, (&'static UnitType, Option<&'static HeroIdentity>, Option<&'static Look>)>,
    houses: Query<'w, 's, &'static Building>,
    heaps: Query<'w, 's, &'static ResourceDeposit>,
}

impl Names<'_, '_> {
    fn kind(&self, id: &EntityId) -> Option<UnitKind> {
        self.units.get(Entity::try_from_bits(id.0)?).ok().map(|(unit, ..)| unit.kind)
    }

    fn of(&self, id: &EntityId) -> Option<String> {
        let thing = Entity::try_from_bits(id.0)?;
        if let Ok((unit, hero, look)) = self.units.get(thing) {
            return Some(Who::new(unit.kind, hero, look).name().into());
        }
        self.houses.get(thing).ok().map(|house| house.kind.display_name().replace("The ", "the "))
    }

    fn read(&self, order: &GameCommand, tick: u64) -> Option<Deed> {
        let what = match order {
            GameCommand::Attack { target, .. } => What::Attacks(self.of(target)?),
            GameCommand::AttackMove { .. } => What::Advances,
            GameCommand::ActivateAbility { unit_id, slot, .. } => {
                What::Does(called(*unit_abilities(self.kind(unit_id)?).get(*slot as usize)?))
            }
            GameCommand::TrainUnit { unit_kind, .. } => What::Trains(*unit_kind),
            GameCommand::Build { building_kind, .. } => What::Builds(*building_kind),
            GameCommand::Research { upgrade, .. } => What::Learns(spaced(&format!("{upgrade:?}"))),
            GameCommand::Move { .. } => What::Moves,
            GameCommand::GatherResource { deposit, .. } => {
                What::Gathers(self.heaps.get(Entity::try_from_bits(deposit.0)?).ok()?.resource_type)
            }
            GameCommand::HoldPosition { .. } => What::Holds,
            GameCommand::Stop { .. } => What::Stops,
            GameCommand::SetRallyPoint { .. } => What::MovesTheFlag,
            _ => return None,
        };
        let who = sent_by(order).to_vec();
        let faction = who.iter().find_map(|id| faction_of(self.kind(id)?)).unwrap_or(Faction::CatGpt);
        Some(Deed { tick, what, who, faction })
    }
}

impl What {
    /// Of several things at a time the one that matters most is told.
    fn weight(&self) -> u8 {
        match self {
            What::Attacks(_) | What::Trains(_) | What::Builds(_) | What::Learns(_) => 2,
            What::Advances | What::Does(_) => 1,
            _ => 0,
        }
    }

    fn words(&self, times: usize, who: &str) -> String {
        match self {
            What::Attacks(whom) => format!("attacks {whom}, {who}"),
            What::Advances => format!("advances, {who}"),
            What::Does(trick) => format!("uses {trick}, {who}"),
            What::Trains(kind) if times > 1 => format!("trains {times} {}", plural(Who::Kind(*kind).name())),
            What::Trains(kind) => format!("trains {}", one(Who::Kind(*kind).name())),
            What::Builds(kind) => format!("builds {}", one(kind.display_name().trim_start_matches("The "))),
            What::Learns(what) => format!("learns {what}"),
            What::Moves => format!("moves {who}"),
            What::Gathers(goods) => format!("gathers {}, {who}", goods_word(*goods)),
            What::Holds => format!("holds, {who}"),
            What::Stops => format!("stops {who}"),
            What::MovesTheFlag => "moves the flag".into(),
        }
    }
}

fn one(name: &str) -> String {
    let vowel = name.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if vowel { "an" } else { "a" })
}

/// "9 cats", "1 mouse".
fn how_many(n: usize, faction: Faction) -> String {
    match (n, animal_word(faction)) {
        (1, "mice") => "1 mouse".into(),
        (1, many) => format!("1 {}", many.trim_end_matches('s')),
        (n, many) => format!("{n} {many}"),
    }
}

/// What one lieutenant did last.
#[derive(Default)]
pub struct Deeds {
    last: VecDeque<Deed>,
    says: Option<(String, u64)>,
}

impl Deeds {
    pub fn note(&mut self, order: &GameCommand, names: &Names, tick: u64) {
        self.last.extend(names.read(order, tick));
    }

    /// What it does now; `None` when it gives no orders.
    pub fn words(&mut self, now: u64) -> Option<&str> {
        self.last.retain(|d| (d.tick..=d.tick + LOOKS_BACK).contains(&now));
        let stands = |says: &(String, u64)| (says.1..says.1 + STANDS).contains(&now);
        if self.last.is_empty() || !self.says.as_ref().is_some_and(stands) {
            self.says = self.most().map(|words| (words, now));
        }
        self.says.as_ref().map(|(words, _)| words.as_str())
    }

    fn most(&self) -> Option<String> {
        let mut things: Vec<(&What, usize, Vec<EntityId>, &Deed)> = Vec::new();
        for deed in &self.last {
            match things.iter_mut().find(|(what, ..)| **what == deed.what) {
                Some((_, times, who, last)) => {
                    *times += 1;
                    who.extend(&deed.who);
                    *last = deed;
                }
                None => things.push((&deed.what, 1, deed.who.clone(), deed)),
            }
        }
        for (_, _, who, _) in &mut things {
            who.sort_unstable_by_key(|id| id.0);
            who.dedup();
        }
        let (what, times, who, last) =
            things.into_iter().max_by_key(|(what, _, who, last)| (what.weight(), who.len(), last.tick))?;
        Some(what.words(times, &how_many(who.len(), last.faction)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deed(tick: u64, what: What, who: std::ops::Range<u64>) -> Deed {
        Deed { tick, what, who: who.map(EntityId).collect(), faction: Faction::CatGpt }
    }

    #[test]
    fn the_last_seconds_in_a_few_words() {
        let mut captain = Deeds::default();
        assert_eq!(captain.words(0), None);
        let swarmer = || What::Attacks("Swarmer".into());
        // The same nine in two runs are nine.
        captain.last.extend([deed(1, What::Moves, 0..12), deed(1, swarmer(), 0..9), deed(5, swarmer(), 0..9)]);
        assert_eq!(captain.words(5), Some("attacks Swarmer, 9 cats"));
        assert_eq!(captain.words(5 + LOOKS_BACK + 1), None, "it has been quiet since");

        let mut quartermaster = Deeds::default();
        quartermaster.last.extend([deed(1, What::Gathers(ResourceType::Food), 3..4)]);
        assert_eq!(quartermaster.words(1), Some("gathers food, 1 cat"));
        quartermaster.last.extend([deed(3, What::Trains(UnitKind::Hisser), 0..0)]);
        assert_eq!(quartermaster.words(3), Some("gathers food, 1 cat"), "words do not flicker");
        assert_eq!(quartermaster.words(20), Some("trains a Hisser"));
    }
}
