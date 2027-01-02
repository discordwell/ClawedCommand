//! The Strait in the client: starting and stopping the sim, drawing it, the
//! HUD, and the player's controls.
//!
//! The game logic lives in `cc_sim::strait_sim` and runs on `FixedUpdate`.
//! This module only turns input into `StraitCommand`s and draws `StraitPos`
//! entities. The board is drawn top-down (not isometric) so the whole 300 x 60
//! strait fits one screen.
//!
//! Screenshot demo (native builds): `CC_STRAIT_DEMO=prelude|battle|win|lose`
//! with `--demo dream prelude|strait` skips the briefing, lets the ladder
//! policy play (`battle`/`win`: every trick; `lose`: the naive player) at 8x
//! speed, saves one PNG to `CC_STRAIT_SHOT` (default `strait_<mode>.png`) and
//! exits.

use bevy::prelude::*;

use cc_core::mission::MissionMap;
use cc_core::mutator::{DreamSceneType, MissionMutator};
use cc_core::strait::*;
use cc_core::terrain::TerrainType;
use cc_sim::campaign::air::Air;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::{DialogueEvent, Manner};
use cc_sim::strait_sim::*;

pub use cc_sim::strait_sim::StraitState;

use crate::audio::{PlaySound, Sound};
use crate::ui::kit::{self, Fit};

// ---------------------------------------------------------------------------
// Look
// ---------------------------------------------------------------------------

/// World pixels per strait tile.
const TILE: f32 = 4.0;
const TERM_GREEN: Color = Color::srgb(0.25, 0.95, 0.35);
const TERM_GREEN_DIM: Color = Color::srgb(0.15, 0.6, 0.22);
const HOSTILE_RED: Color = Color::srgb(0.95, 0.2, 0.15);
const WARNING_AMBER: Color = Color::srgb(1.0, 0.72, 0.15);
const TANKER_BLUE: Color = Color::srgb(0.35, 0.6, 1.0);
const SAT_CYAN: Color = Color::srgb(0.3, 0.9, 0.95);
const DEFCON_BG: Color = Color::srgb(0.01, 0.012, 0.025);
const BUTTON_IDLE: Color = Color::srgba(0.02, 0.10, 0.05, 0.9);
const BUTTON_LIT: Color = Color::srgba(0.06, 0.28, 0.12, 0.95);

/// Where the board's center sits in world space: far from the hidden
/// isometric map, so nothing else in the world draws over it.
const BOARD_CENTER: Vec2 = Vec2::new(0.0, 20_000.0);

fn to_screen(x: f32, y: f32) -> Vec2 {
    BOARD_CENTER + Vec2::new((x - 150.0) * TILE, (30.0 - y) * TILE)
}

/// The nearest point to `eye` from which the board is still in view.
pub fn keep_on_board(eye: Vec2) -> Vec2 {
    let most = Vec2::new(150.0, 75.0) * TILE;
    eye.clamp(BOARD_CENTER - most, BOARD_CENTER + most)
}

fn from_screen(v: Vec2) -> (f32, f32) {
    let v = v - BOARD_CENTER;
    (v.x / TILE + 150.0, 30.0 - v.y / TILE)
}

// ---------------------------------------------------------------------------
// Resources and markers
// ---------------------------------------------------------------------------

/// The strait input consumed this frame's mouse; the RTS mouse handler skips.
#[derive(Resource, Default)]
pub struct StraitMouseConsumed(pub bool);

/// Which mission the running sim belongs to, so a reload or retry restarts it.
#[derive(Resource, Default)]
struct StraitSession {
    mission: Option<usize>,
    /// The window its screen was laid out for.
    fit: Fit,
    attempts: u64,
    saved_clear_color: Option<Color>,
    /// The camera's place and zoom before the strait framed the board.
    saved_camera: Option<(Transform, Projection)>,
}

/// A pending click order.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClickMode {
    #[default]
    Select,
    /// `P` waits for two clicks: the first end of the route, then the second.
    PatrolStart,
    PatrolEnd { from: (i32, i32) },
    Bomb,
    Airstrike,
    Satellite,
}

#[derive(Resource, Default)]
pub struct StraitInput {
    pub selected: Vec<u32>,
    pub mode: ClickMode,
    drag_start: Option<Vec2>,
    drag_now: Vec2,
}

/// Coastline segments in screen space, built once per attempt.
#[derive(Resource, Default)]
struct Coastline(Vec<(Vec2, Vec2)>);

/// On-screen flashes: (effect, seconds shown).
#[derive(Resource, Default)]
struct FxQueue(Vec<(StraitFx, f32)>);

/// Prelude dialogue beats already shown.
#[derive(Resource, Default)]
struct PreludeBeats {
    alpha: bool,
    opening: bool,
    push: bool,
    delta: bool,
    bravo: bool,
    cascade: bool,
    scrub: bool,
}

/// Everything the strait puts on the screen.
#[derive(Component)]
struct StraitUi;

/// The name of a lance on the board, beside its drones: `None` is the player's.
#[derive(Component)]
struct LanceName(Option<u8>);

/// Who flies the other lances of the prelude.
const LANCES: [(&str, &str); 3] = [("BRAVO", "PARK"), ("CHARLIE", "ORTIZ"), ("DELTA", "VANCE")];
/// The clock on the board when the prelude begins, in seconds of the day.
const WATCH_BEGAN: u64 = 4 * 3600 + 7 * 60 + 12;

/// What Rex has said so far. The talk stands in the same place and goes first.
#[derive(Component)]
struct StraitTips;

/// A button that does what its key does.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct StraitButton(KeyCode);

/// The Strait's orders: key, its name, what it does, and whether the watch over
/// the convoy alone has it.
const ORDERS: [(KeyCode, &str, &str, bool); 9] = [
    (KeyCode::KeyQ, "Q", "All drones", false),
    (KeyCode::KeyP, "P", "Patrol", false),
    (KeyCode::KeyB, "B", "Bomb", false),
    (KeyCode::KeyG, "G", "Guard the base", true),
    (KeyCode::KeyX, "X", "Airstrike", true),
    (KeyCode::KeyO, "O", "Satellite", true),
    (KeyCode::KeyM, "M", "Patriots: missiles only", true),
    (KeyCode::KeyR, "R", "Rebuild a drone", true),
    (KeyCode::Enter, "Enter", "Launch the convoy", true),
];

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum HudLine {
    Convoy,
    Assets,
    Mode,
    Banner,
}

// ---------------------------------------------------------------------------
// Run conditions
// ---------------------------------------------------------------------------

fn strait_scene(campaign: &CampaignState) -> Option<DreamSceneType> {
    if campaign.phase != CampaignPhase::InMission {
        return None;
    }
    campaign.current_mission.as_ref()?.mutators.iter().find_map(|m| match m {
        MissionMutator::DreamSequence { scene_type: s @ (DreamSceneType::Strait | DreamSceneType::StraitPrelude), .. } => Some(*s),
        _ => None,
    })
}

pub fn is_dream_strait_active(campaign: Res<CampaignState>) -> bool {
    strait_scene(&campaign).is_some()
}

// ---------------------------------------------------------------------------
// Registration (called from DreamPlugin)
// ---------------------------------------------------------------------------

pub fn register_strait_systems(app: &mut App) {
    add_strait_input(app);
    freeze_when_paused(app);
    app.add_plugins(StraitSimPlugin)
        .init_resource::<StraitSession>()
        .init_resource::<Coastline>()
        .init_resource::<FxQueue>()
        .init_resource::<PreludeBeats>()
        .add_systems(
            Update,
            (
                strait_lifecycle,
                (strait_collect_fx, strait_draw, strait_hud, strait_buttons, name_lances, strait_prelude_dialogue, hear_them_out)
                    .run_if(resource_exists::<StraitState>),
            )
                .chain(),
        );

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    if let Ok(mode) = std::env::var("CC_STRAIT_DEMO") {
        demo::register(app, &mode);
    }
}

/// The pause menu (and any campaign phase that stops the sim) freezes the mission.
fn freeze_when_paused(app: &mut App) {
    app.configure_sets(FixedUpdate, StraitSimSet.run_if(cc_sim::systems::game_is_playing));
}

fn add_strait_input(app: &mut App) {
    app.init_resource::<StraitMouseConsumed>().init_resource::<StraitInput>().add_systems(
        PreUpdate,
        (
            strait_reset_consumed,
            strait_input.run_if(resource_exists::<StraitState>.and(is_dream_strait_active)),
        )
            .chain()
            // Read this frame's input, never the previous frame's: the Enter
            // that closed the briefing must not reach the convoy.
            .after(bevy::input::InputSystems)
            .after(bevy::ui::UiSystems::Focus)
            // Esc opens the pause menu first; no orders while it is open.
            .after(crate::ui::pause_menu::pause_menu_toggle)
            .run_if(cc_sim::systems::game_is_playing),
    );
}

