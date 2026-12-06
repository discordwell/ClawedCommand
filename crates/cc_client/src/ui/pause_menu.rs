//! Pause menu (Esc while playing) and RTS HUD visibility by phase.

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::GameState;

use crate::dream_strait::StraitInputState;
use crate::input::InputMode;
use crate::mission_loader::{MissionRequest, PendingMissionRequest};
use crate::renderer::minimap::MinimapNode;

/// Whether the pause menu is open.
#[derive(Resource, Default)]
pub struct PauseMenuOpen(pub bool);

/// Marker for the pause menu root.
#[derive(Component)]
pub struct PauseMenuRoot;

/// A pause menu button.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum PauseButton {
    Resume,
    Restart,
    QuitToWorldMap,
    QuitToTitle,
}

const BUTTON_IDLE: Color = Color::srgba(0.12, 0.16, 0.22, 0.95);
const BUTTON_HOVER: Color = Color::srgba(0.18, 0.30, 0.36, 0.98);

pub fn spawn_pause_menu(mut commands: Commands) {
    commands
        .spawn((
            PauseMenuRoot,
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
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            Visibility::Hidden,
            ZIndex(140),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.96)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("PAUSED"),
                    TextColor(Color::srgb(0.92, 0.94, 0.96)),
                    TextFont {
                        font_size: 30.0,
                        ..default()
                    },
                    Node {
                        margin: UiRect::bottom(Val::Px(10.0)),
                        ..default()
                    },
                ));
                for (button, label) in [
                    (PauseButton::Resume, "RESUME"),
                    (PauseButton::Restart, "RESTART MISSION"),
                    (PauseButton::QuitToWorldMap, "QUIT TO WORLD MAP"),
                    (PauseButton::QuitToTitle, "QUIT TO TITLE"),
                ] {
                    panel
                        .spawn((
                            button,
                            Button,
                            Node {
                                width: Val::Px(240.0),
                                padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                                justify_content: JustifyContent::Center,
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(BUTTON_IDLE),
                        ))
                        .with_child((
                            Text::new(label),
                            TextColor(Color::srgb(0.9, 0.92, 0.95)),
                            TextFont {
                                font_size: 15.0,
                                ..default()
                            },
                        ));
                }
            });
        });
}

/// True while the player is actually playing: a mission in progress or a skirmish.
fn is_playing(campaign: &CampaignState) -> bool {
    match campaign.phase {
        CampaignPhase::InMission => true,
        CampaignPhase::Inactive => true,
        _ => false,
    }
}

/// Esc opens and closes the menu when it has nothing else to cancel (build
/// placement, attack-move, a Strait drone selection). F10 is the fog toggle.
pub fn pause_menu_toggle(
    keys: Res<ButtonInput<KeyCode>>,
    campaign: Res<CampaignState>,
    input_mode: Res<InputMode>,
    strait_input: Option<Res<StraitInputState>>,
    mut open: ResMut<PauseMenuOpen>,
    mut game_state: ResMut<GameState>,
) {
    if !is_playing(&campaign) {
        if open.0 {
            open.0 = false;
        }
        return;
    }
    let esc_is_free = *input_mode == InputMode::Normal
        && strait_input.is_none_or(|s| s.selected_drones.is_empty());
    if !(keys.just_pressed(KeyCode::Escape) && esc_is_free) {
        return;
    }
    open.0 = !open.0;
    set_paused(&mut game_state, open.0);
}

fn set_paused(game_state: &mut GameState, paused: bool) {
    match (*game_state, paused) {
        (GameState::Playing, true) => *game_state = GameState::Paused,
        (GameState::Paused, false) => *game_state = GameState::Playing,
        _ => {}
    }
}

