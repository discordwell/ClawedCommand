//! Plays a scenario into the running app the way a player would: keyboard and mouse messages
//! (read by Bevy's own input systems), a virtual cursor, and voice transcripts. Checks conditions,
//! saves screenshots, and writes `report.json` before asking the app to exit.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::ecs::system::SystemState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey, NativeKeyCode};
use bevy::input::mouse::MouseButtonInput;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;

use cc_core::components::{Dead, HeroIdentity, Owner, Position};
use cc_core::coords::{GridPos, WorldPos};
use cc_sim::resources::MapResource;

use super::EXIT_HUNG;
use super::report::{Failure, Report, RunResult, SharedReport, StepRecord, StepStatus};
use super::timing;
use super::scenario::{KeyName, Scenario, Step, Target, key_code_from_name};
use crate::LOCAL_PLAYER;
use crate::explore::pointer::Pictures;
use crate::probe::{clickable_ancestor, node_center, visible_text_nodes, world_to_viewport};
use crate::renderer::minimap::{MinimapNode, to_minimap};

/// How long a screenshot may take to reach disk before its step fails. The first one on a busy
/// machine without a graphics card takes its time.
const SHOT_TIMEOUT: Duration = Duration::from_secs(60);
/// Extra wall time past the scenario timeout before the watchdog thread kills a stuck process.
const WATCHDOG_GRACE: Duration = Duration::from_secs(30);

#[derive(Resource)]
pub struct Runner {
    scenario: Scenario,
    out_dir: PathBuf,
    report: SharedReport,
    started: Instant,
    frame: u64,
    step: usize,
    /// Frames spent in the current step; 0 on its first frame.
    step_frame: u32,
    step_start_frame: u64,
    step_start_game: f64,
    step_start_wall: Instant,
    /// Where the current click step aims, resolved on its first frame.
    click_at: Option<Vec2>,
    /// The frame of the step in which its button goes down.
    press_frame: u32,
    /// A `WalkTo` in progress.
    walk: Option<Walk>,
    /// Logical cursor position injected this frame; `clear_injected_cursor` removes it in
    /// `PostUpdate`, so bevy_winit's `changed_windows` (in `Last`) never sees it and never warps
    /// the real OS cursor.
    cursor: Option<Vec2>,
    ending: Option<Ending>,
    exit_sent: bool,
    /// `CC_SCENARIO_DRAW=shots`: leave out the drawing of frames nobody looks
    /// at, which on a machine without a graphics card is nearly all the time.
    only_shots: bool,
}

struct Ending {
    failure: Failure,
    since: Instant,
}

/// Screenshot paths whose PNG has been written.
#[derive(Resource, Default)]
pub struct CapturedShots(HashSet<PathBuf>);

enum Progress {
    Running,
    Done {
        detail: String,
        screenshot: Option<PathBuf>,
    },
    Failed {
        message: String,
        observed: Option<String>,
    },
}

fn done(detail: impl Into<String>) -> Progress {
    Progress::Done {
        detail: detail.into(),
        screenshot: None,
    }
}

fn failed(message: impl Into<String>, observed: Option<String>) -> Progress {
    Progress::Failed {
        message: message.into(),
        observed,
    }
}

impl Runner {
    pub fn new(scenario: Scenario, out_dir: PathBuf, report: SharedReport) -> Self {
        Self {
            scenario,
            out_dir,
            report,
            started: Instant::now(),
            frame: 0,
            step: 0,
            step_frame: 0,
            step_start_frame: 0,
            step_start_game: 0.0,
            step_start_wall: Instant::now(),
            click_at: None,
            press_frame: 0,
            walk: None,
            cursor: None,
            ending: None,
            exit_sent: false,
            only_shots: std::env::var("CC_SCENARIO_DRAW").is_ok_and(|v| v == "shots"),
        }
    }

    /// Whether somebody looks at this frame. One in twenty is drawn all the
    /// same, so that everything a picture needs is there when one is taken.
    fn looked_at(&self) -> bool {
        !self.only_shots
            || self.frame % 20 == 0
            || self.ending.is_some()
            || matches!(self.scenario.steps.get(self.step), Some(Step::Shot(_) | Step::Timing(_)))
    }