/// Unattended runs for screenshots: the ladder policy plays the real client.
#[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
mod demo {
    use super::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use cc_agent::strait_policy::{DECISION_TICKS, HumanPolicy, LADDER};

    #[derive(Resource)]
    struct Demo {
        mode: String,
        policy: HumanPolicy,
        shot_at_frame: Option<u32>,
        frame: u32,
    }

    pub fn register(app: &mut App, mode: &str) {
        let level = if mode == "lose" { 0 } else { LADDER.len() };
        app.insert_resource(Demo { mode: mode.to_string(), policy: HumanPolicy::at_level(level), shot_at_frame: None, frame: 0 })
            .add_systems(FixedUpdate, demo_play.before(StraitSimSet).run_if(resource_exists::<StraitState>))
            .add_systems(Update, demo_shoot);
    }

    fn demo_play(world: &mut World) {
        if world.resource::<StraitState>().mission_tick % DECISION_TICKS != 0 {
            return;
        }
        let Some(snap) = cc_agent::strait_bindings::snapshot_from_world(world) else { return };
        let mut demo = world.resource_mut::<Demo>();
        if demo.mode == "prelude" {
            return;
        }
        let orders = demo.policy.act(&snap);
        world.resource_mut::<StraitCommands>().0.extend(orders);
    }

    #[allow(clippy::too_many_arguments)]
    fn demo_shoot(
        mut commands: Commands,
        window: Single<&Window>,
        mut camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
        mut demo: ResMut<Demo>,
        mut campaign: ResMut<CampaignState>,
        mut time: ResMut<Time<Virtual>>,
        state: Option<Res<StraitState>>,
        tankers: Query<&StraitTanker>,
        mut exit: MessageWriter<AppExit>,
    ) {
        demo.frame += 1;
        if campaign.phase == CampaignPhase::Briefing {
            campaign.phase = CampaignPhase::InMission;
        }
        if let Some(at) = demo.shot_at_frame {
            if demo.frame >= at + 60 {
                exit.write(AppExit::Success);
            }
            return;
        }
        let Some(state) = state else { return };
        time.set_relative_speed(8.0);
        // The unattended cursor may sit on a window edge and edge-pan the
        // camera; hold the opening framing for the shot.
        let (ref mut t, ref mut p) = *camera;
        super::frame(t, p, Vec2::new(window.width(), window.height()));
        let at_sea = tankers.iter().filter(|t| !t.arrived && !t.destroyed).count();
        let ready = match demo.mode.as_str() {
            "prelude" => state.allies_lost >= 3,
            "battle" => at_sea >= 3 && state.mission_tick % 10 == 0,
            "win" => matches!(state.outcome, Some(StraitOutcome::Win { .. })) && state.ticks_since_complete >= 8,
            _ => matches!(state.outcome, Some(StraitOutcome::Lose(_))) && state.ticks_since_complete >= 8,
        };
        if ready {
            time.set_relative_speed(0.0);
            let path = std::env::var("CC_STRAIT_SHOT").unwrap_or_else(|_| format!("strait_{}.png", demo.mode));
            info!("strait demo: {} at tick {} -> {path}", demo.mode, state.mission_tick);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            demo.shot_at_frame = Some(demo.frame);
        }
    }
}

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

/// Start a fresh attempt when a strait mission begins (or is reloaded), and
/// tear everything down when it ends.
fn strait_lifecycle(world: &mut World) {
    let (scene, mission_key) = {
        let campaign = world.resource::<CampaignState>();
        let key = campaign.current_mission.as_ref().map(|m| std::sync::Arc::as_ptr(m) as usize);
        (strait_scene(campaign), key)
    };
    let running = world.contains_resource::<StraitState>();
    let session_key = world.resource::<StraitSession>().mission;

    match scene {
        Some(scene) if !running || session_key != mission_key => {
            let config = match scene {
                DreamSceneType::StraitPrelude => StraitConfig::prelude(),
                _ => StraitConfig::default(),
            };
            begin_attempt(world, config, mission_key);
        }
        // A phone was turned.
        Some(_) if running && world.get_resource::<Fit>().is_some_and(|f| *f != world.resource::<StraitSession>().fit) => {
            let scenario = world.resource::<StraitState>().scenario;
            teardown_ui(world);
            frame_camera(world, scenario);
            spawn_hud(world, scenario);
        }
        None if running => end_attempt(world),
        _ => {}
    }
}

fn begin_attempt(world: &mut World, config: StraitConfig, mission_key: Option<usize>) {
    teardown_ui(world);
    let seed = {
        let mut session = world.resource_mut::<StraitSession>();
        session.mission = mission_key;
        session.attempts += 1;
        session.attempts
    };
    let scenario = config.scenario;
    start_strait(world, StraitConfig { seed, ..config });

    // DEFCON look: black board, no terrain tiles, fog or minimap.
    let previous = world.resource::<ClearColor>().0;
    world.resource_mut::<StraitSession>().saved_clear_color.get_or_insert(previous);
    world.resource_mut::<ClearColor>().0 = DEFCON_BG;
    set_world_chrome(world, Visibility::Hidden);

    let coast = world
        .resource::<CampaignState>()
        .current_mission
        .as_ref()
        .map(|m| coastline(&m.map))
        .unwrap_or_default();
    world.insert_resource(Coastline(coast));
    world.insert_resource(StraitInput::default());
    world.insert_resource(FxQueue::default());
    world.insert_resource(PreludeBeats::default());

    let mut cam = world.query_filtered::<(&Transform, &Projection), With<Camera2d>>();
    if let Some((t, p)) = cam.iter(world).next().map(|(t, p)| (*t, p.clone())) {
        world.resource_mut::<StraitSession>().saved_camera.get_or_insert((t, p));
    }
    frame_camera(world, scenario);
    spawn_hud(world, scenario);
    if scenario == StraitScenario::Prelude {
        // Somebody else has had the board until now. The four are picked.
        let mut drones = world.query_filtered::<&StraitDrone, Without<AlliedDrone>>();
        let four = drones.iter(world).map(|d| d.drone_id).collect();
        world.resource_mut::<StraitInput>().selected = four;
    }
}

fn end_attempt(world: &mut World) {
    stop_strait(world);
    teardown_ui(world);
    world.insert_resource(Coastline::default());
    world.insert_resource(StraitInput::default());
    if let Some(color) = world.resource_mut::<StraitSession>().saved_clear_color.take() {
        world.resource_mut::<ClearColor>().0 = color;
    }
    if let Some((saved_t, saved_p)) = world.resource_mut::<StraitSession>().saved_camera.take() {
        let mut q = world.query_filtered::<(&mut Transform, &mut Projection), With<Camera2d>>();
        for (mut t, mut p) in q.iter_mut(world) {
            *t = saved_t;
            *p = saved_p.clone();
        }
    }
    world.resource_mut::<StraitSession>().mission = None;
    set_world_chrome(world, Visibility::Inherited);
}

fn teardown_ui(world: &mut World) {
    let nodes: Vec<Entity> = world.query_filtered::<Entity, With<StraitUi>>().iter(world).collect();
    for e in nodes {
        world.despawn(e);
    }
}

/// Hide or show the parts of the normal game view the strait replaces.
fn set_world_chrome(world: &mut World, vis: Visibility) {
    let mut q = world.query_filtered::<&mut Visibility, Or<(
        With<crate::renderer::ground::MapVisual>,
        With<crate::renderer::minimap::MinimapNode>,
    )>>();
    for mut v in q.iter_mut(world) {
        *v = vis;
    }
}

/// Frame the whole strait: the fleet at Dubai and the full convoy lane. On an upright
/// phone the prelude begins nearer, where Alpha and its mark can be told apart.
fn frame_camera(world: &mut World, scenario: StraitScenario) {
    let fit = world.get_resource::<Fit>().copied().unwrap_or_default();
    let win = world
        .query::<&Window>()
        .iter(world)
        .next()
        .map(|w| Vec2::new(w.width(), w.height()))
        .unwrap_or(Vec2::new(1280.0, 720.0));
    let mut q = world.query_filtered::<(&mut Transform, &mut Projection), With<Camera2d>>();
    for (mut t, mut p) in q.iter_mut(world) {
        frame(&mut t, &mut p, win);
        if scenario == StraitScenario::Prelude
            && win.x < 600.0
            && let Projection::Orthographic(lens) = &mut *p
        {
            lens.scale /= 1.8;
            t.translation.x = to_screen(130.0, 30.0).x;
            t.translation.y = BOARD_CENTER.y - 0.1 * win.y * lens.scale;
        }
        // Lower where the phone's HUD and talk stand closer over it.
        if fit.small()
            && let Projection::Orthographic(lens) = &*p
        {
            t.translation.y += (SMALL_BOARD_AT - 0.4) * win.y * lens.scale;
        }
    }
}

