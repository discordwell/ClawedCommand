//! The card between two acts. It passes by itself; a click, Space or Enter
//! passes it at once.

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::cinematic::{act_display_name, faction_accent_color, faction_hero_portrait};
use super::dialogue::PortraitHandles;
use super::kit;

/// Auto-advance timer for the act title card.
#[derive(Resource)]
pub struct ActTitleTimer(pub Timer);

impl Default for ActTitleTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(2.6, TimerMode::Once))
    }
}

/// Marker for the act title card root.
#[derive(Component)]
pub struct ActTitleRoot;

/// Marker for the act title text.
#[derive(Component)]
pub struct ActTitleText;

/// Marker for the act title portrait.
#[derive(Component)]
pub struct ActTitlePortrait;

pub fn spawn_act_title_card(mut commands: Commands) {
    commands.spawn((ActTitleRoot, kit::screen(Color::BLACK, 110))).with_child((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(22.0),
            ..default()
        },
        children![
            (
                ActTitlePortrait,
                ImageNode::default(),
                Node { width: Val::Px(150.0), height: Val::Px(150.0), ..default() },
            ),
            (
                ActTitleText,
                kit::label("", 40.0, kit::INK),
                TextLayout::new_with_justify(Justify::Center),
            ),
        ],
    ));
}

/// Update the act title card visibility and content.
pub fn update_act_title_card(
    time: Res<Time<Real>>,
    campaign: Res<CampaignState>,
    mut timer: ResMut<ActTitleTimer>,
    mut root: Query<(&mut Visibility, &mut BackgroundColor), With<ActTitleRoot>>,
    mut title: Query<(&mut Text, &mut TextColor), With<ActTitleText>>,
    mut portrait: Query<&mut ImageNode, With<ActTitlePortrait>>,
    asset_server: Res<AssetServer>,
    mut portraits: ResMut<PortraitHandles>,
) {
    let up = campaign.phase == CampaignPhase::ActTitleCard;
    let act = campaign.entering_act.unwrap_or(0);
    let accent = faction_accent_color(act);
    for (mut vis, mut back) in root.iter_mut() {
        kit::show(&mut vis, up);
        // Nearly black, with a breath of the act's colour.
        back.0 = Color::BLACK.mix(&accent, 0.012);
    }
    if !up {
        timer.0.reset();
        return;
    }
    timer.0.tick(time.delta());
    if let Ok((mut text, mut color)) = title.single_mut() {
        kit::put(&mut text, act_display_name(act));
        color.0 = accent.with_alpha((timer.0.elapsed_secs() / 0.6).min(1.0));
    }
    if let Ok(mut img) = portrait.single_mut() {
        let key = faction_hero_portrait(act);
        img.image = portraits
            .handles
            .entry(key.to_string())
            .or_insert_with(|| asset_server.load(format!("portraits/{key}.png")))
            .clone();
    }
}

/// Pass the card.
pub fn act_title_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    timer: Res<ActTitleTimer>,
    mut campaign: ResMut<CampaignState>,
) {
    if campaign.phase != CampaignPhase::ActTitleCard {
        return;
    }
    let skip = timer.0.elapsed_secs() > 0.15
        && (mouse.just_pressed(MouseButton::Left)
            || keys.any_just_pressed([KeyCode::Space, KeyCode::Enter]));
    if skip || timer.0.just_finished() {
        campaign.phase = CampaignPhase::Briefing;
    }
}