    fn frame_update(&mut self, world: &mut World) {
        self.frame += 1;
        self.cursor = None;
        if self.exit_sent {
            return;
        }
        self.sync_totals(world);
        if self.ending.is_some() {
            self.try_end(world);
            return;
        }
        let timeout = self.scenario.timeout_secs;
        if self.started.elapsed().as_secs_f32() > timeout {
            self.fail(world, format!("scenario timeout: {timeout} s of wall time used"), None);
            return;
        }
        let Some(step) = self.scenario.steps.get(self.step).cloned() else {
            self.end(world, RunResult::Pass, 0, None);
            return;
        };
        match self.play(world, &step) {
            Progress::Running => self.step_frame += 1,
            Progress::Done { detail, screenshot } => {
                eprintln!(
                    "[scenario] step {} ok (frame {}, game {:.2}s): {step:?} {detail}",
                    self.step,
                    self.frame,
                    game_secs(world)
                );
                self.record(world, StepStatus::Pass, detail, None, screenshot);
                self.step += 1;
                self.step_frame = 0;
                self.step_start_frame = self.frame + 1;
                self.click_at = None;
                self.walk = None;
            }
            Progress::Failed { message, observed } => self.fail(world, message, observed),
        }
        if let Some(pos) = self.cursor {
            set_cursor(world, Some(pos));
        }
    }

    fn play(&mut self, world: &mut World, step: &Step) -> Progress {
        let f = self.step_frame;
        if f == 0 {
            self.step_start_game = game_secs(world);
            self.step_start_wall = Instant::now();
        }
        let waited = game_secs(world) - self.step_start_game;
        match step {
            Step::WaitUntil(cond, secs) => {
                let o = cond.eval(world);
                if o.holds {
                    done(o.observed)
                } else if waited > f64::from(*secs) {
                    failed(format!("condition still false after {secs} game s"), Some(o.observed))
                } else {
                    Progress::Running
                }
            }
            Step::Assert(cond) => {
                let o = cond.eval(world);
                if o.holds {
                    done(o.observed)
                } else {
                    failed("assertion is false", Some(o.observed))
                }
            }
            Step::WaitFrames(n) => {
                if f >= *n {
                    done("")
                } else {
                    Progress::Running
                }
            }
            Step::Wait(secs) => {
                if waited >= f64::from(*secs) {
                    done("")
                } else {
                    Progress::Running
                }
            }
            Step::Key(KeyName(code)) => {
                if f == 0 {
                    send_key(world, *code, ButtonState::Pressed);
                    Progress::Running
                } else {
                    send_key(world, *code, ButtonState::Released);
                    done("")
                }
            }
            Step::HoldKey(KeyName(code), frames) => {
                if f == 0 {
                    send_key(world, *code, ButtonState::Pressed);
                    Progress::Running
                } else if f >= (*frames).max(1) {
                    send_key(world, *code, ButtonState::Released);
                    done("")
                } else {
                    Progress::Running
                }
            }
            Step::PressUntil(KeyName(code), cond, max_presses) => {
                // Three frames per press: check (and press), release, let the game react.
                match f % 3 {
                    0 => {
                        let o = cond.eval(world);
                        let presses = f / 3;
                        if o.holds {
                            done(format!("{presses} presses: {}", o.observed))
                        } else if presses >= *max_presses {
                            failed(
                                format!("condition still false after {presses} presses"),
                                Some(o.observed),
                            )
                        } else {
                            send_key(world, *code, ButtonState::Pressed);
                            Progress::Running
                        }
                    }
                    1 => {
                        send_key(world, *code, ButtonState::Released);
                        Progress::Running
                    }
                    _ => Progress::Running,
                }
            }
            Step::TypeText(text) => {
                let chars: Vec<char> = text.chars().collect();
                let i = (f / 2) as usize;
                let Some(&c) = chars.get(i) else {
                    return done("");
                };
                if f % 2 == 0 {
                    send_char(world, c, ButtonState::Pressed);
                    Progress::Running
                } else {
                    send_char(world, c, ButtonState::Released);
                    if i + 1 == chars.len() {
                        done("")
                    } else {
                        Progress::Running
                    }
                }
            }
            Step::Click(target) => self.click(world, target, MouseButton::Left, waited),
            Step::WalkTo(x, y) => self.walk_to(world, GridPos::new(*x, *y), waited),
            Step::FollowGoal(cond, secs) => {
                let o = cond.eval(world);
                if o.holds {
                    let clicks = self.walk.as_ref().map_or(0, |w| w.clicks);
                    done(format!("{clicks} clicks: {}", o.observed))
                } else if waited > f64::from(*secs) {
                    let goal = world.resource::<crate::ui::goals::GoalLine>().text().to_string();
                    failed(format!("condition still false after {secs} game s, goal {goal:?}"), Some(o.observed))
                } else {
                    self.follow_goal(world);
                    Progress::Running
                }
            }
            Step::RightClick(target) => self.click(world, target, MouseButton::Right, waited),
            Step::Voice(text) => send_voice(world, text),
            Step::StraitPolicy(level) => start_strait_policy(world, *level),
            Step::Shot(name) => self.shot(world, name),
            Step::Log(msg) => done(msg.clone()),
            Step::Timing(frames) => {
                if f == 0 {
                    timing::start(world);
                    Progress::Running
                } else if f >= *frames {
                    done(timing::report(world))
                } else {
                    Progress::Running
                }
            }
        }
    }

