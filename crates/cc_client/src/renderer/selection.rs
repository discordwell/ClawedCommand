//! Whose a unit is and whether it is selected, shown on the ground under it:
//! a ring in the colour of its side, four bright arcs around that ring while
//! it is selected, a shadow, and a star over a leader. The pictures of the
//! units themselves are never tinted.

use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::renderer::building_gen::building_width;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::zoom_lod::ZoomTier;
use crate::setup::BuildingMesh;
use cc_core::components::{Backdrop, Building, Dead, Owner, Selected};

/// Whose something is, as far as the player is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Mine,
    Enemy,
}

pub fn side_of(owner: &Owner) -> Side {
    if owner.player_id == LOCAL_PLAYER {
        Side::Mine
    } else {
        Side::Enemy
    }
}

/// The colours of the sides, everywhere: rings, bars, marks, minimap.
pub fn side_color(side: Side) -> Color {
    match side {
        Side::Mine => Color::srgb(0.16, 0.86, 0.95),
        Side::Enemy => Color::srgb(1.0, 0.16, 0.24),
    }
}

/// Claude's, and its lieutenants': on the map, in the small map, on the screen. Of
/// all that is far from the colours of the sides and of the player's marks, also
/// for who does not see red and green, this is the furthest.
pub const CLAUDE: Color = Color::srgb(0.66, 0.36, 1.0);

/// Under people of the story whom one cannot fight.
pub const BYSTANDER: Color = Color::srgb(0.86, 0.84, 0.74);

/// The ring under a building and the arcs around it, as children of it. What
/// units have under and over them is drawn with them (`figures::marks`).
#[derive(Component)]
pub struct GroundMarks {
    ring: Entity,
    select: Entity,
    /// Seconds left of the flash of a fresh selection.
    flash: f32,
}

/// One of the pictures in [`GroundMarks`].
#[derive(Component)]
pub struct Mark;

pub const FLASH_SECS: f32 = 0.28;
/// Layers under a unit: above the ground, below the units one tile behind.
pub const SHADOW_Z: f32 = -0.006;
pub const RING_Z: f32 = -0.004;
pub const SELECT_Z: f32 = -0.003;
pub const STAR_Z: f32 = 0.03;
/// Smallest parent scale the fit divides by. A parent at scale 0 (first
/// spawn-pop frame) then gives its child a scale of 0 instead of a NaN.
const MIN_PARENT_SCALE: f32 = 1e-3;

/// Local transform for a child that cancels its parent's current scale and
/// lean, so it sits at `world_offset` from the parent at its own size.
/// Parents are scaled, squashed and tilted every frame by their tweens.
pub fn fit_to_parent(parent: &Transform, world_offset: Vec3) -> Transform {
    let scale = parent.scale.max(Vec3::splat(MIN_PARENT_SCALE));
    let unlean = parent.rotation.inverse();
    // Exact for an even scale; a squash of a few percent is not seen.
    Transform {
        translation: unlean * world_offset / scale,
        rotation: unlean,
        scale: 1.0 / scale,
    }
}

pub struct GroundMarksPlugin;

impl Plugin for GroundMarksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, spawn_ground_marks).add_systems(
            PostUpdate,
            place_ground_marks
                .before(TransformSystems::Propagate)
                .before(VisibilitySystems::VisibilityPropagate),
        );
    }
}

fn spawn_ground_marks(
    mut commands: Commands,
    images: Option<Res<MarkImages>>,
    buildings: Query<Entity, (With<BuildingMesh>, With<Owner>, Without<GroundMarks>)>,
) {
    let Some(images) = images else {
        return;
    };
    for entity in buildings.iter() {
        let mut mark = |image: &Handle<Image>| {
            let picture = Sprite::from_image(image.clone());
            commands.spawn((Mark, picture, Transform::default(), Visibility::Hidden)).id()
        };
        let marks = GroundMarks { ring: mark(&images.ring), select: mark(&images.select), flash: 0.0 };
        commands.entity(entity).add_children(&[marks.ring, marks.select]).insert(marks);
    }
}

/// Lay every mark where its building stands, after all of Update.
fn place_ground_marks(
    time: Res<Time>,
    tier: Res<ZoomTier>,
    explore: Option<Res<ExploreState>>,
    mut owners: Query<
        (&mut GroundMarks, &Transform, &Owner, Option<Ref<Selected>>, &Building, (Has<Dead>, Has<Backdrop>)),
        Without<Mark>,
    >,
    mut marks: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<Mark>>,
) {
    // In the dreams and the city people walk about; nobody takes sides.
    let peaceful = explore.is_some_and(|e| e.is_scene);
    let far = *tier == ZoomTier::Strategic;
    for (mut own, parent, owner, selected, building, (dead, only_seen)) in owners.iter_mut() {
        if selected.as_ref().is_some_and(|s| s.is_added()) {
            own.flash = FLASH_SECS;
        }
        own.flash = (own.flash - time.delta_secs()).max(0.0);
        let flash = own.flash / FLASH_SECS;
        // Who is only there to be seen is nobody's enemy.
        let side = if only_seen && side_of(owner) == Side::Enemy {
            BYSTANDER
        } else {
            side_color(side_of(owner))
        };
        let width = building_width(building.kind);
        let ground = Vec2::new(0.0, -width * 0.2);
        let size = Vec2::new(width * 1.16, width * 1.16 * 0.52);
        let bright = if far || selected.is_some() { 1.0 } else { 0.92 };
        let arcs = (size + Vec2::new(12.0, 6.0)) * (1.0 + 0.6 * flash * flash);
        for (entity, show, z, size, color) in [
            (own.ring, true, RING_Z, size * if far { 1.35 } else { 1.0 }, side.with_alpha(bright)),
            (own.select, selected.is_some(), SELECT_Z, arcs, side.mix(&Color::WHITE, 0.75)),
        ] {
            let Ok((mut sprite, mut transform, mut visibility)) = marks.get_mut(entity) else {
                continue;
            };
            let show = show && !dead && !peaceful;
            visibility.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
            if show {
                sprite.custom_size = Some(size);
                sprite.color = color;
                *transform = fit_to_parent(parent, ground.extend(z));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_keeps_its_place_and_size_under_a_leaning_parent() {
        let parent =
            Transform::from_rotation(Quat::from_rotation_z(0.06)).with_scale(Vec3::splat(0.25));
        let world = parent.mul_transform(fit_to_parent(&parent, Vec3::new(0.0, 12.0, 0.0)));
        assert!(world.rotation.angle_between(Quat::IDENTITY) < 1e-4);
        assert!((world.translation - Vec3::new(0.0, 12.0, 0.0)).length() < 1e-3);
        assert!((world.scale - Vec3::ONE).length() < 1e-4);
    }

    #[test]
    fn a_parent_at_scale_zero_gives_no_nan() {
        let parent = Transform::from_scale(Vec3::ZERO);
        let world = parent.mul_transform(fit_to_parent(&parent, Vec3::new(0.0, 12.0, 0.0)));
        assert!(world.is_finite());
    }
}
