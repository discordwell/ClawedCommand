//! A scene in the middle of a fight looks like one: two black bars, no panels,
//! because nobody takes orders while it lasts.

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState, Talk};

use super::kit;
use crate::explore::ExploreState;

/// Whether such a scene is up.
#[derive(Resource, Default, PartialEq)]
pub struct InScene(pub bool);

/// How much of the window each bar takes.
const SHARE: f32 = 8.0;
/// Seconds until the bars stand.
const DRAWN_SECS: f32 = 0.35;

#[derive(Component)]
pub struct Bar;

#[derive(Component)]
pub struct NextHint;

pub fn spawn_letterbox(mut commands: Commands) {
    for top in [true, false] {
        let mut node = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            height: Val::Percent(0.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexEnd,
            padding: UiRect::horizontal(Val::Px(24.0)),
            overflow: Overflow::clip(),
            ..default()
        };
        if top {
            node.top = Val::Px(0.0);
        } else {
            node.bottom = Val::Px(0.0);
        }
        let mut bar = commands.spawn((Bar, node, BackgroundColor(Color::BLACK), ZIndex(38)));
        if !top {
            bar.with_child((NextHint, kit::label("Space: next", 14.0, kit::FAINT)));
        }
    }
}

pub fn draw_letterbox(
    time: Res<Time<Real>>,
    talk: Res<Talk>,
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    mut scene: ResMut<InScene>,
    mut bars: Query<&mut Node, With<Bar>>,
    mut hint: Query<&mut Text, With<NextHint>>,
    mut drawn: Local<f32>,
) {
    let asked = explore.as_ref().is_some_and(|e| e.choice.is_some());
    let on = talk.holds
        && campaign.phase == CampaignPhase::InMission
        && !explore.is_some_and(|e| e.is_scene);
    scene.set_if_neq(InScene(on));
    let step = time.delta_secs() / DRAWN_SECS;
    let now = (*drawn + if on { step } else { -step }).clamp(0.0, 1.0);
    if now != *drawn {
        *drawn = now;
        for mut node in &mut bars {
            node.height = Val::Percent(SHARE * now);
        }
    }
    for mut text in &mut hint {
        let finger = kit::by_finger();
        kit::put(&mut text, if asked { "" } else if finger { "Tap: next" } else { "Space: next" });
    }
}
