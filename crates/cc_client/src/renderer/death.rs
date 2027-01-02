//! The fallen go down as their kind does, lie there for a moment, and break
//! into pixels and static, as the story has it (story/prologue.md): the figure
//! flickers and is gone, and squares in its own colours drift off.

use bevy::prelude::*;

use crate::renderer::figures::{Figure, Figures};
use crate::renderer::hits::{puff, scatter};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::tweens::TweenState;
use crate::renderer::vfx::{MAX_PARTICLES, Particle};
use crate::setup::UnitMesh;
use cc_core::components::Dead;

/// Seconds since a unit fell.
#[derive(Component, Default)]
pub struct DeathTimer(f32);

const GO_DOWN_SECS: f32 = 0.6;
const LIE_SECS: f32 = 0.45;
const BREAK_SECS: f32 = 0.35;

pub fn begin_death(
    mut commands: Commands,
    images: Option<Res<MarkImages>>,
    fallen: Query<(Entity, &Transform, &TweenState), (With<Dead>, With<UnitMesh>, Without<DeathTimer>)>,
) {
    for (entity, at, tween) in fallen.iter() {
        commands.entity(entity).insert(DeathTimer::default());
        if let Some(images) = images.as_ref() {
            commands.spawn((
                Particle::moving(0.4, Vec2::Y * 6.0, 0.5, 1.2).fading(0.4, 0.0),
                puff(images, Color::srgb(0.86, 0.8, 0.68), tween.size * 0.5),
                Transform::from_translation(at.translation + Vec3::new(0.0, 5.0, 0.1)),
            ));
        }
    }
}

pub fn fall_down(
    mut commands: Commands,
    time: Res<Time>,
    figures: Option<Res<Figures>>,
    present: Query<(), With<Particle>>,
    mut fallen: Query<(Entity, &mut DeathTimer, &Transform, &TweenState, &mut Figure), With<UnitMesh>>,
) {
    let Some(figures) = figures else {
        return;
    };
    let mut room = MAX_PARTICLES.saturating_sub(present.iter().count());
    for (entity, mut timer, at, tween, mut figure) in fallen.iter_mut() {
        let before = timer.0;
        timer.0 += time.delta_secs();
        figure.moment.blow = None;
        figure.moment.hit = 0.0;
        figure.moment.fall = (timer.0 / GO_DOWN_SECS).clamp(0.01, 1.0);
        let t = (timer.0 - GO_DOWN_SECS - LIE_SECS) / BREAK_SECS;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if t < 0.0 {
            continue;
        }
        // Static: now there, now not.
        let there = (timer.0 * 26.0) as u32 % 3 != 2;
        figure.tint.alpha = if there { 1.0 - t * t } else { 0.15 };
        if before < GO_DOWN_SECS + LIE_SECS {
            let colors = figures.measure(figure.puppet).colors;
            let bits = (10 + (tween.size / 5.0) as usize).min(room);
            room -= bits;
            crumble(&mut commands, at, tween.size, colors, entity.index_u32().wrapping_mul(31), bits as u32);
        }
    }
}

/// Squares in its own colours drift off.
fn crumble(commands: &mut Commands, at: &Transform, size: f32, colors: [Color; 6], seed: u32, bits: u32) {
    for i in 0..bits {
        let (a, b, c) = (scatter(seed + i), scatter(seed + i + 97), scatter(seed + i + 211));
        let offset = Vec2::new((a - 0.5) * 0.9, 0.1 + b * 1.1) * size;
        let away = Vec2::new((a - 0.5) * 70.0, 22.0 + 52.0 * c);
        commands.spawn((
            Particle::moving(0.7 + 0.6 * b, away, 1.0, 0.5).fading(1.0, 0.2),
            Sprite::from_color(colors[i as usize % colors.len()], Vec2::splat(4.0 + 4.0 * c)),
            Transform::from_translation(at.translation + offset.extend(0.2)),
        ));
    }
}
