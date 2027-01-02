//! What a blow looks like. A unit that loses health is a [`UnitHit`]; from it
//! come the star of the blow, the dust, the flinch, a number where numbers
//! help, and a small jolt of the picture when it is a hard one.

use bevy::prelude::*;
use bevy::transform::TransformSystems;

use cc_core::components::{
    AttackTarget, Building, Dead, Health, Owner, Selected, UnderConstruction,
};

use cc_sim::campaign::yard::Salvaged;
use cc_sim::resources::MapResource;

use crate::audio::{PlaySound, Sound};
use crate::renderer::building_gen::building_width;
use crate::renderer::ground::relief::on_ground;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::selection::{Side, side_of};
use crate::renderer::tweens::TweenState;
use crate::renderer::vfx::{MAX_PARTICLES, Particle};
use crate::renderer::zoom_lod;
use crate::setup::{BuildingMesh, UnitMesh};
use crate::who::{Feral, Who};

/// A unit or building lost health since the last frame.
#[derive(Message, Clone, Copy, Debug)]
pub struct UnitHit {
    pub unit: Entity,
    pub damage: f32,
    /// Part of its full health.
    pub share: f32,
}

/// Health at the last look.
#[derive(Component)]
struct Seen(f32);

pub struct HitsPlugin;

impl Plugin for HitsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<UnitHit>()
            .init_resource::<Shake>()
            .add_systems(PreUpdate, settle_camera)
            .add_systems(
                Update,
                (
                    notice_hits,
                    (strike_effects, damage_numbers, jolt)
                        .after(notice_hits)
                        .run_if(zoom_lod::is_tactical),
                    salvage_numbers.run_if(resource_exists::<MapResource>),
                    drift_numbers,
                    smoke_and_dust.run_if(zoom_lod::is_tactical),
                ),
            )
            .add_systems(
                PostUpdate,
                shake_camera.before(TransformSystems::Propagate),
            );
    }
}

fn notice_hits(
    mut commands: Commands,
    mut units: Query<
        (Entity, &Health, Option<&mut Seen>),
        (Or<(With<UnitMesh>, With<BuildingMesh>)>, Changed<Health>),
    >,
    mut hits: MessageWriter<UnitHit>,
) {
    for (unit, health, seen) in units.iter_mut() {
        let now: f32 = health.current.to_num();
        let Some(mut seen) = seen else {
            commands.entity(unit).insert(Seen(now));
            continue;
        };
        let damage = seen.0 - now;
        seen.0 = now;
        if damage >= 0.5 {
            let share = damage / health.max.to_num::<f32>().max(1.0);
            hits.write(UnitHit { unit, damage, share });
        }
    }
}

/// Cheap spread for effects: 0 to 1, different for each `n`.
pub fn scatter(n: u32) -> f32 {
    let h = n.wrapping_mul(0x9E37_79B1);
    ((h ^ (h >> 15)).wrapping_mul(0x85EB_CA77) >> 8) as f32 / (1u32 << 24) as f32
}

const DUST: Color = Color::srgb(0.86, 0.8, 0.68);

fn strike_effects(
    mut commands: Commands,
    mut hits: MessageReader<UnitHit>,
    mut n: Local<u32>,
    images: Option<Res<MarkImages>>,
    present: Query<(), With<Particle>>,
    units: Query<(&Transform, &TweenState)>,
) {
    let Some(images) = images else {
        return;
    };
    let mut room = MAX_PARTICLES.saturating_sub(present.iter().count());
    for hit in hits.read() {
        // Poison and the like nibble; that is no blow.
        if hit.damage < 2.0 || room < 5 {
            continue;
        }
        let Ok((at, tween)) = units.get(hit.unit) else {
            continue;
        };
        *n = n.wrapping_add(7);
        let spread = Vec2::new(scatter(*n) - 0.5, scatter(*n + 1) - 0.5);
        let body = at.translation.truncate() + Vec2::Y * tween.size * 0.6;
        let place = body + spread * tween.size * 0.7;
        let hard = (hit.share * 4.0).min(1.0);
        let size = 15.0 + 14.0 * hard;
        commands.spawn((
            Particle::still(0.15, 0.6, 1.15).fading(1.0, 0.4),
            Sprite {
                image: images.burst.clone(),
                color: Color::srgb(1.0, 0.95, 0.7),
                custom_size: Some(Vec2::splat(size)),
                ..default()
            },
            Transform::from_translation(place.extend(at.translation.z + 0.3))
                .with_rotation(Quat::from_rotation_z(spread.x * 3.0)),
        ));
        room -= 1;
        for i in 0..2 + (hard * 2.0) as u32 {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let speed = Vec2::new(side * (14.0 + 22.0 * scatter(*n + i)), 12.0);
            commands.spawn((
                Particle::moving(0.34, speed, 0.5, 1.1).fading(0.55, 0.0),
                puff(&images, DUST, 7.0 + 5.0 * hard),
                Transform::from_translation(
                    (at.translation.truncate() + Vec2::new(side * 6.0, 4.0))
                        .extend(at.translation.z + 0.002),
                ),
            ));
            room -= 1;
        }
    }
}

