//! The fallen break into pixels and static, as the story has it (story/prologue.md):
//! the figure tips, flickers and is gone, and squares in its own colours drift off.

use bevy::prelude::*;

use crate::renderer::hits::{puff, scatter};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::tweens::TweenState;
use crate::renderer::unit_art::{ArtMeasures, UnitArt};
use crate::renderer::units::Facing;
use crate::renderer::vfx::{MAX_PARTICLES, Particle};
use crate::setup::UnitMesh;
use cc_core::components::Dead;

/// Seconds since a unit fell, and its size when it did.
#[derive(Component)]
pub struct DeathTimer {
    age: f32,
    scale: Vec3,
}

const FALL_SECS: f32 = 0.45;

pub fn begin_death(
    mut commands: Commands,
    images: Option<Res<MarkImages>>,
    measures: Res<ArtMeasures>,
    present: Query<(), With<Particle>>,
    fallen: Query<
        (Entity, &Transform, &TweenState, &UnitArt),
        (With<Dead>, With<UnitMesh>, Without<DeathTimer>),
    >,
) {
    let mut room = MAX_PARTICLES.saturating_sub(present.iter().count());
    for (entity, at, tween, art) in fallen.iter() {
        commands.entity(entity).insert(DeathTimer {
            age: 0.0,
            scale: at.scale,
        });
        let colors = measures.get(&art.idle).colors;
        let bits = (10 + (tween.size / 5.0) as usize).min(room);
        room -= bits;
        let seed = entity.index_u32().wrapping_mul(31);
        for i in 0..bits as u32 {
            let (a, b, c) = (scatter(seed + i), scatter(seed + i + 97), scatter(seed + i + 211));
            let offset = Vec2::new((a - 0.5) * 0.9, 0.1 + b * 1.1) * tween.size;
            let away = Vec2::new((a - 0.5) * 70.0, 22.0 + 52.0 * c);
            commands.spawn((
                Particle::moving(0.55 + 0.5 * b, away, 1.0, 0.45).fading(1.0, 0.1),
                Sprite::from_color(
                    colors[i as usize % colors.len()],
                    Vec2::splat(3.0 + 3.5 * c),
                ),
                Transform::from_translation(at.translation + offset.extend(0.2)),
            ));
        }
        if let Some(images) = images.as_ref() {
            commands.spawn((
                Particle::moving(0.4, Vec2::Y * 6.0, 0.5, 1.2).fading(0.55, 0.0),
                puff(images, Color::srgb(0.86, 0.8, 0.68), tween.size * 0.6),
                Transform::from_translation(at.translation + Vec3::new(0.0, 5.0, 0.1)),
            ));
        }
    }
}

pub fn fall_apart(
    mut commands: Commands,
    time: Res<Time>,
    mut fallen: Query<
        (Entity, &mut DeathTimer, &Facing, &mut Transform, &mut Sprite),
        With<UnitMesh>,
    >,
) {
    for (entity, mut timer, facing, mut transform, mut sprite) in fallen.iter_mut() {
        timer.age += time.delta_secs();
        let t = timer.age / FALL_SECS;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let back = if facing.left { -1.0 } else { 1.0 };
        transform.rotation = Quat::from_rotation_z(back * t * 0.9);
        transform.scale = timer.scale * Vec3::new(1.0 + 0.15 * t, 1.0 - 0.35 * t, 1.0);
        // Static: now there, now not.
        let there = (timer.age * 26.0) as u32 % 3 != 2;
        sprite.color = Color::srgba(1.0, 1.0, 1.0, if there { 1.0 - t * t } else { 0.15 });
    }
}
