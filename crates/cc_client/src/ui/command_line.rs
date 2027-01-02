//! The line for orders in words: a slim bar at the bottom of the screen in
//! every RTS mission.
//!
//! Enter (or `/`) opens it, or a click on "Tell them"; typing goes nowhere
//! else while it is open. Enter sends, Esc closes, Up brings back what was
//! said before, Tab takes a suggestion. The words go to
//! [`cc_voice::words`] as a [`VoiceCommandEvent`]; what Le Chat answers
//! stands in the bar for a while, with the sentences he suggests as buttons.
//! What anybody says while one plays ([`cc_sim::campaign::air`]) stands there
//! too, with their face: in the one place that never covers the ground.
//! The world slows down while somebody is typing or talking.
//!
//! On a phone only a field of the page brings up the keyboard. The page shows
//! its own then (`site/play/typing.js`) and the line here follows it.

use std::time::Duration;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::time::{Real, Virtual};

use cc_core::mission::{DialogueLine, Mood};
use cc_sim::campaign::air::{self, Air};
use cc_sim::resources::{GameState, SimClock};
use cc_voice::events::{VoiceCommandEvent, VoiceOutcome};
use cc_voice::pipeline::TalkButton;
use cc_voice::scene::VoiceOnlyMission;
use cc_voice::status::{Activity, Availability, MicMode};
use cc_voice::words::suggest::suggest;
use cc_voice::words::world::{Eyes, LeChat, Sight, TrickLines};
use cc_voice::yell_key::YellKey;
use cc_voice::{VoiceScene, VoiceSet, VoiceStatus};

use crate::audio::{PlaySound, Sound};
use crate::input::InputMode;
use crate::renderer::fog::FogOfWar;
use crate::ui::portraits::PortraitHandles;
use crate::ui::kit::{self, Fit, KeyName};
use crate::ui::talk_log::LogButton;
use crate::ui::{portraits, voices};
#[cfg(target_arch = "wasm32")]
use crate::ui::kit::Scrolls;
use crate::ui::stage::Stage;
use crate::ui::pause_menu::{PauseMenuOpen, close_pause_menu, pause_menu_toggle};
use crate::ui::unit_panel::{PanelBody, UnitPanelRoot};
use crate::ui::shout;

/// The line and what is in it.
#[derive(Resource, Default)]
pub struct CommandLine {
    pub open: bool,
    text: String,
    /// Where the next letter goes, in letters from the start.
    caret: usize,
    said: Vec<String>,
    /// Which of `said` is shown, counted from the newest.
    back: Option<usize>,
    ideas: Vec<String>,
    /// Moves the ideas along from one opening to the next.
    turn: usize,
    /// Set for the frame after opening, to ask for ideas.
    fresh: bool,
    /// Typed into the page's field, which shows the words and the ideas itself.
    by_page: bool,
    /// Whether it may open now.
    may: bool,
}

/// What the page's field for typing says.
pub enum Field {
    Open,
    /// All that stands in it.
    Text(String),
    Send(String),
    Close,
}

fn field_news() -> Vec<Field> {
    #[cfg(target_arch = "wasm32")]
    return crate::web::field_news();
    #[cfg(not(target_arch = "wasm32"))]
    Vec::new()
}

/// Letters that fit an order. Nobody has said a longer one yet.
const LONGEST: usize = 120;
/// So long after the last letter somebody is no longer typing, in seconds.
const STILL_TYPES: f32 = 1.2;
/// The key to yell with, held: the largest one, and where everybody finds it.
const YELL_KEY: KeyCode = KeyCode::Space;
/// How fast the world runs while somebody is typing.
const HUSH: f32 = 0.3;
/// How long an answer stays, and how much longer for each letter. One that asks
/// for other words stays longer.
const ANSWER_SECS: f32 = 2.0;
const PUZZLED_SECS: f32 = 6.0;
const SECS_PER_LETTER: f32 = 0.05;

const BAR: Color = Color::srgba(0.04, 0.05, 0.08, 0.88);
const BUTTON: Color = Color::srgba(0.14, 0.24, 0.28, 0.95);
const BUTTON_HOVER: Color = Color::srgba(0.20, 0.38, 0.42, 1.0);
const LISTENING: Color = Color::srgba(0.16, 0.50, 0.28, 1.0);
const PALE: Color = Color::srgb(0.90, 0.93, 0.95);
const DIM: Color = Color::srgb(0.55, 0.62, 0.68);
const LE_CHAT: Color = Color::srgb(0.45, 0.95, 0.80);
const PUZZLED: Color = Color::srgb(1.0, 0.78, 0.55);

pub struct CommandLinePlugin;

impl Plugin for CommandLinePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CommandLine>()
            .init_resource::<TalkNotice>()
            .insert_resource(TrickLines(crate::tricks::what_it_does))
            .add_systems(Startup, spawn)
            // Before every reader of keys, so that a typed W moves no camera.
            .add_systems(
                PreUpdate,
                take_keys.after(bevy::input::InputSystems).before(pause_menu_toggle),
            )
            .add_systems(
                Update,
                (
                    (follow_view, press_buttons, think_of_ideas).chain().before(VoiceSet::Input),
                    (hush, (log_answers, draw_bar, draw_ideas, draw_face, fold, make_room).chain(), play_sounds).after(VoiceSet::Report),
                ),
            );
        #[cfg(target_arch = "wasm32")]
        app.add_systems(Last, tell_the_page);
    }
}

