//! Sounds in the browser: the page mixes them (`site/play/sound.js`), because
//! the game has only the one thread that also draws. A page without that script
//! is a silent one.

use bevy::prelude::*;
use wasm_bindgen::prelude::*;

use super::{Hear, MusicLevels, Outbox, Track};
use crate::content;
use crate::loading::LoadingTracker;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ccSound, js_name = play, catch)]
    fn js_play(file: &str, gain: f32, rate: f32, pan: f32) -> Result<(), JsValue>;

    /// Fetch these effects, first things first.
    #[wasm_bindgen(js_namespace = ccSound, js_name = load, catch)]
    fn js_load(files: Vec<String>) -> Result<(), JsValue>;

    /// `level` below zero stops the piece.
    #[wasm_bindgen(js_namespace = ccSound, js_name = music, catch)]
    fn js_music(file: &str, level: f32, lead: f32, seconds: f32) -> Result<(), JsValue>;
}

pub(super) fn register(app: &mut App) {
    app.add_systems(PostUpdate, (fetch, play, music).in_set(Hear::Play));
}

/// Once the first picture stands, so that sounds do not hold it up.
fn fetch(tracker: Res<LoadingTracker>, mut done: Local<bool>) {
    if *done || !tracker.complete {
        return;
    }
    *done = true;
    let mut files: Vec<String> = content::sound_effects().map(String::from).collect();
    // The interface and the first animals a player meets, then the rest.
    let early = ["hover", "click", "mark", "text", "radio", "talk_", "select_cat", "accept_cat", "select_otter", "accept_otter"];
    files.sort_by_key(|f| early.iter().position(|e| f.starts_with(e)).unwrap_or(early.len()));
    let _ = js_load(files);
}

fn play(mut out: ResMut<Outbox>) {
    for sound in out.0.drain(..) {
        let _ = js_play(&sound.file, sound.gain, sound.rate, sound.pan);
    }
}

fn music(levels: Res<MusicLevels>, mut sent: Local<MusicLevels>) {
    for (i, track) in Track::ALL.into_iter().enumerate() {
        if levels.0[i] != sent.0[i] {
            let _ = js_music(track.file(), levels.0[i].unwrap_or(-1.0), Track::LEAD, track.seconds());
        }
    }
    *sent = *levels;
}
