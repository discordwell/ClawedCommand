use bevy::prelude::*;

use crate::input::DragSelectState;
use crate::renderer::selection::{Side, side_color};

/// Marker for the box-select rectangle sprite.
#[derive(Component)]
pub struct BoxSelectRect;

/// Over everything on the map.
const BOX_Z: f32 = 999.0;

/// The box one drags around units: a clear frame, hardly any fill, so that
/// those inside stay visible.
pub fn render_box_select(
    mut commands: Commands,
    mut gizmos: Gizmos,
    drag_state: Res<DragSelectState>,
    window: Single<&Window>,
    camera_q: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut existing: Query<(Entity, &mut Sprite, &mut Transform), With<BoxSelectRect>>,
) {
    let (camera, view) = *camera_q;
    let corners = drag_state
        .start
        .filter(|_| drag_state.active)
        .zip(window.cursor_position())
        .and_then(|(from, to)| {
            let on_map = |at| camera.viewport_to_world_2d(view, at).ok();
            Some((on_map(from)?, on_map(to)?))
        });
    let Some((from, to)) = corners else {
        for (entity, ..) in existing.iter() {
            commands.entity(entity).despawn();
        }
        return;
    };
    let (middle, size) = ((from + to) / 2.0, (to - from).abs());
    let color = side_color(Side::Mine);
    gizmos.rect_2d(middle, size, color);
    if let Some((_, mut sprite, mut transform)) = existing.iter_mut().next() {
        sprite.custom_size = Some(size);
        transform.translation = middle.extend(BOX_Z);
    } else {
        commands.spawn((
            BoxSelectRect,
            Sprite::from_color(color.with_alpha(0.1), size),
            Transform::from_translation(middle.extend(BOX_Z)),
        ));
    }
}