    /// Hover, press, release, then let the cursor go.
    fn click(&mut self, world: &mut World, target: &Target, button: MouseButton, waited: f64) -> Progress {
        // Nobody is on a button in the moment it comes up, and some take no click that early.
        let reach = if matches!(target, Target::UiText(_)) { 0.2 } else { 0.0 };
        if self.step_frame == 0 || waited < reach {
            return match resolve_target(world, target) {
                Ok(pos) => {
                    self.click_at = Some(pos);
                    self.cursor = Some(pos);
                    self.press_frame = self.step_frame + 1;
                    Progress::Running
                }
                Err(e) => failed(e, None),
            };
        }
        let Some(pos) = self.click_at else {
            return failed("click target lost", None);
        };
        match self.step_frame - self.press_frame {
            0 | 1 => {
                self.cursor = Some(pos);
                let state = if self.step_frame == self.press_frame {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                if let Some(window) = primary_window(world) {
                    world.write_message(MouseButtonInput {
                        button,
                        state,
                        window,
                    });
                }
                Progress::Running
            }
            _ => done(format!("{button:?} at ({:.0}, {:.0})", pos.x, pos.y)),
        }
    }

    /// One frame of a `WalkTo`: click toward the target along the shortest path, as a player
    /// clicks a visible spot on the way, until the hero arrives.
    fn walk_to(&mut self, world: &mut World, target: GridPos, waited: f64) -> Progress {
        const ARRIVED: f32 = 1.5;
        const BUDGET_SECS: f64 = 180.0;
        let Some(hero) = explore_hero_tile(world) else {
            return failed("WalkTo needs an explore scene hero", None);
        };
        let dist = (((hero.x - target.x).pow(2) + (hero.y - target.y).pow(2)) as f32).sqrt();
        let walk = self.walk.get_or_insert_with(Walk::default);
        if dist <= ARRIVED && walk.click_frame.is_none() {
            return done(format!("at ({}, {}) after {} clicks", hero.x, hero.y, walk.clicks));
        }
        if waited > BUDGET_SECS {
            return failed(
                format!("hero still {dist:.1} tiles away after {BUDGET_SECS} game s and {} clicks", walk.clicks),
                Some(format!("hero at ({}, {})", hero.x, hero.y)),
            );
        }
        // A click in progress: hover, press, release. The view moves along with the hero, so the
        // tile is looked up anew, and a tile that something has moved over is left alone.
        if let Some(n) = walk.click_frame {
            let tile = walk.waypoint.expect("waypoint set with the click");
            let pos = match world_to_viewport(world, WorldPos::from_grid(tile)) {
                Ok(pos) if n != 1 || !is_taken(world, tile, pos) => pos,
                _ => {
                    let walk = self.walk.as_mut().expect("set above");
                    (walk.click_frame, walk.waypoint) = (None, None);
                    return Progress::Running;
                }
            };
            self.cursor = Some(pos);
            if n == 1 || n == 2 {
                let state = if n == 1 { ButtonState::Pressed } else { ButtonState::Released };
                if let Some(window) = primary_window(world) {
                    world.write_message(MouseButtonInput { button: MouseButton::Left, state, window });
                }
            }
            let walk = self.walk.as_mut().expect("set above");
            walk.click_frame = if n >= 2 { None } else { Some(n + 1) };
            return Progress::Running;
        }
        // The player waits while a script or a dialogue runs.
        let can_move = world
            .get_resource::<crate::explore::ExploreState>()
            .is_some_and(|s| s.player_can_move())
            && !world.get_resource::<crate::ui::dialogue::DialogueState>().is_some_and(|d| d.active);
        let walk = self.walk.as_mut().expect("set above");
        if walk.last_tile == Some(hero) {
            walk.still_frames += 1;
        } else {
            walk.still_frames = 0;
            walk.last_tile = Some(hero);
        }
        let reached_waypoint = walk.waypoint.is_some_and(|w| (w.x - hero.x).abs().max((w.y - hero.y).abs()) <= 1);
        let needs_click = walk.waypoint.is_none() || reached_waypoint || walk.still_frames > 30;
        if !can_move || !needs_click {
            return Progress::Running;
        }
        match walk_waypoint(world, hero, target) {
            Ok((tile, pos)) => {
                let walk = self.walk.as_mut().expect("set above");
                walk.waypoint = Some(tile);
                walk.click_frame = Some(0);
                walk.still_frames = 0;
                walk.clicks += 1;
                self.cursor = Some(pos);
                Progress::Running
            }
            Err(e) => failed(e, Some(format!("hero at ({}, {})", hero.x, hero.y))),
        }
    }

    /// One frame of a `FollowGoal`: whenever nothing goes on by itself, a click on what the
    /// arrow points at, or on the talk.
    fn follow_goal(&mut self, world: &mut World) {
        let talk = world.get_resource::<crate::ui::dialogue::DialogueState>().is_some_and(|d| d.active);
        let free = world
            .get_resource::<crate::explore::ExploreState>()
            .is_some_and(|s| s.player_can_move() && s.interact_request.is_none());
        let tip = world.resource::<crate::ui::goals::GoalLine>().tip;
        let hero = explore_hero_tile(world);
        let walk = self.walk.get_or_insert_with(Walk::default);
        if let (Some(n), Some(pos)) = (walk.click_frame, walk.aim) {
            self.cursor = Some(pos);
            walk.click_frame = if n >= 2 { None } else { Some(n + 1) };
            if let (1 | 2, Some(window)) = (n, primary_window(world)) {
                let state = if n == 1 { ButtonState::Pressed } else { ButtonState::Released };
                world.write_message(MouseButtonInput { button: MouseButton::Left, state, window });
            }
            return;
        }
        walk.still_frames = if walk.last_tile == hero { walk.still_frames + 1 } else { 0 };
        walk.last_tile = hero;
        let aim = if talk { Some(Vec2::new(640.0, 300.0)) } else { tip.filter(|_| free && walk.still_frames > 10) };
        if let Some(aim) = aim {
            (walk.aim, walk.click_frame, walk.still_frames) = (Some(aim), Some(0), 0);
            walk.clicks += 1;
            self.cursor = Some(aim);
        }
    }

    fn shot(&mut self, world: &mut World, name: &str) -> Progress {
        let path = self.out_dir.join(format!("{name}.png"));
        if self.step_frame == 0 {
            take_shot(world, path);
            return Progress::Running;
        }
        if world.resource::<CapturedShots>().0.contains(&path) {
            if path.exists() {
                Progress::Done {
                    detail: path.display().to_string(),
                    screenshot: Some(path),
                }
            } else {
                failed(format!("screenshot not written: {}", path.display()), None)
            }
        } else if self.step_start_wall.elapsed() > SHOT_TIMEOUT {
            failed(format!("screenshot not captured within {} s", SHOT_TIMEOUT.as_secs()), None)
        } else {
            Progress::Running
        }
    }

    /// Records the failure, takes `FAIL_<step>.png`, and ends the run once it is on disk.
    fn fail(&mut self, world: &mut World, message: String, observed: Option<String>) {
        let shot = self.out_dir.join(format!("FAIL_{:02}.png", self.step));
        take_shot(world, shot.clone());
        let step = self.scenario.steps.get(self.step).cloned();
        eprintln!(
            "[scenario] step {} FAILED (frame {}): {}: {message}{}",
            self.step,
            self.frame,
            step.as_ref().map(|s| format!("{s:?}")).unwrap_or_default(),
            observed
                .as_ref()
                .map(|o| format!(" (observed: {o})"))
                .unwrap_or_default()
        );
        if step.is_some() {
            self.record(
                world,
                StepStatus::Fail,
                message.clone(),
                observed.clone(),
                Some(shot.clone()),
            );
        }
        self.ending = Some(Ending {
            failure: Failure {
                step: step.is_some().then_some(self.step),
                message,
                observed,
                screenshot: Some(shot.display().to_string()),
            },
            since: Instant::now(),
        });
    }

    fn try_end(&mut self, world: &mut World) {
        let Some(ending) = &self.ending else {
            return;
        };
        let shot = ending.failure.screenshot.clone().map(PathBuf::from);
        let flushed = shot
            .as_ref()
            .is_none_or(|p| world.resource::<CapturedShots>().0.contains(p));
        if !flushed && ending.since.elapsed() < SHOT_TIMEOUT {
            return;
        }
        let mut failure = self.ending.take().unwrap().failure;
        if !shot.is_some_and(|p| p.exists()) {
            failure.screenshot = None;
        }
        self.end(world, RunResult::Fail, super::EXIT_FAIL, Some(failure));
    }

    fn end(&mut self, world: &mut World, result: RunResult, code: i32, failure: Option<Failure>) {
        self.sync_totals(world);
        {
            let mut report = self.report.lock().unwrap();
            let recorded = report.steps.len();
            for (index, step) in self.scenario.steps.iter().enumerate().skip(recorded) {
                report.steps.push(StepRecord {
                    index,
                    step: format!("{step:?}"),
                    status: StepStatus::NotRun,
                    start_frame: 0,
                    end_frame: 0,
                    game_secs: 0.0,
                    wall_secs: 0.0,
                    took_game_secs: 0.0,
                    detail: String::new(),
                    observed: None,
                    screenshot: None,
                });
            }
            report.finish(result, code, failure);
            if let Err(e) = report.write(&self.out_dir) {
                eprintln!("[scenario] cannot write report: {e}");
            }
            eprintln!("[scenario] {}", report.summary);
            eprintln!("[scenario] report: {}", self.out_dir.join("report.json").display());
        }
        set_cursor(world, None);
        self.exit_sent = true;
        world.write_message(AppExit::from_code(code.clamp(0, 255) as u8));
    }

    fn record(
        &mut self,
        world: &World,
        status: StepStatus,
        detail: String,
        observed: Option<String>,
        screenshot: Option<PathBuf>,
    ) {
        let game = game_secs(world);
        let mut report = self.report.lock().unwrap();
        let screenshot = screenshot.map(|p| p.display().to_string());
        if let Some(s) = &screenshot {
            report.screenshots.push(s.clone());
        }
        report.steps.push(StepRecord {
            index: self.step,
            step: format!("{:?}", self.scenario.steps[self.step]),
            status,
            start_frame: self.step_start_frame,
            end_frame: self.frame,
            game_secs: game,
            wall_secs: self.started.elapsed().as_secs_f64(),
            took_game_secs: game - self.step_start_game,
            detail,
            observed,
            screenshot,
        });
    }

    fn sync_totals(&self, world: &World) {
        let mut report = self.report.lock().unwrap();
        report.frames = self.frame;
        report.game_secs = game_secs(world);
        report.wall_secs = self.started.elapsed().as_secs_f64();
    }
}

/// Runs one frame of the scenario. Scheduled in `PreUpdate` before Bevy's input systems, so the
/// key and button messages it writes become `ButtonInput` presses this same frame.
pub fn drive(world: &mut World) {
    world.resource_scope(|world, mut runner: Mut<Runner>| {
        let before = runner.looked_at();
        runner.frame_update(world);
        let draw = before || runner.looked_at();
        for mut camera in world.query::<&mut Camera>().iter_mut(world) {
            camera.is_active = draw;
        }
    });
}

/// Takes back the virtual cursor once the frame's input and game systems have read it.
pub fn clear_injected_cursor(
    runner: Res<Runner>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if runner.cursor.is_some() {
        for mut window in &mut windows {
            window.bypass_change_detection().set_cursor_position(None);
        }
    }
}

fn game_secs(world: &World) -> f64 {
    world.resource::<Time<Virtual>>().elapsed_secs_f64()
}

fn primary_window(world: &mut World) -> Option<Entity> {
    world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .ok()
}

fn set_cursor(world: &mut World, pos: Option<Vec2>) {
    let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
    if let Ok(mut window) = windows.single_mut(world) {
        // Bypass change detection: a changed Window makes bevy_winit move the real OS cursor.
        window.bypass_change_detection().set_cursor_position(pos);
    }
}

fn take_shot(world: &mut World, path: PathBuf) {
    let mut save = save_to_disk(path.clone());
    world.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>, mut shots: ResMut<CapturedShots>| {
            save(captured);
            shots.0.insert(path.clone());
        },
    );
}

