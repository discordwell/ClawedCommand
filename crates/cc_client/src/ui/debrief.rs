//! The screen after a mission: won or lost, why, and one click to go on.

use bevy::prelude::*;

use cc_core::mission::{MissionCategory, ObjectiveCondition};
use cc_core::mutator::MissionMutator;
use cc_sim::campaign::air::Chatter;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, MissionResult};
use cc_sim::campaign::triggers::Facts;

use super::campaign_menu::AvailableMissions;
use super::cinematic::{act_display_name, faction_accent_color, faction_hero_portrait};
use super::dialogue::PortraitHandles;
use super::{kit, portraits};
use super::talk_log::{LogButton, LogPage};
use crate::moments;
use crate::mission_loader::{MissionRequest, PendingMissionRequest};

/// Debrief line when a mission fails and its RON gives no `failure_text`.
const DEFAULT_FAILURE_TEXT: &str = "The mission is lost. Regroup and try again.";

/// From then on Enter presses the main button. Before, it is the Enter of
/// somebody who was about to type an order.
const ENTER_SECS: f32 = 2.0;

/// How long the screen has been up, in seconds.
#[derive(Resource, Default)]
pub struct DebriefState {
    shown_for: f32,
}

/// Marker for debrief overlay root.
#[derive(Component)]
pub struct DebriefRoot;

#[derive(Component)]
pub struct DebriefCard;

/// What of the card moves when there is more than fits.
#[derive(Component)]
pub struct DebriefBody;

/// The texts of the card.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum DebriefLine {
    Title,
    Mission,
    Text,
    Goals,
    NextAct,
    NextName,
    NextText,
}

/// What people say at the end.
#[derive(Component)]
pub struct DebriefTalk;

/// What comes next, in a box of its own.
#[derive(Component)]
pub struct NextBox;

