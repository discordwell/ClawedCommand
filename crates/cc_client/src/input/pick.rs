//! Who is under the pointer. Clicks go by what the player sees: a unit is hit
//! anywhere on its figure, not only at its feet.

use bevy::prelude::*;

use cc_core::components::{Backdrop, Building, Dead, MoveTarget, Owner, Selected, UnitType};
use cc_sim::campaign::state::CampaignState;

use crate::renderer::building_gen::building_width;
use crate::renderer::selection::{Side, side_of};
use crate::LOCAL_PLAYER;
use crate::renderer::tweens::TweenState;
use crate::ui::kit::Fit;

/// The unit or building under the pointer this frame.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hovered(pub Option<Target>);

/// The player's own unit under the pointer, also where an enemy is nearer to it:
/// a click that picks somebody means one's own.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnHovered(pub Option<Target>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub entity: Entity,
    pub side: Side,
    pub is_unit: bool,
}

/// A few pixels of grace around a figure.
const GRACE: f32 = 5.0;
/// Half of what a finger hits without looking, in pixels of the window.
const FINGERTIP: f32 = 20.0;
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
pub fn oval(point: Vec2, middle: Vec2, half: Vec2) -> f32 {
    ((point - middle) / half).length()
}

pub fn find_hovered(
    window: Single<&Window>,
    camera_q: Single<(&Camera, &GlobalTransform, Option<&Projection>), With<Camera2d>>,
    units: Query<
        (Entity, &Transform, &Owner, Option<&TweenState>, &InheritedVisibility, Has<MoveTarget>),
        (With<UnitType>, Without<Dead>, Without<Backdrop>),
    >,
    buildings: Query<(Entity, &Transform, &Owner, &Building), Without<Dead>>,
    picked: Query<&Owner, (With<Selected>, With<UnitType>)>,
    fit: Option<Res<Fit>>,
    campaign: Res<CampaignState>,
    (mut hovered, mut own): (ResMut<Hovered>, ResMut<OwnHovered>),
) {
    let mut mine: Option<(f32, Target)> = None;
    // In a skirmish and where the mission lets one build.
    let base = campaign.current_mission.as_ref().is_none_or(|m| !m.builds.is_empty());
    // A finger is broad. While it has somebody to send it means an enemy before
    // one's own beside him, and the ground before one's own near by.
    let fingers = fit.is_some_and(|f| f.fingers);
    let sends = fingers && picked.iter().any(|o| o.player_id == LOCAL_PLAYER);
    let (camera, view, lens) = *camera_q;
    // From far away a figure is smaller than the finger.
    let least = match lens {
        Some(Projection::Orthographic(lens)) if fingers => FINGERTIP * lens.scale,
        _ => 0.0,
    };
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
            let target = Target { entity, side: side_of(owner), is_unit: true };
            let half = Vec2::new(0.6, 0.75) * tween.size + GRACE;
            let half = if sends && target.side == Side::Mine { half } else { half.max(Vec2::splat(least)) };
            let how_far = oval(point, middle, half);
            if target.side == Side::Mine && how_far < 1.0 && mine.is_none_or(|(b, _)| how_far < b) {
                mine = Some((how_far, target));
            }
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
            // A unit in front of a building wins, its middle is nearer. In a base
            // not over the heart of a house of one's own, where its people stand
            // about; where nobody builds it always does.
            let how_far = oval(point, at.translation.truncate(), half);
            let rank = match (target.side, base) {
                (Side::Mine, true) => how_far * 0.5,
                (Side::Mine, false) if how_far < 1.0 => 0.95,
                _ => how_far + 0.05,
            };
            offer(rank, target);
        }
    }
    hovered.set_if_neq(Hovered(best.map(|(_, target)| target)));
    own.set_if_neq(OwnHovered(mine.map(|(_, target)| target)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::who::Who;
    use bevy::camera::{CameraProjection, RenderTargetInfo};
    use cc_core::components::{BuildingKind, UnitKind};
    use cc_core::hero::HeroId;
    use cc_core::mission::MissionDefinition;
    use cc_sim::campaign::state::CampaignPhase;

    /// Regression: at the last choice of the campaign Kelpie stands right before
    /// the machine. A click on Kelpie picked the machine, and the way to the
    /// wall or to the rock did nothing.
    #[test]
    fn who_stands_before_a_house_is_picked_where_nobody_builds() {
        let missions = [
            (include_str!("../../../../assets/campaign/act5_m4_threshold.ron"), true),
            // Workers stand about there, and the house is wanted.
            (include_str!("../../../../assets/campaign/act4_m14_junkyard_fort.ron"), false),
        ];
        for (text, unit_wins) in missions {
            let mut app = App::new();
            app.init_resource::<Hovered>()
                .init_resource::<OwnHovered>()
                .init_resource::<CampaignState>().add_systems(Update, find_hovered);
            let mission: MissionDefinition = ron::from_str(text).expect("a mission");
            let mut campaign = app.world_mut().resource_mut::<CampaignState>();
            campaign.load_mission(mission);
            campaign.phase = CampaignPhase::InMission;
            let mut window = Window::default();
            window.resolution.set(800.0, 600.0);
            window.set_cursor_position(Some(Vec2::new(400.0, 300.0)));
            app.world_mut().spawn(window);
            let mut lens = OrthographicProjection::default_2d();
            lens.update(800.0, 600.0);
            let mut camera = Camera::default();
            camera.computed.target_info =
                Some(RenderTargetInfo { physical_size: UVec2::new(800, 600), scale_factor: 1.0 });
            camera.computed.clip_from_view = lens.get_clip_from_view();
            app.world_mut().spawn((Camera2d, camera, GlobalTransform::default()));
            let mine = Owner { player_id: LOCAL_PLAYER };
            app.world_mut().spawn((Building { kind: BuildingKind::SunkenServer }, mine, Transform::default()));
            // The pointer is on the chest, a little off the middle.
            let tween = TweenState::new(Who::Hero(HeroId::Kelpie));
            let feet = Transform::from_xyz(8.0, 6.0 - body_height(&tween), 0.0);
            app.world_mut().spawn((UnitType { kind: UnitKind::Chonk }, mine, feet, tween, InheritedVisibility::VISIBLE));
            app.update();
            let hovered = app.world().resource::<Hovered>().0.expect("somebody");
            assert_eq!(hovered.is_unit, unit_wins);
        }
    }
}
