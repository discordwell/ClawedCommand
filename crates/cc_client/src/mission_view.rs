//! What a mission draws on the map besides units and ground: how far lookouts
//! see, and the glances the camera takes at places the story points to.

use bevy::prelude::*;

use cc_core::components::{Building, Dead, HeroIdentity, MoveTarget, Owner, Position, Selected, UnitType};
use cc_core::coords::{TILE_HALF_HEIGHT, TILE_HALF_WIDTH, WorldPos, depth_z};
use cc_core::math::Fixed;
use cc_core::mission::FocusTarget;
use cc_sim::campaign::instincts::{ALARM_TICKS, Lookout};
use cc_sim::campaign::state::{CampaignPhase, CampaignState, Talk};
use cc_sim::resources::MapResource;

use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::ui::goals::GoalLine;
use crate::ui::kit::Fit;
use crate::renderer::fog::FogOfWar;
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

/// Kelpie is part of what is shown, in squared tiles.
const HERO_THERE: Fixed = Fixed::const_from_int(25);

#[derive(Default)]
pub enum Glance {
    #[default]
    None,
    /// Away from `home`, for so many seconds now.
    There { home: Vec2, secs: f32 },
    Back { home: Vec2 },
}

/// `PanCamera` in a mission: the camera glides to a place, stays while the
/// scene there is spoken, and glides back to where the player was looking. Where
/// Kelpie stands it stays: the story goes on there.
pub fn look_there(
    time: Res<Time<Real>>,
    talk: Res<Talk>,
    map: Res<MapResource>,
    mut explore: ResMut<ExploreState>,
    mut glance: Local<Glance>,
    heroes: Query<(&HeroIdentity, &Owner, &Position), Without<Dead>>,
    window: Single<&Window>,
    fit: Res<Fit>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
) {
    let (ref mut camera, projection) = *camera;
    let off = match projection {
        Projection::Orthographic(lens) => fit.free(&window).middle * lens.scale,
        _ => Vec2::ZERO,
    };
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
            on_ground(&map.map, WorldPos::from_grid(*place)) - off
        }
        (Glance::There { home, secs }, Some(FocusTarget::Pos(place))) => {
            *secs += time.delta_secs();
            if *secs > LEAST_SECS && !talk.holds {
                let there = WorldPos::from_grid(*place);
                let hero_there = heroes.iter().any(|(hero, owner, at)| {
                    hero.mission_critical && owner.player_id == LOCAL_PLAYER && at.world.distance_squared(there) < HERO_THERE
                });
                let home = if hero_there { here } else { *home };
                explore.camera_target = None;
                *glance = Glance::Back { home };
                home
            } else {
                on_ground(&map.map, WorldPos::from_grid(*place)) - off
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
            let z = if thing.flat { -0.55 } else { depth_z(at) };
            commands.spawn((
                SceneryPicture(thing.until.clone()),
                Sprite {
                    image: assets.load(format!("sprites/scenery/{}.png", thing.picture)),
                    custom_size: Some(Vec2::splat(thing.width)),
                    ..default()
                },
                Transform::from_translation((on_ground(&map.map, at) + foot).extend(z)),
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

/// The name of a place on the map, by its number in the mission.
#[derive(Component)]
pub struct PlaceName(usize);

/// A house so near to a place, in squared tiles, bears its name.
const NAMED_HOUSE: f32 = 9.0;

/// Under the units, over the ground they stand on.
const NAMES_Z: f32 = -0.4;

/// What people call a place stands small on the ground there, where a house is
/// or where the goal line speaks of it.
pub fn name_places(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    fog: Option<Res<FogOfWar>>,
    goal: Res<GoalLine>,
    explore: Res<ExploreState>,
    houses: Query<&Position, (With<Building>, Without<Dead>)>,
    camera: Single<&Projection, With<Camera2d>>,
    mut names: Query<(Entity, &PlaceName, &mut Transform, &mut Visibility)>,
    mut written: Local<u64>,
) {
    let mission = campaign.current_mission.as_ref().filter(|_| campaign.phase == CampaignPhase::InMission && !explore.is_scene);
    let now = if mission.is_some() { campaign.mission_generation } else { 0 };
    if *written != now {
        *written = now;
        for (name, ..) in &names {
            commands.entity(name).despawn();
        }
        for (i, place) in mission.iter().flat_map(|m| m.places.iter().enumerate()) {
            let name = place.name.strip_prefix("the ").unwrap_or(&place.name);
            commands.spawn((
                PlaceName(i),
                Text2d::new(format!(" {name} ")),
                TextFont { font_size: 13.0, ..default() },
                TextColor(Color::srgba(0.93, 0.95, 0.97, 0.9)),
                TextBackgroundColor(Color::srgba(0.02, 0.03, 0.06, 0.45)),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        return;
    }
    let Some(mission) = mission else {
        return;
    };
    // As large on the glass however far away.
    let zoom = match *camera {
        Projection::Orthographic(lens) => lens.scale.max(0.8),
        _ => 1.0,
    };
    for (_, name, mut at, mut vis) in &mut names {
        let Some(place) = mission.places.get(name.0) else {
            continue;
        };
        let here = WorldPos::from_grid(place.at);
        let spoken_of = goal.text().contains(place.name.strip_prefix("the ").unwrap_or(&place.name));
        let shown = spoken_of || houses.iter().any(|h| h.world.distance_squared(here) < NAMED_HOUSE);
        vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        let under = Vec2::Y * (54.0 + 12.0 * zoom);
        // Where nobody looks there is nobody to cover, but the dark.
        let z = if fog.as_ref().is_none_or(|f| f.in_sight(place.at)) { NAMES_Z } else { Z };
        let to = Transform::from_translation((on_ground(&map.map, here) - under).extend(z)).with_scale(Vec3::splat(zoom));
        at.set_if_neq(to);
    }
}

/// Seconds after the player moved the view before the camera helps again.
const HANDS_OFF_SECS: f32 = 3.0;
/// The army may walk this far from the middle of the window before the camera
/// comes along, as a share of the window.
const FREE_SHARE: Vec2 = Vec2::new(0.22, 0.18);

/// While the goal is out of view the camera looks ahead of the army towards it,
/// by this share of the window.
const AHEAD_SHARE: f32 = 0.3;

/// In a mission the camera comes along when the selected units walk out of the
/// middle of the window, and looks ahead to a goal that is out of view, so that
/// a click on the arrow at the edge always leads on. Whoever moves the view by
/// hand is left alone for a while.
pub fn come_along(
    time: Res<Time<Real>>,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    explore: Res<ExploreState>,
    window: Single<&Window>,
    army: Query<(&Position, &Owner, Has<MoveTarget>), (With<Selected>, With<UnitType>)>,
    goal: Res<GoalLine>,
    fit: Res<Fit>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
    mut last: Local<Vec2>,
    mut hands_off: Local<f32>,
) {
    let (ref mut view, projection) = *camera;
    let here = view.translation.truncate();
    *hands_off -= time.delta_secs();
    if here.distance(*last) > 0.5 {
        *hands_off = HANDS_OFF_SECS;
        *last = here;
    }
    let mission = campaign.phase == CampaignPhase::InMission && campaign.current_mission.is_some();
    // A skirmish has a mark once it is time to march.
    let marches = campaign.phase == CampaignPhase::Inactive && goal.mark.is_some();
    if !(mission || marches) || explore.is_scene || explore.camera_target.is_some() || *hands_off > 0.0 {
        return;
    }
    let mine = || army.iter().filter(|(_, owner, _)| owner.player_id == LOCAL_PLAYER);
    let walking = mine().any(|(.., moving)| moving);
    let mine: Vec<Vec2> = mine().map(|(pos, ..)| on_ground(&map.map, pos.world)).collect();
    let Projection::Orthographic(lens) = projection else {
        return;
    };
    if mine.is_empty() {
        return;
    }
    let mut middle = mine.iter().sum::<Vec2>() / mine.len() as f32;
    let free_part = fit.free(&window);
    let view_size = free_part.size * lens.scale;
    let here = here + free_part.middle * lens.scale;
    let free = view_size * FREE_SHARE;
    let in_view = (middle - here).abs().cmple(view_size / 2.0).all();
    match goal.mark.filter(|_| goal.off_screen && in_view) {
        Some(mark) => {
            let way = on_ground(&map.map, mark) - middle;
            middle += way.clamp_length_max(view_size.min_element() * AHEAD_SHARE);
        }
        None if !walking => return,
        None => {}
    }
    let off = middle - here;
    let too_far = off - off.clamp(-free, free);
    view.translation += (too_far * (time.delta_secs() * 3.0).min(1.0)).extend(0.0);
    *last = view.translation.truncate();
}
