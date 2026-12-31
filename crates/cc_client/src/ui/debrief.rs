use bevy::prelude::*;

use cc_core::mission::NextMission;
use cc_core::mutator::MissionMutator;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, MissionResult};

use crate::mission_loader::{MissionRequest, PendingMissionRequest};

/// Debrief line when a mission fails and its RON gives no `failure_text`.
const DEFAULT_FAILURE_TEXT: &str = "The mission is lost. Regroup and try again.";

const TYPEWRITER_SPEED: f32 = 40.0;

/// Debrief typewriter + UI state.
#[derive(Resource)]
pub struct DebriefState {
    pub chars_revealed: usize,
    pub char_timer: f32,
    pub active: bool,
    pub full_text: String,
}

impl Default for DebriefState {
    fn default() -> Self {
        Self {
            chars_revealed: 0,
            char_timer: 0.0,
            active: false,
            full_text: String::new(),
        }
    }
}

/// Marker for debrief overlay root.
#[derive(Component)]
pub struct DebriefRoot;

/// Marker for the VICTORY/DEFEAT title text.
#[derive(Component)]
pub struct DebriefTitle;

/// Marker for the mission name subtitle.
#[derive(Component)]
pub struct DebriefSubtitle;

/// Marker for the debrief body text (typewriter).
#[derive(Component)]
pub struct DebriefText;

/// Marker for objective checklist rows.
#[derive(Component)]
pub struct ObjectiveRow {
    pub index: usize,
}