pub fn puff(images: &MarkImages, color: Color, size: f32) -> Sprite {
    Sprite {
        image: images.puff.clone(),
        color,
        custom_size: Some(Vec2::splat(size)),
        ..default()
    }
}

/// Smoke over buildings that are more than half destroyed, dust around those that rise.
fn smoke_and_dust(
    mut commands: Commands,
    time: Res<Time>,
    mut clock: Local<f32>,
    mut n: Local<u32>,
    images: Option<Res<MarkImages>>,
    buildings: Query<
        (&Health, &Transform, &Building, Has<UnderConstruction>, Has<Dead>),
        With<BuildingMesh>,
    >,
) {
    *clock += time.delta_secs();
    let Some(images) = images.filter(|_| *clock > 0.16) else {
        return;
    };
    *clock = 0.0;
    for (health, at, building, rising, falls) in buildings.iter() {
        *n = n.wrapping_add(1);
        let width = building_width(building.kind);
        if rising || falls {
            let side = scatter(*n) - 0.5;
            let place = Vec3::new(side * width * 0.9, -width * 0.24, 0.1);
            commands.spawn((
                Particle::moving(0.7, Vec2::new(side * 24.0, 9.0), 0.6, 1.3).fading(0.8, 0.0),
                puff(&images, DUST, 17.0),
                Transform::from_translation(at.translation + place),
            ));
        } else if health.current + health.current < health.max && *n % 2 == 0 {
            let place = Vec3::new((scatter(*n) - 0.5) * width * 0.4, width * 0.26, 0.1);
            let grey = Color::srgb(0.32, 0.31, 0.34);
            commands.spawn((
                Particle::moving(1.5, Vec2::new(7.0, 24.0), 0.5, 1.7).fading(0.65, 0.0),
                puff(&images, grey, 16.0),
                Transform::from_translation(at.translation + place),
            ));
        }
    }
}

/// A number that rises from a unit and fades. Blows that follow soon are added
/// to it, so a unit has one number, not a pile.
#[derive(Component)]
struct Number {
    of: Entity,
    age: f32,
    damage: f32,
}

const NUMBER_SECS: f32 = 0.8;
/// Numbers that stand on no unit lie over them all.
const NUMBER_Z: f32 = 101.5;
/// While a number is younger than this, further damage goes into it.
const ADD_UP_SECS: f32 = 0.55;
/// Numbers are for following one fight. In a crowd they are noise.
const MAX_NUMBERS: usize = 8;
const FEW: usize = 3;

/// Numbers over my heroes, over whoever a leader fights, and over the target
/// of a hand's count of selected units.
fn damage_numbers(
    mut commands: Commands,
    mut hits: MessageReader<UnitHit>,
    units: Query<(&Transform, &Owner, &TweenState, &Who)>,
    selected: Query<(&Owner, Option<&AttackTarget>), With<Selected>>,
    leaders: Query<(&Owner, &Who, Option<&AttackTarget>)>,
    mut present: Query<(&mut Number, &mut Text2d)>,
) {
    let mut room = MAX_NUMBERS.saturating_sub(present.iter().count());
    for hit in hits.read() {
        let Ok((at, owner, tween, who)) = units.get(hit.unit) else {
            continue;
        };
        let fought = |target: Option<&AttackTarget>| {
            target.is_some_and(|t| t.target.0 == hit.unit.to_bits())
        };
        let mine = side_of(owner) == Side::Mine;
        let shown = if mine {
            matches!(who, Who::Hero(_) | Who::Mech)
        } else {
            let hero = leaders.iter().any(|(o, a, t)| {
                side_of(o) == Side::Mine && matches!(a, Who::Hero(_) | Who::Mech) && fought(t)
            });
            hero || (selected.iter().count() <= FEW && selected.iter().any(|(_, t)| fought(t)))
        };
        if !shown {
            continue;
        }
        let running = present
            .iter_mut()
            .find(|(n, _)| n.of == hit.unit && n.age < ADD_UP_SECS);
        if let Some((mut number, mut text)) = running {
            number.damage += hit.damage;
            text.0 = format!("{:.0}", number.damage);
            continue;
        }
        if room == 0 {
            continue;
        }
        room -= 1;
        let color = if mine {
            Color::srgb(1.0, 0.45, 0.38)
        } else {
            Color::srgb(1.0, 0.95, 0.6)
        };
        commands.spawn((
            Number { of: hit.unit, age: 0.0, damage: hit.damage },
            Text2d::new(format!("{:.0}", hit.damage)),
            TextFont { font_size: 26.0, ..default() },
            TextColor(color),
            bevy::sprite::Text2dShadow { offset: Vec2::new(2.5, -2.5), color: Color::BLACK },
            Transform::from_translation(
                at.translation + Vec3::new(tween.size * 0.55, tween.size * 1.1, 0.6),
            )
            .with_scale(Vec3::splat(0.6)),
        ));
    }
}