fn send_voice(world: &mut World, text: &str) -> Progress {
    #[cfg(feature = "native")]
    {
        let sent = world.write_message(cc_voice::events::VoiceCommandEvent::heard(text.to_string()));
        if sent.is_some() {
            done(format!("said {text:?}"))
        } else {
            failed("voice messages are not registered (no VoicePlugin)", None)
        }
    }
    #[cfg(not(feature = "native"))]
    {
        let _ = (world, text);
        failed("voice is not compiled in (needs the `native` feature)", None)
    }
}

fn send_key(world: &mut World, key_code: KeyCode, state: ButtonState) {
    let (logical_key, text) = logical_key(key_code);
    send_keyboard(world, key_code, logical_key, text, state);
}

/// Punctuation keys of a US keyboard and the character each types unshifted.
const PUNCTUATION: [(KeyCode, char); 11] = [
    (KeyCode::Slash, '/'),
    (KeyCode::Minus, '-'),
    (KeyCode::Equal, '='),
    (KeyCode::Comma, ','),
    (KeyCode::Period, '.'),
    (KeyCode::Semicolon, ';'),
    (KeyCode::Quote, '\''),
    (KeyCode::BracketLeft, '['),
    (KeyCode::BracketRight, ']'),
    (KeyCode::Backslash, '\\'),
    (KeyCode::Backquote, '`'),
];

