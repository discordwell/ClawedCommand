//! Sonic Barrage: a scream down a line that blows everybody in it back.

use bevy::prelude::*;

use cc_core::abilities::{AbilityId, ability_def};
use cc_core::commands::EntityId;
use cc_core::components::{Building, Dead, Health, Owner, Position, UnderWater, UnitType};
use cc_core::coords::WorldPos;
use cc_core::math::{FIXED_ZERO, Fixed, approx_distance};
use cc_core::status_effects::StatusEffectId;
use cc_core::tuning::{
    SONIC_BARRAGE_DAMAGE, SONIC_BARRAGE_PUSH, SONIC_BARRAGE_RATTLED_TICKS, SONIC_BARRAGE_WIDTH,
};

use super::{CastTrick, Shown};
use crate::resources::MapResource;
use crate::systems::damage::afflict;

/// The way from one place to another, one tile long.
fn way(from: WorldPos, to: WorldPos) -> Option<(Fixed, Fixed)> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let far = approx_distance(dx, dy);
    (far > FIXED_ZERO).then(|| (dx / far, dy / far))
}

/// Whether the scream from `from` towards `to` hits who stands at `at`.
pub fn in_the_line(from: WorldPos, to: WorldPos, at: WorldPos) -> bool {
    let Some((wx, wy)) = way(from, to) else { return false };
    let (x, y) = (at.x - from.x, at.y - from.y);
    let along = x * wx + y * wy;
    let (aside_x, aside_y) = (x - along * wx, y - along * wy);
    let range = ability_def(AbilityId::SonicBarrage).range;
    along >= FIXED_ZERO
        && along <= range
        && aside_x * aside_x + aside_y * aside_y <= SONIC_BARRAGE_WIDTH * SONIC_BARRAGE_WIDTH
}

pub(super) fn scream(world: &mut World, cast: &CastTrick) {
    let Some((wx, wy)) = way(cast.from, cast.at) else { return };
    let mut all = world.query_filtered::<
        (Entity, &Position, &Owner, Has<Building>),
        (Or<(With<UnitType>, With<Building>)>, Without<Dead>, Without<UnderWater>),
    >();
    let hit: Vec<(Entity, WorldPos, bool)> = all
        .iter(world)
        .filter(|(_, at, owner, _)| owner.player_id != cast.owner && in_the_line(cast.from, cast.at, at.world))
        .map(|(e, at, _, house)| (e, at.world, house))
        .collect();
    let half = Fixed::from_num(0.5);
    for (foe, mut at, house) in hit {
        if let Some(mut health) = world.get_mut::<Health>(foe) {
            health.current = (health.current - SONIC_BARRAGE_DAMAGE).max(FIXED_ZERO);
        }
        if house {
            continue;
        }
        // Back as far as there is ground to stand on.
        let map = &world.resource::<MapResource>().map;
        for _ in 0..SONIC_BARRAGE_PUSH {
            let next = WorldPos::new(at.x + wx * half, at.y + wy * half);
            let (here, there) = (at.to_grid(), next.to_grid());
            if here != there && !(map.is_passable(there) && map.can_move_between(here, there)) {
                break;
            }
            at = next;
        }
        if let Some(mut place) = world.get_mut::<Position>(foe) {
            place.world = at;
        }
        let caster = EntityId::from_entity(cast.caster);
        afflict(world, foe, StatusEffectId::Rattled, SONIC_BARRAGE_RATTLED_TICKS, caster);
    }
    let range = ability_def(AbilityId::SonicBarrage).range;
    let end = WorldPos::new(cast.from.x + wx * range, cast.from.y + wy * range);
    cast.show(world, Shown::Barrage, end);
}
