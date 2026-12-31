//! What is under the pointer. Clicks go by what the player sees: a unit is
//! hit anywhere on its figure, not only at its feet, and the ground is the
//! ground as drawn, raised where it is high.

use bevy::prelude::*;

use cc_core::components::{Building, Dead, Owner, UnitType};
use cc_core::coords::{ScreenPos, WorldPos, screen_to_world};
use cc_core::map::GameMap;
use cc_core::terrain::ELEVATION_PIXEL_OFFSET;

use crate::renderer::building_gen::building_width;
use crate::renderer::selection::{Side, side_of};
use crate::renderer::tweens::TweenState;

/// The unit or building under the pointer this frame.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hovered(pub Option<Target>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub entity: Entity,
    pub side: Side,
    pub is_unit: bool,
}

/// A few pixels of grace around a figure.
const GRACE: f32 = 5.0;

/// Middle of a drawn figure above the ground it stands on.
pub fn body_height(tween: &TweenState) -> f32 {
    tween.size * 0.6
}

/// How far a point is from the middle of an oval, 1 being its edge.
fn oval(point: Vec2, middle: Vec2, half: Vec2) -> f32 {
    ((point - middle) / half).length()
}

pub fn find_hovered(
    window: Single<&Window>,
    camera_q: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    units: Query<
        (Entity, &Transform, &Owner, Option<&TweenState>, &InheritedVisibility),
        (With<UnitType>, Without<Dead>),
    >,
    buildings: Query<(Entity, &Transform, &Owner, &Building), Without<Dead>>,
    mut hovered: ResMut<Hovered>,
) {
    let (camera, view) = *camera_q;
    let point = window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world_2d(view, cursor).ok());
    let mut best: Option<(f32, Target)> = None;
    let mut offer = |how_far: f32, target: Target| {
        if how_far < 1.0 && best.is_none_or(|(b, _)| how_far < b) {
            best = Some((how_far, target));
        }
    };
    if let Some(point) = point {
        for (entity, at, owner, tween, visible) in units.iter() {
            let Some(tween) = tween.filter(|_| visible.get()) else {
                continue;
            };
            let middle = at.translation.truncate() + Vec2::Y * body_height(tween);
            let half = Vec2::new(0.6, 0.75) * tween.size + GRACE;
            let target = Target { entity, side: side_of(owner), is_unit: true };
            offer(oval(point, middle, half), target);
        }
        for (entity, at, owner, building) in buildings.iter() {
            let half = Vec2::new(0.5, 0.45) * building_width(building.kind);
            let target = Target { entity, side: side_of(owner), is_unit: false };
            // A unit in front of a building wins: its middle is nearer.
            offer(oval(point, at.translation.truncate(), half) + 0.05, target);
        }
    }
    hovered.set_if_neq(Hovered(best.map(|(_, target)| target)));
}

/// The map position drawn at a point of the scene, taking hills into account.
pub fn ground_at(map: &GameMap, scene: Vec2) -> WorldPos {
    let flat = |lift: f32| {
        screen_to_world(ScreenPos {
            x: scene.x,
            y: lift - scene.y,
        })
    };
    // High ground hides what is behind it, so try it first.
    for level in (1..=2u8).rev() {
        let at = flat(level as f32 * ELEVATION_PIXEL_OFFSET);
        if map.elevation_at(at.to_grid()) == level {
            return at;
        }
    }
    flat(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::units::ground_point;
    use cc_core::coords::GridPos;

    /// Regression: clicks ignored the height of the ground, so an order on a
    /// plateau went to a tile further north than the one under the pointer.
    #[test]
    fn a_click_on_a_hill_means_the_tile_drawn_there() {
        let mut map = GameMap::new(20, 20);
        for x in 5..15 {
            for y in 5..15 {
                map.get_mut(GridPos::new(x, y)).unwrap().elevation = 2;
            }
        }
        for tile in [GridPos::new(10, 10), GridPos::new(2, 3)] {
            let drawn = ground_point(&map, WorldPos::from_grid(tile));
            assert_eq!(ground_at(&map, drawn.truncate()).to_grid(), tile);
        }
    }
}