#[derive(Component)]
pub struct NextPortrait;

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
    let line = |line: DebriefLine, size: f32, color: Color| (line, kit::label("", size, color));
    let act = |action| DebriefButton { action };
    commands
        .spawn((DebriefRoot, kit::screen(Color::srgba(0.0, 0.0, 0.0, 0.6), 100)))
        .with_child((
            moments::poster_row(),
            children![
                moments::poster_place(),
                (
                    DebriefCard,
                    kit::card(620.0),
                    Children::spawn((
                        Spawn((DebriefBody, kit::scroll_body(), Children::spawn((
                        Spawn(line(DebriefLine::Title, 38.0, kit::GOLD)),
                        Spawn(line(DebriefLine::Mission, 15.0, kit::FAINT)),
                        Spawn(line(DebriefLine::Text, 17.0, kit::INK)),
                        Spawn((DebriefTalk, portraits::talk_column())),
                        Spawn(line(DebriefLine::Goals, 15.0, kit::INK)),
                        Spawn((
                            NextBox,
                            Node {
                                column_gap: Val::Px(12.0),
                                align_items: AlignItems::Center,
                                padding: UiRect::all(Val::Px(10.0)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(kit::BUTTON),
                            children![
                                (
                                    NextPortrait,
                                    ImageNode::default(),
                                    Node {
                                        width: Val::Px(64.0),
                                        height: Val::Px(64.0),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                ),
                                (
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(3.0),
                                        flex_shrink: 1.0,
                                        ..default()
                                    },
                                    children![
                                        line(DebriefLine::NextAct, 12.0, kit::ACCENT),
                                        line(DebriefLine::NextName, 18.0, kit::INK),
                                        line(DebriefLine::NextText, 14.0, kit::FAINT),
                                    ],
                                ),
                            ],
                        )),
                        )))),
                        // They stand below what moves, however much there is to read.
                        Spawn((
                            Node {
                                column_gap: Val::Px(12.0),
                                row_gap: Val::Px(10.0),
                                flex_wrap: FlexWrap::Wrap,
                                flex_shrink: 0.0,
                                ..default()
                            },
                            children![
                                kit::button(act(DebriefAction::NextMission), "NEXT MISSION", kit::MAIN),
                                kit::button(act(DebriefAction::Retry), "RETRY", kit::MAIN),
                                kit::button(act(DebriefAction::ReturnToMap), "MAP", kit::PLAIN),
                                kit::button(LogButton, "WHAT WAS SAID", kit::PLAIN),
                            ],
                        )),
                    )),
                ),
            ],
        ));
}

/// True if the current mission ends without a debrief screen (dream chain, and
/// one that goes straight on).
pub fn skips_debrief(campaign: &CampaignState) -> bool {
    campaign.current_mission.as_ref().is_some_and(|m| {
        m.straight_on || m.mutators.iter().any(|mu| {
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
        // The last mission of the story goes straight on to the title.
        _ if campaign.current_mission.as_ref().is_some_and(|m| m.straight_on) => MissionRequest::QuitToTitle,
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

/// Show the debrief and fill it in.
pub fn update_debrief(
    mut commands: Commands,
    (time, chatter): (Res<Time<Real>>, Res<Chatter>),
    facts: Facts,
    available: Res<AvailableMissions>,
    asset_server: Res<AssetServer>,
    mut faces: ResMut<PortraitHandles>,
    (talk, log): (Single<Entity, With<DebriefTalk>>, Option<Res<LogPage>>),
    mut campaign: ResMut<CampaignState>,
    mut debrief: ResMut<DebriefState>,
    mut root: Query<&mut Visibility, With<DebriefRoot>>,
    mut card: Query<&mut BorderColor, With<DebriefCard>>,
    mut lines: Query<(&DebriefLine, &mut Text, &mut TextColor, &mut Node), Without<DebriefButton>>,
    mut next_box: Query<
        &mut Node,
        (With<NextBox>, Without<DebriefLine>, Without<DebriefButton>, Without<NextPortrait>),
    >,
    mut portrait: Query<
        (&mut ImageNode, &mut Node),
        (With<NextPortrait>, Without<DebriefLine>, Without<DebriefButton>),
    >,
    mut buttons: Query<(&DebriefButton, &mut Node)>,
) {
    let up = campaign.phase == CampaignPhase::Debriefing && !skips_debrief(&campaign);
    // The log takes its place while it is open, also the poster's.
    for mut vis in root.iter_mut() {
        kit::show(&mut vis, up && !log.as_ref().is_some_and(|l| l.0));
    }
    if !up {
        debrief.shown_for = 0.0;
        return;
    }
    let first = debrief.shown_for == 0.0;
    debrief.shown_for += time.delta_secs().max(0.001);
    if !first {
        return;
    }
    campaign.record_mission_end();
    let Some(mission) = campaign.current_mission.clone() else {
        return;
    };
    let won = campaign.last_mission_result == Some(MissionResult::Victory);
    let next = campaign.route_after_end().filter(|_| won);
    let next = next.and_then(|id| available.missions.iter().find(|m| m.id == id));
    // What begins in the middle of things is not announced.
    let named = next.filter(|n| n.category != MissionCategory::Interlude);
    let new_act = next.is_some_and(|n| n.act != mission.act);
    let color = if won { kit::GOLD } else { kit::RED };
    for mut border in card.iter_mut() {
        border.set_all(color);
    }

    let goals = mission
        .objectives
        .iter()
        .filter(|o| won && !matches!(o.condition, ObjectiveCondition::HeroDied(_)))
        .map(|o| {
            let done = campaign.objective_status.iter().any(|s| s.id == o.id && s.completed);
            format!("[{}] {}", if done { "x" } else { " " }, o.description)
        });
    let goals = goals.collect::<Vec<_>>().join("\n");
    let seconds = facts.clock.tick / 10;
    let reason = campaign.last_failure_reason.as_deref();
    for (line, mut text, mut ink, mut node) in lines.iter_mut() {
        let says = match line {
            DebriefLine::Title => {
                ink.0 = color;
                match (won, new_act, mission.act) {
                    (false, ..) => "LOST".to_string(),
                    (true, true, act) if act > 0 => format!("ACT {act} COMPLETE"),
                    _ => "VICTORY".to_string(),
                }
            }
            DebriefLine::Mission => {
                let (name, beaten) = (&mission.name, campaign.enemy_kill_count);
                format!("{name}    {}:{:02}    {beaten} beaten", seconds / 60, seconds % 60)
            }
            DebriefLine::Text if won => {
                facts.pick(&mission.debrief_variants, &mission.debrief_text, &campaign).to_string()
            }
            DebriefLine::Text => {
                let advice = facts.pick(&mission.failure_variants, &mission.failure_text, &campaign);
                debrief_body(&mission, won, reason, advice)
            }
            DebriefLine::Goals => goals.clone(),
            DebriefLine::NextAct => named.map_or(String::new(), |n| {
                ink.0 = faction_accent_color(n.act);
                format!("NEXT: {}", act_display_name(n.act))
            }),
            DebriefLine::NextName => named.map_or(String::new(), |n| n.name.clone()),
            // The first sentence of the next briefing.
            DebriefLine::NextText => named.map_or(String::new(), |n| {
                let text = n.briefing_for(&*campaign);
                text.split_inclusive(['.', '!', '?']).next().unwrap_or_default().to_string()
            }),
        };
        node.display = if says.is_empty() { Display::None } else { Display::Flex };
        kit::put(&mut text, &says);
    }
    let lines = if won && *chatter != Chatter::None { std::mem::take(&mut campaign.end_card) } else { Vec::new() };
    portraits::show_talk(&mut commands.entity(*talk), &lines, &mut faces, &asset_server);
    for mut node in next_box.iter_mut() {
        node.display = if named.is_some() { Display::Flex } else { Display::None };
    }
    if let (Ok((mut image, _)), Some(next)) = (portrait.single_mut(), next) {
        let key = faction_hero_portrait(next.act);
        image.image = faces
            .handles
            .entry(key.to_string())
            .or_insert_with(|| asset_server.load(format!("portraits/{key}.png")))
            .clone();
    }
    for (button, mut node) in buttons.iter_mut() {
        let there = match button.action {
            DebriefAction::NextMission => next.is_some(),
            DebriefAction::Retry => !won,
            DebriefAction::ReturnToMap => true,
        };
        node.display = if there { Display::Flex } else { Display::None };
    }
}

/// The debrief body: victory prose, or the failure reason plus failure text.
pub fn debrief_body(
    mission: &cc_core::mission::MissionDefinition,
    is_victory: bool,
    failure_reason: Option<&str>,
    advice: &str,
) -> String {
    if is_victory {
        return mission.debrief_text.clone();
    }
    let text = if advice.is_empty() { DEFAULT_FAILURE_TEXT } else { advice };
    match failure_reason {
        Some(reason) if !reason.is_empty() => format!("{reason}\n\n{text}"),
        _ => text.to_string(),
    }
}

/// The buttons; Enter presses the main one.
pub fn debrief_interaction(
    keys: Res<ButtonInput<KeyCode>>,
    debrief: Res<DebriefState>,
    campaign: Res<CampaignState>,
    log: Option<Res<LogPage>>,
    mut requests: ResMut<PendingMissionRequest>,
    interactions: Query<(&DebriefButton, &Interaction), Changed<Interaction>>,
) {
    if campaign.phase != CampaignPhase::Debriefing || log.is_some_and(|l| l.0) {
        return;
    }
    let next = || match campaign.route_after_end() {
        Some(next) => MissionRequest::start_id(next),
        None => MissionRequest::QuitToWorldMap,
    };
    for (btn, interaction) in interactions.iter() {
        if *interaction != Interaction::Pressed {
            continue;
        }
        requests.set(match btn.action {
            DebriefAction::NextMission => next(),
            DebriefAction::Retry => MissionRequest::Restart,
            DebriefAction::ReturnToMap => MissionRequest::QuitToWorldMap,
        });
        return;
    }
    if debrief.shown_for > ENTER_SECS && keys.just_pressed(KeyCode::Enter) {
        requests.set(match campaign.last_mission_result {
            Some(MissionResult::Victory) => next(),
            _ => MissionRequest::Restart,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::mission::{MissionDefinition, NextMission};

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
        let body = debrief_body(&mission, false, Some("The convoy was lost."), &mission.failure_text);
        assert!(body.contains("The convoy was lost."));
        assert!(body.contains("You wake at your desk."));
        assert!(!body.contains("monkeys"), "victory prose must not show on failure");
        assert_eq!(debrief_body(&mission, true, None, ""), "The monkeys are defeated.");
    }
}