fn send_char(world: &mut World, c: char, state: ButtonState) {
    let key_code = match c {
        ' ' => KeyCode::Space,
        c if c.is_ascii_alphabetic() => {
            key_code_from_name(&format!("Key{}", c.to_ascii_uppercase())).unwrap()
        }
        c if c.is_ascii_digit() => key_code_from_name(&format!("Digit{c}")).unwrap(),
        c => PUNCTUATION
            .iter()
            .find(|(_, p)| *p == c)
            .map(|(k, _)| *k)
            .unwrap_or(KeyCode::Unidentified(NativeKeyCode::Unidentified)),
    };
    let logical = if c == ' ' {
        Key::Space
    } else {
        Key::Character(c.to_string().into())
    };
    send_keyboard(world, key_code, logical, Some(c.to_string()), state);
}

fn send_keyboard(
    world: &mut World,
    key_code: KeyCode,
    logical_key: Key,
    text: Option<String>,
    state: ButtonState,
) {
    let Some(window) = primary_window(world) else {
        return;
    };
    let text = match state {
        ButtonState::Pressed => text.map(Into::into),
        ButtonState::Released => None,
    };
    world.write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text,
        repeat: false,
        window,
    });
}

/// The logical key and text a US keyboard reports for a physical key.
fn logical_key(code: KeyCode) -> (Key, Option<String>) {
    let named = match code {
        KeyCode::Space => return (Key::Space, Some(" ".into())),
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Escape => Key::Escape,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Tab => Key::Tab,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::F1 => Key::F1,
        KeyCode::F2 => Key::F2,
        KeyCode::F3 => Key::F3,
        KeyCode::F4 => Key::F4,
        KeyCode::F5 => Key::F5,
        KeyCode::F6 => Key::F6,
        KeyCode::F7 => Key::F7,
        KeyCode::F8 => Key::F8,
        KeyCode::F9 => Key::F9,
        KeyCode::F10 => Key::F10,
        KeyCode::F11 => Key::F11,
        KeyCode::F12 => Key::F12,
        _ => {
            if let Some((_, c)) = PUNCTUATION.iter().find(|(k, _)| *k == code) {
                return (Key::Character(c.to_string().into()), Some(c.to_string()));
            }
            let name = format!("{code:?}");
            let ch = name
                .strip_prefix("Key")
                .or_else(|| name.strip_prefix("Digit"))
                .filter(|rest| rest.len() == 1)
                .map(|rest| rest.to_ascii_lowercase());
            return match ch {
                Some(s) => (Key::Character(s.clone().into()), Some(s)),
                None => (Key::Unidentified(NativeKey::Unidentified), None),
            };
        }
    };
    (named, None)
}

