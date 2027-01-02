//! What the computer player does before its army is ready: a few of its
//! fighters come for the player's workers now and then, and a few go for a
//! parcel. They are its own people and it has to train them anew.

use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    AttackTarget, Born, Building, Dead, Gathering, MoveTarget, MovementSpeed, Owner, Position, UnitType,
};
use cc_core::coords::GridPos;

use super::MultiAiState;
use super::fsm::{AI_HOME_RADIUS, AiDifficulty, AiPhase, AiState};
use super::head_start::as_good_as;
use crate::resources::{CommandQueue, SimClock};
use crate::systems::parcel_system::Parcel;

/// How often it looks whether somebody should go, in ticks.
const LOOK: u64 = 10;

/// So long before the army may march the raids end, in ticks.
const BEFORE_THE_MARCH: u64 = 300;

/// What a level sends, in ticks and fighters.
struct Plan {
    first: u64,
    every: u64,
    /// The first raid is so strong, in cats, and each one is stronger by one
    /// than the one before, up to so many.
    raid: u32,
    most: u32,
    /// So many go for a parcel, so long after it fell: whoever sends somebody
    /// at once is there first.
    fetch: u32,
    late: u64,
}

fn plan(level: AiDifficulty) -> Plan {
    match level {
        AiDifficulty::Easy => Plan { first: 1200, every: 700, raid: 2, most: 3, fetch: 2, late: 220 },
        AiDifficulty::Medium => Plan { first: 1000, every: 600, raid: 2, most: 4, fetch: 3, late: 130 },
        AiDifficulty::Hard => Plan { first: 1000, every: 500, raid: 2, most: 3, fetch: 3, late: 60 },
    }
}

/// Only a skirmish has this.
#[derive(Resource, Default)]
pub struct Parties {
    raids: u32,
    last: u64,
    /// Since when a parcel lies there, and whether somebody went.
    parcel: Option<(u64, bool)>,
}

type Free = (Without<Dead>, Without<AttackTarget>, Without<MoveTarget>, Without<Building>);

#[allow(clippy::type_complexity)]
pub fn parties_system(
    clock: Res<SimClock>,
    one: Res<AiState>,
    several: Res<MultiAiState>,
    mut parties: ResMut<Parties>,
    mut queue: ResMut<CommandQueue>,
    fighters: Query<(Entity, &Position, &Owner, &UnitType, &MovementSpeed, &Born), Free>,
    houses: Query<(&Position, &Owner, &Building, &Born), Without<Dead>>,
    workers: Query<(&Position, &Owner), (With<Gathering>, Without<Dead>)>,
    parcels: Query<&Position, With<Parcel>>,
) {
    let tick = clock.tick;
    if !tick.is_multiple_of(LOOK) {
        return;
    }
    let ai = several.players.first().unwrap_or(&one);
    let plan = plan(ai.difficulty);
    let many = |cats: u32| as_good_as(cats, &ai.fmap);
    let parcel = parcels.iter().next().map(|at| at.world.to_grid());
    parties.parcel = parcel.map(|_| parties.parcel.unwrap_or((tick, false)));
    if !matches!(ai.phase, AiPhase::BuildUp | AiPhase::MidGame) {
        return;
    }
    let house = houses.iter().sort::<&Born>().find(|(_, o, b, _)| o.player_id == ai.player_id && b.kind.is_hq());
    let Some(home) = house.map(|(at, ..)| at.world.to_grid()) else { return };
    let apart = |a: GridPos, b: GridPos| (a.x - b.x).abs().max((a.y - b.y).abs());
    let mine = fighters.iter().sort::<&Born>().filter(|(_, _, o, unit, ..)| o.player_id == ai.player_id && !unit.kind.is_worker());
    let (mut party, strays): (Vec<_>, Vec<_>) = mine
        .map(|(unit, at, _, _, pace, _)| (std::cmp::Reverse(pace.speed), unit, apart(at.world.to_grid(), home)))
        .partition(|(.., far)| *far <= AI_HOME_RADIUS);
    if !strays.is_empty() {
        // Done out there. They wait for the others at home.
        let unit_ids = strays.iter().map(|(_, unit, _)| EntityId::from_entity(*unit)).collect();
        queue.push_for_player(ai.player_id, GameCommand::AttackMove { unit_ids, target: home });
    }
    // The quick ones go.
    party.sort_by_key(|(pace, ..)| *pace);
    let mut send = |many: usize, target: GridPos| {
        let unit_ids = party.iter().take(many).map(|(_, unit, _)| EntityId::from_entity(*unit)).collect();
        queue.push_for_player(ai.player_id, GameCommand::AttackMove { unit_ids, target });
    };
    if let (Some(at), Some((since, false))) = (parcel, parties.parcel)
        && tick >= since + plan.late
        && party.len() >= many(plan.fetch)
    {
        send(many(plan.fetch), at);
        parties.parcel = Some((since, true));
        return;
    }
    let strong = many((plan.raid + parties.raids).min(plan.most));
    let due = if parties.raids == 0 { plan.first } else { parties.last + plan.every };
    // Nobody goes when the army is about to, and somebody stays with the house.
    let calm = tick + BEFORE_THE_MARCH < ai.profile.quiet_until || party.len() * 2 < ai.profile.attack_threshold as usize;
    if tick >= due && calm && party.len() > strong {
        let prey = workers.iter().filter(|(_, o)| o.player_id != ai.player_id).map(|(at, _)| at.world.to_grid());
        if let Some(prey) = prey.min_by_key(|at| (apart(*at, home), at.x, at.y)) {
            send(strong, prey);
            parties.raids += 1;
            parties.last = tick;
        }
    }
}