/// The line belongs to RTS play: not to menus, dreams, the pause menu or the
/// stage, and an open script window has the keyboard first.
fn may_open(
    scene: &VoiceScene,
    mode: &InputMode,
    pause: Option<&PauseMenuOpen>,
    stage: Option<&Stage>,
    scripting: bool,
) -> bool {
    *scene == VoiceScene::Rts
        && *mode != InputMode::Prompt
        && !scripting
        && !pause.is_some_and(|p| p.0)
        && !stage.is_some_and(|s| s.is_up())
}

impl CommandLine {
    fn open_up(&mut self) {
        self.open = true;
        self.fresh = true;
        self.text.clear();
        self.caret = 0;
        self.back = None;
    }

    /// Open, and drawn here and not by the page.
    fn shown(&self) -> bool {
        self.open && !self.by_page
    }

    fn close(&mut self) {
        self.open = false;
        self.by_page = false;
        self.text.clear();
        self.caret = 0;
        self.ideas.clear();
    }

    /// Close and give back what was typed, if anything was.
    fn send(&mut self) -> Option<String> {
        let text = self.text.trim().to_string();
        self.close();
        if text.is_empty() {
            return None;
        }
        self.remember(&text);
        Some(text)
    }

    fn remember(&mut self, text: &str) {
        self.said.retain(|s| s != text);
        self.said.push(text.to_string());
    }

    fn set(&mut self, text: String) {
        self.caret = text.chars().count();
        self.text = text;
    }

    fn byte(&self, letter: usize) -> usize {
        self.text.char_indices().nth(letter).map_or(self.text.len(), |(i, _)| i)
    }

    fn insert(&mut self, typed: &str) {
        for c in typed.chars().filter(|c| !c.is_control()) {
            if self.text.chars().count() < LONGEST {
                let at = self.byte(self.caret);
                self.text.insert(at, c);
                self.caret += 1;
            }
        }
        self.back = None;
    }

    fn erase(&mut self, from: usize, to: usize) {
        let (a, b) = (self.byte(from), self.byte(to));
        self.text.replace_range(a..b, "");
        self.caret = from;
    }

    /// The start of the word before the caret.
    fn word_start(&self) -> usize {
        let letters: Vec<char> = self.text.chars().take(self.caret).collect();
        let mut at = letters.len();
        while at > 0 && letters[at - 1] == ' ' {
            at -= 1;
        }
        while at > 0 && letters[at - 1] != ' ' {
            at -= 1;
        }
        at
    }

    /// Up and Down walk through what was said; below the newest is an empty
    /// line.
    fn look_back(&mut self, older: bool) {
        let next = match (self.back, older) {
            (None, true) => Some(0),
            (Some(i), true) => Some((i + 1).min(self.said.len().saturating_sub(1))),
            (Some(0) | None, false) => None,
            (Some(i), false) => Some(i - 1),
        };
        let said = next.and_then(|i| self.said.iter().rev().nth(i)).cloned();
        self.back = next.filter(|_| said.is_some());
        self.set(said.unwrap_or_default());
    }

    /// Tab: the next suggestion that begins with what is typed, or the next
    /// one at all.
    fn complete(&mut self) {
        let fits: Vec<String> = {
            let begun: Vec<String> =
                self.ideas.iter().filter(|i| i.starts_with(&self.text) && **i != self.text).cloned().collect();
            if begun.is_empty() { self.ideas.clone() } else { begun }
        };
        let now = fits.iter().position(|i| *i == self.text);
        if let Some(next) = fits.get(now.map_or(0, |i| (i + 1) % fits.len())) {
            self.set(next.clone());
        }
    }

    /// One key. True: send it.
    fn key(&mut self, event: &KeyboardInput, ctrl: bool) -> bool {
        match &event.logical_key {
            Key::Enter => return true,
            Key::Escape => self.close(),
            Key::Backspace if ctrl => self.erase(self.word_start(), self.caret),
            Key::Backspace if self.caret > 0 => self.erase(self.caret - 1, self.caret),
            Key::Delete if self.caret < self.text.chars().count() => {
                let at = self.caret;
                self.erase(at, at + 1);
            }
            Key::ArrowLeft if ctrl => self.caret = self.word_start(),
            Key::ArrowLeft => self.caret = self.caret.saturating_sub(1),
            Key::ArrowRight => self.caret = (self.caret + 1).min(self.text.chars().count()),
            Key::Home => self.caret = 0,
            Key::End => self.caret = self.text.chars().count(),
            Key::ArrowUp => self.look_back(true),
            Key::ArrowDown => self.look_back(false),
            Key::Tab => self.complete(),
            Key::Space => self.insert(" "),
            Key::Character(c) if !ctrl => self.insert(event.text.as_deref().unwrap_or(c)),
            _ => {}
        }
        false
    }
}

