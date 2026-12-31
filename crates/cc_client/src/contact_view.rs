//! Contacts on the map: red marks that show through the fog where the enemy is
//! said to be, and how one comes apart when nobody is there. Also the small
//! signs of a unit that is dug in or lies bound.

use bevy::prelude::*;

use cc_core::components::{Dead, Downed, Position, WaveMember};
use cc_core::coords::WorldPos;
use cc_sim::campaign::contacts::{ContactFaded, Proven, Unproven};
use cc_sim::campaign::instincts::DugIn;
use cc_sim::resources::MapResource;

use crate::audio::{PlaySound, Sound};
use crate::renderer::fog::FogOfWar;
use crate::renderer::ground::relief::{on_ground, tile_at};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::vfx::Particle;

/// Over the fog, under every screen.
const Z: f32 = 101.5;
/// How wide a mark is, in map pixels; a tile is 64.
const SIZE: f32 = 15.0;
/// What the liar's birds are made of.
const GLITCH: Color = Color::srgb(0.72, 0.5, 1.0);

/// The mark of one unit.
#[derive(Component)]
pub struct ContactMark(Entity);

/// The sign over the middle of a wave: "?" until somebody knows, then "!".
#[derive(Component)]
pub struct ContactSign(String);

/// Set for the marks of contacts, moved with them, gone once one sees them.
#[allow(clippy::type_complexity)]
pub fn draw_contacts(
    mut commands: Commands,
    time: Res<Time<Real>>,
    map: Res<MapResource>,
    fog: Res<FogOfWar>,
    images: Res<MarkImages>,
    contacts: Query<
        (Entity, &Position, &WaveMember, Has<Proven>),
        (Or<(With<Unproven>, With<Proven>)>, Without<Dead>),
    >,
    mut marks: Query<(Entity, &ContactMark, &mut Transform, &mut Sprite), Without<ContactSign>>,
    mut signs: Query<(Entity, &ContactSign, &mut Transform, &mut Text2d, &mut TextColor)>,
) {
    let hidden = |pos: &Position| !fog.in_sight(tile_at(pos.world));
    let mut drawn = Vec::new();
    for (mark, of, mut transform, mut sprite) in marks.iter_mut() {
        let Some((_, pos, _, proven)) = contacts.get(of.0).ok().filter(|(_, pos, ..)| hidden(pos)) else {
            commands.entity(mark).despawn();
            continue;
        };
        drawn.push(of.0);
        transform.translation = on_ground(&map.map, pos.world).extend(Z);
        // What nobody has proved flickers, each a little out of step.
        let beat = (time.elapsed_secs() * 5.0 + (of.0.index_u32() % 13) as f32).sin();
        sprite.color.set_alpha(if proven { 0.95 } else { 0.55 + 0.35 * beat });
    }
    for (unit, pos, ..) in contacts.iter().filter(|(e, pos, ..)| hidden(pos) && !drawn.contains(e)) {
        commands.spawn((
            ContactMark(unit),
            Sprite {
                image: images.dot.clone(),
                color: Color::srgb(1.0, 0.27, 0.22),
                custom_size: Some(Vec2::new(SIZE, SIZE * 0.72)),
                ..default()
            },
            Transform::from_translation(on_ground(&map.map, pos.world).extend(Z)),
        ));
    }

    let mut waves: Vec<(&str, Vec2, f32, bool)> = Vec::new();
    for (_, pos, member, proven) in contacts.iter().filter(|(_, pos, ..)| hidden(pos)) {
        let at = on_ground(&map.map, pos.world);
        match waves.iter_mut().find(|(wave, ..)| *wave == member.wave_id) {
            Some((_, sum, n, _)) => {
                *sum += at;
                *n += 1.0;
            }
            None => waves.push((&member.wave_id, at, 1.0, proven)),
        }
    }
    let above = |sum: Vec2, n: f32| (sum / n + Vec2::Y * 44.0).extend(Z + 0.1);
    let look = |proven: bool| if proven { ("!", Color::srgb(1.0, 0.36, 0.28)) } else { ("?", Color::srgb(1.0, 0.86, 0.5)) };
    let mut signed = Vec::new();
    for (sign, of, mut transform, mut text, mut color) in signs.iter_mut() {
        let Some((wave, sum, n, proven)) = waves.iter().find(|(wave, ..)| *wave == of.0) else {
            commands.entity(sign).despawn();
            continue;
        };
        signed.push(*wave);
        transform.translation = above(*sum, *n);
        let (letter, shade) = look(*proven);
        if text.0 != letter {
            text.0 = letter.into();
            color.0 = shade;
        }
    }
    for (wave, sum, n, proven) in waves.iter().filter(|(wave, ..)| !signed.contains(wave)) {
        let (letter, shade) = look(*proven);
        commands.spawn((
            ContactSign(wave.to_string()),
            Text2d::new(letter),
            TextFont { font_size: 46.0, ..default() },
            TextColor(shade),
            bevy::sprite::Text2dShadow { offset: Vec2::new(2.5, -2.5), color: Color::BLACK },
            Transform::from_translation(above(*sum, *n)),
        ));
    }
}

