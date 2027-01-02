//! Booby Trap: a bomb in the ground that waits for a foot.

use bevy::prelude::*;

use cc_core::components::{Backdrop, BuriedBomb, Dead, Owner, Position, UnderWater, UnitType};
use cc_core::math::FIXED_ONE;
use cc_core::status_effects::StatusEffectId;
use cc_core::tuning::{TRAP_ARMS_TICKS, TRAP_DAMAGE, TRAP_RADIUS, TRAP_STEP, TRAP_STUN_TICKS};

use super::{CastTrick, Shown, TrickShown};
use crate::campaign::birds::Flies;
use crate::systems::damage::{AoeCcCommand, AoeDamageCommand};

pub(super) fn lay(world: &mut World, cast: &CastTrick) {
    world.spawn((Position { world: cast.at }, BuriedBomb { arms_in: TRAP_ARMS_TICKS, owner: cast.owner }));
    cast.show(world, Shown::TrapLaid, cast.at);
}

/// It goes off under the first enemy who walks over it.
#[allow(clippy::type_complexity)]
pub fn trap_system(
    mut commands: Commands,
    mut shown: MessageWriter<TrickShown>,
    mut bombs: Query<(Entity, &Position, &mut BuriedBomb)>,
    feet: Query<
        (&Position, &Owner),
        (With<UnitType>, Without<Dead>, Without<Flies>, Without<Backdrop>, Without<UnderWater>),
    >,
) {
    for (entity, at, mut bomb) in bombs.iter_mut() {
        if bomb.arms_in > 0 {
            bomb.arms_in -= 1;
            continue;
        }
        let on_it = |(foot, owner): (&Position, &Owner)| {
            owner.player_id != bomb.owner && foot.world.distance_squared(at.world) <= TRAP_STEP * TRAP_STEP
        };
        if !feet.iter().any(on_it) {
            continue;
        }
        commands.queue(AoeDamageCommand {
            source_entity: entity,
            source_pos: at.world,
            radius: TRAP_RADIUS,
            damage: TRAP_DAMAGE,
            building_multiplier: FIXED_ONE,
            source_owner: bomb.owner,
        });
        commands.queue(AoeCcCommand {
            source_entity: entity,
            source_pos: at.world,
            radius: TRAP_RADIUS,
            effect: StatusEffectId::Stunned,
            duration: TRAP_STUN_TICKS,
            source_owner: bomb.owner,
        });
        commands.entity(entity).despawn();
        shown.write(TrickShown { what: Shown::TrapSprung, from: at.world, at: at.world, by: bomb.owner });
    }
}
