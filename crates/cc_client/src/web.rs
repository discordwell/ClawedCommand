//! What the web page and the game say to each other.

use std::cell::{Cell, RefCell};

use bevy::prelude::*;
use wasm_bindgen::prelude::*;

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

/// Write the state a page script asked for.
pub fn answer_state_request(world: &mut World) {
    if STATE_WANTED.replace(false) {
        let text = crate::probe::snapshot(world).to_string();
        STATE.with_borrow_mut(|s| *s = text);
    }
}
