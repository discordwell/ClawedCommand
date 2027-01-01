//! What shuts a way in a mission: hedges and gates while they stand, and roofs
//! that came down.

use bevy::prelude::*;
use std::collections::{HashSet, VecDeque};

use cc_core::components::{
    AttackMoveTarget, Building, BuildingKind, ChasingTarget, Dead, Health, MoveTarget, Owner, Path,
    Position, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::math::FIXED_ZERO;
use cc_core::terrain::{FLAG_TEMP_BLOCKED, FactionId};

use crate::pathfinding;
use crate::resources::MapResource;

use super::state::CampaignState;

/// A hedge or a gate shuts its tile until it falls, and `CaveIn` shuts a
/// tunnel for good. Whoever was on the way through looks for another way.
#[allow(clippy::type_complexity)]
pub fn barrier_system(
    mut commands: Commands,
    mut map: ResMut<MapResource>,
    mut campaign: ResMut<CampaignState>,
    mut standing: Local<HashSet<GridPos>>,
    buildings: Query<(&Building, &Position), Without<Dead>>,
    mut units: Query<
        (Entity, &Position, &Owner, &mut Health, Option<&Path>, Has<AttackMoveTarget>),
        (With<UnitType>, Without<Dead>),
    >,
) {
    let now: HashSet<GridPos> = buildings
        .iter()
        .filter(|(b, _)| matches!(b.kind, BuildingKind::ThornHedge | BuildingKind::BulwarkGate))
        .map(|(_, pos)| pos.world.to_grid())
        .collect();
    let blocked = |map: &MapResource, tile: &GridPos| {
        map.map.get(*tile).is_none_or(|t| t.is_dynamically_blocked())
    };
    let mut shut: HashSet<GridPos> = now.iter().copied().filter(|t| !blocked(&map, t)).collect();
    let mut buried = HashSet::new();
    if !campaign.cave_ins.is_empty() {
        for (from, to) in std::mem::take(&mut campaign.cave_ins) {
            for y in from.y..=to.y {
                buried.extend((from.x..=to.x).map(|x| GridPos::new(x, y)));
            }
        }
        shut.extend(buried.iter().copied().filter(|t| !blocked(&map, t)));
    }
    for tile in standing.iter().filter(|t| !now.contains(t)) {
        if let Some(tile) = map.map.get_mut(*tile) {
            tile.dynamic_flags &= !FLAG_TEMP_BLOCKED;
        }
    }
    if *standing != now {
        *standing = now;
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