/// What a fallen enemy brought in.
fn salvage_numbers(
    mut commands: Commands,
    mut salvaged: MessageReader<Salvaged>,
    map: Res<MapResource>,
    mut sounds: MessageWriter<PlaySound>,
) {
    for (i, scrap) in salvaged.read().enumerate() {
        if i == 0 {
            sounds.write(PlaySound::new(Sound::Delivered));
        }
        let at = on_ground(&map.map, scrap.at) + Vec2::Y * 46.0;
        commands.spawn((
            Number { of: Entity::PLACEHOLDER, age: -0.7, damage: 0.0 },
            Text2d::new(format!("+{} scrap", scrap.amount)),
            TextFont { font_size: 30.0, ..default() },
            TextColor(Color::srgb(1.0, 0.72, 0.25)),
            bevy::sprite::Text2dShadow { offset: Vec2::new(2.5, -2.5), color: Color::BLACK },
            Transform::from_translation(at.extend(NUMBER_Z)).with_scale(Vec3::splat(0.6)),
        ));
    }
}

fn drift_numbers(
    mut commands: Commands,
    time: Res<Time>,
    mut numbers: Query<(Entity, &mut Number, &mut Transform, &mut TextColor)>,
) {
    for (entity, mut number, mut transform, mut color) in numbers.iter_mut() {
        number.age += time.delta_secs();
        let t = number.age / NUMBER_SECS;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation.y += 26.0 * (1.0 - t) * time.delta_secs();
        color.0.set_alpha(1.0 - ((t - 0.55) / 0.45).max(0.0));
    }
}

/// Jolt of the picture after a hard blow: how much is left, and how far the
/// camera is from where it belongs.
#[derive(Resource, Default)]
pub struct Shake {
    left: f32,
    clock: f32,
    moved: Vec2,
}

impl Shake {
    /// Shake at least so much, 1 for the hardest.
    pub fn by(&mut self, force: f32) {
        self.left = self.left.max(force.min(1.0));
    }
}

/// Most the picture moves, in screen pixels.
const JOLT: f32 = 5.0;

fn jolt(mut hits: MessageReader<UnitHit>, units: Query<(&Who, &Owner)>, mut shake: ResMut<Shake>) {
    for hit in hits.read() {
        let Ok((who, owner)) = units.get(hit.unit) else {
            continue;
        };
        let force = match who {
            Who::Hero(_) | Who::Mech if side_of(owner) == Side::Mine => hit.share * 4.0,
            Who::Feral(Feral::PackLeader) | Who::Hero(_) => hit.share * 3.0,
            _ if hit.damage >= 20.0 => 0.35,
            _ => 0.0,
        };
        shake.by(force);
    }
}

fn shake_camera(
    time: Res<Time>,
    mut shake: ResMut<Shake>,
    mut camera: Query<(&mut Transform, &Projection), With<Camera2d>>,
) {
    if shake.left <= 0.01 {
        return;
    }
    let Ok((mut transform, Projection::Orthographic(view))) = camera.single_mut() else {
        return;
    };
    shake.clock += time.delta_secs();
    let reach = JOLT * view.scale * shake.left * shake.left;
    let moved = Vec2::new((shake.clock * 71.0).sin(), (shake.clock * 93.0).cos()) * reach;
    transform.translation += moved.extend(0.0);
    shake.moved = moved;
    shake.left -= time.delta_secs() * 4.0;
}

/// Put the camera back before anybody reads or moves it.
fn settle_camera(mut shake: ResMut<Shake>, mut camera: Query<&mut Transform, With<Camera2d>>) {
    if shake.moved == Vec2::ZERO {
        return;
    }
    if let Ok(mut transform) = camera.single_mut() {
        transform.translation -= shake.moved.extend(0.0);
    }
    shake.moved = Vec2::ZERO;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scatter_spreads() {
        let all: Vec<f32> = (0..64).map(scatter).collect();
        assert!(all.iter().all(|v| (0.0..1.0).contains(v)));
        let mean = all.iter().sum::<f32>() / 64.0;
        assert!((mean - 0.5).abs() < 0.15, "{mean}");
    }
}
