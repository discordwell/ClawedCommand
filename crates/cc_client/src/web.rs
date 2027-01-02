//! What the web page and the game say to each other.

use std::cell::{Cell, RefCell};

use bevy::prelude::*;
use wasm_bindgen::prelude::*;

use crate::ui::command_line::Field;

/// The value of `?name=value` in the page address; empty for a bare `?name`.
pub fn query_value(name: &str) -> Option<String> {
    let query = web_sys::window()?.location().search().ok()?;
    query.trim_start_matches('?').split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (key == name).then(|| value.to_string())
    })
}

/// Whether the page is in a tab that nobody sees.
pub fn hidden() -> bool {
    web_sys::window().and_then(|w| w.document()).is_some_and(|page| page.hidden())
}

/// Whether the player's pointer is a finger and not a mouse.
pub fn by_finger() -> bool {
    let query = web_sys::window().and_then(|w| w.match_media("(pointer: coarse)").ok()?);
    query.is_some_and(|q| q.matches())
}

thread_local! {
    static STATE_WANTED: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<String> = RefCell::new(String::from("null"));
}

/// For page scripts: the state of the game as JSON (see [`crate::probe`]).
/// The world is only reachable from inside a frame, so a call asks for a fresh
/// state and returns the one before it.
#[wasm_bindgen]
pub fn cc_state() -> String {
    STATE_WANTED.set(true);
    STATE.with_borrow(Clone::clone)
}

// ---------------------------------------------------------------------------
// The title (site/play/title.js), which the page shows before there is a game
// ---------------------------------------------------------------------------

thread_local! {
    static READY: Cell<bool> = const { Cell::new(false) };
    static TITLE_UP: Cell<bool> = const { Cell::new(false) };
    static PRESSED: Cell<Option<u8>> = const { Cell::new(None) };
}

/// For the page: the game draws and listens.
#[wasm_bindgen]
pub fn cc_ready() -> bool {
    READY.get()
}

/// For the page: nothing but the title is on the screen. Kelpie and the cat
/// are the page's.
#[wasm_bindgen]
pub fn cc_title_up() -> bool {
    TITLE_UP.get()
}

/// For the page: this button of the title was pressed before the game was there
/// (by its place, see [`crate::ui::campaign_menu::TitleButton`]).
#[wasm_bindgen]
pub fn cc_press(button: u8) {
    PRESSED.set(Some(button));
}

pub fn set_ready() {
    READY.set(true);
}

pub fn show_title(up: bool) {
    TITLE_UP.set(up);
}

pub fn pressed() -> Option<u8> {
    PRESSED.take()
}

// ---------------------------------------------------------------------------
// Fingers and typing (site/play/touch.js, typing.js)
// ---------------------------------------------------------------------------

/// What a touch is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Map = 0,
    Button = 1,
    /// Works as long as it is held.
    Held = 2,
    /// Opens the page's field.
    Field = 3,
    /// A screen that may be higher than the window: one finger moves it.
    Scroll = 4,
    /// A row wider than its place: one finger moves it sideways.
    Row = 5,
}

/// Two fingers on the map, since the last picture.
pub struct Grip {
    /// The middle between them, in pixels of the page.
    pub at: Vec2,
    pub by: Vec2,
    /// How much further apart they are, 1 for as before.
    pub spread: f32,
}

thread_local! {
    static FIELD: RefCell<Vec<Field>> = const { RefCell::new(Vec::new()) };
    static LINE: RefCell<(bool, Vec<String>)> = const { RefCell::new((false, Vec::new())) };
    static GRIPS: RefCell<Vec<Grip>> = const { RefCell::new(Vec::new()) };
    static GRIPPED: Cell<bool> = const { Cell::new(false) };
    static PLACES: RefCell<Vec<(Rect, Place)>> = const { RefCell::new(Vec::new()) };
}

/// For the page: its field is open.
#[wasm_bindgen]
pub fn cc_field_open() {
    FIELD.with_borrow_mut(|n| n.push(Field::Open));
}

/// For the page: this stands in the field now.
#[wasm_bindgen]
pub fn cc_field_text(text: String) {
    FIELD.with_borrow_mut(|n| n.push(Field::Text(text)));
}

