use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::renderer::animation::{AnimIndices, AnimState, AnimTimer, PrevAnimState};
<<<<<<< HEAD
use crate::renderer::tweens::TweenState;
use crate::renderer::unit_art::UnitArtLibrary;
use crate::setup::UnitMesh;
use crate::who::Who;
use cc_core::components::{AttackTarget, Dead, HeroIdentity, Look, Position, UnitType, Velocity};
use cc_core::coords::{WorldPos, depth_z, world_to_screen};
use cc_core::terrain::ELEVATION_PIXEL_OFFSET;
=======
use crate::renderer::ground::relief::height_at;
use crate::renderer::hero_sprites::HeroSprites;
use crate::renderer::tweens::TweenState;
use crate::renderer::unit_gen::{UnitSprites, kind_index};
use crate::renderer::zoom_lod::{self, ZoomTier};
use crate::setup::{TeamMaterials, UnitMesh, team_color, unit_scale};
use cc_core::components::{HeroIdentity, Owner, Position, UnitType};
use cc_core::coords::{depth_z, world_to_screen};
>>>>>>> love
use cc_sim::resources::MapResource;

/// Which way a unit looks. The pictures look right; `left` mirrors them.
#[derive(Component, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facing {
    pub left: bool,
}

/// Sideways speed on the screen, in tiles per tick, below which a unit walking
/// straight up or down keeps looking the way it did.
const TURN_SPEED: f32 = 0.01;

/// Where a map position is drawn: on the ground there, at its height.
pub fn ground_point(map: &cc_core::map::GameMap, at: WorldPos) -> Vec3 {
    let screen = world_to_screen(at);
    let lift = map.elevation_at(at.to_grid()) as f32 * ELEVATION_PIXEL_OFFSET;
    Vec3::new(screen.x, lift - screen.y, depth_z(at))
}

/// Put every unit where the simulation has it. The transform is the point
/// between its feet; tweens add their hop, lean and scale to it later.
pub fn sync_unit_sprites(
    map_res: Res<MapResource>,
    mut query: Query<(&Position, &mut Transform), With<UnitMesh>>,
) {
    for (pos, mut transform) in query.iter_mut() {
<<<<<<< HEAD
        transform.translation = ground_point(&map_res.map, pos.world);
=======
        let screen = world_to_screen(pos.world);
        let elevation_offset = height_at(&map_res.map, pos.world);
        transform.translation.x = screen.x;
        transform.translation.y = -screen.y + elevation_offset;
        transform.translation.z = depth_z(pos.world);
>>>>>>> love
    }
}

/// Look where it goes, or at what it fights.
pub fn turn_units(
    mut units: Query<
        (&Position, &Velocity, Option<&AttackTarget>, &mut Facing),
        (With<UnitMesh>, Without<Dead>),
    >,
    positions: Query<&Position>,
) {
    for (pos, velocity, target, mut facing) in units.iter_mut() {
        let across = |x: f32, y: f32| x - y;
        let mut dx = across(velocity.dx.to_num(), velocity.dy.to_num());
        if dx.abs() < TURN_SPEED
            && let Some(foe) = target
            && let Some(entity) = Entity::try_from_bits(foe.target.0)
            && let Ok(at) = positions.get(entity)
        {
            dx = across(
                (at.world.x - pos.world.x).to_num(),
                (at.world.y - pos.world.y).to_num(),
            );
        }
        if dx.abs() >= TURN_SPEED && facing.left != (dx < 0.0) {
            facing.left = dx < 0.0;
        }
    }
}

/// Give every unit the simulation made (mission, production, summons) its
/// pictures and moving parts.
pub fn spawn_unit_visuals(
    mut commands: Commands,
    library: Option<Res<UnitArtLibrary>>,
    map_res: Res<MapResource>,
    new_units: Query<
        (Entity, &UnitType, &Position, Option<&HeroIdentity>, Option<&Look>),
        Without<UnitMesh>,
    >,
) {
<<<<<<< HEAD
    let Some(library) = library else {
        return;
    };
    for (entity, unit, pos, hero, look) in new_units.iter() {
        let who = Who::new(unit.kind, hero, look);
        // A hero nobody has drawn yet wears the picture of its kind.
        let Some(art) = library.get(who).or_else(|| library.get(Who::Kind(unit.kind))) else {
            continue;
        };
        let art = art.clone();
        commands.entity(entity).insert((
            UnitMesh,
            Sprite::from_image(art.idle.clone()),
            Anchor::default(),
            Transform::from_translation(ground_point(&map_res.map, pos.world))
                .with_scale(Vec3::ZERO),
            Facing::default(),
            AnimState::default(),
            PrevAnimState::default(),
            AnimIndices::default(),
            AnimTimer::default(),
            TweenState::new(who),
            art,
        ));
=======
    for (entity, unit_type, owner, pos, hero_identity) in new_units.iter() {
        let screen = world_to_screen(pos.world);
        let elev = height_at(&map_res.map, pos.world);
        let scale = unit_scale(unit_type.kind);
        let tint = team_color(owner.player_id);

        if let Some(ref sprites) = unit_sprites {
            // Use hero sprite if available, otherwise fall back to unit kind sprite
            let hero_hit = hero_identity
                .and_then(|hi| hero_sprites.as_ref()?.sprites.get(&hi.hero_id).cloned());
            let has_hero_sprite = hero_hit.is_some();
            let image = hero_hit
                .unwrap_or_else(|| sprites.sprites[kind_index(unit_type.kind)].clone());
            commands.entity(entity).insert((
                UnitMesh,
                Sprite {
                    image,
                    // Don't tint hero sprites — they have their own colors
                    color: if has_hero_sprite { Color::WHITE } else { tint },
                    ..default()
                },
                Transform::from_xyz(screen.x, -screen.y + elev, depth_z(pos.world))
                    .with_scale(Vec3::splat(
                        // Hero sprites with custom art render bigger for visibility
                        if has_hero_sprite { scale.max(0.75) } else { scale },
                    )),
                AnimState::default(),
                PrevAnimState::default(),
                AnimIndices::default(),
                AnimTimer::default(),
                TweenState::new(unit_type.kind),
            ));
        } else if let Some(ref team_mats) = team_mats {
            // Fallback: colored circle mesh
            let body_mesh = meshes.add(Circle::new(12.0));
            let body_mat = if owner.player_id == LOCAL_PLAYER {
                team_mats.player.clone()
            } else {
                team_mats.enemy.clone()
            };
            commands.entity(entity).insert((
                UnitMesh,
                Mesh2d(body_mesh),
                MeshMaterial2d(body_mat),
                Transform::from_xyz(screen.x, -screen.y + elev, depth_z(pos.world))
                    .with_scale(Vec3::splat(scale)),
            ));
        }

        // Spawn strategic zoom icon as child (hidden unless in Strategic tier)
        zoom_lod::spawn_strategic_icon(
            &mut commands,
            &mut meshes,
            &mut materials,
            entity,
            scale,
            tint,
            &tier,
        );
>>>>>>> love
    }
}
