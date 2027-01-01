//! Says once in a mission that two fingers move the map, when the goal lies out
//! of view. Who has done it is not told again.

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::campaign_save::{read_setting, write_setting};
use super::goals::GoalLine;
use super::kit;

const STORED_AS: &str = "two_fingers";
/// The goal is out of view so long before it is said, and then it stays.
const AFTER_SECS: f32 = 6.0;
const STAYS_SECS: f32 = 9.0;

#[derive(Component)]
pub struct Tip;

pub fn spawn_tip(mut commands: Commands) {
    commands.spawn((kit::strip(43), Visibility::Hidden, Tip)).with_child((
        Node {
            padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(kit::PANEL),
        children![kit::label("Two fingers move the map and zoom.", 14.0, kit::GOLD)],
    ));
}

#[derive(Default)]
pub struct Told {
    /// Known from an earlier visit, once that has been looked up.
    knows: Option<bool>,
    mission: u64,
    waited: f32,
    shown: f32,
}

pub fn tell_of_two_fingers(
    time: Res<Time<Real>>,
    fit: Res<kit::Fit>,
    goal: Res<GoalLine>,
    campaign: Res<CampaignState>,
    scene: Res<super::letterbox::InScene>,
    mut tip: Single<(&mut Visibility, &mut Node), With<Tip>>,
    mut told: Local<Told>,
) {
    if !fit.fingers {
        return;
    }
    let knows = *told.knows.get_or_insert_with(|| read_setting(STORED_AS).is_some());
    if !knows && kit::two_fingers_used() {
        told.knows = Some(true);
        if let Err(e) = write_setting(STORED_AS, "used") {
            warn!("not kept that two fingers are known: {e}");
        }
    }
    if told.mission != campaign.mission_generation {
        *told = Told { knows: told.knows, mission: campaign.mission_generation, ..default() };
    }
    let plays = campaign.phase == CampaignPhase::InMission && !scene.0;
    // One thing at a time: the very first goal is a lesson of its own.
    let first_lesson = campaign.completed_missions.is_empty() && campaign.guide_step == 0;
    if plays && !first_lesson && goal.off_screen && told.shown == 0.0 {
        told.waited += time.delta_secs();
    }
    let on = plays && told.knows == Some(false) && told.waited > AFTER_SECS && told.shown < STAYS_SECS;
    if on {
        told.shown += time.delta_secs();
    }
    let (ref mut vis, ref mut node) = *tip;
    kit::show(vis, on);
    // Over the small map, or held sideways over the row of the units.
    let bottom = Val::Px(if fit.low { 76.0 } else if fit.narrow { 360.0 } else { 200.0 });
    if node.bottom != bottom {
        node.bottom = bottom;
    }
}
