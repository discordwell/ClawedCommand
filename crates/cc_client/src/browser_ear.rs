//! The browser's own speech recognition as the game's ear. The page listens
//! (`site/play/speech.js`); this side says when, shows the words as they come
//! and hands the finished sentence on like any other speech.

use std::cell::RefCell;

use bevy::prelude::*;
use bevy::time::Real;
use wasm_bindgen::prelude::*;

use cc_voice::events::VoiceCommandEvent;
use cc_voice::pipeline::{TalkButton, VoiceKeysBlocked};
use cc_voice::status::{Activity, Availability, MicMode};
use cc_voice::{VoiceConfig, VoiceScene, VoiceSet, VoiceStatus};

use crate::ui::command_line::TalkNotice;

#[wasm_bindgen]
extern "C" {
    /// Is there a recogniser, and whose? Empty when there is none.
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = maker, catch)]
    fn js_maker() -> Result<String, JsValue>;
    /// Has the player been told where the sound goes?
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = told, catch)]
    fn js_told() -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = tell, catch)]
    fn js_tell() -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = start, catch)]
    fn js_start() -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = stop, catch)]
    fn js_stop() -> Result<(), JsValue>;
}

/// What the page tells the game.
enum News {
    /// The words so far.
    Words(String),
    /// The recogniser is done. `why`: empty, or what went wrong.
    Over { text: String, why: String },
}

thread_local! {
    static NEWS: RefCell<Vec<News>> = const { RefCell::new(Vec::new()) };
}

/// For the page: the words so far, while somebody speaks.
#[wasm_bindgen]
pub fn cc_words(text: String) {
    NEWS.with_borrow_mut(|n| n.push(News::Words(text)));
}

/// For the page: nobody speaks any more; this is what was said.
#[wasm_bindgen]
pub fn cc_words_over(text: String, why: String) {
    NEWS.with_borrow_mut(|n| n.push(News::Over { text, why }));
}

pub struct BrowserEarPlugin;

impl Plugin for BrowserEarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TalkNotice>()
            .add_systems(PostStartup, wake)
            .add_systems(Update, (hold_to_talk, take_news).chain().in_set(VoiceSet::Input));
    }
}

fn wake(mut status: ResMut<VoiceStatus>) {
    let maker = js_maker().unwrap_or_default();
    if !maker.is_empty() {
        status.availability = Availability::Ready { model: maker, gpu: false };
        status.mode = MicMode::PushToTalk;
    }
}

/// A press shorter than this is a tap: listen until the speaker pauses.
const TAP_SECS: f32 = 0.35;

/// Listen while the button or the key is held.
fn hold_to_talk(
    button: Res<TalkButton>,
    keys: Res<ButtonInput<KeyCode>>,
    config: Res<VoiceConfig>,
    blocked: Res<VoiceKeysBlocked>,
    scene: Res<VoiceScene>,
    time: Res<Time<Real>>,
    mut status: ResMut<VoiceStatus>,
    mut notice: ResMut<TalkNotice>,
    mut held_since: Local<Option<f32>>,
) {
    let Availability::Ready { model: maker, .. } = &status.availability else { return };
    let maker = maker.clone();
    let key = !blocked.0 && keys.pressed(config.push_to_talk_key);
    let held = *scene != VoiceScene::Off && (button.0 || key);
    let now = time.elapsed_secs();
    match (held, *held_since) {
        (true, None) => {
            *held_since = Some(now);
            // Once, before the first sound leaves this machine.
            if !js_told().unwrap_or(false) {
                let _ = js_tell();
                notice.0 = format!("Your voice goes to {maker} to be written down. Fine? Then hold again and talk.");
                return;
            }
            notice.0.clear();
            if js_start().is_ok() {
                status.activity = Activity::Listening;
                status.partial = None;
            }
        }
        (false, Some(since)) => {
            *held_since = None;
            if now - since > TAP_SECS {
                let _ = js_stop();
            }
        }
        _ => {}
    }
}

fn take_news(
    mut status: ResMut<VoiceStatus>,
    mut notice: ResMut<TalkNotice>,
    mut said: MessageWriter<VoiceCommandEvent>,
) {
    for news in NEWS.with_borrow_mut(std::mem::take) {
        match news {
            News::Words(text) => status.partial = Some(text),
            News::Over { text, why } => {
                status.activity = Activity::Idle;
                status.partial = None;
                if !text.is_empty() {
                    said.write(VoiceCommandEvent::heard(text));
                } else if why == "not-allowed" {
                    notice.0 = "The browser won't let me use the microphone. Typing works.".into();
                } else if why == "network" {
                    notice.0 = "No connection to the people who write speech down. Typing works.".into();
                } else {
                    notice.0 = "I heard nothing. Hold, talk, let go.".into();
                }
            }
        }
    }
}