/// How far down the middle of the board stands on a phone, as a share of the window.
const SMALL_BOARD_AT: f32 = 0.45;

/// Center the board and fit its full width, leaving room above and below for
/// the HUD and the legend.
fn frame(t: &mut Transform, p: &mut Projection, win: Vec2) {
    if let Projection::Orthographic(ortho) = p {
        let fit_w = (300.0 * TILE + 60.0) / win.x;
        let fit_h = (60.0 * TILE) / (win.y * 0.4);
        ortho.scale = fit_w.max(fit_h).clamp(0.5, 3.5);
        // Board center at 40% of the screen height: the HUD sits above it,
        // the legend and the dialogue box below.
        t.translation.x = BOARD_CENTER.x;
        t.translation.y = BOARD_CENTER.y - 0.1 * win.y * ortho.scale;
    }
}

/// Water/land edges of the mission map as screen-space segments.
fn coastline(map: &MissionMap) -> Vec<(Vec2, Vec2)> {
    let MissionMap::Inline { width, height, tiles, .. } = map else { return Vec::new() };
    let (w, h) = (*width as usize, *height as usize);
    let water = |x: usize, y: usize| matches!(tiles[y * w + x], TerrainType::Water | TerrainType::Shallows);
    let mut segs = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if x + 1 < w && water(x, y) != water(x + 1, y) {
                let ex = x as f32 + 0.5;
                segs.push((to_screen(ex, y as f32 - 0.5), to_screen(ex, y as f32 + 0.5)));
            }
            if y + 1 < h && water(x, y) != water(x, y + 1) {
                let ey = y as f32 + 0.5;
                segs.push((to_screen(x as f32 - 0.5, ey), to_screen(x as f32 + 0.5, ey)));
            }
        }
    }
    segs
}

// ---------------------------------------------------------------------------
// HUD
// ---------------------------------------------------------------------------

fn text(font_size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (Text::new(""), TextFont { font_size, ..default() }, TextColor(color))
}

/// The hint ladder's words (`assets/data/strait_hints.ron`).
fn strait_hints() -> Vec<StraitHint> {
    crate::content::read(STRAIT_HINTS_ASSET)
        .and_then(|t| parse_strait_hints(&t).map_err(|e| e.to_string()))
        .unwrap_or_else(|e| {
            error!("strait hints: {e}");
            Vec::new()
        })
}

/// The tips Kell has been given: one per failed Strait, in ladder order.
pub fn earned_tips_text(failures: i64) -> Option<String> {
    let hints = strait_hints();
    let tips = earned_tips(&hints, failures);
    (!tips.is_empty()).then(|| format!("WHAT REX SAID\n{}", tips.join("\n")))
}

fn spawn_hud(world: &mut World, scenario: StraitScenario) {
    let panel = BackgroundColor(Color::srgba(0.0, 0.03, 0.02, 0.82));
    let failures = world.resource::<CampaignState>().persistent.counter(STRAIT_FAILURES);
    let tips = (scenario == StraitScenario::Convoy).then(|| earned_tips_text(failures)).flatten();
    let fit = world.get_resource::<Fit>().copied().unwrap_or_default();
    world.resource_mut::<StraitSession>().fit = fit;
    let small = fit.small();
    if scenario == StraitScenario::Prelude {
        for lance in [None, Some(0), Some(1), Some(2)] {
            let (name, color) = match lance {
                None => ("ALPHA", TERM_GREEN),
                Some(i) => (LANCES[i as usize].0, WARNING_AMBER),
            };
            world.spawn((
                StraitUi,
                LanceName(lance),
                Text2d::new(name),
                TextFont { font_size: 13.0, ..default() },
                TextColor(color),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
    // The menu button has the corner.
    let right = if fit.fingers { Val::Px(kit::FINGER + 16.0) } else { Val::Auto };

    world
        .spawn((
            StraitUi,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                left: Val::Px(8.0),
                right,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(if small { 1.0 } else { 4.0 }),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                ..default()
            },
            panel,
            ZIndex(30),
        ))
        .with_children(|p| {
            let size = |usual: f32| if small { 13.0 } else { usual };
            p.spawn((HudLine::Convoy, text(size(18.0), TERM_GREEN)));
            p.spawn((HudLine::Assets, text(size(16.0), TERM_GREEN)));
            p.spawn((HudLine::Mode, text(size(16.0), WARNING_AMBER)));
        });

    world
        .spawn((
            StraitUi,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(30.0),
                left: Val::Percent(20.0),
                right: Val::Percent(20.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            ZIndex(31),
        ))
        .with_children(|p| {
            p.spawn((
                HudLine::Banner,
                text(24.0, TERM_GREEN),
                TextLayout::new_with_justify(Justify::Center),
                Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)), ..default() },
                BackgroundColor(Color::NONE),
            ));
        });

    let legend = if fit.fingers {
        "Tap or drag: choose drones    Tap the sea: send them    Two fingers: look around"
    } else {
        "Click or drag: choose drones    Right-click: send them    WASD: look around    + -: zoom"
    };
    let key: &[(&str, Color)] = match scenario {
        StraitScenario::Prelude => {
            &[("Lance Alpha (yours)", TERM_GREEN), ("other lances", WARNING_AMBER), ("AA", HOSTILE_RED)]
        }
        StraitScenario::Convoy => &[
            ("drones", TERM_GREEN),
            ("tankers", TANKER_BLUE),
            ("missiles, suicide drones", WARNING_AMBER),
            ("shore threats", HOSTILE_RED),
            ("satellite", SAT_CYAN),
        ],
    };
    world
        .spawn((
            StraitUi,
            Node {
                position_type: PositionType::Absolute,
                top: if small { Val::Auto } else { Val::Percent(63.0) },
                bottom: if small { Val::Px(6.0) } else { Val::Auto },
                left: Val::Px(8.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                ..default()
            },
            panel,
            ZIndex(30),
        ))
        .with_children(|p| {
            p.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(6.0),
                row_gap: Val::Px(5.0),
                max_width: Val::Px(900.0),
                ..default()
            })
            .with_children(|row| {
                let convoy = scenario == StraitScenario::Convoy;
                for (code, key, does, _) in ORDERS.iter().filter(|o| convoy || !o.3) {
                    row.spawn((
                        StraitButton(*code),
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BorderColor::all(TERM_GREEN_DIM),
                        BackgroundColor(BUTTON_IDLE),
                    ))
                    .with_child((
                        Text::new(with_key(key, does)),
                        TextFont { font_size: 14.0, ..default() },
                        TextColor(TERM_GREEN),
                    ));
                }
            });
            // Sideways the line over the board says it, when it is time.
            if !fit.low {
                p.spawn((Text::new(legend), TextFont { font_size: 13.0, ..default() }, TextColor(TERM_GREEN_DIM)));
            }
            p.spawn(Node {
                column_gap: Val::Px(if small { 14.0 } else { 24.0 }),
                flex_wrap: if small { FlexWrap::Wrap } else { FlexWrap::NoWrap },
                ..default()
            })
            .with_children(|row| {
                for (what, color) in key {
                    row.spawn((Text::new(*what), TextFont { font_size: 13.0, ..default() }, TextColor(*color)));
                }
            });
            // What Rex has told Kell on the wakes so far, under the controls.
            if let Some(tips) = tips.map(|t| if fit.fingers { keys_to_buttons(&t) } else { t }) {
                p.spawn((StraitTips, Text::new(tips), TextFont { font_size: 13.0, ..default() }, TextColor(WARNING_AMBER)));
            }
        });
}

/// Whether an order can be given now.
fn can_order(code: KeyCode, input: &StraitInput, state: &StraitState) -> bool {
    match code {
        KeyCode::KeyP | KeyCode::KeyB | KeyCode::KeyG => !input.selected.is_empty(),
        KeyCode::KeyX => state.airstrike_charges > 0,
        KeyCode::KeyR => state.drone_rebuild_charges > 0,
        _ => true,
    }
}

