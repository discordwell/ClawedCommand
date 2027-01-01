//! What water does, as one sees it: who stands in it up to the waist, who is
//! under, the front of a flood, and how long a wheel still rests.

use bevy::prelude::*;

use cc_core::components::{Backdrop, Dead, Position, Swims, UnderWater, UnitType};
use cc_core::coords::{GridPos, WorldPos, depth_z};
use cc_core::map::GameMap;
use cc_core::mission::Tide;
use cc_core::terrain::TerrainType;
use cc_sim::campaign::levers::Lever;
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::MapResource;

use crate::audio::{PlaySound, Sound};
use crate::renderer::fog::FogOfWar;
use crate::renderer::ground::relief::{on_ground, tile_at};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::unit_art::UnitArt;
use crate::renderer::vfx::Particle;
use crate::setup::UnitMesh;

/// Over the fog, under every screen.
const Z: f32 = 101.4;
const SHEEN: Color = Color::srgba(0.66, 0.96, 1.0, 0.85);
const DEEP: Color = Color::srgba(0.17, 0.5, 0.58, 0.78);
/// A figure under water.
const SUNK: Color = Color::srgba(0.42, 0.86, 0.94, 0.42);

/// The water before somebody's legs.
#[derive(Component)]
pub struct Waterline {
    of: Entity,
    rim: bool,
}

fn in_water(map: &GameMap, pos: WorldPos) -> bool {
    matches!(
        map.terrain_at(tile_at(pos)),
        Some(TerrainType::Water | TerrainType::Shallows)
    )
}

/// Everybody who stands in water stands in it, not on it.
#[allow(clippy::type_complexity)]
pub fn draw_waterlines(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    fog: Res<FogOfWar>,
    images: Res<MarkImages>,
    campaign: Res<CampaignState>,
    units: Query<(Entity, &Position, &UnitArt, Has<UnderWater>), (With<UnitType>, Without<Dead>)>,
    mut lines: Query<(Entity, &Waterline, &mut Transform, &mut Sprite)>,
) {
    if !campaign.current_mission.as_ref().is_some_and(|m| m.swim) {
        for (line, ..) in lines.iter() {
            commands.entity(line).despawn();
        }
        return;
    }
    let seen = |pos: &Position| in_water(&map.map, pos.world) && fog.in_sight(tile_at(pos.world));
    let place = |unit: Entity, pos: WorldPos, rim: bool, under: bool| {
        let beat = (time.elapsed_secs() * 2.3 + (unit.index_u32() % 11) as f32).sin();
        let up = if under { 9.0 } else { 3.0 };
        let at = on_ground(&map.map, pos) + Vec2::Y * (up + beat * 0.8);
        let grown = if rim { 1.06 + 0.07 * beat } else { 1.0 };
        let over = if rim { 0.0045 } else { 0.004 };
        Transform::from_translation(at.extend(depth_z(pos) + over)).with_scale(Vec3::splat(grown))
    };
    let mut drawn = Vec::new();
    for (line, of, mut transform, mut sprite) in lines.iter_mut() {
        let Some((unit, pos, _, under)) = units.get(of.of).ok().filter(|(_, pos, ..)| seen(pos)) else {
            commands.entity(line).despawn();
            continue;
        };
        if of.rim {
            drawn.push(unit);
        }
        *transform = place(unit, pos.world, of.rim, under);
        let shade = if of.rim { SHEEN } else { DEEP };
        let strength = if under { 0.5 } else { 1.0 };
        sprite.color = shade.with_alpha(shade.alpha() * strength);
    }
    for (unit, pos, art, under) in units.iter().filter(|(e, pos, ..)| seen(pos) && !drawn.contains(e)) {
        let width = art.who.size() * 0.95;
        for (image, rim, color) in [(&images.dot, false, DEEP), (&images.ring, true, SHEEN)] {
            commands.spawn((
                Waterline { of: unit, rim },
                Sprite {
                    image: image.clone(),
                    color,
                    custom_size: Some(Vec2::new(width, width * 0.42)),
                    ..default()
                },
                place(unit, pos.world, rim, under),
            ));
        }
    }
}

/// Who is under water is a shape in it, with a bubble now and then.
pub fn sink_figures(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    mut figures: Query<
        (Entity, &Position, &mut Sprite, Has<UnderWater>),
        (With<UnitMesh>, With<Swims>, Without<Dead>, Without<Backdrop>),
    >,
) {
    let before = time.elapsed_secs() - time.delta_secs();
    for (unit, pos, mut sprite, under) in figures.iter_mut() {
        let color = if under { SUNK } else { Color::WHITE };
        if sprite.color != color && (under || sprite.color == SUNK) {
            sprite.color = color;
        }
        let out_of_step = (unit.index_u32() % 17) as f32 * 0.21;
        let breath = |t: f32| ((t + out_of_step) / 2.6).floor();
        if under && breath(before) != breath(time.elapsed_secs()) {
            commands.spawn((
                Particle::moving(1.0, Vec2::new(0.0, 15.0), 0.6, 1.2).fading(0.9, 0.0),
                Sprite {
                    image: images.ring.clone(),
                    color: SHEEN,
                    custom_size: Some(Vec2::splat(9.0)),
                    ..default()
                },
                Transform::from_translation(
                    (on_ground(&map.map, pos.world) + Vec2::new(out_of_step * 4.0 - 6.0, 12.0))
                        .extend(depth_z(pos.world) + 0.01),
                ),
            ));
        }
    }
}

