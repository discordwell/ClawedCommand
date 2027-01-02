use bevy::prelude::*;

use cc_core::components::{Position, Projectile, ProjectileKind, Velocity};
use cc_core::coords::{depth_z, world_to_screen};
use cc_core::math::FIXED_ZERO;
use super::ground::relief::height_at;
use cc_sim::resources::MapResource;

use crate::renderer::units::Stood;
use crate::renderer::projectile_assets::{ProjectileSprites, kind_size, kind_to_index};

/// Shots fly at the height of the bodies they come from, in map pixels.
pub const SHOT_HEIGHT: f32 = 20.0;

/// Marker for projectile sprites (distinguishes from unit sprites).
#[derive(Component)]
pub struct ProjectileSprite;

/// Give every shot its picture.
pub fn spawn_projectile_sprites(
    mut commands: Commands,
    proj_sprites: Option<Res<ProjectileSprites>>,
    projectiles: Query<
        (Entity, &Position, Option<&ProjectileKind>),
        (With<Projectile>, Without<ProjectileSprite>),
    >,
) {
    let Some(sprites) = proj_sprites else {
        return;
    };
    for (entity, pos, proj_kind) in projectiles.iter() {
        let kind = proj_kind.copied().unwrap_or_default();
        let sprite = Sprite {
            image: sprites.sprites[kind_to_index(kind)].clone(),
            custom_size: Some(kind_size(kind)),
            ..default()
        };
        commands
            .entity(entity)
            .insert((ProjectileSprite, Stood(pos.world), sprite, Transform::default()));
    }
}

/// Sync projectile Transform positions from their simulation Position.
/// Also applies velocity-based rotation so projectiles point in their travel direction.
pub fn sync_projectile_sprites(
    map_res: Res<MapResource>,
    steps: Res<Time<Fixed>>,
    mut query: Query<(&Position, &Stood, &Velocity, &mut Transform), With<ProjectileSprite>>,
) {
    let t = steps.overstep_fraction();
    for (pos, stood, vel, mut transform) in query.iter_mut() {
        let at = stood.on_the_way(pos.world, t);
        let screen = world_to_screen(at);
        let elevation_offset = height_at(&map_res.map, at);
        transform.translation.x = screen.x;
        transform.translation.y = SHOT_HEIGHT - screen.y + elevation_offset;
        // Projectiles render above units
        transform.translation.z = depth_z(at) + 0.5;

        // Rotate to face travel direction (project velocity to screen space)
        if vel.dx != FIXED_ZERO || vel.dy != FIXED_ZERO {
            let vx: f32 = vel.dx.to_num();
            let vy: f32 = vel.dy.to_num();
            // As world_to_screen projects, with y up.
            let screen_vx = vx - vy;
            let screen_vy = -(vx + vy) * 0.5;
            let angle = screen_vy.atan2(screen_vx);
            transform.rotation = Quat::from_rotation_z(angle);
        }
    }
}
