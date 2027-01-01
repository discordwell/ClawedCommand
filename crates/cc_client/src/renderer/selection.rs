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
use crate::renderer::tweens::TweenState;
use crate::renderer::unit_art::{ArtMeasure, ArtMeasures, UnitArt};
use crate::renderer::zoom_lod::ZoomTier;
use crate::setup::{BuildingMesh, UnitMesh};
use cc_core::components::{Backdrop, Building, Dead, Owner, Selected, VoiceBuffed};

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

/// Under people of the story whom one cannot fight.
const BYSTANDER: Color = Color::srgb(0.86, 0.84, 0.74);

/// What lies under or over a unit or building, as children of it.
#[derive(Component)]
pub struct GroundMarks {
    shadow: Entity,
    ring: Entity,
    select: Entity,
    star: Option<Entity>,
    /// Seconds left of the flash of a fresh selection.
    flash: f32,
}

/// One of the pictures in [`GroundMarks`].
#[derive(Component)]
pub struct Mark;

const FLASH_SECS: f32 = 0.28;
/// Layers under a unit: above the ground, below the units one tile behind.
const SHADOW_Z: f32 = -0.006;
const RING_Z: f32 = -0.004;
const SELECT_Z: f32 = -0.003;
const STAR_Z: f32 = 0.03;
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
    units: Query<
        (Entity, Option<&UnitArt>),
        (Or<(With<UnitMesh>, With<BuildingMesh>)>, With<Owner>, Without<GroundMarks>),
    >,
) {
    let Some(images) = images else {
        return;
    };
    for (entity, art) in units.iter() {
        let mut mark = |image: &Handle<Image>| {
            commands
                .spawn((
                    Mark,
                    Sprite::from_image(image.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id()
        };
        let marks = GroundMarks {
            shadow: mark(&images.shadow),
            ring: mark(&images.ring),
            select: mark(&images.select),
            star: art
                .is_some_and(|a| a.who.is_leader())
                .then(|| mark(&images.star)),
            flash: 0.0,
        };
        let mut children = vec![marks.shadow, marks.ring, marks.select];
        children.extend(marks.star);
        commands.entity(entity).add_children(&children).insert(marks);
    }
}

/// Lay every mark where its unit stands. Runs after all of Update, when the
/// unit's transform for this frame is final.
fn place_ground_marks(
    time: Res<Time>,
    tier: Res<ZoomTier>,
    explore: Option<Res<ExploreState>>,
    measures: Res<ArtMeasures>,
    mut owners: Query<
        (
            &mut GroundMarks,
            &Transform,
            &Owner,
            Option<Ref<Selected>>,
            Option<(&TweenState, &UnitArt)>,
            Option<&Building>,
            (Has<Dead>, Has<VoiceBuffed>, Has<Backdrop>),
        ),
        Without<Mark>,
    >,
    mut marks: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<Mark>>,
) {
    // In the dreams and the city people walk about; nobody takes sides.
    let peaceful = explore.is_some_and(|e| e.is_scene);
    let far = *tier == ZoomTier::Strategic;
    for (mut own, parent, owner, selected, unit, building, (dead, heard, only_seen)) in owners.iter_mut() {
        if selected.as_ref().is_some_and(|s| s.is_added()) {
            own.flash = FLASH_SECS;
        }
        own.flash = (own.flash - time.delta_secs()).max(0.0);
        let flash = own.flash / FLASH_SECS;
        let mut put = |entity: Entity, show: bool, at: Vec3, size: Vec2, color: Color| {
            let Ok((mut sprite, mut transform, mut visibility)) = marks.get_mut(entity) else {
                return;
            };
            let want = if show { Visibility::Inherited } else { Visibility::Hidden };
            visibility.set_if_neq(want);
            if show {
                sprite.custom_size = Some(size);
                sprite.color = color;
                *transform = fit_to_parent(parent, at);
            }
        };
        // Who is only there to be seen is nobody's enemy.
        let side = if only_seen && side_of(owner) == Side::Enemy {
            BYSTANDER
        } else {
            side_color(side_of(owner))
        };
        // From the drawn figure back to the point on the ground.
        let (ground, width, squash) = match (unit, building) {
            (Some((tween, _)), _) => (-tween.offset, tween.size * 0.92 + 8.0, 0.5),
            (None, Some(b)) => {
                let w = building_width(b.kind);
                (Vec2::new(0.0, -w * 0.2), w * 1.16, 0.52)
            }
            (None, None) => continue,
        };
        let size = Vec2::new(width, width * squash);
        let is_unit = unit.is_some();
        let peaceful = peaceful || unit.is_some_and(|(_, art)| art.who.is_person());
        put(
            own.shadow,
            is_unit && !dead && !far,
            ground.extend(SHADOW_Z),
            size * Vec2::new(0.95, 0.9),
            Color::WHITE,
        );
        let ring_color = if far {
            side
        } else {
            side.with_alpha(if selected.is_some() { 1.0 } else { 0.92 })
        };
        put(
            own.ring,
            !dead && !peaceful,
            ground.extend(RING_Z),
            size * if far { 1.35 } else { 1.0 },
            ring_color,
        );
        // Gold arcs for a moment around those who heard a spoken order.
        let glow = if selected.is_some() {
            side.mix(&Color::WHITE, 0.75)
        } else {
            Color::srgb(1.0, 0.85, 0.3)
        };
        put(
            own.select,
            (selected.is_some() || heard) && !dead && !peaceful,
            ground.extend(SELECT_Z),
            (size + Vec2::new(12.0, 6.0)) * (1.0 + 0.6 * flash * flash),
            glow,
        );
        if let (Some(star), Some((tween, art))) = (own.star, unit) {
            let top = figure_top(tween, &measures.get(&art.idle));
            put(
                star,
                !dead && !peaceful,
                Vec3::new(0.0, top + 14.0, STAR_Z),
                Vec2::splat(if far { 26.0 } else { 15.0 }),
                Color::srgb(1.0, 0.82, 0.25),
            );
        }
    }
}

/// Top of the drawn figure above its transform, in map pixels. The bar and
/// the star sit on it; it follows the idle picture so that they keep still.
pub fn figure_top(tween: &TweenState, idle: &ArtMeasure) -> f32 {
    idle.height * tween.size / idle.side.max(1.0)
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
