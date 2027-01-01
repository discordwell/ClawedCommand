//! Wheels and stations, as one sees them: the wheel that turns while somebody
//! works it and stands still while enemies are on it, and the word and the ring
//! at a place where something can be done.

use bevy::prelude::*;

use cc_core::components::{Building, Position};
use cc_core::coords::depth_z;
use cc_sim::campaign::levers::{Lever, StationHere, Turning};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::MapResource;

use crate::audio::{PlaySound, Sound};
use crate::renderer::ground::relief::on_ground;
use crate::renderer::mark_images::MarkImages;

/// Over the fog, under every screen.
const Z: f32 = 101.4;
const WATER: Color = Color::srgb(0.36, 0.86, 0.98);
const GOLD: Color = Color::srgb(1.0, 0.82, 0.32);
const RED: Color = Color::srgb(1.0, 0.36, 0.28);

/// The stand of a wheel, how wide it is drawn, and where on it the wheel sits
/// (in parts of that width, from its middle).
const STAND: &str = "sprites/scenery/wheel_stand.png";
const WHEEL: &str = "sprites/scenery/wheel.png";
const WIDTH: f32 = 128.0;
const HUB: Vec2 = Vec2::new(0.0, 0.11);
const WHEEL_WIDTH: f32 = 0.6 * WIDTH;
/// Turns a second while somebody works it, and while the pool fills again.
const WORKED: f32 = 1.3;
const BACK: f32 = -0.06;

/// A piece of what is drawn for a wheel.
#[derive(Component)]
pub struct WheelPart {
    of: Entity,
    part: Part,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Wheel,
    Ring,
    Back,
    Fill,
    Stop,
}

const BAR: Vec2 = Vec2::new(50.0, 7.0);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw_wheels(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    assets: Res<AssetServer>,
    mut sounds: MessageWriter<PlaySound>,
    mut stands: Query<(Entity, &Lever, &Position, &mut Sprite), (With<Building>, Without<WheelPart>)>,
    mut parts: Query<(Entity, &WheelPart, &mut Transform, &mut Visibility, Option<&mut Sprite>)>,
    mut creak: Local<f32>,
) {
    *creak -= time.delta_secs();
    let mut known = Vec::new();
    for (entity, part, mut transform, mut visible, sprite) in parts.iter_mut() {
        let Ok((stand, lever, pos, _)) = stands.get(part.of) else {
            commands.entity(entity).despawn();
            continue;
        };
        known.push(stand);
        let at = on_ground(&map.map, pos.world);
        let wave = time.elapsed_secs();
        let works = matches!(lever.turning, Turning::Turns | Turning::Hindered | Turning::Ready);
        let shows = match part.part {
            Part::Wheel => true,
            Part::Ring => lever.wait == 0 && !works,
            Part::Back | Part::Fill => lever.wait > 0 || works,
            Part::Stop => lever.turning == Turning::Hindered,
        };
        visible.set_if_neq(if shows { Visibility::Inherited } else { Visibility::Hidden });
        match part.part {
            Part::Wheel => {
                let turn = match lever.turning {
                    Turning::Turns => WORKED,
                    Turning::Still if lever.wait > 0 => BACK,
                    _ => 0.0,
                };
                // Held, it only jerks.
                let held = matches!(lever.turning, Turning::Hindered | Turning::Ready);
                let jerk = if held { (wave * 21.0).sin() * 0.9 } else { 0.0 };
                let angle = (turn + jerk) * std::f32::consts::TAU * time.delta_secs();
                transform.translation = (at + HUB * WIDTH).extend(depth_z(pos.world) - 0.049);
                transform.rotate_z(-angle);
                if lever.turning == Turning::Turns && *creak <= 0.0 {
                    *creak = 0.28;
                    sounds.write(PlaySound::new(Sound::Placed).at(at).rate(0.7));
                }
            }
            Part::Ring => {
                let beat = (wave * 3.2).sin();
                transform.translation = (at - Vec2::Y * 34.0).extend(-0.5);
                transform.scale = Vec3::splat(1.0 + 0.05 * beat);
            }
            Part::Back => transform.translation = (at + Vec2::Y * 78.0).extend(Z),
            Part::Fill => {
                let share = if lever.wait > 0 {
                    1.0 - lever.wait as f32 / lever.rest.max(1) as f32
                } else {
                    lever.share()
                };
                let left = at.x - (BAR.x - 3.0) * (1.0 - share) / 2.0;
                transform.translation = Vec3::new(left, at.y + 78.0, Z + 0.05);
                if let Some(mut sprite) = sprite {
                    sprite.custom_size = Some(Vec2::new((BAR.x - 3.0) * share, BAR.y - 3.0));
                    sprite.color = match lever.turning {
                        Turning::Hindered => RED,
                        Turning::Still => WATER,
                        _ => GOLD,
                    };
                }
            }
            Part::Stop => {
                let hop = (wave * 7.0).sin().abs() * 5.0;
                transform.translation = (at + Vec2::Y * (100.0 + hop)).extend(Z + 0.1);
            }
        }
    }
    for (stand, _, _, mut sprite) in stands.iter_mut().filter(|(e, ..)| !known.contains(e)) {
        sprite.image = assets.load(STAND);
        let bar = |color: Color| Sprite { color, custom_size: Some(BAR), ..default() };
        let picture = |image: Handle<Image>, size: Vec2, color: Color| Sprite {
            image,
            color,
            custom_size: Some(size),
            ..default()
        };
        let here = |part| (WheelPart { of: stand, part }, Transform::default(), Visibility::Hidden);
        let wheel = picture(assets.load(WHEEL), Vec2::splat(WHEEL_WIDTH), Color::WHITE);
        let ring = picture(images.ring.clone(), Vec2::new(124.0, 62.0), WATER.with_alpha(0.7));
        commands.spawn((here(Part::Wheel), wheel));
        commands.spawn((here(Part::Ring), ring));
        commands.spawn((here(Part::Back), bar(Color::srgba(0.05, 0.08, 0.11, 0.9))));
        commands.spawn((here(Part::Fill), bar(WATER)));
        commands.spawn((
            here(Part::Stop),
            Text2d::new("!"),
            TextFont { font_size: 44.0, ..default() },
            TextColor(RED),
            bevy::sprite::Text2dShadow { offset: Vec2::new(2.5, -2.5), color: Color::BLACK },
        ));
    }
}