/// Light the order that waits for its click, and dim those that cannot be given.
fn strait_buttons(
    state: Res<StraitState>,
    input: Res<StraitInput>,
    mut buttons: Query<(&StraitButton, &Interaction, &mut BackgroundColor, &mut BorderColor, &Children)>,
    mut labels: Query<(&mut Text, &mut TextColor)>,
) {
    let armed = match input.mode {
        ClickMode::Select => None,
        ClickMode::PatrolStart | ClickMode::PatrolEnd { .. } => Some(KeyCode::KeyP),
        ClickMode::Bomb => Some(KeyCode::KeyB),
        ClickMode::Airstrike => Some(KeyCode::KeyX),
        ClickMode::Satellite => Some(KeyCode::KeyO),
    };
    for (StraitButton(code), interaction, mut back, mut edge, children) in buttons.iter_mut() {
        let can = can_order(*code, &input, &state);
        let color = match (armed == Some(*code), can) {
            (true, _) => WARNING_AMBER,
            (false, true) => TERM_GREEN,
            (false, false) => TERM_GREEN_DIM.with_alpha(0.5),
        };
        back.0 = if can && *interaction != Interaction::None { BUTTON_LIT } else { BUTTON_IDLE };
        edge.set_all(color);
        let Some((mut text, mut ink)) = children.first().and_then(|c| labels.get_mut(*c).ok()) else {
            continue;
        };
        ink.0 = color;
        // Two of them turn something over, and say which way.
        match (*code, state.convoy_hold, state.patriot_mode) {
            (KeyCode::Enter, true, _) => kit::put(&mut text, &with_key("Enter", "Launch the convoy")),
            (KeyCode::Enter, false, _) => kit::put(&mut text, &with_key("Enter", "Hold the convoy")),
            (KeyCode::KeyM, _, PatriotMode::Auto) => kit::put(&mut text, &with_key("M", "Patriots: missiles only")),
            (KeyCode::KeyM, _, PatriotMode::MissilesOnly) => kit::put(&mut text, &with_key("M", "Patriots: all targets")),
            _ => {}
        }
    }
}

/// "Press P, click one end" for who has the button and not the key. Lines that
/// name no key stay as they are.
pub fn keys_to_buttons(said: &str) -> String {
    let named = |word: &str| {
        let order = ORDERS.iter().find(|(_, key, ..)| *key == word)?;
        Some(order.2.split(':').next().unwrap_or(order.2).trim_end_matches(" the convoy"))
    };
    let words: Vec<&str> = said.split_inclusive(|c: char| !c.is_alphanumeric()).collect();
    let bare = |word: &str| word.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
    let asks = words.windows(2).any(|two| bare(two[0]).eq_ignore_ascii_case("press") && named(&bare(two[1])).is_some());
    if !asks && !said.contains("click") {
        return said.to_string();
    }
    let said = said
        .replace("P sets a patrol, B drops a bomb", "Patrol and Bomb are buttons")
        .replace("O key, click", "Satellite, then tap");
    let mut out = String::new();
    for word in said.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let name = bare(word);
        let instead = match name.as_str() {
            "Press" | "Click" => Some("Tap"),
            "press" | "click" => Some("tap"),
            key => named(key),
        };
        out.push_str(instead.unwrap_or(&name));
        out.push_str(&word[name.len()..]);
    }
    out.replace("right-tap to move them", "then tap where they go")
}

/// What a button does, with its key for who has one.
fn with_key(key: &str, does: &str) -> String {
    if kit::by_finger() { does.to_string() } else { format!("[{key}] {does}") }
}