/// For the page: say this, and close the line.
#[wasm_bindgen]
pub fn cc_field_send(text: String) {
    FIELD.with_borrow_mut(|n| n.push(Field::Send(text)));
}

/// For the page: the field is closed, nothing is said.
#[wasm_bindgen]
pub fn cc_field_close() {
    FIELD.with_borrow_mut(|n| n.push(Field::Close));
}

/// For the page: is the line open? A scene or a question may close it.
#[wasm_bindgen]
pub fn cc_line_open() -> bool {
    LINE.with_borrow(|l| l.0)
}

/// For the page: what one could say now.
#[wasm_bindgen]
pub fn cc_line_ideas() -> Vec<String> {
    LINE.with_borrow(|l| l.1.clone())
}

/// For the page: what stands at this place of the window (a [`Place`]).
#[wasm_bindgen]
pub fn cc_place(x: f32, y: f32) -> u8 {
    let at = Vec2::new(x, y);
    PLACES.with_borrow(|places| {
        let here = places.iter().filter(|(area, _)| area.contains(at)).map(|(_, place)| *place as u8);
        here.max().unwrap_or(Place::Map as u8)
    })
}

/// For the page: two fingers moved on the map (see [`Grip`]).
#[wasm_bindgen]
pub fn cc_grip(x: f32, y: f32, dx: f32, dy: f32, spread: f32) {
    let grip = Grip { at: Vec2::new(x, y), by: Vec2::new(dx, dy), spread: spread.clamp(0.5, 2.0) };
    GRIPS.with_borrow_mut(|g| g.push(grip));
    GRIPPED.set(true);
}

/// Whether two fingers have moved the map since the page was opened.
pub fn gripped() -> bool {
    GRIPPED.get()
}

pub fn grips() -> Vec<Grip> {
    GRIPS.with_borrow_mut(std::mem::take)
}

pub fn field_news() -> Vec<Field> {
    FIELD.with_borrow_mut(std::mem::take)
}

pub fn show_line(open: bool, ideas: &[String]) {
    LINE.with_borrow_mut(|l| {
        l.0 = open;
        if l.1 != ideas {
            l.1 = ideas.to_vec();
        }
    });
}

pub fn show_places(places: impl Iterator<Item = (Rect, Place)>) {
    PLACES.with_borrow_mut(|p| {
        p.clear();
        p.extend(places);
    });
}

/// Write the state a page script asked for.
pub fn answer_state_request(world: &mut World) {
    if STATE_WANTED.replace(false) {
        let text = crate::probe::snapshot(world).to_string();
        STATE.with_borrow_mut(|s| *s = text);
    }
}

// ---------------------------------------------------------------------------
// The text of a lieutenant (site/play/script.js)
// ---------------------------------------------------------------------------

/// A text the player wants to keep.
pub struct Written {
    pub name: String,
    pub text: String,
    /// It is to be one that is not there yet.
    pub new: bool,
}

