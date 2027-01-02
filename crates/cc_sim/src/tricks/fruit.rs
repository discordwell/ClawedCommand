//! Fruit Drop: a melon from above. One sees it fall and can step aside.

use bevy::prelude::*;

use cc_core::components::{FallingFruit, Position};
use cc_core::math::FIXED_ONE;
use cc_core::status_effects::StatusEffectId;
use cc_core::tuning::{FRUIT_DAMAGE, FRUIT_FALL_TICKS, FRUIT_RADIUS, FRUIT_STICKY_TICKS};

use super::{CastTrick, Shown, TrickShown};
use crate::systems::damage::{AoeCcCommand, AoeDamageCommand};

pub(super) fn drop(world: &mut World, cast: &CastTrick) {
    world.spawn((Position { world: cast.at }, FallingFruit { left: FRUIT_FALL_TICKS, owner: cast.owner }));
    cast.show(world, Shown::FruitFalls, cast.at);
}

pub fn fruit_system(
    mut commands: Commands,
    mut shown: MessageWriter<TrickShown>,
    mut fruits: Query<(Entity, &Position, &mut FallingFruit)>,
) {
    for (fruit, at, mut falls) in fruits.iter_mut() {
        falls.left = falls.left.saturating_sub(1);
        if falls.left > 0 {
            continue;
        }
        commands.queue(AoeDamageCommand {
            source_entity: fruit,
            source_pos: at.world,
            radius: FRUIT_RADIUS,
            damage: FRUIT_DAMAGE,
            building_multiplier: FIXED_ONE,
            source_owner: falls.owner,
        });
        commands.queue(AoeCcCommand {
            source_entity: fruit,
            source_pos: at.world,
            radius: FRUIT_RADIUS,
            effect: StatusEffectId::Disoriented,
            duration: FRUIT_STICKY_TICKS,
            source_owner: falls.owner,
        });
        commands.entity(fruit).despawn();
        shown.write(TrickShown { what: Shown::FruitLands, from: at.world, at: at.world, by: falls.owner });
    }
}
