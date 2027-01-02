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