#[cfg(feature = "native")]
fn start_strait_policy(world: &mut World, level: usize) -> Progress {
    match super::strait_autopilot::StraitAutopilot::new(level) {
        Ok(pilot) => {
            world.insert_resource(pilot);
            done(format!("the level-{level} policy plays the Strait"))
        }
        Err(e) => failed(e, None),
    }
}

#[cfg(not(feature = "native"))]
fn start_strait_policy(_world: &mut World, _level: usize) -> Progress {
    failed("StraitPolicy needs the native feature (cc_agent)", None)
}

/// State of a `WalkTo` step.
#[derive(Default)]
struct Walk {
    /// The tile last clicked.
    waypoint: Option<GridPos>,
    /// Where on screen that click lands.
    aim: Option<Vec2>,
    /// Frame within the click (hover, press, release), while one is in progress.
    click_frame: Option<u8>,
    last_tile: Option<GridPos>,
    still_frames: u32,
    clicks: u32,
}

/// The explore scene hero's tile.
fn explore_hero_tile(world: &mut World) -> Option<GridPos> {
    let hero = world.get_resource::<crate::explore::ExploreState>()?.hero?;
    world.get::<Position>(hero).map(|p| p.world.to_grid())
}

/// The farthest tile of the shortest path to `target` that sits well inside the window (away
/// from the HUD at the edges), and where on screen it is.
fn walk_waypoint(world: &mut World, from: GridPos, target: GridPos) -> Result<(GridPos, Vec2), String> {
    let path = {
        let map = &world.resource::<MapResource>().map;
        cc_sim::pathfinding::find_path_basic(map, from, target)
            .ok_or_else(|| format!("no path from ({}, {}) to ({}, {})", from.x, from.y, target.x, target.y))?
    };
    let (w, h) = {
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        let window = windows.single(world).map_err(|e| format!("no primary window: {e}"))?;
        (window.width(), window.height())
    };
    let inside = |p: Vec2| p.x > w * 0.15 && p.x < w * 0.85 && p.y > h * 0.18 && p.y < h * 0.78;
    // On the way itself, or beside it where a picture or a button covers the way.
    let apart = |a: GridPos, b: GridPos| (a.x - b.x).abs().max((a.y - b.y).abs());
    for aside in 0..=3 {
        for way in path.iter().rev() {
            for (dx, dy) in (-aside..=aside).flat_map(|x| (-aside..=aside).map(move |y| (x, y))) {
                let tile = GridPos::new(way.x + dx, way.y + dy);
                let onward = dx.abs().max(dy.abs()) == aside
                    && (aside == 0 || apart(tile, target) < apart(from, target))
                    && world.resource::<MapResource>().map.is_passable(tile);
                if onward
                    && let Ok(pos) = world_to_viewport(world, WorldPos::from_grid(tile))
                    && inside(pos)
                    && !is_taken(world, tile, pos)
                {
                    return Ok((tile, pos));
                }
            }
        }
    }
    Err("no free tile on the way is on screen".into())
}

