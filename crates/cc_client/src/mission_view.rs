//! What a mission draws on the map besides units and ground: how far lookouts
//! see, and the glances the camera takes at places the story points to.

use bevy::prelude::*;

use cc_core::components::{Dead, MoveTarget, Owner, Position, Selected, UnitType};
use cc_core::coords::{TILE_HALF_HEIGHT, TILE_HALF_WIDTH, WorldPos, depth_z};
use cc_core::mission::FocusTarget;
use cc_sim::campaign::instincts::{ALARM_TICKS, Lookout};
use cc_sim::campaign::state::{CampaignPhase, CampaignState, Talk};
use cc_sim::resources::MapResource;

use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::renderer::ground::relief::on_ground;

/// Over the fog, under every screen.
const Z: f32 = 101.0;

/// What a lookout sees: a soft disc that turns red while it has somebody in
/// sight. It shows through the fog, because Kelpie hears the enemy's radio.
#[derive(Component)]
pub struct SightDisc(Entity);

pub fn update_sight_discs(
    mut commands: Commands,
    map: Res<MapResource>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    lookouts: Query<(Entity, &Lookout, &Position), Without<Dead>>,
    mut discs: Query<(Entity, &SightDisc, &mut Transform, &MeshMaterial2d<ColorMaterial>)>,
) {
    let mut drawn = Vec::new();
    for (disc, of, mut transform, material) in discs.iter_mut() {
        let Ok((lookout_id, lookout, pos)) = lookouts.get(of.0) else {
            commands.entity(disc).despawn();
            continue;
        };
        drawn.push(lookout_id);
        transform.translation = on_ground(&map.map, pos.world).extend(Z);
        let color = shade(lookout.noticed);
        if materials.get(&material.0).is_some_and(|m| m.color != color)
            && let Some(material) = materials.get_mut(&material.0)
        {
            material.color = color;
        }
    }
    for (id, lookout, pos) in lookouts.iter().filter(|(id, ..)| !drawn.contains(id)) {
        let reach = lookout.sight as f32 * std::f32::consts::SQRT_2;
        commands.spawn((
            SightDisc(id),
            Mesh2d(meshes.add(Ellipse::new(reach * TILE_HALF_WIDTH, reach * TILE_HALF_HEIGHT))),
            MeshMaterial2d(materials.add(shade(lookout.noticed))),
            Transform::from_translation(on_ground(&map.map, pos.world).extend(Z)),
        ));
    }
}

/// Calm yellow, then red as the alarm comes nearer.
fn shade(noticed: u32) -> Color {
    let alarm = (noticed as f32 / ALARM_TICKS as f32).min(1.0);
    Color::srgba(1.0, 0.82 - 0.7 * alarm, 0.3 - 0.2 * alarm, 0.13 + 0.25 * alarm)
}

/// The least time to look, for a pan without a scene.
const LEAST_SECS: f32 = 2.2;
/// How quickly the camera glides: the share of the way it covers in a second.
const GLIDE: f32 = 4.5;

#[derive(Default)]
pub enum Glance {
    #[default]
    None,
    /// Away from `home`, for so many seconds now.
    There { home: Vec2, secs: f32 },
    Back { home: Vec2 },
}

/// `PanCamera` in a mission: the camera glides to a place, stays while the
/// scene there is spoken, and glides back to where the player was looking.
pub fn look_there(
    time: Res<Time<Real>>,
    talk: Res<Talk>,
    map: Res<MapResource>,
    mut explore: ResMut<ExploreState>,
    mut glance: Local<Glance>,
    mut camera: Single<&mut Transform, With<Camera2d>>,
) {
    if explore.is_scene || explore.runtime.is_none() {
        *glance = Glance::None;
        return;
    }
    if matches!(*glance, Glance::None) && explore.camera_target.is_none() {
        return;
    }
    let here = camera.translation.truncate();
    let share = (time.delta_secs() * GLIDE).min(1.0);
    let to = match (&mut *glance, &explore.camera_target) {
        (glance @ (Glance::None | Glance::Back { .. }), Some(FocusTarget::Pos(place))) => {
            let home = if let Glance::Back { home } = glance { *home } else { here };
            *glance = Glance::There { home, secs: 0.0 };
            on_ground(&map.map, WorldPos::from_grid(*place))
        }
        (Glance::There { home, secs }, Some(FocusTarget::Pos(place))) => {
            *secs += time.delta_secs();
            if *secs > LEAST_SECS && !talk.holds {
                let home = *home;
                explore.camera_target = None;
                *glance = Glance::Back { home };
                home
            } else {
                on_ground(&map.map, WorldPos::from_grid(*place))
            }
        }
        (Glance::Back { home }, _) if here.distance(*home) > 6.0 => *home,
        _ => {
            explore.camera_target = None;
            *glance = Glance::None;
            return;
        }
    };
    camera.translation += ((to - here) * share).extend(0.0);
}