/// Marker for debrief buttons.
#[derive(Component)]
pub struct DebriefButton {
    pub action: DebriefAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebriefAction {
    NextMission,
    Retry,
    ReturnToMap,
}

pub fn spawn_debrief(mut commands: Commands) {
    commands
        .spawn((
            DebriefRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
            Visibility::Hidden,
            // Render on top of game
            ZIndex(100),
        ))
        .with_children(|parent| {
            // Central panel
            parent
                .spawn(Node {
                    width: Val::Px(600.0),
                    padding: UiRect::all(Val::Px(32.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                })
                .with_children(|panel| {
                    // Title: VICTORY / MISSION FAILED
                    panel.spawn((
                        DebriefTitle,
                        Text::new(""),
                        TextColor(Color::srgb(1.0, 0.84, 0.0)),
                        TextFont {
                            font_size: 42.0,
                            ..default()
                        },
                    ));

                    // Mission name subtitle
                    panel.spawn((
                        DebriefSubtitle,
                        Text::new(""),
                        TextColor(Color::srgb(0.7, 0.7, 0.7)),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                    ));

                    // Debrief text (typewriter)
                    panel.spawn((
                        DebriefText,
                        Text::new(""),
                        TextColor(Color::srgb(0.9, 0.9, 0.9)),
                        TextFont {
                            font_size: 14.0,
                            ..default()
                        },
                        Node {
                            margin: UiRect::top(Val::Px(8.0)),
                            ..default()
                        },
                    ));

                    // Objective checklist area (will be populated dynamically)
                    // We use marker components on the text children

                    // Button row
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(16.0),
                            margin: UiRect::top(Val::Px(20.0)),
                            ..default()
                        })
                        .with_children(|row| {
                            for (label, action) in [
                                ("NEXT MISSION", DebriefAction::NextMission),
                                ("RETRY", DebriefAction::Retry),
                                ("RETURN TO MAP", DebriefAction::ReturnToMap),
                            ] {
                                row.spawn((
                                    DebriefButton { action },
                                    Button,
                                    Node {
                                        padding: UiRect::axes(Val::Px(20.0), Val::Px(10.0)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.2, 0.2, 0.3, 0.9)),
                                ))
                                .with_child((
                                    Text::new(label),
                                    TextColor(Color::srgb(0.9, 0.9, 0.9)),
                                    TextFont {
                                        font_size: 14.0,
                                        ..default()
                                    },
                                ));
                            }
                        });
                });
        });
}

/// True if the current mission ends without a debrief screen (dream chain).
pub fn skips_debrief(campaign: &CampaignState) -> bool {
    campaign.current_mission.as_ref().is_some_and(|m| {
        m.mutators.iter().any(|mu| {
            matches!(
                mu,
                MissionMutator::DreamSequence {
                    skip_debrief: true,
                    ..
                }
            )
        })
    })
}

/// The request a skipped debrief makes: on victory the next mission (or the
/// world map at the end of a chain); on failure the failure route, else a
/// retry of the same mission.
pub fn auto_advance_request(campaign: &CampaignState) -> MissionRequest {
    match (campaign.last_mission_result, campaign.route_after_end()) {
        (_, Some(next)) => MissionRequest::start_id(next),
        (Some(MissionResult::Failure), None) => MissionRequest::Restart,
        _ => MissionRequest::QuitToWorldMap,
    }
}

/// Dream sequence auto-skip: go straight on without showing the debrief UI.
pub fn dream_debrief_auto_skip(
    mut campaign: ResMut<CampaignState>,
    mut requests: ResMut<PendingMissionRequest>,
) {
    if campaign.phase != CampaignPhase::Debriefing || !skips_debrief(&campaign) {
        return;
    }
    if requests.0.is_some() {
        return; // already advancing
    }
    campaign.record_mission_end();
    requests.set(auto_advance_request(&campaign));
}

/// Update debrief visibility and content.
pub fn update_debrief(
    mut campaign: ResMut<CampaignState>,
    mut debrief_state: ResMut<DebriefState>,
    mut root_vis: Query<&mut Visibility, (With<DebriefRoot>, Without<DebriefTitle>)>,
    mut title_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<DebriefTitle>,
            Without<DebriefRoot>,
            Without<DebriefSubtitle>,
            Without<DebriefText>,
        ),
    >,
    mut subtitle_q: Query<
        &mut Text,
        (
            With<DebriefSubtitle>,
            Without<DebriefRoot>,
            Without<DebriefTitle>,
            Without<DebriefText>,
        ),
    >,
    mut next_btn_q: Query<
        (&DebriefButton, &mut Visibility),
        (Without<DebriefRoot>, Without<DebriefTitle>),
    >,
) {
    let show = campaign.phase == CampaignPhase::Debriefing && !skips_debrief(&campaign);

    for mut vis in root_vis.iter_mut() {
        *vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    if !show {
        if debrief_state.active {
            debrief_state.active = false;
            debrief_state.chars_revealed = 0;
            debrief_state.char_timer = 0.0;
        }
        return;
    }

    let is_victory = campaign.last_mission_result == Some(MissionResult::Victory);

    // Initialize typewriter on first frame
    if !debrief_state.active {
        campaign.record_mission_end();
        debrief_state.full_text = campaign
            .current_mission
            .as_ref()
            .map(|mission| debrief_body(mission, is_victory, campaign.last_failure_reason.as_deref()))
            .unwrap_or_default();
        debrief_state.chars_revealed = 0;
        debrief_state.char_timer = 0.0;
        debrief_state.active = true;
    }

    // Title
    if let Ok((mut text, mut color)) = title_q.single_mut() {
        if is_victory {
            text.0 = "VICTORY".to_string();
            color.0 = Color::srgb(1.0, 0.84, 0.0);
        } else {
            text.0 = "MISSION FAILED".to_string();
            color.0 = Color::srgb(1.0, 0.23, 0.23);
        }
    }

    // Subtitle — mission name
    if let Ok(mut text) = subtitle_q.single_mut() {
        if let Some(mission) = &campaign.current_mission {
            text.0 = mission.name.clone();
        }
    }

    // Show/hide Next Mission button based on victory + next exists
    let has_next = campaign
        .current_mission
        .as_ref()
        .is_some_and(|m| !matches!(m.next_mission, NextMission::None));

    for (btn, mut vis) in next_btn_q.iter_mut() {
        match btn.action {
            DebriefAction::NextMission => {
                *vis = if is_victory && has_next {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            DebriefAction::Retry => {
                *vis = if !is_victory {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            DebriefAction::ReturnToMap => {
                // Always visible
            }
        }
    }
}

/// The debrief body: victory prose, or the failure reason plus failure text.
pub fn debrief_body(
    mission: &cc_core::mission::MissionDefinition,
    is_victory: bool,
    failure_reason: Option<&str>,
) -> String {
    if is_victory {
        return mission.debrief_text.clone();
    }
    let text = if mission.failure_text.is_empty() {
        DEFAULT_FAILURE_TEXT
    } else {
        mission.failure_text.as_str()
    };
    match failure_reason {
        Some(reason) if !reason.is_empty() => format!("{reason}\n\n{text}"),
        _ => text.to_string(),
    }
}

/// Typewriter effect for debrief text.
pub fn debrief_typewriter(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    mut state: ResMut<DebriefState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut text_q: Query<
        &mut Text,
        (
            With<DebriefText>,
            Without<DebriefTitle>,
            Without<DebriefSubtitle>,
        ),
    >,
) {
    if campaign.phase != CampaignPhase::Debriefing || !state.active {
        return;
    }

    let total_chars = state.full_text.chars().count();

    // Space to skip typewriter
    if keys.just_pressed(KeyCode::Space) && state.chars_revealed < total_chars {
        state.chars_revealed = total_chars;
    }

    if state.chars_revealed < total_chars {
        state.char_timer += time.delta_secs();
        let chars_to_add = (state.char_timer * TYPEWRITER_SPEED) as usize;
        if chars_to_add > 0 {
            state.chars_revealed = (state.chars_revealed + chars_to_add).min(total_chars);
            state.char_timer = 0.0;
        }
    }

    if let Ok(mut text) = text_q.single_mut() {
        // Build objectives section
        let mut display = String::new();

        // Debrief text (typewriter)
        let visible: String = state.full_text.chars().take(state.chars_revealed).collect();
        display.push_str(&visible);

        // Objectives (show immediately, below text)
        if state.chars_revealed >= total_chars {
            if let Some(mission) = &campaign.current_mission {
                display.push_str("\n\nOBJECTIVES\n");
                for (i, obj) in mission.objectives.iter().enumerate() {
                    let status = campaign.objective_status.get(i);
                    let icon = if status.is_some_and(|s| s.completed) {
                        "[OK]"
                    } else {
                        "[  ]"
                    };
                    let primary = if obj.primary { "" } else { " (optional)" };
                    display.push_str(&format!("{} {}{}\n", icon, obj.description, primary));
                }
            }
        }

        text.0 = display;
    }
}

/// Handle debrief button interactions.
pub fn debrief_interaction(
    campaign: Res<CampaignState>,
    mut requests: ResMut<PendingMissionRequest>,
    interactions: Query<(&DebriefButton, &Interaction), Changed<Interaction>>,
) {
    if campaign.phase != CampaignPhase::Debriefing {
        return;
    }
    for (btn, interaction) in interactions.iter() {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let request = match btn.action {
            DebriefAction::NextMission => match campaign.route_after_end() {
                Some(next) => MissionRequest::start_id(next),
                None => MissionRequest::QuitToWorldMap,
            },
            DebriefAction::Retry => MissionRequest::Restart,
            DebriefAction::ReturnToMap => MissionRequest::QuitToWorldMap,
        };
        requests.set(request);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::mission::MissionDefinition;

    fn ended(result: MissionResult, next_on_failure: Option<NextMission>) -> CampaignState {
        let mut campaign = CampaignState::default();
        campaign.load_mission(MissionDefinition {
            id: "dream_strait".into(),
            next_mission: NextMission::Fixed("act4_m14_junkyard_fort".into()),
            next_on_failure,
            ..Default::default()
        });
        campaign.phase = CampaignPhase::InMission;
        campaign.end_mission(result, Some("The convoy was lost.".into()));
        campaign
    }

    fn started_id(request: MissionRequest) -> Option<String> {
        match request {
            MissionRequest::Start {
                source: crate::mission_loader::MissionSource::Id(id),
                ..
            } => Some(id),
            _ => None,
        }
    }

    #[test]
    fn skipped_debrief_follows_failure_route() {
        let campaign = ended(
            MissionResult::Failure,
            Some(NextMission::Fixed("dream_office".into())),
        );
        assert_eq!(
            started_id(auto_advance_request(&campaign)).as_deref(),
            Some("dream_office")
        );
        assert_eq!(campaign.persistent.counter("dream_strait.failures"), 1);
    }

    #[test]
    fn skipped_debrief_retries_without_failure_route() {
        let campaign = ended(MissionResult::Failure, None);
        assert!(matches!(
            auto_advance_request(&campaign),
            MissionRequest::Restart
        ));
    }

    #[test]
    fn skipped_debrief_advances_on_victory() {
        let campaign = ended(
            MissionResult::Victory,
            Some(NextMission::Fixed("dream_office".into())),
        );
        assert_eq!(
            started_id(auto_advance_request(&campaign)).as_deref(),
            Some("act4_m14_junkyard_fort")
        );
    }

    #[test]
    fn failure_debrief_shows_reason_and_failure_text() {
        let mission = MissionDefinition {
            debrief_text: "The monkeys are defeated.".into(),
            failure_text: "You wake at your desk.".into(),
            ..Default::default()
        };
        let body = debrief_body(&mission, false, Some("The convoy was lost."));
        assert!(body.contains("The convoy was lost."));
        assert!(body.contains("You wake at your desk."));
        assert!(!body.contains("monkeys"), "victory prose must not show on failure");
        assert_eq!(debrief_body(&mission, true, None), "The monkeys are defeated.");
    }
}