/// The stand is as wide as it is, whatever house it was made from.
pub fn size_wheel_stands(mut stands: Query<(&Lever, &mut Sprite, &Transform), With<Building>>) {
    for (_, mut sprite, transform) in stands.iter_mut() {
        let size = Some(Vec2::splat(WIDTH / transform.scale.x.max(0.01)));
        if sprite.custom_size != size {
            sprite.custom_size = size;
        }
    }
}

/// The ring or the word of a station.
#[derive(Component)]
pub struct StationSign {
    of: Entity,
    word: bool,
}

/// How high the word stands over a station with no picture of its own.
const OVER_A_HOUSE: f32 = 84.0;

#[allow(clippy::type_complexity)]
pub fn draw_stations(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    campaign: Res<CampaignState>,
    stations: Query<(Entity, &StationHere, &Position)>,
    mut signs: Query<(Entity, &StationSign, &mut Transform, &mut Visibility)>,
) {
    let mut known = Vec::new();
    for (sign, of, mut transform, mut visible) in signs.iter_mut() {
        let Ok((station, here, pos)) = stations.get(of.of) else {
            commands.entity(sign).despawn();
            continue;
        };
        known.push(station);
        let open = campaign.phase == CampaignPhase::InMission && here.is_open(&campaign);
        visible.set_if_neq(if open { Visibility::Inherited } else { Visibility::Hidden });
        let at = on_ground(&map.map, pos.world);
        let beat = (time.elapsed_secs() * 2.6 + here.station.at.x as f32).sin();
        if of.word {
            let scenery = campaign.current_mission.iter().flat_map(|m| &m.scenery);
            let picture = scenery.filter(|s| s.at == here.station.at).map(|s| s.width * 0.84);
            let up = picture.reduce(f32::max).unwrap_or(OVER_A_HOUSE) + 10.0 + beat * 2.0;
            transform.translation = (at + Vec2::Y * up).extend(Z);
        } else {
            transform.translation = at.extend(-0.5);
            transform.scale = Vec3::splat(1.0 + 0.06 * beat);
        }
    }
    for (station, here, _) in stations.iter().filter(|(e, ..)| !known.contains(e)) {
        commands.spawn((
            StationSign { of: station, word: false },
            Sprite {
                image: images.ring.clone(),
                color: GOLD,
                custom_size: Some(Vec2::new(140.0, 70.0)),
                ..default()
            },
            Transform::default(),
            Visibility::Hidden,
        ));
        commands.spawn((
            StationSign { of: station, word: true },
            Text2d::new(format!(" {} ", here.station.word)),
            TextFont { font_size: 19.0, ..default() },
            TextColor(GOLD),
            TextBackgroundColor(Color::srgba(0.02, 0.03, 0.06, 0.82)),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}