/// Show the menu, hide QUIT TO WORLD MAP in a skirmish, and act on buttons.
pub fn update_pause_menu(
    campaign: Res<CampaignState>,
    mut open: ResMut<PauseMenuOpen>,
    mut game_state: ResMut<GameState>,
    mut requests: ResMut<PendingMissionRequest>,
    mut root_vis: Query<&mut Visibility, (With<PauseMenuRoot>, Without<PauseButton>)>,
    mut buttons: Query<
        (&PauseButton, Ref<Interaction>, &mut BackgroundColor, &mut Visibility),
        Without<PauseMenuRoot>,
    >,
) {
    let show = open.0 && is_playing(&campaign);
    for mut vis in root_vis.iter_mut() {
        *vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if !show {
        return;
    }

    let in_campaign = campaign.current_mission.is_some();
    let mut pressed = None;
    for (button, interaction, mut bg, mut vis) in buttons.iter_mut() {
        if *button == PauseButton::QuitToWorldMap {
            *vis = if in_campaign {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        bg.0 = if *interaction == Interaction::None {
            BUTTON_IDLE
        } else {
            BUTTON_HOVER
        };
        if *interaction == Interaction::Pressed && interaction.is_changed() {
            pressed = Some(*button);
        }
    }

    let Some(button) = pressed else {
        return;
    };
    open.0 = false;
    set_paused(&mut game_state, false);
    match button {
        PauseButton::Resume => {}
        PauseButton::Restart => requests.set(MissionRequest::Restart),
        PauseButton::QuitToWorldMap => requests.set(MissionRequest::QuitToWorldMap),
        PauseButton::QuitToTitle => requests.set(MissionRequest::QuitToTitle),
    }
}

/// The RTS HUD and minimap show only while playing (mission or skirmish).
/// Uses `Node::display`, so it composes with the dream's own `Visibility`
/// hiding instead of fighting it.
pub fn hud_visibility(
    campaign: Res<CampaignState>,
    mut hud: Query<
        &mut Node,
        Or<(
            With<super::resource_bar::ResourceBarRoot>,
            With<super::build_menu::BuildMenuRoot>,
            With<super::command_card::CommandCardRoot>,
            With<super::ability_bar::AbilityBarRoot>,
            With<super::unit_info::UnitInfoRoot>,
            With<super::building_info::BuildingInfoRoot>,
            With<MinimapNode>,
        )>,
    >,
    #[cfg(any(feature = "native", feature = "wasm-agent"))] mut agent_panel: Query<
        &mut Node,
        (With<super::agent_chat::AgentChatRoot>, Without<MinimapNode>, Without<super::resource_bar::ResourceBarRoot>, Without<super::build_menu::BuildMenuRoot>, Without<super::command_card::CommandCardRoot>, Without<super::ability_bar::AbilityBarRoot>, Without<super::unit_info::UnitInfoRoot>, Without<super::building_info::BuildingInfoRoot>),
    >,
) {
    let display = if is_playing(&campaign) {
        Display::Flex
    } else {
        Display::None
    };
    #[cfg(any(feature = "native", feature = "wasm-agent"))]
    for mut node in agent_panel.iter_mut() {
        if node.display != display {
            node.display = display;
        }
    }
    for mut node in hud.iter_mut() {
        if node.display != display {
            node.display = display;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with(phase: CampaignPhase) -> World {
        let mut world = World::new();
        world.insert_resource(CampaignState {
            phase,
            ..Default::default()
        });
        world.insert_resource(ButtonInput::<KeyCode>::default());
        world.insert_resource(InputMode::Normal);
        world.insert_resource(PauseMenuOpen::default());
        world.insert_resource(GameState::Playing);
        world
    }

    fn press(world: &mut World, key: KeyCode) {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
        keys.press(key);
    }

    #[test]
    fn escape_pauses_and_resumes_a_mission() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = world_with(CampaignPhase::InMission);
        press(&mut world, KeyCode::Escape);
        world.run_system_once(pause_menu_toggle).unwrap();
        assert!(world.resource::<PauseMenuOpen>().0);
        assert_eq!(*world.resource::<GameState>(), GameState::Paused);

        press(&mut world, KeyCode::Escape);
        world.run_system_once(pause_menu_toggle).unwrap();
        assert!(!world.resource::<PauseMenuOpen>().0);
        assert_eq!(*world.resource::<GameState>(), GameState::Playing);
    }

    #[test]
    fn escape_cancels_build_mode_before_pausing() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = world_with(CampaignPhase::InMission);
        world.insert_resource(InputMode::BuildPlacement {
            kind: cc_core::components::BuildingKind::TheBox,
        });
        press(&mut world, KeyCode::Escape);
        world.run_system_once(pause_menu_toggle).unwrap();
        assert!(!world.resource::<PauseMenuOpen>().0);
    }

    #[test]
    fn no_pause_on_briefing() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = world_with(CampaignPhase::Briefing);
        press(&mut world, KeyCode::Escape);
        world.run_system_once(pause_menu_toggle).unwrap();
        assert!(!world.resource::<PauseMenuOpen>().0);
    }
}