/// Every key goes to the open line and to nobody else.
pub(crate) fn take_keys(
    mut line: ResMut<CommandLine>,
    mut events: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut typed: MessageWriter<VoiceCommandEvent>,
    scene: Res<VoiceScene>,
    mode: Res<InputMode>,
    (mut pause, mut game): (Option<ResMut<PauseMenuOpen>>, Option<ResMut<GameState>>),
    stage: Option<Res<Stage>>,
    mut still_types: Local<f32>,
    time: Res<Time<Real>>,
    #[cfg(any(feature = "native", feature = "wasm-agent"))] scripts: Option<
        Res<cc_agent::construct_mode::ConstructModeState>,
    >,
) {
    #[cfg(any(feature = "native", feature = "wasm-agent"))]
    let scripting = scripts.is_some_and(|s| s.active);
    #[cfg(not(any(feature = "native", feature = "wasm-agent")))]
    let scripting = false;
    let may = may_open(&scene, &mode, pause.as_deref(), stage.as_deref(), scripting);
    // Nothing listens in the pause, whatever scene it is.
    let paused = pause.as_deref().is_some_and(|p| p.0)
        && may_open(&VoiceScene::Rts, &mode, None, stage.as_deref(), scripting);
    if line.open && !may {
        line.close();
        *still_types = STILL_TYPES;
    }
    // The battle ended in the middle of a sentence: the rest of it is no row
    // of shortcuts, and its Enter does not begin the mission anew.
    if *still_types > 0.0 {
        *still_types -= time.delta_secs();
        for event in events.read().filter(|e| e.state == ButtonState::Pressed) {
            *still_types = if event.logical_key == Key::Enter { 0.0 } else { STILL_TYPES };
        }
        keys.reset_all();
        return;
    }
    line.may = may;
    let mut say = |text: String| {
        typed.write(VoiceCommandEvent::typed(text));
    };
    for news in field_news() {
        match news {
            Field::Open if line.may => {
                line.open_up();
                line.by_page = true;
            }
            Field::Text(text) if line.open => line.set(text),
            Field::Send(text) if line.open => {
                line.set(text);
                if let Some(text) = line.send() {
                    say(text);
                }
            }
            Field::Close => line.close(),
            _ => {}
        }
    }
    // In one slow frame the line may open, take a whole sentence and close.
    let mut mine = line.open;
    // Windows sends AltGr as Ctrl and Alt together; that is a letter.
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let ctrl = !alt
        && keys.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ]);
    for event in events.read().filter(|e| e.state == ButtonState::Pressed) {
        if !line.open {
            let slash = matches!(&event.logical_key, Key::Character(c) if c == "/") && !ctrl;
            // Who wants to say something while the game is paused goes on with it.
            if paused
                && event.logical_key == Key::Enter
                && let (Some(menu), Some(game)) = (pause.as_deref_mut(), game.as_deref_mut())
            {
                close_pause_menu(menu, game);
                line.open_up();
                mine = true;
                continue;
            }
            if may && !event.repeat && (event.logical_key == Key::Enter || slash) {
                line.open_up();
                mine = true;
            }
            continue;
        }
        if line.key(event, ctrl)
            && let Some(text) = line.send()
        {
            say(text);
        }
    }
    if mine {
        keys.reset_all();
    }
}

/// Le Chat sees what the player sees: the fog, and the middle of the view.
fn follow_view(
    fog: Option<Res<FogOfWar>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    windows: Query<&Window>,
    buttons: Query<&Interaction, With<BarButton>>,
    mut sight: ResMut<Sight>,
) {
    if let Some(fog) = fog.filter(|f| f.enabled) {
        if sight.visible != fog.visible {
            sight.visible.clone_from(&fog.visible);
        }
        sight.width = fog.width;
    } else {
        sight.visible.clear();
    }
    sight.view = camera.iter().next().map(|(_, at)| {
        let at = at.translation();
        cc_core::coords::screen_to_world(cc_core::coords::ScreenPos { x: at.x, y: -at.y }).to_grid()
    });
    // A pointer on the talk button, or on no window, points at nothing.
    let on_bar = buttons.iter().any(|i| *i != Interaction::None);
    sight.pointing = !on_bar && windows.iter().any(|w| w.cursor_position().is_some());
}

/// Suggestions for this moment, worked out once each time the line opens.
fn think_of_ideas(mut line: ResMut<CommandLine>, eyes: Eyes) {
    if !line.fresh {
        return;
    }
    line.fresh = false;
    let turn = line.turn;
    line.turn += 1;
    line.ideas = suggest(&eyes.field(true, None), turn);
    line.ideas.truncate(3);
}

/// Slow the world down while somebody is typing or talking, and let it go
/// again after.
fn hush(
    line: Res<CommandLine>,
    status: Res<VoiceStatus>,
    scene: Res<VoiceScene>,
    mut time: ResMut<Time<Virtual>>,
    mut before: Local<Option<f32>>,
) {
    // With an open ear the world waits only while there are words.
    let talking = status.activity == Activity::Listening
        && (status.mode == MicMode::PushToTalk || status.partial.as_ref().is_some_and(|p| !p.is_empty()));
    let quiet = *scene == VoiceScene::Rts && (line.open || talking);
    match (*before, quiet) {
        (None, true) => {
            let speed = time.relative_speed();
            *before = Some(speed);
            time.set_relative_speed(speed * HUSH);
        }
        (Some(speed), false) => {
            *before = None;
            time.set_relative_speed(speed);
        }
        _ => {}
    }
}

fn play_sounds(
    line: Res<CommandLine>,
    scene: Res<VoiceScene>,
    mut outcomes: MessageReader<VoiceOutcome>,
    mut sounds: MessageWriter<PlaySound>,
    mut was_open: Local<bool>,
) {
    if line.open && !*was_open {
        sounds.write(PlaySound::new(Sound::ConsoleOpen));
    }
    *was_open = line.open;
    for outcome in outcomes.read().filter(|_| *scene == VoiceScene::Rts) {
        let sound = if outcome.result.is_ok() { Sound::Understood } else { Sound::NotUnderstood };
        sounds.write(PlaySound::new(sound));
    }
}

