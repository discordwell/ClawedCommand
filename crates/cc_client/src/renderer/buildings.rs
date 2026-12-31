use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::input::{InputMode, PlacementPreview};
use crate::renderer::building_gen::{BuildingSprites, building_kind_index, building_scale};
use crate::renderer::units::ground_point;
use crate::setup::BuildingMesh;
use cc_core::components::{Building, Health, Position, UnderConstruction};
use cc_core::coords::WorldPos;
use cc_sim::resources::MapResource;

/// A building is drawn just behind a unit on the same spot.
const BEHIND_UNITS: Vec3 = Vec3::new(0.0, 0.0, -0.05);

/// Give buildings the simulation made their picture.
pub fn spawn_building_visuals(
    mut commands: Commands,
    map_res: Res<MapResource>,
    sprites: Option<Res<BuildingSprites>>,
    new_buildings: Query<(Entity, &Building, &Position), Without<BuildingMesh>>,
) {
    let Some(sprites) = sprites else {
        return;
    };
    for (entity, building, pos) in new_buildings.iter() {
        let idx = building_kind_index(building.kind);
        let has_art = sprites.has_art.get(idx).copied().unwrap_or(false);
        let scale = building_scale(building.kind, has_art);
        commands.entity(entity).insert((
            BuildingMesh,
            Sprite::from_image(sprites.sprites[idx].clone()),
            Anchor::default(),
            Transform::from_translation(ground_point(&map_res.map, pos.world) + BEHIND_UNITS)
                .with_scale(Vec3::splat(scale)),
        ));
    }
}

/// Sync building transforms from their simulation Position.
pub fn sync_building_sprites(
    map_res: Res<MapResource>,
    mut query: Query<(&Position, &mut Transform), With<BuildingMesh>>,
) {
    for (pos, mut transform) in query.iter_mut() {
        transform.translation = ground_point(&map_res.map, pos.world) + BEHIND_UNITS;
    }
}

/// Marker for the placement preview ghost entity.
#[derive(Component)]
pub struct PlacementGhost;

/// Show the building about to be placed under the cursor, green where it can stand and red
/// where it cannot.
pub fn render_placement_preview(
    mut commands: Commands,
    preview: Res<PlacementPreview>,
    input_mode: Res<InputMode>,
    map_res: Res<MapResource>,
    sprites: Option<Res<BuildingSprites>>,
    existing_preview: Query<Entity, With<PlacementGhost>>,
) {
    for entity in existing_preview.iter() {
        commands.entity(entity).despawn();
    }
    let (Some(grid), InputMode::BuildPlacement { kind }, Some(sprites)) =
        (preview.grid_pos, *input_mode, sprites)
    else {
        return;
    };
    let idx = building_kind_index(kind);
    let has_art = sprites.has_art.get(idx).copied().unwrap_or(false);
    let color = if preview.valid {
        Color::srgba(0.5, 1.0, 0.5, 0.7)
    } else {
        Color::srgba(1.0, 0.35, 0.3, 0.6)
    };
    commands.spawn((
        PlacementGhost,
        Sprite {
            image: sprites.sprites[idx].clone(),
            color,
            ..default()
        },
        Transform::from_translation(
            ground_point(&map_res.map, WorldPos::from_grid(grid)) + Vec3::Z * 0.5,
        )
        .with_scale(Vec3::splat(building_scale(kind, has_art))),
    ));
}

/// How much of the picture is out of the ground when work begins.
const FIRST_COURSE: f32 = 0.12;

/// A building rises out of the ground as it is built: its top comes first, and the ground
/// line stays where it is.
pub fn raise_construction(
    images: Res<Assets<Image>>,
    mut buildings: Query<
        (Option<&UnderConstruction>, &mut Sprite, &mut Anchor),
        With<BuildingMesh>,
    >,
) {
    for (work, mut sprite, mut anchor) in buildings.iter_mut() {
        let Some(work) = work else {
            if sprite.rect.is_some() {
                sprite.rect = None;
                *anchor = Anchor::default();
            }
            continue;
        };
        let Some(size) = images.get(&sprite.image).map(|i| i.size_f32()) else {
            continue;
        };
        let out = FIRST_COURSE + (1.0 - FIRST_COURSE) * work.progress_f32().clamp(0.0, 1.0);
        sprite.rect = Some(Rect::new(0.0, 0.0, size.x, size.y * out));
        *anchor = Anchor(Vec2::new(0.0, sunk_anchor(out)));
    }
}

/// Anchor that puts the bottom of a picture cut to its top `out` where the whole picture's
/// bottom would be.
fn sunk_anchor(out: f32) -> f32 {
    (1.0 - out) / (2.0 * out)
}

/// Below half its health a building darkens; [`crate::renderer::vfx`] adds the smoke.
pub fn update_building_damage_tint(
    mut buildings: Query<(&Health, &mut Sprite), With<BuildingMesh>>,
) {
    for (health, mut sprite) in buildings.iter_mut() {
        let max = health.max.to_num::<f32>();
        let ratio = if max > 0.0 { health.current.to_num::<f32>() / max } else { 1.0 };
        let light = 1.0 - 0.45 * (1.0 - ratio / 0.5).clamp(0.0, 1.0);
        let want = Color::srgb(light, light, light);
        if sprite.color != want {
            sprite.color = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bottom edge of the cut picture stays at the whole picture's bottom edge.
    #[test]
    fn a_rising_building_keeps_its_ground_line() {
        for out in [0.12, 0.5, 0.9, 1.0] {
            // Centre of what is drawn, in heights of the whole picture.
            let centre = -sunk_anchor(out) * out;
            assert!((centre - out / 2.0 + 0.5).abs() < 1e-6, "{out}");
        }
    }
}