/// Whether a click there is for a thing, a person or a button and not for the floor.
fn is_taken(world: &mut World, tile: GridPos, pos: Vec2) -> bool {
    let things = world
        .get_resource::<crate::explore::ExploreState>()
        .and_then(|s| s.runtime.as_ref())
        .is_some_and(|r| r.scene().interactables.iter().any(|i| i.pos == tile));
    let mut people = world.query::<&crate::explore::ExploreNpc>();
    if things || people.iter(world).any(|n| n.tile() == tile) {
        return true;
    }
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<Camera2d>>();
    let spot = cameras.single(world).ok().and_then(|(camera, eye)| camera.viewport_to_world_2d(eye, pos).ok());
    let mut pictures = SystemState::<Pictures>::new(world);
    if spot.is_some_and(|spot| pictures.get(world).at(spot).is_some()) {
        return true;
    }
    let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
    let pos = pos * windows.single(world).map_or(1.0, |w| w.scale_factor());
    let mut buttons = world
        .query_filtered::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Interaction>>();
    buttons.iter(world).any(|(node, place, seen)| seen.get() && node.contains_point(*place, pos))
}

/// Resolves a click target to a logical window position, failing if it is not on screen.
fn resolve_target(world: &mut World, target: &Target) -> Result<Vec2, String> {
    let pos = match target {
        Target::Screen(x, y) => Vec2::new(*x, *y),
        Target::Grid(x, y) => {
            // Tiles are drawn around their whole-numbered point.
            world_to_viewport(world, WorldPos::from_grid(GridPos::new(*x, *y)))?
        }
        Target::Hero(id) => {
            let mut heroes = world
                .query_filtered::<(&HeroIdentity, &Position, Option<&Owner>), Without<Dead>>();
            let at = heroes
                .iter(world)
                .find(|(h, _, owner)| {
                    h.hero_id == *id && owner.is_none_or(|o| o.player_id == LOCAL_PLAYER)
                })
                .map(|(_, p, _)| p.world)
                .ok_or_else(|| format!("no living {id:?} owned by the local player"))?;
            world_to_viewport(world, at)?
        }
        Target::Thing(id) => {
            let mut pictures = SystemState::<Pictures>::new(world);
            let at = pictures.get(world).spot_on(id).ok_or_else(|| format!("no thing or person {id:?} here"))?;
            let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<Camera2d>>();
            let (camera, eye) = cameras.single(world).map_err(|e| format!("no single game camera: {e}"))?;
            camera
                .world_to_viewport(eye, at.extend(0.0))
                .map_err(|e| format!("cannot project onto the screen: {e:?}"))?
        }
        Target::UiText(needle) => ui_text_center(world, needle)?,
        Target::Minimap(x, y) => minimap_point(world, *x, *y)?,
    };
    let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
    let window = windows
        .single(world)
        .map_err(|e| format!("no primary window: {e}"))?;
    let (w, h) = (window.width(), window.height());
    if pos.x < 0.0 || pos.y < 0.0 || pos.x > w || pos.y > h {
        return Err(format!(
            "{target:?} is off-screen at ({:.0}, {:.0}) in a {w}x{h} window",
            pos.x, pos.y
        ));
    }
    Ok(pos)
}