/// Tell the page how the line stands, and where a touch is for a button: there
/// it makes no right click of a long press, and "Tell them" it takes itself.
#[cfg(target_arch = "wasm32")]
fn tell_the_page(
    line: Res<CommandLine>,
    fit: Res<Fit>,
    window: Single<&Window>,
    buttons: Query<
        (
            &ComputedNode,
            &bevy::ui::UiGlobalTransform,
            &InheritedVisibility,
            Option<&BarButton>,
            Has<Scrolls>,
            Has<crate::ui::kit::Row>,
        ),
        Or<(With<Interaction>, With<Scrolls>, With<crate::ui::kit::Row>)>,
    >,
) {
    use crate::web::{Place, show_line, show_places};
    show_line(line.open, &line.ideas);
    if !fit.fingers {
        return;
    }
    let per_pixel = 1.0 / window.scale_factor();
    show_places(buttons.iter().filter(|(node, _, seen, ..)| seen.get() && node.size().x > 0.0).map(
        |(node, at, _, button, scrolls, row)| {
            let place = match button {
                _ if scrolls => Place::Scroll,
                _ if row && crate::ui::kit::wider(node) > 0.5 => Place::Row,
                Some(BarButton::Tell | BarButton::Words) if line.may => Place::Field,
                Some(BarButton::Talk) => Place::Held,
                _ => Place::Button,
            };
            (Rect::from_center_size(at.translation * per_pixel, node.size() * per_pixel), place)
        },
    ));
}

// ---------------------------------------------------------------------------
// The bar
// ---------------------------------------------------------------------------

/// Space below the bar, and between it and the unit panel.
const BELOW: f32 = 6.0;
const ABOVE: f32 = 6.0;
/// Where the bar begins: beside the minimap, or at the edge of a small window,
/// which has the map elsewhere.
const LEFT: f32 = 234.0;
const LEFT_SMALL: f32 = 12.0;
const LEFT_LOW: f32 = 8.0;
/// How much of its width a low window keeps free beside the words, in percent.
const FREE_LOW: f32 = 34.0;

/// The unit panel moves up for the suggestions and for a long answer. In a low
/// window it stands in the row of the buttons, and the words move up for it.
fn make_room(
    fit: Res<Fit>,
    bar: Query<&ComputedNode, With<BarRoot>>,
    body: Query<&ComputedNode, With<PanelBody>>,
    mut panel: Query<&mut Node, (With<UnitPanelRoot>, Without<WordsArea>)>,
    mut words: Query<&mut Node, With<WordsArea>>,
) {
    let Ok(bar) = bar.single() else { return };
    let height = |node: &ComputedNode| node.size().y * node.inverse_scale_factor();
    let (bottom, lift) = if fit.low {
        let over = body.iter().next().map_or(0.0, height) - fit.button(28.0);
        (BELOW, over.max(0.0))
    } else {
        (BELOW + height(bar) + ABOVE, 0.0)
    };
    let lift = Val::Px(lift.round());
    for mut node in &mut words {
        if node.margin.bottom != lift {
            node.margin.bottom = lift;
        }
    }
    let bottom = Val::Px(bottom.round());
    for mut node in &mut panel {
        if node.bottom != bottom {
            node.bottom = bottom;
        }
    }
}

/// Two rows of words: as much as anybody says at a time.
const TWO_ROWS: f32 = 38.0;

/// On a phone the words stand above the buttons, over the whole width. Held
/// sideways it has the buttons at the right end of the row of the units.
fn fold(
    fit: Res<Fit>,
    line: Res<CommandLine>,
    texts: Query<(&BarText, &Text)>,
    mut root: Query<&mut Node, (With<BarRoot>, Without<WordsArea>, Without<BarRow>)>,
    mut row: Query<(&mut Node, &mut BackgroundColor), (With<BarRow>, Without<WordsArea>)>,
    mut words: Query<(&mut Node, &mut BackgroundColor), (With<WordsArea>, Without<BarRow>)>,
) {
    let empty = !line.shown() && texts.iter().any(|(t, text)| *t == BarText::First && text.0.is_empty());
    for (mut node, mut back) in &mut words {
        // With its margin it always takes a whole row.
        let basis = match *fit {
            f if f.low => Val::Percent(100.0 - FREE_LOW),
            f if f.narrow => Val::Percent(100.0),
            _ => Val::Px(0.0),
        };
        // Held upright the words keep their place, or the panel over them would jump under the finger
        // whenever somebody speaks.
        let upright = fit.narrow && !fit.low;
        let display = if fit.low && empty { Display::None } else { Display::Flex };
        let high = Val::Px(if upright { TWO_ROWS } else { 26.0 });
        if node.min_height != high {
            node.min_height = high;
        }
        if node.flex_basis != basis || node.display != display {
            node.flex_basis = basis;
            node.display = display;
        }
        if fit.is_changed() {
            // On its own plate, as the row has none.
            node.margin.right = if fit.low { Val::Percent(FREE_LOW) } else { Val::Px(0.0) };
            node.border_radius = BorderRadius::all(Val::Px(6.0));
            back.0 = if fit.low { BAR } else { Color::NONE };
        }
    }
    if !fit.is_changed() {
        return;
    }
    for mut node in &mut root {
        let (left, right) = match *fit {
            f if f.low => (LEFT_LOW, LEFT_LOW),
            f if f.narrow => (LEFT_SMALL, 12.0),
            _ => (LEFT, 12.0),
        };
        (node.left, node.right) = (Val::Px(left), Val::Px(right));
    }
    for (mut node, mut back) in &mut row {
        node.justify_content = if fit.low { JustifyContent::FlexEnd } else { JustifyContent::FlexStart };
        node.row_gap = Val::Px(if fit.low { 6.0 } else { 0.0 });
        node.padding = UiRect::all(Val::Px(if fit.low { 4.0 } else { 3.0 }));
        back.0 = if fit.low { Color::NONE } else { BAR };
    }
}

