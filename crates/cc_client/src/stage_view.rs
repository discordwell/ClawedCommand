//! What lies and happens on a mission's stage besides the fight: glitter and
//! who is dazed by it, the light of the hour, sparks on what was rewired.

use bevy::prelude::*;

use cc_core::components::{Dead, Position};
use cc_core::coords::depth_z;
use cc_sim::campaign::junk::{Load, Rewired};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::thief::{Dazed, Glitter, GlitterGone};
use cc_sim::resources::MapResource;

use crate::audio::{PlaySound, Sound};
use crate::renderer::fog::FogOfWar;
use crate::renderer::ground::relief::{on_ground, tile_at};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::vfx::Particle;

/// Over the units, under the fog's marks.
const Z: f32 = 101.4;
const BAG: f32 = 46.0;
const COLOURS: [Color; 4] = [
    Color::srgb(1.0, 0.82, 0.25),
    Color::srgb(0.5, 0.94, 1.0),
    Color::srgb(1.0, 0.45, 0.78),
    Color::srgb(1.0, 1.0, 1.0),
];

/// The picture of one glitter bomb.
#[derive(Component)]
pub struct GlitterPicture(Entity);

/// One of the stars around the head of who is dazed.
#[derive(Component)]
pub struct DazedStar(Entity, u8);

/// The colour that lies over the whole map.
#[derive(Component)]
pub struct Light;

/// Lay out the glitter somebody has seen. It twinkles, so that one sees it in time.
pub fn draw_glitter(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    fog: Res<FogOfWar>,
    assets: Res<AssetServer>,
    images: Res<MarkImages>,
    glitter: Query<(Entity, &Position, &Glitter)>,
    mut pictures: Query<(Entity, &GlitterPicture, &mut Transform)>,
    mut twinkle: Local<f32>,
) {
    *twinkle += time.delta_secs();
    let beat = *twinkle > 0.45;
    if beat {
        *twinkle = 0.0;
    }
    let mut drawn = Vec::new();
    for (picture, of, mut transform) in pictures.iter_mut() {
        let Ok((_, pos, _)) = glitter.get(of.0) else {
            commands.entity(picture).despawn();
            continue;
        };
        drawn.push(of.0);
        let phase = time.elapsed_secs() * 2.4 + of.0.index_u32() as f32;
        transform.rotation = Quat::from_rotation_z(phase.sin() * 0.06);
        if beat && of.0.index_u32() % 2 == (time.elapsed_secs() as u32) % 2 {
            let way = Vec2::from_angle(phase * 5.0);
            let colour = COLOURS[(phase * 3.0) as usize % COLOURS.len()];
            commands.spawn(star(&images, on_ground(&map.map, pos.world) + Vec2::Y * 20.0 + way * 12.0, way * 9.0, 12.0, colour, 0.9));
        }
    }
    for (bomb, pos, Glitter { by }) in glitter.iter() {
        if drawn.contains(&bomb) || *by != 0 && !fog.known(tile_at(pos.world)) {
            continue;
        }
        let foot = on_ground(&map.map, pos.world) + Vec2::Y * BAG * 0.3;
        commands.spawn((
            GlitterPicture(bomb),
            Sprite {
                image: assets.load("sprites/scenery/glitter.png"),
                custom_size: Some(Vec2::splat(BAG)),
                ..default()
            },
            Transform::from_translation(foot.extend(depth_z(pos.world))),
        ));
    }
}

fn star(images: &MarkImages, at: Vec2, way: Vec2, size: f32, color: Color, secs: f32) -> impl Bundle {
    (
        Particle::moving(secs, way, 1.0, 0.3).fading(1.0, 0.0),
        Sprite { image: images.burst.clone(), color, custom_size: Some(Vec2::splat(size)), ..default() },
        Transform::from_translation(at.extend(Z)),
    )
}

/// A bomb goes off in all colours; one that a magpie took is gone with a wink.
pub fn show_glitter_gone(
    mut commands: Commands,
    mut gone: MessageReader<GlitterGone>,
    mut sounds: MessageWriter<PlaySound>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
) {
    for GlitterGone { at, burst } in gone.read() {
        let (count, speed, sound) = if *burst { (34, 120.0, Sound::Zap) } else { (7, 34.0, Sound::Delivered) };
        sounds.write(PlaySound::new(sound));
        let middle = on_ground(&map.map, *at) + Vec2::Y * 14.0;
        for i in 0..count {
            let turn = i as f32 * 2.4;
            let way = Vec2::from_angle(turn) * Vec2::new(1.0, 0.62) * speed * (0.35 + 0.65 * ((i * 7 % 10) as f32 / 10.0));
            let size = 10.0 + (i % 4) as f32 * 5.0;
            commands.spawn(star(&images, middle, way + Vec2::Y * 16.0, size, COLOURS[i % COLOURS.len()], 0.7 + (i % 3) as f32 * 0.35));
        }
        if *burst {
            commands.spawn((
                Particle::still(0.45, 0.4, 2.2).fading(0.55, 0.0),
                Sprite {
                    image: images.puff.clone(),
                    color: Color::srgb(1.0, 0.7, 0.92),
                    custom_size: Some(Vec2::new(90.0, 60.0)),
                    ..default()
                },
                Transform::from_translation(middle.extend(Z - 0.05)),
            ));
        }
    }
}

