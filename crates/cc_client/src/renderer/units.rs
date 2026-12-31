use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::renderer::animation::{AnimIndices, AnimState, AnimTimer, PrevAnimState};
use crate::renderer::tweens::TweenState;
use crate::renderer::unit_art::UnitArtLibrary;
use crate::setup::UnitMesh;
use crate::who::Who;
use cc_core::components::{AttackTarget, Dead, HeroIdentity, Look, Position, UnitType, Velocity};
use cc_core::coords::{WorldPos, depth_z, world_to_screen};
use cc_core::terrain::ELEVATION_PIXEL_OFFSET;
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
        transform.translation = ground_point(&map_res.map, pos.world);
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
    }
}