#[derive(Component)]
struct BarRoot;

/// The buttons and the words.
#[derive(Component)]
struct BarRow;

/// Whoever speaks.
#[derive(Component)]
struct BarFace;

const FACE: f32 = 28.0;

#[derive(Component)]
struct IdeaRow;

/// How loud somebody is, on the button to talk.
#[derive(Component)]
struct TalkBars;

/// The part of the bar that holds the words; a click opens the line.
#[derive(Component)]
struct WordsArea;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BarButton {
    Tell,
    Talk,
    Words,
    Idea(usize),
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum BarText {
    /// "Tell them" or "Send".
    Tell,
    /// "Yell", or how to end it.
    Talk,
    /// The key on the talk button.
    TalkKey,
    /// What stands in the line, in pieces of their own colour.
    First,
    Second,
    Third,
    Idea(usize),
}

const IDEAS: usize = 3;

fn font(size: f32) -> TextFont {
    TextFont { font_size: size, ..default() }
}

fn spawn(mut commands: Commands) {
    let button = |kind: BarButton| {
        (
            kind,
            Button,
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                column_gap: Val::Px(8.0),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(BUTTON),
        )
    };
    commands
        .spawn((
            BarRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(LEFT),
                right: Val::Px(12.0),
                bottom: Val::Px(BELOW),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                display: Display::None,
                ..default()
            },
            ZIndex(45),
        ))
        .with_children(|root| {
            root.spawn((
                IdeaRow,
                Node {
                    column_gap: Val::Px(6.0),
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(4.0)),
                    align_self: AlignSelf::FlexStart,
                    flex_wrap: FlexWrap::Wrap,
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(BAR),
            ))
            .with_children(|row| {
                for i in 0..IDEAS {
                    row.spawn(button(BarButton::Idea(i))).with_child((
                        BarText::Idea(i),
                        Text::new(""),
                        font(14.0),
                        TextColor(PALE),
                    ));
                }
            });
            root.spawn((
                BarRow,
                Node {
                    width: Val::Percent(100.0),
                    min_height: Val::Px(34.0),
                    padding: UiRect::all(Val::Px(3.0)),
                    column_gap: Val::Px(6.0),
                    align_items: AlignItems::Center,
                    flex_wrap: FlexWrap::WrapReverse,
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(BAR),
            ))
            .with_children(|bar| {
                bar.spawn(button(BarButton::Talk)).with_children(|b| {
                    b.spawn((BarText::Talk, Text::new("Yell"), font(17.0), TextColor(PALE)));
                    b.spawn((TalkBars, shout::bars(18.0))).with_children(|row| shout::one_by_one(row, 3.0));
                    b.spawn((KeyName, BarText::TalkKey, Text::new("Space"), font(12.0), TextColor(PALE)));
                });
                bar.spawn(button(BarButton::Tell)).with_children(|b| {
                    b.spawn((BarText::Tell, Text::new("Tell them"), font(15.0), TextColor(PALE)));
                    b.spawn((KeyName, Text::new("Enter"), font(11.0), TextColor(DIM)));
                });
                bar.spawn((
                    LogButton,
                    Button,
                    kit::PLAIN,
                    Node {
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                        column_gap: Val::Px(8.0),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(kit::BUTTON),
                ))
                .with_children(|b| {
                    b.spawn((Text::new("Log"), font(14.0), TextColor(DIM)));
                    b.spawn((KeyName, Text::new("J"), font(11.0), TextColor(DIM)));
                });
                bar.spawn((
                    WordsArea,
                    BarButton::Words,
                    Button,
                    Node {
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        flex_basis: Val::Px(0.0),
                        min_height: Val::Px(26.0),
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|area| {
                    area.spawn((
                        BarFace,
                        ImageNode::default(),
                        Node {
                            width: Val::Px(FACE),
                            height: Val::Px(FACE),
                            margin: UiRect::right(Val::Px(8.0)),
                            flex_shrink: 0.0,
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            display: Display::None,
                            ..default()
                        },
                    ));
                    area.spawn((BarText::First, Text::new(""), font(14.0), TextColor(PALE))).with_children(|t| {
                        t.spawn((BarText::Second, TextSpan::new(""), font(14.0), TextColor(PALE)));
                        t.spawn((BarText::Third, TextSpan::new(""), font(14.0), TextColor(PALE)));
                    });
                });
            });
        });
}

/// The face of who speaks stands before the words.
fn draw_face(
    line: Res<CommandLine>,
    air: Res<Air>,
    le_chat: Res<LeChat>,
    texts: Query<(&BarText, &Text)>,
    server: Res<AssetServer>,
    mut faces: ResMut<PortraitHandles>,
    face: Single<(&mut ImageNode, &mut Node), With<BarFace>>,
) {
    let (mut image, mut node) = face.into_inner();
    let answers = || {
        let first = texts.iter().find(|(t, _)| **t == BarText::First).map(|(_, text)| text.0.trim_end());
        le_chat.line.is_some() && first == Some("Le Chat")
    };
    let speaks = match air.line() {
        _ if line.open => None,
        Some(said) => Some((said.speaker.as_str(), said.look())),
        None if answers() => Some(("Le Chat", Mood::Calm)),
        None => None,
    };
    let display = if speaks.is_some() { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    if let Some((name, mood)) = speaks {
        let picture = portraits::face(name, mood, &mut faces, &server);
        if image.image != picture {
            image.image = picture;
        }
    }
}

/// An answer to an order takes the place of what is on the air, and both stand
/// in the log.
fn log_answers(le_chat: Res<LeChat>, clock: Res<SimClock>, mut air: ResMut<Air>, mut seen: Local<u64>) {
    let Some(said) = le_chat.line.as_ref().filter(|l| l.number != *seen) else { return };
    *seen = said.number;
    air.make_room();
    if let Some(order) = &said.said {
        air.note(air::line("You", order.trim()), clock.tick, true, true);
    }
    air.note(air::line("Le Chat", said.answer.text.as_str()), clock.tick, true, true);
}

/// Clicks on the bar, and the talk button while it is held.
fn press_buttons(
    mut line: ResMut<CommandLine>,
    le_chat: Res<LeChat>,
    mut talk: ResMut<TalkButton>,
    mut said: MessageWriter<VoiceCommandEvent>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut buttons: Query<(&BarButton, Ref<Interaction>, &mut BackgroundColor)>,
    status: Res<VoiceStatus>,
    (keys, scene, curtain): (Res<ButtonInput<KeyCode>>, Res<VoiceScene>, Res<super::stage::InScene>),
    time: Res<Time<Real>>,
    mut space: Local<YellKey>,
) {
    // In a scene Space goes on to the next line, and in the line it is a blank.
    let may = *scene == VoiceScene::Rts && !curtain.0 && !line.open;
    let space = space.yells(keys.pressed(YELL_KEY), may, time.elapsed_secs());
    let mut held = false;
    for (button, interaction, mut color) in &mut buttons {
        let pressed = *interaction == Interaction::Pressed;
        let new = pressed && interaction.is_changed();
        let want = match button {
            // `fold` gives it its plate.
            BarButton::Words => color.0,
            BarButton::Talk if status.activity == Activity::Listening => LISTENING,
            BarButton::Talk if *interaction == Interaction::None => kit::BUTTON_MAIN,
            BarButton::Talk => kit::BUTTON_MAIN_HOVER,
            _ if *interaction == Interaction::None => BUTTON,
            _ => BUTTON_HOVER,
        };
        if color.0 != want {
            color.0 = want;
        }
        if *button == BarButton::Talk {
            held |= pressed;
        }
        if !new {
            continue;
        }
        // The click is for the bar, not for the ground below it.
        mouse.clear_just_pressed(MouseButton::Left);
        match button {
            BarButton::Tell if line.open => {
                if let Some(text) = line.send() {
                    said.write(VoiceCommandEvent::typed(text));
                }
            }
            BarButton::Tell | BarButton::Words => {
                if !line.open {
                    line.open_up();
                }
            }
            BarButton::Talk => line.close(),
            BarButton::Idea(i) => {
                if let Some(idea) = shown_ideas(&line, &le_chat).get(*i).cloned() {
                    line.close();
                    line.remember(&idea);
                    said.write(VoiceCommandEvent::typed(idea));
                }
            }
        }
    }
    let now = TalkButton { held: held || space, stays: held };
    if *talk != now {
        *talk = now;
    }
}

/// The line's own ideas while it is open; else those of the last answer.
fn shown_ideas(line: &CommandLine, le_chat: &LeChat) -> Vec<String> {
    if line.by_page {
        return Vec::new();
    }
    if line.open {
        return line.ideas.clone();
    }
    le_chat.line.as_ref().map(|l| l.answer.examples.clone()).unwrap_or_default()
}

/// How long an answer stands there.
fn reading_time(text: &str, ok: bool) -> Duration {
    let least = if ok { ANSWER_SECS } else { PUZZLED_SECS };
    Duration::from_secs_f32(least + SECS_PER_LETTER * text.len() as f32)
}

/// The three pieces in the bar, each with its colour.
type Pieces = [(String, Color); 3];

/// What stands in the bar: what somebody types or says, else what is on the
/// air, else the last answer.
fn pieces(
    line: &CommandLine,
    status: &VoiceStatus,
    on_air: Option<&DialogueLine>,
    le_chat: Option<&LeChat>,
    hint: &str,
) -> Pieces {
    let none = || (String::new(), PALE);
    if line.by_page {
        return [none(), none(), none()];
    }
    if line.open {
        if line.text.is_empty() {
            return [("| ".into(), LE_CHAT), ("Who, what and where. Esc closes.".into(), DIM), none()];
        }
        let at = line.byte(line.caret);
        return [(line.text[..at].into(), PALE), ("|".into(), LE_CHAT), (line.text[at..].into(), PALE)];
    }
    let open = status.mode == MicMode::OpenMic;
    if status.activity == Activity::Listening && (!open || status.partial.is_some()) {
        let so_far = status.partial.clone().unwrap_or_default();
        let dots = if so_far.is_empty() { "Listening..." } else { "..." };
        return [(so_far, PALE), (dots.into(), LE_CHAT), none()];
    }
    if status.activity == Activity::Transcribing {
        return [("Thinking...".into(), DIM), none(), none()];
    }
    let name = |speaker: &str| (format!("{speaker}  "), voices::color_of(speaker));
    if let Some(said) = on_air {
        return [name(&said.speaker), (said.text.clone(), PALE), none()];
    }
    match le_chat.and_then(|l| l.line.as_ref()) {
        Some(said) => {
            let color = if said.answer.ok { PALE } else { PUZZLED };
            [name("Le Chat"), (said.answer.text.clone(), color), none()]
        }
        None if status.activity == Activity::Listening => [("I hear everything. Just yell.".into(), LE_CHAT), none(), none()],
        None => [(hint.into(), DIM), none(), none()],
    }
}

/// What the bar says before anything was said.
fn hint(status: &VoiceStatus, mission: VoiceOnlyMission, notice: &TalkNotice, fit: Fit) -> String {
    let talk = matches!(status.availability, Availability::Ready { .. });
    if fit.low && !mission.active {
        // The map needs the room more.
        return String::new();
    }
    if fit.small() || fit.fingers {
        return if talk { format!("Hold Yell and say what to do. {}", notice.where_to()) } else { "Tap Tell them for ideas.".into() };
    }
    match (mission.active, talk) {
        (true, true) => format!("Words only here: hold Space and yell, or press Enter and type. {}", notice.where_to()),
        (true, false) => "They listen to words here: press Enter and type.".into(),
        (false, true) => format!("Hold Space and yell what to do. {}", notice.where_to()),
        (false, false) => "Press Enter and tell them what to do.".into(),
    }
}

/// Everything that can be heard is shown where something listens.
fn draw_bar(
    line: Res<CommandLine>,
    status: Res<VoiceStatus>,
    le_chat: Res<LeChat>,
    scene: Res<VoiceScene>,
    mission: Res<VoiceOnlyMission>,
    notice: Res<TalkNotice>,
    fit: Res<Fit>,
    (curtain, air): (Res<super::stage::InScene>, Res<Air>),
    time: Res<Time<Real>>,
    mut roots: Query<&mut Node, (With<BarRoot>, Without<BarButton>)>,
    mut buttons: Query<(&BarButton, &mut Node), Without<BarRoot>>,
    mut texts: Query<(&BarText, Option<&mut Text>, Option<&mut TextSpan>, &mut TextColor)>,
    mut since: Local<(u64, Duration)>,
    mut noticed: Local<(usize, Duration)>,
) {
    let show = |node: &mut Mut<Node>, on: bool| {
        let want = if on { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    };
    // In a scene it shows only to who writes on it.
    let on = *scene == VoiceScene::Rts && (!curtain.0 || line.shown());
    for mut node in &mut roots {
        show(&mut node, on);
    }
    if !on {
        return;
    }
    let can_talk = matches!(status.availability, Availability::Ready { .. });
    for (button, mut node) in &mut buttons {
        if *button == BarButton::Talk {
            show(&mut node, can_talk);
        }
    }
    let number = le_chat.line.as_ref().map_or(0, |l| l.number);
    if since.0 != number {
        *since = (number, time.elapsed());
    }
    let fresh = le_chat
        .line
        .as_ref()
        .is_some_and(|l| time.elapsed() < since.1 + reading_time(&l.answer.text, l.answer.ok));
    let first = if number == 0 || mission.active {
        hint(&status, *mission, &notice, *fit)
    } else if le_chat.waiting.is_empty() {
        String::new()
    } else {
        le_chat.waiting.clone()
    };
    let mut shown = pieces(&line, &status, air.line(), fresh.then_some(&*le_chat), &first);
    if noticed.0 != notice.turn {
        *noticed = (notice.turn, time.elapsed());
    }
    let answered = number > 0 && since.1 > noticed.1;
    let listens = status.activity == Activity::Listening;
    if let Some(failed) = notice.failed.filter(|f| time.elapsed() < noticed.1 + reading_time(f, false) && !answered && !line.open && !listens) {
        shown = [(failed.into(), PUZZLED), (String::new(), PALE), (String::new(), PALE)];
    }
    let [a, b, c] = shown;
    let ideas = if line.open || fresh && air.line().is_none() { shown_ideas(&line, &le_chat) } else { Vec::new() };
    for (kind, text, span, mut color) in &mut texts {
        let (want, tint) = match kind {
            BarText::Tell => (if line.shown() { "Send" } else { "Tell them" }.to_string(), PALE),
            BarText::Talk => (match status.mode {
                MicMode::OpenMic if fit.small() => "Stop",
                MicMode::OpenMic => "Stop listening",
                _ => "Yell",
            }.to_string(), PALE),
            // The open ear is ended by the button, and Space goes on being held.
            BarText::TalkKey => (if status.activity == Activity::Listening { "" } else { "Space" }.to_string(), PALE),
            BarText::First => a.clone(),
            BarText::Second => b.clone(),
            BarText::Third => c.clone(),
            BarText::Idea(i) => (ideas.get(*i).cloned().unwrap_or_default(), PALE),
        };
        if color.0 != tint {
            color.0 = tint;
        }
        if let Some(mut text) = text
            && text.0 != want
        {
            text.0 = want;
        } else if let Some(mut span) = span
            && span.0 != want
        {
            span.0 = want;
        }
    }
}

/// Show as many idea buttons as there are ideas.
fn draw_ideas(
    texts: Query<(&BarText, &Text)>,
    mut row: Query<&mut Node, (With<IdeaRow>, Without<BarButton>)>,
    mut buttons: Query<(&BarButton, &mut Node), Without<IdeaRow>>,
) {
    let has = |i: usize| texts.iter().any(|(t, text)| *t == BarText::Idea(i) && !text.0.is_empty());
    let mut any = false;
    for (button, mut node) in &mut buttons {
        if let BarButton::Idea(i) = button {
            let want = if has(*i) { Display::Flex } else { Display::None };
            any |= has(*i);
            if node.display != want {
                node.display = want;
            }
        }
    }
    for mut node in &mut row {
        let want = if any { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    }
}

/// What the player has to know about the ear.
#[derive(Resource, Default, PartialEq, Debug)]
pub struct TalkNotice {
    /// Who writes the speech down, said beside the button until somebody has talked here once.
    pub goes_to: Option<String>,
    /// The browser is asking the player for the microphone.
    pub asks: bool,
    /// Why nothing was heard the last time.
    pub failed: Option<&'static str>,
    /// Nobody will be heard here: then it is typed.
    pub deaf: bool,
    /// It was only a tap, often on the way past a talk: silence after it is no news.
    pub tapped: bool,
    /// Counts the failures, so that no two in a row read alike.
    turn: usize,
}

/// Nobody said anything.
const SILENCE: &[&str] = &[
    "I heard nothing. Hold, yell, let go.",
    "Not a sound. Louder! The cats are asleep.",
    "Very mysterious. Now with words.",
    "Silence. Is the microphone on the otter's side?",
];

impl TalkNotice {
    /// "Google writes it down."
    fn where_to(&self) -> String {
        self.goes_to.as_ref().map_or(String::new(), |maker| format!("{maker} writes it down."))
    }

    /// The ear is shut: `why` as the browser says it, or nothing when all went well.
    pub fn over(&mut self, why: &str) {
        self.failed = None;
        if why.is_empty() || self.tapped && why == "no-speech" {
            self.deaf = false;
            return;
        }
        self.turn += 1;
        self.deaf = why != "no-speech";
        self.failed = Some(match why {
            "no-speech" => SILENCE[(self.turn - 1) % SILENCE.len()],
            "not-allowed" => "The microphone is blocked. Allow it beside the address, or press Enter and type.",
            "audio-capture" => "No microphone here. Press Enter and type it.",
            "network" => "Nobody writes it down: no connection. Press Enter and type it.",
            _ => "The ear is broken. Press Enter and type it.",
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: who tapped Space to pass over the first talk read "I heard nothing. Hold, yell, let go."
    #[test]
    fn silence_after_a_tap_is_no_news_and_after_a_hold_it_is() {
        let mut notice = TalkNotice { tapped: true, ..Default::default() };
        notice.over("no-speech");
        assert_eq!(notice.failed, None);
        notice.over("not-allowed");
        assert!(notice.failed.is_some(), "a blocked microphone is told in any case");
        notice.tapped = false;
        notice.over("no-speech");
        assert_eq!(notice.failed, Some(SILENCE[1]));
    }

    fn press(line: &mut CommandLine, key: Key) {
        let text = match &key {
            Key::Character(c) => Some(c.clone()),
            _ => None,
        };
        let event = KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: key,
            state: ButtonState::Pressed,
            text,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        line.key(&event, false);
    }

    fn type_in(line: &mut CommandLine, text: &str) {
        for c in text.chars() {
            press(line, if c == ' ' { Key::Space } else { Key::Character(c.to_string().into()) });
        }
    }

    #[test]
    fn letters_go_where_the_caret_is() {
        let mut line = CommandLine::default();
        line.open_up();
        type_in(&mut line, "hisers attack");
        for _ in 0.." ers attack".len() - 1 {
            press(&mut line, Key::ArrowLeft);
        }
        type_in(&mut line, "s");
        press(&mut line, Key::End);
        type_in(&mut line, "é!");
        press(&mut line, Key::Backspace);
        press(&mut line, Key::Backspace);
        assert_eq!(line.send().as_deref(), Some("hissers attack"));
        assert!(!line.open);
    }

    #[test]
    fn up_brings_back_what_was_said_and_down_goes_on() {
        let mut line = CommandLine::default();
        for said in ["attack", "hold"] {
            line.open_up();
            type_in(&mut line, said);
            line.send();
        }
        line.open_up();
        press(&mut line, Key::ArrowUp);
        assert_eq!(line.text, "hold");
        press(&mut line, Key::ArrowUp);
        press(&mut line, Key::ArrowUp);
        assert_eq!(line.text, "attack");
        press(&mut line, Key::ArrowDown);
        assert_eq!(line.text, "hold");
        press(&mut line, Key::ArrowDown);
        assert_eq!(line.text, "");
    }

    #[test]
    fn an_empty_line_sends_nothing() {
        let mut line = CommandLine::default();
        line.open_up();
        type_in(&mut line, "  ");
        assert_eq!(line.send(), None);
    }

    /// Regression: in the pause Enter did nothing, and what was typed then worked as keys.
    #[test]
    fn enter_in_the_pause_goes_on_and_opens_the_line() {
        let mut app = App::new();
        app.init_resource::<CommandLine>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InputMode>()
            .init_resource::<Time<Real>>()
            .insert_resource(VoiceScene::Off)
            .insert_resource(PauseMenuOpen(true))
            .insert_resource(GameState::Paused)
            .add_message::<KeyboardInput>()
            .add_message::<VoiceCommandEvent>()
            .add_systems(Update, take_keys);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert!(app.world().resource::<CommandLine>().open);
        assert!(!app.world().resource::<PauseMenuOpen>().0);
        assert_eq!(*app.world().resource::<GameState>(), GameState::Playing);
    }
}
