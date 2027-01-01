//! What shuts a way in a mission: hedges and gates while they stand, and roofs
//! that came down.

use bevy::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};

use cc_core::commands::EntityId;
use cc_core::components::{
    AttackMoveTarget, AttackTarget, ChasingTarget, Dead, Health, MoveTarget, OutOfReach, Owner,
    Path, Position, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::math::FIXED_ZERO;
use cc_core::terrain::{FLAG_TEMP_BLOCKED, FactionId};

use crate::pathfinding;
use crate::resources::MapResource;

use super::state::CampaignState;

/// A building that shuts its tile (`BuildingSpawn::bars`).
#[derive(Component)]
pub struct Bars {
    pub door: Option<String>,
}

/// A hedge or a gate shuts its tile until it falls, and `CaveIn` shuts a
/// tunnel for good. Whoever was on the way through looks for another way.
#[allow(clippy::type_complexity)]
pub fn barrier_system(
    mut commands: Commands,
    mut map: ResMut<MapResource>,
    mut campaign: ResMut<CampaignState>,
    // What stood in the last tick, and in which mission.
    mut standing: Local<(u64, HashMap<GridPos, Option<String>>)>,
    mut buildings: Query<(&Position, &Bars, &mut Health), (Without<Dead>, Without<UnitType>)>,
    mut units: Query<
        (Entity, &Position, &Owner, &mut Health, Option<&Path>, Has<AttackMoveTarget>),
        (With<UnitType>, Without<Dead>),
    >,
) {
    if standing.0 != campaign.mission_generation {
        *standing = (campaign.mission_generation, HashMap::new());
    }
    let now: HashMap<GridPos, Option<String>> = buildings
        .iter()
        .map(|(pos, bars, _)| (pos.world.to_grid(), bars.door.clone()))
        .collect();
    let blocked = |map: &MapResource, tile: &GridPos| {
        map.map.get(*tile).is_none_or(|t| t.is_dynamically_blocked())
    };
    let mut shut: HashSet<GridPos> = now.keys().copied().filter(|t| !blocked(&map, t)).collect();
    let mut buried = HashSet::new();
    if !campaign.cave_ins.is_empty() {
        for (from, to) in std::mem::take(&mut campaign.cave_ins) {
            for y in from.y..=to.y {
                buried.extend((from.x..=to.x).map(|x| GridPos::new(x, y)));
            }
        }
        shut.extend(buried.iter().copied().filter(|t| !blocked(&map, t)));
    }
    for (tile, door) in standing.1.iter().filter(|(tile, _)| !now.contains_key(tile)) {
        if let Some(tile) = map.map.get_mut(*tile) {
            tile.dynamic_flags &= !FLAG_TEMP_BLOCKED;
        }
        for (_, bars, mut health) in buildings.iter_mut() {
            if door.is_some() && bars.door == *door {
                health.current = FIXED_ZERO;
            }
        }
    }
    if standing.1 != now {
        standing.1 = now;
    }
    if shut.is_empty() {
        return;
    }
    for tile in &shut {
        if let Some(tile) = map.map.get_mut(*tile) {
            tile.dynamic_flags |= FLAG_TEMP_BLOCKED;
        }
    }
    for (unit, pos, owner, mut health, path, fighting) in units.iter_mut() {
        let here = pos.world.to_grid();
        if buried.contains(&here) && owner.player_id != 0 {
            health.current = FIXED_ZERO;
            continue;
        }
        let Some(goal) = path
            .filter(|p| p.waypoints.iter().any(|t| shut.contains(t)))
            .and_then(|p| p.waypoints.back().copied())
        else {
            continue;
        };
        let faction = FactionId::for_player(owner.player_id);
        let mut unit = commands.entity(unit);
        unit.remove::<(ChasingTarget, MoveTarget, Path)>();
        if let Some(way) = pathfinding::find_path(&map.map, here, goal, faction) {
            unit.insert(MoveTarget { target: WorldPos::from_grid(way[0]) });
            unit.insert(Path { waypoints: VecDeque::from(way) });
            if fighting {
                unit.insert(AttackMoveTarget { target: goal });
            }
        }
    }
}

/// Who was sent at a piece of a door that stands behind the others strikes the
/// nearest piece instead: to the eye it is one door.
pub fn nearest_piece_system(
    mut commands: Commands,
    mut blocked: Query<(Entity, &Position, &mut AttackTarget), (Added<OutOfReach>, Without<Dead>)>,
    pieces: Query<(Entity, &Position, &Bars), Without<Dead>>,
) {
    for (unit, at, mut target) in blocked.iter_mut() {
        let meant = Entity::try_from_bits(target.target.0).and_then(|e| pieces.get(e).ok());
        let Some((meant, _, Bars { door: Some(door) })) = meant else {
            continue;
        };
        let nearest = pieces
            .iter()
            .filter(|(.., bars)| bars.door.as_ref() == Some(door))
            .min_by_key(|(_, pos, _)| at.world.distance_squared(pos.world));
        if let Some((piece, ..)) = nearest.filter(|(piece, ..)| *piece != meant) {
            target.target = EntityId::from_entity(piece);
            commands.entity(unit).remove::<OutOfReach>();
        }
    }
}