/// The front of a flood: foam where it runs, and its roar.
pub fn draw_floods(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    fog: Res<FogOfWar>,
    images: Res<MarkImages>,
    mut sounds: MessageWriter<PlaySound>,
    mut heard: Local<usize>,
    mut foamed: Local<f32>,
    time: Res<Time>,
) {
    let rising = campaign.floods.iter().filter(|f| f.tide != Tide::Out);
    let n = rising.clone().count();
    if n > *heard {
        for (sound, rate) in [(Sound::Splash, 0.55), (Sound::Splash, 0.8), (Sound::Collapse, 0.7)] {
            sounds.write(PlaySound::new(sound).rate(rate));
        }
    }
    *heard = n;
    *foamed += time.delta_secs();
    if n == 0 || *foamed < 0.06 {
        return;
    }
    *foamed = 0.0;
    for flood in rising {
        for y in flood.from.y..=flood.to.y {
            for x in flood.from.x..=flood.to.x {
                let way = Vec2::new((x - flood.spring.x) as f32, (y - flood.spring.y) as f32);
                let tile = GridPos::new(x, y);
                let open = map.map.get(tile).is_some_and(|t| t.terrain.base_passable());
                if (way.length() - flood.reach).abs() > 0.9 || !open || !fog.in_sight(tile) {
                    continue;
                }
                let at = on_ground(&map.map, WorldPos::from_grid(tile));
                let run = Vec2::new(way.x - way.y, -(way.x + way.y) * 0.5).normalize_or_zero() * 38.0;
                commands.spawn((
                    Particle::moving(0.55, run + Vec2::Y * 16.0, 0.7, 1.5).fading(0.95, 0.0),
                    Sprite {
                        image: images.puff.clone(),
                        color: Color::srgb(0.88, 1.0, 1.0),
                        custom_size: Some(Vec2::new(44.0, 30.0)),
                        ..default()
                    },
                    Transform::from_translation((at + Vec2::Y * 6.0).extend(Z - 0.2)),
                ));
            }
        }
    }
}

/// Over a wheel: a drop that hops when it can be turned, else how full the
/// pool behind it is.
#[derive(Component)]
pub struct LeverSign {
    of: Entity,
    part: SignPart,
}

#[derive(Clone, Copy, PartialEq)]
enum SignPart {
    Ring,
    Back,
    Fill,
}

const BAR: Vec2 = Vec2::new(46.0, 7.0);

#[allow(clippy::type_complexity)]
pub fn draw_levers(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    levers: Query<(Entity, &Lever, &Position)>,
    mut signs: Query<(Entity, &LeverSign, &mut Transform, &mut Sprite, &mut Visibility)>,
) {
    let mut known = Vec::new();
    for (sign, of, mut transform, mut sprite, mut visible) in signs.iter_mut() {
        let Ok((lever, state, pos)) = levers.get(of.of) else {
            commands.entity(sign).despawn();
            continue;
        };
        known.push(lever);
        let at = on_ground(&map.map, pos.world);
        let ready = state.wait == 0;
        let full = 1.0 - state.wait as f32 / state.rest.max(1) as f32;
        visible.set_if_neq(if ready == (of.part == SignPart::Ring) { Visibility::Inherited } else { Visibility::Hidden });
        match of.part {
            SignPart::Ring => {
                let beat = (time.elapsed_secs() * 3.2).sin();
                transform.translation = (at - Vec2::Y * 4.0).extend(-0.5);
                transform.scale = Vec3::splat(1.0 + 0.06 * beat);
                sprite.color = SHEEN.with_alpha(0.55 + 0.25 * beat);
            }
            SignPart::Back => transform.translation = (at + Vec2::Y * 64.0).extend(Z),
            SignPart::Fill => {
                sprite.custom_size = Some(Vec2::new((BAR.x - 3.0) * full, BAR.y - 3.0));
                let left = at.x - (BAR.x - 3.0) * (1.0 - full) / 2.0;
                transform.translation = Vec3::new(left, at.y + 64.0, Z + 0.05);
            }
        }
    }
    for (lever, ..) in levers.iter().filter(|(e, ..)| !known.contains(e)) {
        let bar = |color: Color| Sprite { color, custom_size: Some(BAR), ..default() };
        let ring = Sprite {
            image: images.ring.clone(),
            color: SHEEN,
            custom_size: Some(Vec2::new(128.0, 64.0)),
            ..default()
        };
        for (part, sprite) in [
            (SignPart::Ring, ring),
            (SignPart::Back, bar(Color::srgba(0.05, 0.08, 0.11, 0.85))),
            (SignPart::Fill, bar(Color::srgb(0.36, 0.86, 0.98))),
        ] {
            commands.spawn((LeverSign { of: lever, part }, sprite, Transform::default(), Visibility::Hidden));
        }
    }
}
