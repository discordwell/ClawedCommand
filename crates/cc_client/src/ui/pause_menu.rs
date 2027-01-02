//! Pause menu (Esc while playing) and RTS HUD visibility by phase.

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::GameState;

use crate::dream_strait::{ClickMode, StraitInput};
use crate::input::InputMode;
use crate::mission_loader::{MissionRequest, PendingMissionRequest};
use crate::renderer::minimap::MinimapNode;

/// Whether the pause menu is open.
#[derive(Resource, Default)]
pub struct PauseMenuOpen(pub bool);

/// Marker for the pause menu root.
#[derive(Component)]
pub struct PauseMenuRoot;

/// HUD systems that turn keys and clicks into orders (command card, ability
/// bar, agent quick commands, construct mode). They run only
/// while the menu is closed, and after the menu has taken its own click.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameHotkeys;

/// The button that opens the menu, for who has no Esc.
#[derive(Component)]
pub struct MenuButton;

/// What fingers do, for who has no keys to look up.
const FINGERS: [&str; 5] = [
    "Tap one of yours: pick it",
    "Tap twice: all of its kind",
    "Tap anywhere else: go there",
    "Drag: pick who is in the box",
    "Two fingers: move the map, zoom",
];

/// What the menu stands on.
#[derive(Component)]
struct PausePanel;

/// In a low window the volume stands beside the buttons and not under them.
fn fold_pause_menu(fit: Res<super::kit::Fit>, mut panel: Query<&mut Node, With<PausePanel>>) {
    if fit.is_changed() {
        for mut node in &mut panel {
            node.flex_direction = if fit.low { FlexDirection::Row } else { FlexDirection::Column };
            node.padding = UiRect::all(Val::Px(if fit.low { 18.0 } else { 28.0 }));
        }
    }
}

/// A pause menu button.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum PauseButton {
    Resume,
    Restart,
    Log,
    /// The page's dialog with the line to copy. It stands over the menu.
    Claude,
    QuitToWorldMap,
    QuitToTitle,
}

const BUTTON_IDLE: Color = Color::srgba(0.12, 0.16, 0.22, 0.95);
const BUTTON_HOVER: Color = Color::srgba(0.18, 0.30, 0.36, 0.98);

pub fn spawn_pause_menu(mut commands: Commands) {
    let bar = || {
        let node = Node { width: Val::Px(5.0), height: Val::Px(18.0), ..default() };
        (node, BackgroundColor(super::kit::INK))
    };
    commands.spawn((
        MenuButton,
        Button,
        super::kit::PLAIN,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(8.0),
            top: Val::Px(6.0),
            width: Val::Px(super::kit::FINGER),
            height: Val::Px(super::kit::FINGER),
            column_gap: Val::Px(6.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(super::kit::BUTTON),
        Visibility::Hidden,
        ZIndex(46),
        children![bar(), bar()],
    ));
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
            // The backdrop takes the pointer: HUD buttons under it get no
            // press, including the one under a menu button's click.
            bevy::ui::FocusPolicy::Block,
            Visibility::Hidden,
            ZIndex(140),
        ))
        .with_children(|root| {
            let column = Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                align_items: AlignItems::Center,
                ..default()
            };
            root.spawn((
                PausePanel,
                Node {
                    column_gap: Val::Px(28.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..column.clone()
                },
                BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.96)),
            ))
            .with_children(|panel| {
                panel.spawn(column).with_children(|panel| {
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
                        (PauseButton::Log, "WHAT WAS SAID"),
                        (PauseButton::Claude, "LET YOUR CLAUDE COMMAND"),
                        (PauseButton::Restart, "RESTART MISSION"),
                        (PauseButton::QuitToWorldMap, "QUIT TO WORLD MAP"),
                        (PauseButton::QuitToTitle, "QUIT TO TITLE"),
                    ] {
                        // Natively Claude comes with `--mcp`.
                        if button == PauseButton::Claude && cfg!(not(target_arch = "wasm32")) {
                            continue;
                        }
                        panel
                            .spawn((
                                button,
                                Button,
                                Node {
                                    width: Val::Px(250.0),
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
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(4.0),
                        margin: UiRect::top(Val::Px(12.0)),
                        ..default()
                    })
                    .with_children(|side| {
                        crate::audio::volume::spawn_controls(side);
                        super::chatter::spawn_row(side);
                        for line in FINGERS {
                            side.spawn((
                                super::kit::FingersOnly,
                                super::kit::label(line, 13.0, super::kit::FAINT),
                                Node { display: Display::None, ..default() },
                            ));
                        }
                    });
            });
        });
}