thread_local! {
    static OPENED: RefCell<Option<String>> = const { RefCell::new(None) };
    static WRITTEN: RefCell<Option<Written>> = const { RefCell::new(None) };
    static KEPT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// For the page: a text the player wants to read, once, as JSON with `name` (none
/// for a new one), `text`, and what is `wrong` with it.
#[wasm_bindgen]
pub fn cc_script() -> Option<String> {
    OPENED.take()
}

/// For the page: keep this text.
#[wasm_bindgen]
pub fn cc_script_keep(name: String, text: String, new: bool) {
    KEPT.set(None);
    WRITTEN.set(Some(Written { name: name.trim().into(), text, new }));
}

/// For the page: what became of it. Empty if it was kept, else what is wrong.
#[wasm_bindgen]
pub fn cc_script_kept() -> Option<String> {
    KEPT.take()
}

pub fn open_script(script: &serde_json::Value) {
    OPENED.set(Some(script.to_string()));
}

pub fn written() -> Option<Written> {
    WRITTEN.take()
}

pub fn answer_script(kept: Result<(), String>) {
    KEPT.set(Some(kept.err().unwrap_or_default()));
}

// ---------------------------------------------------------------------------
// A Claude made by hand, to try out what one sees of it (only in --fast builds)
// ---------------------------------------------------------------------------

#[cfg(all(feature = "wasm-agent", debug_assertions))]
pub use by_hand::play_claude;

#[cfg(all(feature = "wasm-agent", debug_assertions))]
mod by_hand {
    use std::sync::Arc;

    use cc_agent::commander::call::{Call, Waiting};
    use cc_agent::commander::events::CommanderEvents;
    use cc_agent::commander::session::CommanderLink;
    use cc_agent::commander::{Content, Profile, Seat, ToolOutput};
    use cc_core::commands::CommandSource;
    use cc_sim::resources::CommandQueue;

    use super::*;

    struct Ask {
        lieutenant: Option<String>,
        tool: String,
        args: String,
    }

    thread_local! {
        static ASKED: RefCell<Vec<Ask>> = const { RefCell::new(Vec::new()) };
        static SAID: RefCell<String> = const { RefCell::new(String::new()) };
        static WAITS: RefCell<Vec<Waiting>> = const { RefCell::new(Vec::new()) };
    }

    /// Call one of Claude's tools. What it answers is there after a picture
    /// ([`cc_claude_said`]). With `lieutenant`, what it orders comes from that one.
    /// Two tools are not Claude's: "army" (see `enlist`), and "fails", with which a
    /// lieutenant fails for the reason in `args`.
    #[wasm_bindgen]
    pub fn cc_claude(tool: String, args: String, lieutenant: Option<String>) {
        ASKED.with_borrow_mut(|a| a.push(Ask { lieutenant, tool, args }));
    }

    #[wasm_bindgen]
    pub fn cc_claude_said() -> String {
        SAID.take()
    }

    fn write_down(out: ToolOutput) {
        let texts = out.content.iter().filter_map(|c| match c {
            Content::Text(text) => Some(text.as_str()),
            Content::Png(_) => None,
        });
        SAID.set(texts.collect());
    }

    /// Units for both sides: rows of player, kind, x and y.
    fn enlist(world: &mut World, rows: &str) {
        let rows: Vec<(u8, String, i32, i32)> = serde_json::from_str(rows).unwrap_or_default();
        let mut commands = world.commands();
        for (player, kind, x, y) in rows {
            if let Ok(kind) = kind.parse() {
                let at = cc_core::coords::GridPos::new(x, y);
                cc_sim::systems::production_system::spawn_unit(&mut commands, kind, player, at, &Default::default());
            }
        }
        world.flush();
    }

    pub fn play_claude(world: &mut World, mut seat: Local<Option<Seat>>) {
        let now = world.resource::<Time<bevy::time::Real>>().elapsed_secs_f64();
        WAITS.with_borrow_mut(|waits| {
            waits.retain_mut(|look| look(world, now).map(write_down).is_none());
        });
        for ask in ASKED.take() {
            if ask.tool == "army" {
                enlist(world, &ask.args);
                continue;
            }
            if ask.tool == "fails" {
                let tick = world.resource::<cc_sim::resources::SimClock>().tick;
                let why = serde_json::json!({"script": ask.lieutenant, "error": ask.args});
                world.resource_mut::<CommanderEvents>().push(tick, "script_error", why);
                continue;
            }
            world.insert_resource(CommanderLink { serving: true, here: true });
            let seat = seat.get_or_insert_with(|| Seat::new(Profile::Frontier));
            let args = serde_json::from_str(&ask.args).unwrap_or_default();
            let before = world.resource::<CommandQueue>().commands.len();
            match seat.call(world, now, &ask.tool, &args) {
                Call::Done(out) => write_down(out),
                Call::Waits(look) => WAITS.with_borrow_mut(|waits| waits.push(look)),
            }
            let Some(name) = ask.lieutenant else { continue };
            let name: Arc<str> = name.as_str().into();
            for order in world.resource_mut::<CommandQueue>().commands.iter_mut().skip(before) {
                (order.source, order.by) = (CommandSource::Script, Some(name.clone()));
            }
        }
    }
}