/// Three stars go round the head of who is dazed.
pub fn draw_dazed(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    fog: Res<FogOfWar>,
    images: Res<MarkImages>,
    dazed: Query<(Entity, &Position), (With<Dazed>, Without<Dead>)>,
    mut stars: Query<(Entity, &DazedStar, &mut Transform)>,
) {
    let place = |pos: &Position, i: u8| {
        let turn = time.elapsed_secs() * 4.2 + f32::from(i) * std::f32::consts::TAU / 3.0;
        (on_ground(&map.map, pos.world) + Vec2::new(turn.cos() * 17.0, 44.0 + turn.sin() * 6.0)).extend(Z)
    };
    let seen = |pos: &Position| fog.in_sight(tile_at(pos.world));
    let mut drawn = Vec::new();
    for (entity, DazedStar(of, i), mut transform) in stars.iter_mut() {
        match dazed.get(*of) {
            Ok((_, pos)) if seen(pos) => transform.translation = place(pos, *i),
            _ => {
                commands.entity(entity).despawn();
                continue;
            }
        }
        drawn.push(*of);
    }
    for (unit, pos) in dazed.iter().filter(|(e, pos)| !drawn.contains(e) && seen(pos)) {
        for i in 0..3 {
            commands.spawn((
                DazedStar(unit, i),
                Sprite {
                    image: images.burst.clone(),
                    color: COLOURS[i as usize],
                    custom_size: Some(Vec2::splat(15.0)),
                    ..default()
                },
                Transform::from_translation(place(pos, i)),
            ));
        }
    }
}

/// What the King put together throws sparks, so that one sees whose it is now.
pub fn draw_rewired(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    rewired: Query<(Entity, &Position), (With<Rewired>, Without<Dead>)>,
    mut wait: Local<f32>,
) {
    *wait += time.delta_secs();
    if *wait < 0.16 {
        return;
    }
    *wait = 0.0;
    for (unit, pos) in rewired.iter() {
        let turn = time.elapsed_secs() * 7.0 + unit.index_u32() as f32 * 1.7;
        if turn.sin() < 0.2 {
            continue;
        }
        let at = on_ground(&map.map, pos.world) + Vec2::new(turn.cos() * 12.0, 24.0);
        commands.spawn(star(&images, at, Vec2::new(turn.cos() * 40.0, 50.0), 11.0, Color::srgb(1.0, 0.62, 0.15), 0.35));
    }
}

/// What somebody carries, over their head.
#[derive(Component)]
pub struct LoadPicture(Entity);

pub fn draw_loads(
    mut commands: Commands,
    map: Res<MapResource>,
    fog: Res<FogOfWar>,
    assets: Res<AssetServer>,
    time: Res<Time>,
    carriers: Query<(Entity, &Position, &Load), Without<Dead>>,
    mut pictures: Query<(Entity, &LoadPicture, &mut Transform)>,
) {
    let seen = |pos: &Position| fog.in_sight(tile_at(pos.world));
    let place = |pos: &Position| {
        let step = (time.elapsed_secs() * 9.0).sin().abs() * 2.0;
        (on_ground(&map.map, pos.world) + Vec2::Y * (42.0 + step)).extend(depth_z(pos.world) + 0.02)
    };
    let mut drawn = Vec::new();
    for (picture, of, mut transform) in pictures.iter_mut() {
        match carriers.get(of.0) {
            Ok((_, pos, _)) if seen(pos) => transform.translation = place(pos),
            _ => {
                commands.entity(picture).despawn();
                continue;
            }
        }
        drawn.push(of.0);
    }
    for (unit, pos, Load(picture)) in carriers.iter().filter(|(e, pos, _)| !drawn.contains(e) && seen(pos)) {
        commands.spawn((
            LoadPicture(unit),
            Sprite {
                image: assets.load(format!("sprites/scenery/{picture}.png")),
                custom_size: Some(Vec2::splat(44.0)),
                ..default()
            },
            Transform::from_translation(place(pos)),
        ));
    }
}

/// The light of a mission: dusk, smoke, dawn.
pub fn light_the_stage(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    lights: Query<Entity, With<Light>>,
    mut lit: Local<u64>,
) {
    let up = campaign.current_mission.as_ref().filter(|_| campaign.phase != CampaignPhase::MainMenu);
    let now = if up.is_some() { campaign.mission_generation } else { 0 };
    if *lit == now {
        return;
    }
    *lit = now;
    for light in lights.iter() {
        commands.entity(light).despawn();
    }
    if let Some((r, g, b, a)) = up.and_then(|m| m.light) {
        commands.spawn((
            Light,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::srgba(r, g, b, a)),
            GlobalZIndex(-10),
            bevy::ui::FocusPolicy::Pass,
        ));
    }
}
