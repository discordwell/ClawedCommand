use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::input::{InputMode, PlacementPreview};
use crate::renderer::building_gen::{BuildingSprites, building_kind_index, building_scale};
use crate::renderer::unit_art::ArtMeasures;
use crate::renderer::units::ground_point;
use crate::setup::BuildingMesh;
use cc_core::components::{Building, Dead, Health, Position, UnderConstruction};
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

/// Seconds since a building was destroyed.
#[derive(Component, Default)]
pub struct Collapse(f32);

const COLLAPSE_SECS: f32 = 1.1;

/// A destroyed building sinks into its own dust and is gone.
pub fn collapse(
    mut commands: Commands,
    time: Res<Time>,
    destroyed: Query<Entity, (With<Dead>, With<BuildingMesh>, Without<Collapse>)>,
    mut falling: Query<(Entity, &mut Collapse)>,
) {
    for building in &destroyed {
        commands.entity(building).insert(Collapse::default());
    }
    for (building, mut collapse) in &mut falling {
        collapse.0 += time.delta_secs();
        if collapse.0 >= COLLAPSE_SECS {
            commands.entity(building).despawn();
        }
    }
}

/// A building rises out of the ground as it is built: its top comes first, and the ground
/// line stays where it is. One that is destroyed goes down the same way. [`crate::renderer::hits`] adds the dust.
pub fn raise_construction(
    images: Res<Assets<Image>>,
    measures: Res<ArtMeasures>,
    mut buildings: Query<
        (Option<&UnderConstruction>, Option<&Collapse>, &mut Sprite, &mut Anchor),
        With<BuildingMesh>,
    >,
) {
    for (work, collapse, mut sprite, mut anchor) in buildings.iter_mut() {
        let risen = |w: &UnderConstruction| {
            FIRST_COURSE + (1.0 - FIRST_COURSE) * w.progress_f32().clamp(0.0, 1.0)
        };
        let gone = |c: &Collapse| 1.0 - (c.0 / COLLAPSE_SECS).clamp(0.0, 0.98).powi(2);
        let Some(out) = collapse.map(gone).or(work.map(risen)) else {
            if sprite.rect.is_some() {
                sprite.rect = None;
                *anchor = Anchor::default();
            }
            continue;
        };
        let Some(size) = images.get(&sprite.image).map(|i| i.size_f32()) else {
            continue;
        };
        let art = measures.get(&sprite.image);
        let (cut, up) = sunk(size.y, art.feet.y, art.height, out);
        sprite.rect = Some(Rect::new(0.0, 0.0, size.x, cut));
        *anchor = Anchor(Vec2::new(0.0, up));
    }
}

/// How many rows of a picture `picture` high to show, and the anchor that puts the last of
/// them on the line where the art ends (`foot`, up from the picture's middle).
fn sunk(picture: f32, foot: f32, art: f32, out: f32) -> (f32, f32) {
    let bottom = picture / 2.0 - foot;
    let cut = bottom - art * (1.0 - out);
    (cut, -(foot + cut / 2.0) / cut)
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

    /// Regression: only units were taken off the map when they died, and the
    /// towers of a mission stood there for ever, red on the small map.
    #[test]
    fn a_destroyed_building_leaves_the_map() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(100),
            ))
            .add_systems(Update, collapse);
        let tower = app.world_mut().spawn((BuildingMesh, Dead)).id();
        let house = app.world_mut().spawn(BuildingMesh).id();
        for _ in 0..15 {
            app.update();
        }
        assert!(app.world().get_entity(tower).is_err(), "the tower still stands");
        assert!(app.world().get_entity(house).is_ok());
    }

    /// The last row shown lies where the last row of the finished building will.
    #[test]
    fn a_rising_building_keeps_its_ground_line() {
        for out in [0.12, 0.5, 1.0] {
            let (cut, up) = sunk(256.0, -100.0, 200.0, out);
            // Where the bottom edge is, up from the point the picture hangs on.
            let bottom = -up * cut - cut / 2.0;
            assert!((bottom + 100.0).abs() < 1e-3, "{out}: {bottom}");
            assert!((cut - (28.0 + 200.0 * out)).abs() < 1e-3);
        }
    }
}
