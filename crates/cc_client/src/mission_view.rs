//! What a mission draws on the map besides units and ground: how far lookouts
//! see, and the glances the camera takes at places the story points to.

use bevy::prelude::*;

use cc_core::components::{Dead, Position};
use cc_core::coords::{TILE_HALF_HEIGHT, TILE_HALF_WIDTH, WorldPos};
use cc_core::mission::FocusTarget;
use cc_sim::campaign::instincts::{ALARM_TICKS, Lookout};
use cc_sim::campaign::state::Talk;
use cc_sim::resources::MapResource;

use crate::explore::{ExploreState, iso_on};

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
        transform.translation = iso_on(&map.map, pos.world).extend(Z);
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
            Transform::from_translation(iso_on(&map.map, pos.world).extend(Z)),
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
            iso_on(&map.map, WorldPos::from_grid(*place))
        }
        (Glance::There { home, secs }, Some(FocusTarget::Pos(place))) => {
            *secs += time.delta_secs();
            if *secs > LEAST_SECS && !talk.holds {
                let home = *home;
                explore.camera_target = None;
                *glance = Glance::Back { home };
                home
            } else {
                iso_on(&map.map, WorldPos::from_grid(*place))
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