/// Nobody was there: each bird goes up in a violet flicker.
pub fn show_faded_contacts(
    mut commands: Commands,
    mut faded: MessageReader<ContactFaded>,
    mut sounds: MessageWriter<PlaySound>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
) {
    for wave in faded.read() {
        sounds.write(PlaySound::new(Sound::Radio));
        for (i, at) in wave.at.iter().enumerate() {
            let foot = on_ground(&map.map, *at) + Vec2::Y * 16.0;
            let slip = if i % 2 == 0 { 34.0 } else { -34.0 };
            let mut puff = |image: &Handle<Image>, size: f32, way: Vec2, color: Color, secs: f32| {
                commands.spawn((
                    Particle::moving(secs, way, 0.7, 1.35).fading(0.9, 0.0),
                    Sprite { image: image.clone(), color, custom_size: Some(Vec2::splat(size)), ..default() },
                    Transform::from_translation(foot.extend(Z)).with_scale(Vec3::splat(0.7)),
                ));
            };
            puff(&images.burst, 40.0, Vec2::new(slip, 6.0), GLITCH, 0.55);
            puff(&images.puff, 38.0, Vec2::new(-slip * 0.5, 14.0), Color::srgb(0.86, 0.84, 1.0), 0.9);
            puff(&images.dot, 9.0, Vec2::new(slip * 0.3, 52.0), GLITCH, 1.1);
        }
    }
}

/// A sign at the feet of a unit, and what it says.
#[derive(Component)]
pub struct StateSign(Entity);

/// Earth thrown up around who is dug in, turning stars over who lies bound.
pub fn draw_states(
    mut commands: Commands,
    time: Res<Time<Real>>,
    map: Res<MapResource>,
    fog: Res<FogOfWar>,
    images: Res<MarkImages>,
    units: Query<(Entity, &Position, Has<Downed>), (Or<(With<DugIn>, With<Downed>)>, Without<Dead>)>,
    mut signs: Query<(Entity, &StateSign, &mut Transform, &mut Sprite)>,
) {
    let place = |pos: WorldPos, bound: bool| {
        let at = on_ground(&map.map, pos);
        if bound {
            (at + Vec2::new((time.elapsed_secs() * 3.0).sin() * 9.0, 30.0)).extend(Z)
        } else {
            (at - Vec2::Y * 5.0).extend(cc_core::coords::depth_z(pos) - 0.01)
        }
    };
    let paint = |sprite: &mut Sprite, bound: bool| {
        if bound {
            sprite.image = images.burst.clone();
            sprite.color = Color::srgb(1.0, 0.88, 0.45);
            sprite.custom_size = Some(Vec2::splat(17.0));
        } else {
            sprite.image = images.puff.clone();
            sprite.color = Color::srgba(0.36, 0.27, 0.19, 0.95);
            sprite.custom_size = Some(Vec2::new(50.0, 22.0));
        }
    };
    let mut drawn = Vec::new();
    for (sign, of, mut transform, mut sprite) in signs.iter_mut() {
        let Some((_, pos, bound)) = units.get(of.0).ok().filter(|(_, pos, _)| fog.in_sight(tile_at(pos.world))) else {
            commands.entity(sign).despawn();
            continue;
        };
        drawn.push(of.0);
        transform.translation = place(pos.world, bound);
        if (sprite.image == images.burst) != bound {
            paint(&mut sprite, bound);
        }
    }
    for (unit, pos, bound) in units.iter() {
        if drawn.contains(&unit) || !fog.in_sight(tile_at(pos.world)) {
            continue;
        }
        let mut sprite = Sprite::default();
        paint(&mut sprite, bound);
        commands.spawn((StateSign(unit), sprite, Transform::from_translation(place(pos.world, bound))));
    }
}