/// The pause menu's systems, as the native client schedules them.
///
/// The Esc toggle runs in PreUpdate, right after Bevy reads the keyboard, so
/// it acts before every game input reader (the Strait's input runs in
/// PreUpdate too, the RTS input chain in Update) and the Esc it consumes
/// reaches none of them. Game input that runs in Update orders itself after
/// `update_pause_menu`, which consumes the click on a menu button.
pub fn register_pause_systems(app: &mut App) {
    app.add_systems(
        PreUpdate,
        pause_menu_toggle.after(bevy::input::InputSystems).run_if(crate::watch::nobody_watches),
    )
    .add_systems(Update, ((press_menu_button, update_pause_menu).chain(), hud_visibility, fold_pause_menu.run_if(resource_exists::<super::kit::Fit>)))
    .configure_sets(
        Update,
        GameHotkeys
            .run_if(pause_menu_closed)
            .after(update_pause_menu),
    );
}

/// True while the player is actually playing: a mission in progress or a skirmish.
pub fn is_playing(campaign: &CampaignState) -> bool {
    match campaign.phase {
        CampaignPhase::InMission => true,
        CampaignPhase::Inactive => true,
        _ => false,
    }
}

/// Esc opens and closes the menu when it has nothing else to cancel (build
/// placement, attack-move, a Strait drone selection or targeting mode). F10
/// is the fog toggle.
/// Runs before the game's input systems and consumes the Esc it acts on, so
/// that press does not also deselect or cancel anything.
pub fn pause_menu_toggle(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    campaign: Res<CampaignState>,
    input_mode: Res<InputMode>,
    strait_input: Option<Res<StraitInput>>,
    mut open: ResMut<PauseMenuOpen>,
    mut game_state: ResMut<GameState>,
) {
    if !is_playing(&campaign) {
        if open.0 {
            open.0 = false;
        }
        return;
    }
    // An open menu always takes the Esc that closes it.
    let esc_is_free = open.0
        || *input_mode == InputMode::Normal
            && strait_input
                .is_none_or(|s| s.selected.is_empty() && s.mode == ClickMode::Select);
    if !(keys.just_pressed(KeyCode::Escape) && esc_is_free) {
        return;
    }
    keys.clear_just_pressed(KeyCode::Escape);
    open.0 = !open.0;
    set_paused(&mut game_state, open.0);
}

/// Run condition: game input (hotkeys, mouse orders) is live only while the
/// pause menu is closed and no screen covers the map. Without the second, the
/// click that closes a briefing took the selection from the army behind it.
pub fn pause_menu_closed(
    open: Option<Res<PauseMenuOpen>>,
    campaign: Option<Res<CampaignState>>,
    watching: Option<Res<crate::watch::Watching>>,
) -> bool {
    watching.is_none() && !open.is_some_and(|open| open.0) && campaign.is_none_or(|c| is_playing(&c))
}

/// Open the menu and pause the game, as Esc does ("pause" by voice).
pub fn open_pause_menu(open: &mut PauseMenuOpen, game_state: &mut GameState) {
    open.0 = true;
    set_paused(game_state, true);
}

/// Close it, and the game goes on.
pub fn close_pause_menu(open: &mut PauseMenuOpen, game_state: &mut GameState) {
    open.0 = false;
    set_paused(game_state, false);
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
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut log: Option<ResMut<super::talk_log::LogPage>>,
    mut root_vis: Query<&mut Visibility, (With<PauseMenuRoot>, Without<PauseButton>)>,
    mut buttons: Query<
        (
            &PauseButton,
            Ref<Interaction>,
            &mut BackgroundColor,
            &mut Visibility,
        ),
        Without<PauseMenuRoot>,
    >,
) {
    let show = open.0 && is_playing(&campaign) && !log.as_ref().is_some_and(|l| l.0);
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
    // The click belongs to the menu: drop the press so neither game input
    // later this frame nor the release that follows acts on it.
    mouse.reset(MouseButton::Left);
    if button == PauseButton::Log {
        if let Some(log) = log.as_mut() {
            log.0 = true;
        }
        return;
    }
    if button == PauseButton::Claude {
        #[cfg(all(target_arch = "wasm32", feature = "wasm-agent"))]
        crate::commander::tab::open_dialog();
        return;
    }
    open.0 = false;
    set_paused(&mut game_state, false);
    match button {
        PauseButton::Resume | PauseButton::Log | PauseButton::Claude => {}
        PauseButton::Restart => requests.set(MissionRequest::Restart),
        PauseButton::QuitToWorldMap => requests.set(MissionRequest::QuitToWorldMap),
        PauseButton::QuitToTitle => requests.set(MissionRequest::QuitToTitle),
    }
}

