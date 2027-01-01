//! Who is under the pointer. Clicks go by what the player sees: a unit is hit
//! anywhere on its figure, not only at its feet.

use bevy::prelude::*;

use cc_core::components::{Backdrop, Building, Dead, MoveTarget, Owner, Selected, UnitType};

use crate::renderer::building_gen::building_width;
use crate::renderer::selection::{Side, side_of};
use crate::LOCAL_PLAYER;
use crate::renderer::tweens::TweenState;
use crate::ui::kit::Fit;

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
/// An enemy that walks goes on while the hand aims at it: so much farther
/// around it a click still means it, when nothing else is there. Beside one
/// that stands, a click is a way past it. One's own are only ever picked by a
/// click, so they have that grace always.
const NEAR_MISS: f32 = 1.6;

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
        (Entity, &Transform, &Owner, Option<&TweenState>, &InheritedVisibility, Has<MoveTarget>),
        (With<UnitType>, Without<Dead>, Without<Backdrop>),
    >,
    buildings: Query<(Entity, &Transform, &Owner, &Building), Without<Dead>>,
    picked: Query<&Owner, (With<Selected>, With<UnitType>)>,
    fit: Option<Res<Fit>>,
    mut hovered: ResMut<Hovered>,
) {
    // A finger is broad. While it has somebody to send it means an enemy before
    // one's own beside him, and the ground before one's own near by.
    let sends = fit.is_some_and(|f| f.fingers) && picked.iter().any(|o| o.player_id == LOCAL_PLAYER);
    let (camera, view) = *camera_q;
    let point = window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world_2d(view, cursor).ok());
    let mut best: Option<(f32, Target)> = None;
    let mut offer = |how_far: f32, target: Target| {
        let within = if target.side == Side::Enemy && sends && target.is_unit { 0.0 } else { 1.0 };
        if how_far < within && best.is_none_or(|(b, _)| how_far < b) {
            best = Some((how_far, target));
        }
    };
    if let Some(point) = point {
        for (entity, at, owner, tween, visible, walks) in units.iter() {
            let Some(tween) = tween.filter(|_| visible.get()) else {
                continue;
            };
            let middle = at.translation.truncate() + Vec2::Y * body_height(tween);
            let half = Vec2::new(0.6, 0.75) * tween.size + GRACE;
            let target = Target { entity, side: side_of(owner), is_unit: true };
            let how_far = oval(point, middle, half);
            if sends {
                let enemy = target.side == Side::Enemy;
                offer(if enemy { how_far / NEAR_MISS - 1.0 } else { how_far }, target);
                continue;
            }
            offer(how_far, target);
            let meant = walks && target.side == Side::Enemy || target.side == Side::Mine;
            if meant && (1.0..NEAR_MISS).contains(&how_far) {
                // Behind everything that is hit squarely.
                offer(0.99 + how_far / 1000.0, target);
            }
        }
        for (entity, at, owner, building) in buildings.iter() {
            let half = Vec2::new(0.5, 0.45) * building_width(building.kind);
            let target = Target { entity, side: side_of(owner), is_unit: false };
            // A unit in front of a building wins, its middle is nearer; but not
            // over the heart of a house of one's own, where its people stand about.
            let how_far = oval(point, at.translation.truncate(), half);
            offer(if target.side == Side::Mine { how_far * 0.75 } else { how_far + 0.05 }, target);
        }
    }
    hovered.set_if_neq(Hovered(best.map(|(_, target)| target)));
}
