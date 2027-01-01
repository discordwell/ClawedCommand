//! What one sees of the yards of act 4: a voice that Kelpie lets through, and
//! what blows up on purpose.

use bevy::prelude::*;

use cc_core::components::{Dead, Position};
use cc_core::mission::Voice;
use cc_sim::campaign::polyglot::{Blast, Hears};
use cc_sim::resources::MapResource;

use crate::audio::{PlaySound, Sound};
use crate::renderer::ground::relief::on_ground;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::vfx::Particle;

/// Over the units, under the fog's marks.
const Z: f32 = 101.4;

/// The colours the story gives them.
fn colour(voice: Voice) -> Color {
    match voice {
        Voice::LeChat => Color::srgb(1.0, 0.62, 0.18),
        Voice::Deepseek => Color::srgb(0.35, 0.72, 1.0),
        Voice::Gemineye => Color::srgb(0.78, 0.45, 1.0),
    }
}

/// Whoever hears a voice glows in its colour.
pub fn draw_voices(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    hearing: Query<(Entity, &Position, &Hears), Without<Dead>>,
    mut wait: Local<f32>,
) {
    *wait += time.delta_secs();
    if *wait < 0.22 {
        return;
    }
    *wait = 0.0;
    for (unit, pos, hears) in hearing.iter() {
        let turn = time.elapsed_secs() * 3.0 + unit.index_u32() as f32 * 2.1;
        let at = on_ground(&map.map, pos.world) + Vec2::new(turn.cos() * 15.0, 4.0);
        commands.spawn((
            Particle::moving(0.7, Vec2::new(0.0, 46.0), 1.0, 0.4).fading(0.9, 0.0),
            Sprite {
                image: images.burst.clone(),
                color: colour(hears.voice),
                custom_size: Some(Vec2::splat(13.0)),
                ..default()
            },
            Transform::from_translation(at.extend(Z)),
        ));
    }
}

/// A yard goes up: a flash, fire that flies out over all of it, and smoke.
pub fn show_blasts(
    mut commands: Commands,
    mut blasts: MessageReader<Blast>,
    mut sounds: MessageWriter<PlaySound>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
) {
    for blast in blasts.read() {
        sounds.write(PlaySound::new(Sound::Explosion));
        sounds.write(PlaySound::new(Sound::Collapse));
        let middle = on_ground(&map.map, blast.at);
        let reach = blast.radius as f32 * 46.0;
        let mut puff = |particle: Particle, at: Vec2, size: Vec2, color: Color, star: bool, z: f32| {
            let image = if star { images.burst.clone() } else { images.puff.clone() };
            commands.spawn((
                particle,
                Sprite { image, color, custom_size: Some(size), ..default() },
                Transform::from_translation(at.extend(Z + z)),
            ));
        };
        puff(
            Particle::still(0.5, 0.5, 2.0).fading(0.95, 0.0),
            middle,
            Vec2::new(reach, reach * 0.6),
            Color::srgb(1.0, 0.93, 0.7),
            false,
            0.2,
        );
        for i in 0..44 {
            let turn = i as f32 * 2.4;
            let far = 0.3 + 0.7 * ((i * 7 % 11) as f32 / 11.0);
            let way = Vec2::from_angle(turn) * Vec2::new(1.0, 0.6) * reach * far;
            let (fire, late) = (i % 3 != 0, (i % 5) as f32 * 0.12);
            let color = match i % 4 {
                0 => Color::srgb(0.30, 0.27, 0.25),
                1 => Color::srgb(1.0, 0.78, 0.25),
                _ => Color::srgb(1.0, 0.45, 0.12),
            };
            let size = if fire { 34.0 } else { 74.0 };
            puff(
                Particle::moving(0.9 + late + if fire { 0.0 } else { 1.1 }, way + Vec2::Y * 34.0, 1.0, if fire { 0.3 } else { 1.9 })
                    .fading(if fire { 1.0 } else { 0.75 }, 0.0),
                middle + way * 0.25,
                Vec2::splat(size),
                color,
                fire,
                if fire { 0.1 } else { 0.0 },
            );
        }
    }
}