/// The menu button is there for fingers, and does what Esc does.
pub fn press_menu_button(
    campaign: Res<CampaignState>,
    fit: Option<Res<super::kit::Fit>>,
    mut open: ResMut<PauseMenuOpen>,
    mut game_state: ResMut<GameState>,
    mut button: Query<(&mut Visibility, Ref<Interaction>), With<MenuButton>>,
) {
    for (mut vis, touch) in &mut button {
        let there = fit.as_ref().is_some_and(|f| f.fingers) && is_playing(&campaign) && !open.0;
        super::kit::show(&mut vis, there);
        if there && touch.is_changed() && *touch == Interaction::Pressed {
            open_pause_menu(&mut open, &mut game_state);
        }
    }
}

/// The RTS HUD, minimap and dialogue box show only while playing (mission or
/// skirmish), so a line left open when a mission ends does not sit under the
/// debrief.
/// Uses `Node::display`, so it composes with the dream's own `Visibility`
/// hiding instead of fighting it.
pub fn hud_visibility(
    campaign: Res<CampaignState>,
    game: Res<GameState>,
    scene: Option<Res<super::stage::InScene>>,
    mut hud: Query<
        (
            &mut Node,
            Has<super::dialogue::DialogueRoot>,
        ),
        Or<(
            With<super::resource_bar::ResourceBarRoot>,
            With<super::unit_panel::UnitPanelRoot>,
            With<MinimapNode>,
            With<super::dialogue::DialogueRoot>,
        )>,
    >,
    #[cfg(any(feature = "native", feature = "wasm-agent"))] mut agent_panel: Query<
        &mut Node,
        (
            With<super::agent_chat::AgentChatRoot>,
            Without<MinimapNode>,
            Without<super::resource_bar::ResourceBarRoot>,
            Without<super::unit_panel::UnitPanelRoot>,
            Without<super::dialogue::DialogueRoot>,
        ),
    >,
) {
    // Under the card at the end they would shine through.
    let display = if is_playing(&campaign) && crate::moments::over(&game, &campaign).is_none() {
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
    let scene = scene.is_some_and(|s| s.0);
    for (mut node, talk) in hud.iter_mut() {
        let display = if scene && !talk { Display::None } else { display };
        if node.display != display {
            node.display = display;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_sim::resources::SimClock;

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

    /// The real native wiring: SimPlugin, the game's InputPlugin and the two
    /// owners of GameState's pause (this menu and the prompt overlay).
    /// Ordering comes from the plugins, not from the test.
    fn native_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(cc_sim::SimPlugin)
            .add_plugins(crate::input::InputPlugin)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<crate::renderer::minimap::MinimapClickConsumed>()
            .init_resource::<cc_agent::construct_mode::ConstructModeState>()
            .init_resource::<PauseMenuOpen>()
            .init_resource::<crate::ui::prompt_overlay::ScriptManagerExpanded>()
            .init_resource::<PendingMissionRequest>()
            .add_systems(Update, crate::ui::prompt_overlay::prompt_overlay_visibility);
        register_pause_systems(&mut app);
        app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        press(app.world_mut(), key);
        app.world_mut().run_schedule(PreUpdate);
        app.world_mut().run_schedule(Update);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
    }

    /// Regression: the prompt overlay set Paused back to Playing every frame,
    /// so the sim kept running under the PAUSED menu.
    #[test]
    fn pause_menu_keeps_the_sim_frozen() {
        let mut app = native_app();
        tap(&mut app, KeyCode::Escape);
        for _ in 0..5 {
            app.world_mut().run_schedule(Update);
        }
        let before = app.world().resource::<SimClock>().tick;
        for _ in 0..20 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert!(app.world().resource::<PauseMenuOpen>().0, "menu open");
        assert_eq!(*app.world().resource::<GameState>(), GameState::Paused);
        assert_eq!(
            app.world().resource::<SimClock>().tick,
            before,
            "clock moved"
        );

        tap(&mut app, KeyCode::Escape);
        assert!(
            !app.world().resource::<PauseMenuOpen>().0,
            "Esc closes the menu"
        );
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<SimClock>().tick,
            before + 1,
            "resumed"
        );
    }

    /// Regression: with no order between the two Esc readers, one Esc could
    /// both cancel build placement and open the menu, and the Esc that opened
    /// or closed the menu also deselected everything.
    #[test]
    fn one_escape_does_one_thing() {
        let mut app = native_app();
        app.insert_resource(InputMode::BuildPlacement {
            kind: cc_core::components::BuildingKind::TheBox,
        });
        tap(&mut app, KeyCode::Escape);
        assert_eq!(*app.world().resource::<InputMode>(), InputMode::Normal);
        assert!(
            !app.world().resource::<PauseMenuOpen>().0,
            "build Esc opened the menu"
        );

        app.world_mut()
            .resource_mut::<cc_sim::resources::CommandQueue>()
            .commands
            .clear();
        tap(&mut app, KeyCode::Escape);
        assert!(app.world().resource::<PauseMenuOpen>().0);
        tap(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<PauseMenuOpen>().0);
        assert!(
            app.world()
                .resource::<cc_sim::resources::CommandQueue>()
                .commands
                .is_empty(),
            "the menu's Esc also issued game commands"
        );
    }

    /// A dialogue line still open when the mission ends hides under the
    /// debrief, and shows again in play.
    #[test]
    fn dialogue_box_hides_outside_play() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = world_with(CampaignPhase::Debriefing);
        let dialogue = world
            .spawn((super::super::dialogue::DialogueRoot, Node::default()))
            .id();
        world.run_system_once(hud_visibility).unwrap();
        assert_eq!(world.get::<Node>(dialogue).unwrap().display, Display::None);
        world.resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
        world.run_system_once(hud_visibility).unwrap();
        assert_eq!(world.get::<Node>(dialogue).unwrap().display, Display::Flex);
    }

    #[test]
    fn no_pause_on_briefing() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = world_with(CampaignPhase::Briefing);
        press(&mut world, KeyCode::Escape);
        world.run_system_once(pause_menu_toggle).unwrap();
        assert!(!world.resource::<PauseMenuOpen>().0);
    }

    // --- Dream missions under the pause menu ---------------------------------
    // The Strait and the office run their own systems outside the RTS sim
    // chain. These apps wire them and the pause menu the way the client does.

    fn dream_app(mission_id: &str) -> App {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            .init_resource::<Messages<cc_sim::campaign::triggers::DialogueEvent>>()
            .insert_resource(ClearColor(Color::BLACK))
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_micros(16_667),
            ))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(InputMode::Normal)
            .init_resource::<PauseMenuOpen>()
            .init_resource::<PendingMissionRequest>()
            .insert_resource(GameState::Playing);
        register_pause_systems(&mut app);
        let mut campaign = CampaignState::default();
        campaign.load_mission(crate::mission_loader::load_mission_definition(mission_id).unwrap());
        campaign.phase = CampaignPhase::InMission;
        app.insert_resource(campaign);
        app.world_mut().spawn(Window::default());
        app.world_mut()
            .spawn((Camera2d, GlobalTransform::default()));
        app
    }

    /// A Strait mission's pause-menu wiring without the Strait's own systems: the
    /// menu only reads `StraitInput` to decide whether Esc belongs to the Strait.
    fn strait_app() -> App {
        let mut app = dream_app("dream_strait");
        app.init_resource::<StraitInput>();
        app
    }

    fn tap_frame(app: &mut App, key: KeyCode) {
        press(app.world_mut(), key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
    }

    /// Regression: the Strait's own input ran first and cleared the drone
    /// selection, so the menu's "nothing to cancel" check passed and the same
    /// Esc also opened the menu. With drones selected, Esc belongs to the Strait.
    #[test]
    fn strait_esc_with_drones_selected_leaves_menu_closed() {
        let mut app = strait_app();
        app.world_mut().resource_mut::<StraitInput>().selected.push(7);
        tap_frame(&mut app, KeyCode::Escape);
        assert!(
            !app.world().resource::<PauseMenuOpen>().0,
            "one Esc also opened the menu"
        );
        // The Strait clears its selection on that Esc; the next one opens the menu.
        app.world_mut().resource_mut::<StraitInput>().selected.clear();
        tap_frame(&mut app, KeyCode::Escape);
        assert!(
            app.world().resource::<PauseMenuOpen>().0,
            "second Esc opens the menu"
        );
    }

    /// Esc in a Strait targeting mode (bomb, airstrike, satellite) only leaves
    /// that mode.
    #[test]
    fn strait_esc_in_targeting_mode_leaves_menu_closed() {
        let mut app = strait_app();
        app.world_mut().resource_mut::<StraitInput>().mode = ClickMode::Airstrike;
        tap_frame(&mut app, KeyCode::Escape);
        assert!(
            !app.world().resource::<PauseMenuOpen>().0,
            "one Esc also opened the menu"
        );
    }

    /// The native app plus the HUD systems that read keys and clicks, wired
    /// the way UiPlugin wires them, a selected TheBox and a selected hisser.
    fn hud_app() -> App {
        use cc_core::components::{Building, BuildingKind, Owner, Producer, Selected};
        let mut app = native_app();
        app.add_plugins(AssetPlugin::default())
            .init_resource::<crate::ui::dialogue::DialogueState>()
            .init_resource::<crate::ui::portraits::PortraitHandles>();
        crate::ui::add_hud_input_systems(&mut app);
        let world = app.world_mut();
        let purse = &mut world.resource_mut::<cc_sim::resources::PlayerResources>().players[0];
        purse.food = 10_000;
        purse.supply_cap = 10;
        world.spawn((
            Building {
                kind: BuildingKind::TheBox,
            },
            Owner { player_id: 0 },
            Producer,
            Selected,
        ));
        app
    }

    fn queued(app: &mut App) -> Vec<cc_core::commands::GameCommand> {
        std::mem::take(
            &mut app
                .world_mut()
                .resource_mut::<cc_sim::resources::CommandQueue>()
                .commands,
        )
        .into_iter()
        .map(|q| q.command)
        .collect()
    }

    /// Regression (lifecycle verifier): HUD hotkeys, order button clicks and
    /// the dialogue's Space acted under the pause menu, so orders queued
    /// while PAUSED ran on resume and dialogue moved on behind the menu.
    #[test]
    fn hud_input_under_the_pause_menu_issues_no_orders() {
        use cc_core::commands::GameCommand;
        let mut app = hud_app();
        app.world_mut()
            .resource_mut::<crate::ui::dialogue::DialogueState>()
            .push_lines(&["One.", "Two."].map(|text| cc_core::mission::DialogueLine {
                speaker: "Rex".into(),
                text: text.into(),
                voice_style: Default::default(),
                ..default()
            }));
        app.world_mut()
            .resource_mut::<crate::ui::dialogue::DialogueState>()
            .chars_revealed = 99;
        tap(&mut app, KeyCode::Escape);
        assert!(app.world().resource::<PauseMenuOpen>().0, "menu open");
        queued(&mut app);

        for key in [KeyCode::KeyQ, KeyCode::KeyG, KeyCode::Space] {
            tap(&mut app, key);
        }
        let held = app.world_mut().spawn((
            super::super::unit_panel::OrderButton(0),
            Interaction::Pressed,
        )).id();
        app.world_mut().run_schedule(Update);
        // Nobody can hold a button through the menu's backdrop.
        app.world_mut().despawn(held);
        let orders = queued(&mut app);
        assert!(orders.is_empty(), "orders under the menu: {orders:?}");
        assert_eq!(
            *app.world().resource::<InputMode>(),
            InputMode::Normal,
            "G armed attack-move under the menu"
        );
        assert_eq!(
            app.world()
                .resource::<crate::ui::dialogue::DialogueState>()
                .current_index,
            0,
            "Space moved the dialogue under the menu"
        );

        // Control: with the menu closed the same keys act, and once. (Regression: the
        // command card and the keyboard handler both listened for Q, so one press
        // trained two units.)
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::KeyQ);
        let trained = queued(&mut app)
            .iter()
            .filter(|c| matches!(c, GameCommand::TrainUnit { .. }))
            .count();
        assert_eq!(trained, 1, "one press of Q trains one unit");
    }

    /// The menu's dimmed backdrop takes the pointer, so a click on a menu
    /// button never also presses the HUD button under it.
    #[test]
    fn the_pause_backdrop_blocks_clicks_to_the_hud() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::ui::FocusPolicy;
        let mut world = World::new();
        world.run_system_once(spawn_pause_menu).unwrap();
        let mut roots = world.query_filtered::<&FocusPolicy, With<PauseMenuRoot>>();
        assert_eq!(roots.single(&world).ok(), Some(&FocusPolicy::Block));
    }

    /// Regression: the click on a pause button stayed a live left press, so
    /// game input running after the menu closed acted on it (Kell walked to
    /// the button's spot, or a drag-select started), and its release was a
    /// click-select.
    #[test]
    fn pause_button_click_does_not_reach_the_game() {
        let mut app = dream_app("prologue");
        app.world_mut().resource_mut::<PauseMenuOpen>().0 = true;
        app.world_mut().spawn((
            PauseButton::Resume,
            Interaction::Pressed,
            BackgroundColor::default(),
            Visibility::default(),
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(
            !app.world().resource::<PauseMenuOpen>().0,
            "Resume closes the menu"
        );
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        assert!(
            !mouse.just_pressed(MouseButton::Left),
            "the click is still live"
        );
        mouse.release(MouseButton::Left);
        assert!(
            !mouse.just_released(MouseButton::Left),
            "its release is a game click"
        );
    }
}