/// Center of the clickable node whose visible text contains `needle`: the nearest ancestor with
/// an `Interaction` (a button), else the text node itself.
fn ui_text_center(world: &mut World, needle: &str) -> Result<Vec2, String> {
    let texts = visible_text_nodes(world);
    let matches: Vec<Entity> = texts
        .iter()
        .filter(|t| t.text.contains(needle))
        .map(|t| t.entity)
        .collect();
    if matches.is_empty() {
        let seen: Vec<&str> = texts.iter().take(30).map(|t| t.text.as_str()).collect();
        return Err(format!("no visible text contains {needle:?}; visible: {seen:?}"));
    }
    let node = matches
        .iter()
        .find_map(|&e| clickable_ancestor(world, e))
        .unwrap_or(matches[0]);
    node_center(world, node).ok_or_else(|| format!("text {needle:?} is not a laid-out UI node"))
}

/// The minimap point for a tile.
fn minimap_point(world: &mut World, x: i32, y: i32) -> Result<Vec2, String> {
    let map = {
        let map = &world.resource::<MapResource>().map;
        Vec2::new(map.width as f32, map.height as f32)
    };
    let mut minimaps = world.query_filtered::<&Children, With<MinimapNode>>();
    let image = minimaps
        .iter(world)
        .next()
        .and_then(|children| children.first().copied())
        .ok_or("no minimap on screen")?;
    let transform = world
        .get::<UiGlobalTransform>(image)
        .ok_or("minimap image has no layout")?;
    let computed = world
        .get::<ComputedNode>(image)
        .ok_or("minimap image has no layout")?;
    let size = computed.size();
    let min = transform.translation - size / 2.0;
    let at = to_minimap(map, WorldPos::from_grid(GridPos::new(x, y)));
    Ok((min + at * size) * computed.inverse_scale_factor())
}

/// Ends a process whose main loop has stopped: writes the report as `hung` and exits.
pub fn spawn_watchdog(report: SharedReport, out_dir: PathBuf, timeout_secs: f32) {
    let budget = Duration::from_secs_f32(timeout_secs) + WATCHDOG_GRACE;
    std::thread::Builder::new()
        .name("scenario-watchdog".into())
        .spawn(move || {
            std::thread::sleep(budget);
            let mut r = report.lock().unwrap_or_else(|e| e.into_inner());
            let step = r.steps.len();
            let message = if r.result == RunResult::Running {
                format!("no progress: the run did not end within {:.0} s", budget.as_secs_f32())
            } else {
                format!("the run ended ({:?}) but the process did not exit", r.result)
            };
            r.finish(
                RunResult::Hung,
                EXIT_HUNG,
                Some(Failure {
                    step: Some(step),
                    message,
                    observed: None,
                    screenshot: None,
                }),
            );
            let _ = r.write(&out_dir);
            eprintln!("[scenario] {}", r.summary);
            std::process::exit(EXIT_HUNG);
        })
        .expect("spawn scenario watchdog");
}

/// Writes the report as `panic` before the default hook prints the panic.
pub fn install_panic_hook(report: SharedReport, out_dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(mut r) = report.try_lock()
            && r.result == RunResult::Running
        {
            let step = r.steps.len();
            r.finish(
                RunResult::Panic,
                101,
                Some(Failure {
                    step: Some(step),
                    message: format!("panic: {info}"),
                    observed: None,
                    screenshot: None,
                }),
            );
            let _ = r.write(&out_dir);
            eprintln!("[scenario] {}", r.summary);
        }
        previous(info);
    }));
}

/// A fresh shared report for a run.
pub fn new_report(name: &str, file: &Path, args: &[String], out_dir: &Path) -> SharedReport {
    std::sync::Arc::new(std::sync::Mutex::new(Report::new(name, file, args, out_dir)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_keys_match_a_us_keyboard() {
        assert!(matches!(logical_key(KeyCode::KeyF), (Key::Character(c), Some(t)) if c == "f" && t == "f"));
        assert!(matches!(logical_key(KeyCode::Digit7), (Key::Character(c), _) if c == "7"));
        assert!(matches!(logical_key(KeyCode::Space), (Key::Space, Some(t)) if t == " "));
        assert!(matches!(logical_key(KeyCode::Enter), (Key::Enter, None)));
        assert!(matches!(logical_key(KeyCode::F12), (Key::F12, None)));
        assert!(matches!(logical_key(KeyCode::Slash), (Key::Character(c), Some(t)) if c == "/" && t == "/"));
        assert!(matches!(logical_key(KeyCode::ShiftLeft), (Key::Unidentified(_), None)));
    }
}