/// A picture of the mission's `scenery`, and the trigger that takes it away.
#[derive(Component)]
pub struct SceneryPicture(Option<String>);

/// Stand the scenery of a mission on its map, once a mission.
pub fn place_scenery(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    assets: Res<AssetServer>,
    pictures: Query<(Entity, &SceneryPicture)>,
    mut placed: Local<u64>,
) {
    let up = campaign.current_mission.as_ref().filter(|_| campaign.phase != CampaignPhase::MainMenu);
    if up.is_none() || *placed != campaign.mission_generation {
        for (picture, _) in pictures.iter() {
            commands.entity(picture).despawn();
        }
        *placed = if up.is_some() { campaign.mission_generation } else { 0 };
        for thing in up.iter().flat_map(|m| &m.scenery) {
            let at = WorldPos::from_grid(thing.at);
            // It stands on the lower third of its picture.
            let foot = Vec2::Y * thing.width * 0.36;
            commands.spawn((
                SceneryPicture(thing.until.clone()),
                Sprite {
                    image: assets.load(format!("sprites/scenery/{}.png", thing.picture)),
                    custom_size: Some(Vec2::splat(thing.width)),
                    ..default()
                },
                Transform::from_translation((on_ground(&map.map, at) + foot).extend(depth_z(at))),
            ));
        }
        return;
    }
    for (picture, SceneryPicture(until)) in pictures.iter() {
        if until.as_ref().is_some_and(|t| campaign.fired_triggers.contains(t)) {
            commands.entity(picture).despawn();
        }
    }
}

/// Seconds after the player moved the view before the camera helps again.
const HANDS_OFF_SECS: f32 = 3.0;
/// The army may walk this far from the middle of the window before the camera
/// comes along, as a share of the window.
const FREE_SHARE: Vec2 = Vec2::new(0.22, 0.18);

/// In a mission the camera comes along when the selected units walk out of the
/// middle of the window, until the player moves the view by hand.
pub fn come_along(
    time: Res<Time<Real>>,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    explore: Res<ExploreState>,
    window: Single<&Window>,
    army: Query<(&Position, &Owner), (With<Selected>, With<UnitType>, With<MoveTarget>)>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
    mut last: Local<Vec2>,
    mut hands_off: Local<f32>,
) {
    let (ref mut view, projection) = *camera;
    let here = view.translation.truncate();
    *hands_off -= time.delta_secs();
    if here != *last {
        *hands_off = HANDS_OFF_SECS;
        *last = here;
    }
    let playing = campaign.phase == CampaignPhase::InMission && campaign.current_mission.is_some();
    if !playing || explore.is_scene || explore.camera_target.is_some() || *hands_off > 0.0 {
        return;
    }
    let mine: Vec<Vec2> = army
        .iter()
        .filter(|(_, owner)| owner.player_id == LOCAL_PLAYER)
        .map(|(pos, _)| on_ground(&map.map, pos.world))
        .collect();
    let Projection::Orthographic(lens) = projection else {
        return;
    };
    if mine.is_empty() {
        return;
    }
    let middle = mine.iter().sum::<Vec2>() / mine.len() as f32;
    let free = Vec2::new(window.width(), window.height()) * lens.scale * FREE_SHARE;
    let off = middle - here;
    let too_far = off - off.clamp(-free, free);
    view.translation += (too_far * (time.delta_secs() * 3.0).min(1.0)).extend(0.0);
    *last = view.translation.truncate();
}
