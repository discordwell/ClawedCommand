//! What makes a skirmish normal or hard: the enemy begins with more and waits
//! for a larger army before it marches. Its level alone only changes how often
//! it thinks.

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::components::{
    Building, BuildingKind, Faction, GridCell, Health, Owner, Position, Producer, ProductionQueue, UnitKind,
    Velocity,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::unit_stats::base_stats;

use super::fsm::{AiDifficulty, AiPersonalityProfile, FactionMap, faction_personality};
use crate::resources::{MapResource, PlayerResources};
use crate::systems::production_system::spawn_unit;

struct Extra {
    houses: Vec<BuildingKind>,
    fighters: usize,
    workers: usize,
    food: u32,
}

/// So many fighters of a side are worth a march at an enemy of that level. A
/// badger counts for two cats.
pub fn army_to_beat(level: AiDifficulty, side: &FactionMap) -> usize {
    let cats: u32 = match level {
        AiDifficulty::Easy => 8,
        AiDifficulty::Medium => 12,
        AiDifficulty::Hard => 18,
    };
    // And two cats for three mice.
    let cats = if side.worker == UnitKind::Nibblet { cats * 3 / 2 } else { cats };
    cats.div_ceil(room_for_one(side)).max(5) as usize
}

/// The supply that the plainest fighter of a side takes.
pub fn room_for_one(side: &FactionMap) -> u32 {
    building_stats(side.barracks).can_produce.first().map_or(1, |k| base_stats(*k).supply_cost.max(1))
}

/// The temper of a side, as patient as its level. Without patience it would
/// send its head start over in the first minute.
pub fn temper(faction: Faction, level: AiDifficulty) -> AiPersonalityProfile {
    let mut temper = faction_personality(faction);
    let raid = match level {
        AiDifficulty::Easy => 5,
        // A first raid that a first army can meet.
        AiDifficulty::Medium => 7,
        AiDifficulty::Hard => 18,
    };
    temper.attack_threshold = match faction {
        // Mice are cheap: a dozen stand there before anybody has a barracks.
        Faction::TheClawed => raid * 4 / 3,
        // And a few badgers are a raid.
        Faction::SeekersOfTheDeep if level != AiDifficulty::Hard => raid * 2 / 3,
        _ => raid,
    };
    // One of them is as good as two others, so they are to be fewer.
    if faction == Faction::SeekersOfTheDeep && level != AiDifficulty::Hard {
        temper.target_workers -= 1;
    }
    // Time for a first army, whoever one plays against. Ten ticks a second.
    temper.quiet_until = match level {
        AiDifficulty::Easy | AiDifficulty::Medium => 2700,
        AiDifficulty::Hard => 1500,
    };
    temper
}

/// Give a player what its level adds to the house, workers and two fighters
/// that everybody begins with.
pub fn give_head_start(world: &mut World, player: u8, home: GridPos, side: &FactionMap, level: AiDifficulty) {
    let extra = match level {
        AiDifficulty::Easy => return,
        AiDifficulty::Medium => Extra {
            houses: vec![side.barracks, side.supply],
            fighters: 1,
            workers: 1,
            food: 0,
        },
        AiDifficulty::Hard => Extra {
            houses: vec![side.barracks, side.supply, side.defense_tower],
            fighters: 3,
            workers: 2,
            food: 150,
        },
    };

    // In front of the house first: on the side of the middle of the map.
    let map = &world.resource::<MapResource>().map;
    let (dx, dy) = (
        (map.width as i32 / 2 - home.x).signum(),
        (map.height as i32 / 2 - home.y).signum(),
    );
    let level_here = map.elevation_at(home);
    let ring = |apart: i32| {
        let mut ring: Vec<GridPos> = (-apart..=apart)
            .flat_map(|x| (-apart..=apart).map(move |y| (x, y)))
            .filter(|(x, y)| x.abs().max(y.abs()) == apart)
            .map(|(x, y)| GridPos::new(home.x + x, home.y + y))
            .filter(|at| map.is_passable(*at) && map.elevation_at(*at) == level_here)
            .collect();
        ring.sort_by_key(|at| -((at.x - home.x) * dx + (at.y - home.y) * dy));
        ring
    };
    let (yard, street) = (ring(4), ring(6));
    let (house_spots, fighter_spots) = (yard, street);

    for (kind, at) in extra.houses.iter().zip(house_spots.into_iter().step_by(3)) {
        let stats = building_stats(*kind);
        let mut house = world.spawn((
            Position { world: WorldPos::from_grid(at) },
            Velocity::zero(),
            GridCell { pos: at },
            Owner { player_id: player },
            Building { kind: *kind },
            Health { current: stats.health, max: stats.health },
        ));
        if !stats.can_produce.is_empty() {
            house.insert((Producer, ProductionQueue::default()));
        }
        world.resource_mut::<PlayerResources>().players[player as usize].supply_cap +=
            stats.supply_provided;
    }
    let trained = building_stats(side.barracks).can_produce;
    let fighters = (0..extra.fighters).map(|i| trained[i % trained.len().min(2)]);
    let workers = std::iter::repeat_n(side.worker, extra.workers);
    let kinds: Vec<UnitKind> = fighters.chain(workers).collect();
    for (kind, at) in kinds.into_iter().zip(fighter_spots) {
        spawn_unit(&mut world.commands(), kind, player, at, &Default::default());
        world.resource_mut::<PlayerResources>().players[player as usize].supply +=
            base_stats(kind).supply_cost;
    }
    world.flush();
    world.resource_mut::<PlayerResources>().players[player as usize].food += extra.food;
}