fn strait_hud(
    state: Res<StraitState>,
    config: Res<StraitConfigRes>,
    input: Res<StraitInput>,
    drones: Query<(&StraitDrone, Option<&AlliedDrone>)>,
    tankers: Query<&StraitTanker>,
    mut lines: Query<(&HudLine, &mut Text, &mut TextColor, Option<&mut BackgroundColor>)>,
    fit: Option<Res<Fit>>,
) {
    let fingers = fit.is_some_and(|f| f.fingers);
    let at_sea = tankers.iter().filter(|t| !t.arrived && !t.destroyed).count();
    let mine = drones.iter().filter(|(d, allied)| d.alive && allied.is_none()).count();
    let prelude = state.scenario == StraitScenario::Prelude;

    for (line, mut text, mut color, bg) in lines.iter_mut() {
        let mut banner_bg: Option<Color> = None;
        let banner_bg = &mut banner_bg;
        let s = match line {
            HudLine::Convoy if prelude => {
                let at = WATCH_BEGAN + state.mission_tick / 10;
                let clock = format!("{:02}:{:02}:{:02}", at / 3600, at / 60 % 60, at % 60);
                let own = format!("ALPHA  FISHER {mine}/{}", config.initial_patrol_drones);
                let lance = |(i, (name, who)): (usize, &(&str, &str))| {
                    let n = drones.iter().filter(|(d, l)| d.alive && l.is_some_and(|l| l.lance as usize == i)).count();
                    format!("{name}  {who} {n}")
                };
                let others: Vec<String> = LANCES.iter().enumerate().map(lance).collect();
                format!("HORMUZ  {clock}    {own}    {}", others.join("    "))
            }
            HudLine::Convoy => {
                let lost_color = if state.tankers_destroyed + 1 >= config.max_tankers_lost() { HOSTILE_RED } else { TERM_GREEN };
                color.0 = lost_color;
                format!(
                    "CONVOY {}    THROUGH {}/{}    LOST {}/{}    AT SEA {}    WAITING {}",
                    match (state.outcome, state.convoy_hold) {
                        (Some(_), _) => "ENDED",
                        (None, true) => "HELD",
                        (None, false) => "SAILING",
                    },
                    state.tankers_arrived,
                    config.min_tankers_win,
                    state.tankers_destroyed,
                    config.max_tankers_lost(),
                    at_sea,
                    config.total_tankers - state.tankers_spawned,
                )
            }
            HudLine::Assets if prelude => String::new(),
            HudLine::Assets => {
                color.0 = if state.base_hp * 2 <= config.base_hp || state.patriot_count < 5 { WARNING_AMBER } else { TERM_GREEN };
                let rebuild = if state.drone_rebuilding { format!(" (next in {}s)", state.drone_rebuild_timer / 10) } else { String::new() };
                format!(
                    "BASE {}/{}    PATRIOTS {} {}    DRONES {}    STRIKES {}/{}    REBUILDS {}/{}{}",
                    state.base_hp,
                    config.base_hp,
                    state.patriot_count,
                    match state.patriot_mode {
                        PatriotMode::Auto => "ALL TARGETS",
                        PatriotMode::MissilesOnly => "MISSILES ONLY",
                    },
                    mine,
                    state.airstrike_charges,
                    config.airstrike_max_charges,
                    state.drone_rebuild_charges,
                    config.drone_rebuild_max_charges,
                    rebuild,
                )
            }
            HudLine::Mode => {
                let sel = input.selected.len();
                let mode = match input.mode {
                    // What one must know first stands here, whoever reads what is said or not.
                    ClickMode::Select if !prelude && state.convoy_hold && state.tankers_spawned == 0 => match (sel, fingers) {
                        (0, _) => "CONVOY WAITS: choose drones and send them along the lane, then launch it".to_string(),
                        (_, true) => format!("{}: tap the lane to send them, then launch the convoy", drones_selected(sel)),
                        _ => format!("{}: right-click the lane to send them, then launch the convoy", drones_selected(sel)),
                    },
                    ClickMode::Select if sel == 0 && fingers => "NO DRONES SELECTED: tap one, or drag a box".to_string(),
                    ClickMode::Select if sel == 0 => "NO DRONES SELECTED".to_string(),
                    ClickMode::Select if fingers => format!("{}: tap where to send them", drones_selected(sel)),
                    ClickMode::Select => drones_selected(sel),
                    ClickMode::PatrolStart => format!("PATROL: click one end of the route ({sel} drones)"),
                    ClickMode::PatrolEnd { .. } => format!("PATROL: click the other end ({sel} drones)"),
                    ClickMode::Bomb => format!("BOMB: click a target ({sel} drones)"),
                    ClickMode::Airstrike => "AIRSTRIKE: click a target".to_string(),
                    ClickMode::Satellite => "SATELLITE: click where to look".to_string(),
                };
                if fingers { kit::finger_words(&mode) } else { mode }
            }
            HudLine::Banner => match state.outcome {
                None => String::new(),
                Some(outcome) => {
                    *banner_bg = Some(Color::srgba(0.0, 0.0, 0.0, 0.85));
                    color.0 = match outcome {
                        StraitOutcome::Win { .. } => TERM_GREEN,
                        _ => HOSTILE_RED,
                    };
                    let head = match outcome {
                        StraitOutcome::Win { .. } => "CONVOY THROUGH",
                        StraitOutcome::Lose(_) => "MISSION FAILED",
                        StraitOutcome::PreludeOver => "TRANSIT SCRUBBED",
                    };
                    format!("{head}\n{}", outcome.describe(&config))
                }
            },
        };
        if text.0 != s {
            text.0 = s;
        }
        if let (Some(c), Some(mut bg)) = (*banner_bg, bg) {
            bg.0 = c;
        }
    }
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

fn strait_reset_consumed(mut consumed: ResMut<StraitMouseConsumed>) {
    consumed.0 = false;
}

#[allow(clippy::too_many_arguments)]
fn strait_input(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    camera_q: Single<(&Camera, &GlobalTransform, &Projection), With<Camera2d>>,
    mut input: ResMut<StraitInput>,
    mut consumed: ResMut<StraitMouseConsumed>,
    mut orders: ResMut<StraitCommands>,
    state: Res<StraitState>,
    drones: Query<(&StraitDrone, &StraitPos), Without<AlliedDrone>>,
    rts_mode: Option<ResMut<crate::input::InputMode>>,
    buttons: Query<(&Interaction, &StraitButton), Changed<Interaction>>,
    hud: Query<&Interaction>,
    fit: Option<Res<Fit>>,
) {
    let fingers = fit.is_some_and(|f| f.fingers);
    // The strait owns the mouse while it runs.
    consumed.0 = true;
    // Typing into the AI prompt is not a strait order. The RTS keys G and M
    // flip the RTS click mode; there are no RTS units here, so undo it.
    if let Some(mut rts_mode) = rts_mode {
        match *rts_mode {
            crate::input::InputMode::Prompt => return,
            crate::input::InputMode::Normal => {}
            _ => *rts_mode = crate::input::InputMode::Normal,
        }
    }
    let alive: Vec<(u32, StraitPos)> = drones.iter().filter(|(d, _)| d.alive).map(|(d, p)| (d.drone_id, *p)).collect();
    input.selected.retain(|id| alive.iter().any(|(a, _)| a == id));
    if state.mission_complete {
        input.mode = ClickMode::Select;
        return;
    }
    let convoy = state.scenario == StraitScenario::Convoy;
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    // -- Keys, and the buttons that stand for them --
    let clicked = buttons.iter().find(|(i, _)| **i == Interaction::Pressed).map(|(_, b)| b.0);
    let pressed = |key: KeyCode| keys.just_pressed(key) || clicked == Some(key);
    if pressed(KeyCode::KeyQ) {
        input.selected = alive.iter().map(|(id, _)| *id).collect();
    }
    if keys.just_pressed(KeyCode::Escape) {
        if input.mode == ClickMode::Select {
            input.selected.clear();
        }
        input.mode = ClickMode::Select;
    }
    let arm = |key: KeyCode, mode: ClickMode, needs_selection: bool, input: &mut StraitInput| {
        if pressed(key) && (!needs_selection || !input.selected.is_empty()) {
            input.mode = if input.mode == mode { ClickMode::Select } else { mode };
        }
    };
    arm(KeyCode::KeyP, ClickMode::PatrolStart, true, &mut input);
    arm(KeyCode::KeyB, ClickMode::Bomb, true, &mut input);
    if convoy {
        arm(KeyCode::KeyX, ClickMode::Airstrike, false, &mut input);
        // O for orbit: V stays the global voice toggle.
        arm(KeyCode::KeyO, ClickMode::Satellite, false, &mut input);
        if pressed(KeyCode::KeyG) {
            orders.0.extend(group_guard(&input.selected));
        }
        if pressed(KeyCode::KeyM) {
            orders.0.push(StraitCommand::SetPatriotMode { missiles_only: state.patriot_mode == PatriotMode::Auto });
        }
        if pressed(KeyCode::KeyR) {
            orders.0.push(StraitCommand::RebuildDrone);
        }
        if pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
            orders.0.push(if state.convoy_hold { StraitCommand::LaunchAllBoats } else { StraitCommand::HoldBoats });
        }
    }

    // -- Mouse --
    let Some(cursor) = window.cursor_position() else { return };
    let (camera, cam_xf, projection) = *camera_q;
    let Ok(world) = camera.viewport_to_world_2d(cam_xf, cursor) else { return };
    let scale = match projection {
        Projection::Orthographic(o) => o.scale,
        _ => 1.0,
    };
    let (gx, gy) = from_screen(world);
    let (tx, ty) = (gx.round() as i32, gy.round() as i32);
    input.drag_now = world;
    // A press on a button or on the talk is not one on the board.
    let on_board = hud.iter().all(|i| *i == Interaction::None);

    if on_board && mouse.just_pressed(MouseButton::Right) {
        if input.mode != ClickMode::Select {
            input.mode = ClickMode::Select;
        } else {
            orders.0.extend(group_move(&input.selected, (tx, ty)));
        }
        return;
    }

    if on_board && mouse.just_pressed(MouseButton::Left) {
        match input.mode {
            ClickMode::Select => input.drag_start = Some(world),
            ClickMode::PatrolStart => input.mode = ClickMode::PatrolEnd { from: (tx, ty) },
            ClickMode::PatrolEnd { from } => {
                orders.0.extend(group_patrol(&input.selected, from, (tx, ty)));
                input.mode = ClickMode::Select;
            }
            ClickMode::Bomb => {
                orders.0.extend(group_bomb(&input.selected, (tx, ty)));
                input.mode = ClickMode::Select;
            }
            ClickMode::Airstrike => {
                orders.0.push(StraitCommand::CallAirstrike { x: tx, y: ty });
                input.mode = ClickMode::Select;
            }
            ClickMode::Satellite => {
                orders.0.push(StraitCommand::SetSatelliteFocal { x: tx, y: ty });
                input.mode = ClickMode::Select;
            }
        }
    }

    if mouse.just_released(MouseButton::Left)
        && let Some(start) = input.drag_start.take()
    {
        let drag = (world - start).abs();
        let dragged = drag.x.max(drag.y) > 6.0 * scale;
        let reach = if fingers { 20.0 } else { 10.0 } * scale;
        // A tap of a finger on the sea sends who is chosen, and so drops nobody.
        let on_drone = alive.iter().any(|(_, p)| to_screen(p.x, p.y).distance(world) <= reach);
        if fingers && !dragged && !on_drone && !input.selected.is_empty() {
            orders.0.extend(group_move(&input.selected, (tx, ty)));
            return;
        }
        if !shift {
            input.selected.clear();
        }
        if dragged {
            let (min, max) = (start.min(world), start.max(world));
            for (id, p) in &alive {
                let s = to_screen(p.x, p.y);
                if s.cmpge(min).all() && s.cmple(max).all() && !input.selected.contains(id) {
                    input.selected.push(*id);
                }
            }
        } else {
            let hit = alive
                .iter()
                .map(|(id, p)| (*id, to_screen(p.x, p.y).distance(world)))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((id, _)) = hit {
                if let Some(i) = input.selected.iter().position(|s| *s == id) {
                    input.selected.remove(i);
                } else {
                    input.selected.push(id);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

fn sound_of(fx: StraitFx) -> PlaySound {
    let (sound, rate, x, y) = match fx {
        StraitFx::Bomb { x, y } => (Sound::Explosion, 1.15, x, y),
        StraitFx::Airstrike { x, y } => (Sound::Explosion, 0.9, x, y),
        StraitFx::TankerHit { x, y } => (Sound::Collapse, 0.9, x, y),
        StraitFx::TankerLost { x, y } => (Sound::Splash, 0.7, x, y),
        StraitFx::DroneLost { x, y } => (Sound::Splash, 1.2, x, y),
        StraitFx::Intercept { x, y } => (Sound::Zap, 1.0, x, y),
        StraitFx::BaseHit => return PlaySound::new(Sound::Alarm),
    };
    PlaySound::new(sound).at(to_screen(x, y)).rate(rate)
}

fn strait_collect_fx(
    mut state: ResMut<StraitState>,
    mut fx: ResMut<FxQueue>,
    time: Res<Time>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let dt = time.delta_secs();
    for f in fx.0.iter_mut() {
        f.1 += dt;
    }
    fx.0.retain(|f| f.1 < 1.2);
    for f in state.fx.drain(..) {
        sounds.write(sound_of(f));
        fx.0.push((f, 0.0));
    }
}

#[allow(clippy::too_many_arguments)]
fn strait_draw(
    mut gizmos: Gizmos,
    time: Res<Time>,
    state: Res<StraitState>,
    config: Res<StraitConfigRes>,
    vision: Res<StraitVision>,
    coast: Res<Coastline>,
    input: Res<StraitInput>,
    fx: Res<FxQueue>,
    drones: Query<(&StraitDrone, &StraitPos, Has<AlliedDrone>)>,
    tankers: Query<(&StraitTanker, &StraitPos)>,
    launchers: Query<(&StraitLauncher, &StraitPos)>,
    aa: Query<(&StraitAaDrone, &StraitPos)>,
    soldiers: Query<&StraitPos, With<StraitSoldier>>,
    shaheeds: Query<(&StraitShaheed, &StraitPos)>,
    missiles: Query<(&StraitMissile, &StraitPos)>,
) {
    let t = time.elapsed_secs();
    let pulse = 0.6 + 0.4 * (t * 6.0).sin();

    for (a, b) in &coast.0 {
        gizmos.line_2d(*a, *b, Color::srgba(0.15, 0.85, 0.35, 0.65));
    }

    if state.scenario == StraitScenario::Convoy {
        // Shipping lane and the finish line at the east end.
        for y in [28.5, 31.5] {
            gizmos.line_2d(to_screen(0.0, y), to_screen(299.0, y), Color::srgba(0.3, 0.45, 0.9, 0.25));
        }
        gizmos.line_2d(to_screen(299.0, 26.0), to_screen(299.0, 34.0), TANKER_BLUE);
    }

    // Base.
    let base = to_screen(config.base_x as f32, config.base_y as f32);
    gizmos.rect_2d(base, Vec2::splat(4.0 * TILE), TERM_GREEN);
    gizmos.rect_2d(base, Vec2::splat(2.0 * TILE), TERM_GREEN_DIM);

    // Where the lance is sent.
    if let Some((x, y)) = state.mark {
        let at = to_screen(x, y);
        let green = TERM_GREEN.with_alpha(pulse);
        gizmos.circle_2d(at, 9.0 + 5.0 * pulse, green);
        for side in [Vec2::X, Vec2::Y] {
            gizmos.line_2d(at - side * 22.0, at - side * 6.0, green);
            gizmos.line_2d(at + side * 6.0, at + side * 22.0, green);
        }
        if let Some((_, p, _)) = drones.iter().find(|(d, _, allied)| d.alive && !allied) {
            gizmos.line_2d(to_screen(p.x, p.y), at, TERM_GREEN.with_alpha(0.22));
        }
    }

    // Satellite.
    if let Some((x, y, r)) = vision.satellite {
        let c = to_screen(x as f32, y as f32);
        gizmos.circle_2d(c, r as f32 * TILE, SAT_CYAN.with_alpha(0.7));
        gizmos.line_2d(c - Vec2::X * 6.0, c + Vec2::X * 6.0, SAT_CYAN);
        gizmos.line_2d(c - Vec2::Y * 6.0, c + Vec2::Y * 6.0, SAT_CYAN);
    }

    // Drones.
    for (d, p, allied) in drones.iter() {
        if !d.alive {
            continue;
        }
        let s = to_screen(p.x, p.y);
        let color = if allied { WARNING_AMBER } else { TERM_GREEN };
        gizmos.circle_2d(s, 2.5, color);
        if d.bomb_ready && !allied {
            gizmos.circle_2d(s, 0.8, color);
        }
        if !allied {
            gizmos.circle_2d(s, config.drone_vision_radius as f32 * TILE, Color::srgba(0.15, 0.7, 0.25, 0.12));
        }
        if input.selected.contains(&d.drone_id) {
            gizmos.circle_2d(s, 5.5, Color::srgb(0.7, 1.0, 0.7));
        }
        match d.mode {
            DroneMode::BombTarget { x, y } => {
                let tgt = to_screen(x, y);
                gizmos.line_2d(s, tgt, HOSTILE_RED.with_alpha(0.35));
                gizmos.line_2d(tgt + Vec2::new(-3.0, -3.0), tgt + Vec2::new(3.0, 3.0), HOSTILE_RED);
                gizmos.line_2d(tgt + Vec2::new(-3.0, 3.0), tgt + Vec2::new(3.0, -3.0), HOSTILE_RED);
            }
            DroneMode::MoveTo { x, y } if !allied => {
                gizmos.line_2d(s, to_screen(x, y), TERM_GREEN.with_alpha(0.2));
            }
            DroneMode::Patrol if !allied && d.patrol_waypoints.len() > 1 => {
                let w = &d.patrol_waypoints;
                gizmos.line_2d(
                    to_screen(w[0].x as f32, w[0].y as f32),
                    to_screen(w[1].x as f32, w[1].y as f32),
                    TERM_GREEN.with_alpha(0.12),
                );
            }
            DroneMode::GuardBase => {
                gizmos.line_2d(s, base, TERM_GREEN.with_alpha(0.15));
            }
            _ => {}
        }
    }

    // Tankers: blue hulls with one pip per hit point left.
    for (tk, p) in tankers.iter() {
        if tk.arrived || tk.destroyed {
            continue;
        }
        let s = to_screen(p.x, p.y);
        gizmos.rect_2d(s, Vec2::new(10.0, 4.5), TANKER_BLUE);
        for i in 0..tk.hp {
            gizmos.circle_2d(s + Vec2::new(-4.0 + i as f32 * 4.0, 5.0), 0.8, TANKER_BLUE);
        }
    }

    // Shore threats, drawn only where the player has vision.
    for (l, p) in launchers.iter() {
        let hidden = l.phase == LauncherPhase::Hidden;
        if !vision.sees(p, hidden) {
            continue;
        }
        let s = to_screen(p.x, p.y);
        let color = if hidden { HOSTILE_RED.with_alpha(0.5) } else { HOSTILE_RED };
        let (top, bl, br) = (s + Vec2::new(0.0, 6.0), s + Vec2::new(-5.0, -3.5), s + Vec2::new(5.0, -3.5));
        gizmos.line_2d(top, bl, color);
        gizmos.line_2d(bl, br, color);
        gizmos.line_2d(br, top, color);
        if l.phase == LauncherPhase::Firing {
            gizmos.circle_2d(s, 9.0 * pulse, HOSTILE_RED);
        }
    }
    for (a, p) in aa.iter() {
        if !a.alive || !vision.sees(p, false) {
            continue;
        }
        let s = to_screen(p.x, p.y);
        let r = 4.0;
        gizmos.line_2d(s + Vec2::Y * r, s + Vec2::X * r, HOSTILE_RED);
        gizmos.line_2d(s + Vec2::X * r, s - Vec2::Y * r, HOSTILE_RED);
        gizmos.line_2d(s - Vec2::Y * r, s - Vec2::X * r, HOSTILE_RED);
        gizmos.line_2d(s - Vec2::X * r, s + Vec2::Y * r, HOSTILE_RED);
        gizmos.circle_2d(s, config.aa_suppress_range * TILE, HOSTILE_RED.with_alpha(0.25));
    }
    for p in soldiers.iter() {
        if !vision.sees(p, false) {
            continue;
        }
        let s = to_screen(p.x, p.y);
        gizmos.line_2d(s - Vec2::X * 2.5, s + Vec2::X * 2.5, HOSTILE_RED);
        gizmos.line_2d(s - Vec2::Y * 2.5, s + Vec2::Y * 2.5, HOSTILE_RED);
    }

    // Radar tracks: missiles and flying shaheeds always show.
    for (sh, p) in shaheeds.iter() {
        if !sh.alive || (sh.launch_delay > 0 && !vision.sees(p, false)) {
            continue;
        }
        let s = to_screen(p.x, p.y);
        let color = if sh.launch_delay > 0 { WARNING_AMBER.with_alpha(0.5) } else { WARNING_AMBER };
        gizmos.line_2d(s + Vec2::new(-3.0, 2.0), s + Vec2::new(3.0, 0.0), color);
        gizmos.line_2d(s + Vec2::new(-3.0, -2.0), s + Vec2::new(3.0, 0.0), color);
        gizmos.line_2d(s + Vec2::new(-3.0, 2.0), s + Vec2::new(-3.0, -2.0), color);
    }
    for (m, p) in missiles.iter() {
        if let MissileState::InFlight { origin_x, origin_y, .. } = m.state {
            let s = to_screen(p.x, p.y);
            gizmos.line_2d(to_screen(origin_x, origin_y), s, WARNING_AMBER.with_alpha(0.35));
            gizmos.circle_2d(s, 2.0, WARNING_AMBER);
        }
    }

    // Pending airstrikes: a ring that closes as the strike comes in.
    for &(x, y, left) in &state.pending_airstrikes {
        let s = to_screen(x as f32, y as f32);
        let r = config.airstrike_radius as f32 * TILE;
        let k = left as f32 / config.airstrike_delay_ticks.max(1) as f32;
        gizmos.circle_2d(s, r, HOSTILE_RED.with_alpha(0.8));
        gizmos.circle_2d(s, r * (1.0 + 2.0 * k), WARNING_AMBER.with_alpha(0.5));
    }

    // Flashes.
    for &(f, age) in &fx.0 {
        let k = (age / 1.2).clamp(0.0, 1.0);
        let fade = 1.0 - k;
        let (at, color, size) = match f {
            StraitFx::Bomb { x, y } => (to_screen(x, y), WARNING_AMBER, config.drone_bomb_range * TILE),
            StraitFx::Airstrike { x, y } => (to_screen(x, y), HOSTILE_RED, config.airstrike_radius as f32 * TILE * 1.5),
            StraitFx::TankerHit { x, y } => (to_screen(x, y), WARNING_AMBER, 10.0),
            StraitFx::TankerLost { x, y } => (to_screen(x, y), HOSTILE_RED, 22.0),
            StraitFx::DroneLost { x, y } => (to_screen(x, y), HOSTILE_RED, 8.0),
            StraitFx::Intercept { x, y } => (to_screen(x, y), Color::WHITE, 6.0),
            StraitFx::BaseHit => (base, HOSTILE_RED, 20.0),
        };
        gizmos.circle_2d(at, size * (0.4 + k), color.with_alpha(fade));
    }

    // Box selection.
    if let Some(start) = input.drag_start {
        let (min, max) = (start.min(input.drag_now), start.max(input.drag_now));
        gizmos.rect_2d((min + max) / 2.0, max - min, TERM_GREEN.with_alpha(0.6));
    }
}

// ---------------------------------------------------------------------------
// Prelude dialogue
// ---------------------------------------------------------------------------

fn drones_selected(n: usize) -> String {
    format!("{n} DRONE{} SELECTED", if n == 1 { "" } else { "S" })
}

/// The name of each lance stands over its first drone.
fn name_lances(
    drones: Query<(&StraitDrone, &StraitPos, Option<&AlliedDrone>)>,
    lens: Single<&Projection, With<Camera2d>>,
    mut names: Query<(&LanceName, &mut Transform, &mut Visibility)>,
) {
    let zoom = match *lens {
        Projection::Orthographic(lens) => lens.scale,
        _ => 1.0,
    };
    for (name, mut at, mut vis) in &mut names {
        let first = drones.iter().filter(|(d, _, l)| d.alive && l.map(|l| l.lance) == name.0).min_by_key(|(d, ..)| d.drone_id);
        kit::show(&mut vis, first.is_some());
        if let Some((_, p, _)) = first {
            let over = to_screen(p.x, p.y) + Vec2::Y * 15.0 * zoom;
            at.set_if_neq(Transform::from_translation(over.extend(5.0)).with_scale(Vec3::splat(zoom)));
        }
    }
}

/// `opening` and `deploy_hint` in dream_strait.ron speak at ticks 5 and 60: until then nobody knows whether they will.
const WORDS_BEGIN: u64 = 80;
/// Whoever says nothing and does nothing is attacked after this, in ticks.
const LONGEST_WAIT: u64 = 600;

/// In the Strait the enemy waits until Kell and Rex have said what is on the board, or the convoy sails.
fn hear_them_out(mut state: ResMut<StraitState>, air: Res<Air>) {
    let tick = state.mission_tick;
    let waits = state.scenario == StraitScenario::Convoy
        && state.convoy_hold
        && tick < LONGEST_WAIT
        && (tick < WORDS_BEGIN || air.tells());
    if state.enemy_waits != waits {
        state.enemy_waits = waits;
    }
}

/// Prelude beats fire on what happens on the board, not on a clock:
/// Alpha is sent to its mark [11]; it is there [0,1,2]; allies push [3,4]; Delta has lost two [5]; Bravo is down to two [6];
/// eleven down, Rex's "Eleven down. Twelve." [7,8]; thirteen down or the end, the convoy scrubs [9,10].
/// And the board waits for them: nobody more falls before what was lost is told.
fn strait_prelude_dialogue(
    mut state: ResMut<StraitState>,
    air: Res<Air>,
    mut beats: ResMut<PreludeBeats>,
    campaign: Res<CampaignState>,
    allies: Query<(&StraitDrone, &AlliedDrone)>,
    mut writer: MessageWriter<DialogueEvent>,
) {
    if state.scenario != StraitScenario::Prelude {
        return;
    }
    let Some(mission) = campaign.current_mission.as_ref() else { return };
    let mut say = |flag: &mut bool, when: bool, idx: &[usize]| {
        if *flag || !when {
            return;
        }
        *flag = true;
        let lines: Vec<_> = idx.iter().filter_map(|&i| mission.dialogue.get(i).cloned()).collect();
        if !lines.is_empty() {
            writer.write(DialogueEvent { lines, manner: Manner::Story });
        }
    };
    let lost = state.allies_lost;
    say(&mut beats.alpha, state.mission_tick >= 2, &[11]);
    say(&mut beats.opening, state.mark.is_none() || state.mission_tick >= 120, &[0, 1, 2]);
    say(&mut beats.push, state.allies_pushing, &[3, 4]);
    // What they say of their birds is what the board shows.
    let flying = |lance: u8| allies.iter().filter(|(d, l)| d.alive && l.lance == lance).count();
    say(&mut beats.delta, state.allies_pushing && flying(2) <= 3, &[5]);
    say(&mut beats.bravo, state.allies_pushing && flying(0) <= 2, &[6]);
    say(&mut beats.cascade, lost >= 11 || state.mission_complete, &[7, 8]);
    say(&mut beats.scrub, lost >= 13 || state.mission_complete, &[9, 10]);
    let told = |line: usize| mission.dialogue.get(line).is_none_or(|l| air.told(&l.text));
    let down = if !told(7) { 11 } else if !told(8) { 12 } else if !told(9) { 13 } else { 16 };
    let delta = if !told(5) { 3 } else if !told(6) { 2 } else { 0 };
    let up = (16 - down, [2, 0, delta]);
    if state.allies_up != up {
        state.allies_up = up;
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;
    use cc_core::mission::MissionDefinition;

    fn mission(ron_str: &str) -> MissionDefinition {
        ron::from_str(ron_str).expect("mission parses")
    }

    /// The client lifecycle without a window: campaign phase drives start/stop.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Time::<Fixed>::from_hz(10.0))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .insert_resource(ClearColor::default())
            .insert_resource(CampaignState::default())
            // SimPlugin provides this in the game; input and sim gate on it.
            .insert_resource(cc_sim::resources::GameState::Playing)
            .add_message::<DialogueEvent>()
            .add_plugins(StraitSimPlugin)
            .init_resource::<StraitSession>()
            .add_systems(Update, strait_lifecycle);
        app
    }

    fn enter(app: &mut App, m: MissionDefinition) {
        let mut c = app.world_mut().resource_mut::<CampaignState>();
        c.load_mission(m);
        c.phase = CampaignPhase::InMission;
    }

    #[test]
    fn the_hud_lists_one_tip_per_failure_and_none_on_the_first_pass() {
        assert_eq!(earned_tips_text(0), None);
        let one = earned_tips_text(1).unwrap();
        assert!(one.contains("SHORE:") && !one.contains("WAIT:"), "{one}");
        let all = earned_tips_text(12).unwrap();
        for tag in ["SHORE:", "WAIT:", "PATRIOTS:", "GUARD:", "AA:"] {
            assert!(all.contains(tag), "{tag} missing from {all}");
        }
    }

    #[test]
    fn coordinates_round_trip() {
        let (x, y) = from_screen(to_screen(37.0, 12.0));
        assert!((x - 37.0).abs() < 1e-4 && (y - 12.0).abs() < 1e-4);
    }

    /// Regression: `StraitState` was never reset, so after the prelude the
    /// strait mission loaded already finished and never started.
    #[test]
    fn prelude_then_strait_starts_fresh() {
        let mut app = app();
        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_strait_prelude.ron")));
        app.update();
        assert_eq!(app.world().resource::<StraitState>().scenario, StraitScenario::Prelude);
        for _ in 0..4_000 {
            app.update();
            if app.world().resource::<StraitState>().reported {
                break;
            }
        }
        assert!(app.world().resource::<StraitState>().mission_complete);

        // The campaign moves on (debrief), then loads the strait.
        app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::Debriefing;
        app.update();
        assert!(app.world().get_resource::<StraitState>().is_none(), "torn down between missions");
        assert_eq!(app.world().resource::<ClearColor>().0, ClearColor::default().0, "clear color restored");

        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_strait.ron")));
        for _ in 0..20 {
            app.update();
        }
        let s = app.world().resource::<StraitState>();
        assert_eq!(s.scenario, StraitScenario::Convoy);
        assert!(!s.mission_complete);
        assert!(s.mission_tick > 0, "the strait sim runs");
        assert_eq!(s.drones_alive, StraitConfig::default().initial_patrol_drones);
    }

    /// Regression: the Strait kept running behind PAUSED (missiles, tankers,
    /// the convoy clock).
    #[test]
    fn strait_freezes_while_paused() {
        use cc_sim::resources::GameState;
        let mut app = app();
        freeze_when_paused(&mut app);
        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_strait.ron")));
        for _ in 0..20 {
            app.update();
        }
        let tick = |app: &App| app.world().resource::<StraitState>().mission_tick;
        let before = tick(&app);
        assert!(before > 0, "the strait sim runs");
        *app.world_mut().resource_mut::<GameState>() = GameState::Paused;
        for _ in 0..50 {
            app.update();
        }
        assert_eq!(tick(&app), before, "Strait advanced under the pause menu");
        *app.world_mut().resource_mut::<GameState>() = GameState::Playing;
        for _ in 0..10 {
            app.update();
        }
        assert!(tick(&app) > before, "resumed");
    }

    /// A retry that reloads the same mission without leaving InMission still
    /// gets a fresh attempt.
    #[test]
    fn reloading_the_mission_restarts_the_attempt() {
        let mut app = app();
        let m = mission(include_str!("../../../assets/campaign/dream_strait.ron"));
        enter(&mut app, m.clone());
        app.update();
        app.world_mut().resource_mut::<StraitState>().tankers_destroyed = 5;
        for _ in 0..5 {
            app.update();
        }
        assert!(app.world().resource::<StraitState>().mission_complete);

        enter(&mut app, m);
        app.update();
        let s = app.world().resource::<StraitState>();
        assert!(!s.mission_complete);
        assert_eq!(s.tankers_destroyed, 0);
    }

    /// The briefing prints every objective; none may name a mechanic the
    /// player cannot use (zero-days are hidden, see TDL.md).
    #[test]
    fn briefing_objectives_name_only_playable_mechanics() {
        for m in [
            mission(include_str!("../../../assets/campaign/dream_strait.ron")),
            mission(include_str!("../../../assets/campaign/dream_strait_prelude.ron")),
        ] {
            for o in &m.objectives {
                let d = o.description.to_lowercase();
                assert!(!d.contains("zero-day") && !d.contains("compute"), "{}: {}", m.id, o.description);
            }
        }
    }

    /// Leaving the strait for any other mission removes the sim and puts the
    /// camera back where the strait found it.
    #[test]
    fn other_missions_have_no_strait_state() {
        let mut app = app();
        let before = Transform::from_xyz(640.0, -320.0, 999.0);
        let cam = app.world_mut().spawn((Camera2d, before)).id();
        let scale = |app: &App| match app.world().get::<Projection>(cam) {
            Some(Projection::Orthographic(o)) => o.scale,
            _ => panic!("orthographic camera"),
        };
        let scale_before = scale(&app);

        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_strait.ron")));
        app.update();
        assert!(app.world().get_resource::<StraitState>().is_some());
        assert_ne!(*app.world().get::<Transform>(cam).unwrap(), before, "the strait frames the board");

        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_lake.ron")));
        app.update();
        assert!(app.world().get_resource::<StraitState>().is_none());
        assert_eq!(*app.world().get::<Transform>(cam).unwrap(), before, "camera restored");
        assert_eq!(scale(&app), scale_before, "zoom restored");
    }

    /// Regression: the strait hides the minimap, but its click handler still
    /// read the bottom-left corner. A click there moved the camera to the iso
    /// map, off the strait board, with no way back.
    #[test]
    fn a_click_where_the_hidden_minimap_sits_keeps_the_board_framed() {
        use crate::renderer::minimap::{MinimapClickConsumed, MinimapNode, minimap_click};
        let mut app = app();
        let cam = app.world_mut().spawn((Camera2d, Transform::default())).id();
        app.world_mut().spawn((MinimapNode, Visibility::Inherited));
        let mut window = Window::default(); // 1280x720
        window.set_cursor_position(Some(Vec2::new(100.0, 690.0))); // inside the minimap rect
        app.world_mut().spawn(window);
        app.insert_resource(ButtonInput::<MouseButton>::default())
            .init_resource::<MinimapClickConsumed>()
            .init_resource::<crate::input::InputMode>()
            .init_resource::<cc_sim::resources::CommandQueue>()
            .init_resource::<crate::renderer::camera::View>()
            .insert_resource(cc_sim::resources::MapResource { map: cc_core::map::GameMap::new(300, 60) })
            .add_systems(Update, minimap_click.after(strait_lifecycle));

        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_strait.ron")));
        app.update();
        let framed = *app.world().get::<Transform>(cam).unwrap();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        let after = *app.world().get::<Transform>(cam).unwrap();
        assert_eq!(after.translation, framed.translation, "camera left the board");
        assert!(!app.world().resource::<MinimapClickConsumed>().0, "the click reaches the strait");
    }

    /// Regression: the view is kept over the map in every mission, and the
    /// strait's board lies far from the map, so the mission was a black screen.
    #[test]
    fn the_view_stays_on_the_board() {
        let mut app = app();
        let cam = app.world_mut().spawn((Camera2d, Transform::default())).id();
        app.world_mut().spawn(Window::default());
        app.insert_resource(ButtonInput::<KeyCode>::default())
            .add_message::<bevy::input::mouse::MouseWheel>()
            .init_resource::<crate::input::InputMode>()
            .init_resource::<crate::renderer::camera::View>()
            .insert_resource(cc_sim::resources::MapResource { map: cc_core::map::GameMap::new(300, 60) })
            .add_systems(Update, crate::renderer::camera::camera_system.after(strait_lifecycle));

        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_strait.ron")));
        for _ in 0..3 {
            app.update();
        }
        let eye = app.world().get::<Transform>(cam).unwrap().translation.truncate();
        assert!((eye - BOARD_CENTER).abs().cmple(Vec2::new(10.0, 120.0)).all(), "looking at {eye}");
        // Panning as far as it goes does not lose it either.
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ArrowRight);
        for _ in 0..600 {
            app.update();
        }
        let eye = app.world().get::<Transform>(cam).unwrap().translation.x;
        assert!(eye > BOARD_CENTER.x && eye <= BOARD_CENTER.x + 150.0 * TILE, "looking at {eye}");
    }

    /// The mouse alone can give every order the keys give, and a press on a
    /// button is not one on the board under it.
    #[test]
    fn the_buttons_give_the_orders() {
        let mut app = app();
        app.add_plugins(bevy::input::InputPlugin);
        add_strait_input(&mut app);
        app.world_mut().spawn(Camera2d);
        app.world_mut().spawn(Window::default());
        enter(&mut app, mission(include_str!("../../../assets/campaign/dream_strait.ron")));
        app.update();
        let press = |app: &mut App, code: KeyCode| {
            let mut buttons = app.world_mut().query::<(&StraitButton, &mut Interaction)>();
            let (_, mut it) = buttons.iter_mut(app.world_mut()).find(|(b, _)| b.0 == code).expect("a button");
            *it = Interaction::Pressed;
            app.update();
            for (_, mut it) in buttons.iter_mut(app.world_mut()) {
                *it = Interaction::None;
            }
            app.update();
        };
        press(&mut app, KeyCode::KeyB);
        assert_eq!(app.world().resource::<StraitInput>().mode, ClickMode::Select, "nobody is chosen to bomb");
        press(&mut app, KeyCode::KeyQ);
        assert_eq!(app.world().resource::<StraitInput>().selected.len(), 20);
        press(&mut app, KeyCode::KeyB);
        assert_eq!(app.world().resource::<StraitInput>().mode, ClickMode::Bomb);
        press(&mut app, KeyCode::KeyX);
        assert_eq!(app.world().resource::<StraitInput>().mode, ClickMode::Airstrike);
        press(&mut app, KeyCode::Enter);
        assert!(!app.world().resource::<StraitState>().convoy_hold, "the convoy sails");
    }
}
