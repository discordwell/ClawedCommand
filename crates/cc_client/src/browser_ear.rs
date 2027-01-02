//! The browser's own speech recognition as the game's ear. The page listens
//! (`site/play/speech.js`); this side says when, shows the words as they come
//! and hands every finished sentence on like any other speech.
//!
//! Held, the button listens as long as it is held. A tap leaves the ear open
//! until the next one.

use std::cell::RefCell;

use bevy::prelude::*;
use bevy::time::Real;
use wasm_bindgen::prelude::*;

use cc_voice::events::{VoiceCommandEvent, Volume};
use cc_voice::pipeline::{TalkButton, VoiceKeysBlocked};
use cc_voice::status::{Activity, Availability, MicMode};
use cc_voice::yell_key::TAP_SECS;
use cc_voice::{VoiceConfig, VoiceScene, VoiceSet, VoiceStatus};

use crate::ui::command_line::TalkNotice;

#[wasm_bindgen]
extern "C" {
    /// Is there a recogniser, and whose? Empty when there is none.
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = maker, catch)]
    fn js_maker() -> Result<String, JsValue>;
    /// Did this player ever talk here? Then they know where the sound goes.
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = told, catch)]
    fn js_told() -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = start, catch)]
    fn js_start() -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = keep, catch)]
    fn js_keep(once: bool) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = stop, catch)]
    fn js_stop() -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = ccSpeech, js_name = loudness, catch)]
    fn js_loudness() -> Result<f32, JsValue>;
}

/// What the page tells the game.
enum News {
    /// The browser asks the player for the microphone.
    Asks,
    /// Now every word is heard.
    Listens,
    /// The words so far.
    Words(String),
    /// A sentence, in every way it may have been meant, and how loud it was.
    Said(Vec<String>, Volume),
    /// The ear is shut. Empty, or what went wrong.
    Over(String),
}

thread_local! {
    static NEWS: RefCell<Vec<News>> = const { RefCell::new(Vec::new()) };
}

fn tell(news: News) {
    NEWS.with_borrow_mut(|n| n.push(news));
}

/// For the page: the browser "asks" the player, or the ear "listens".
#[wasm_bindgen]
pub fn cc_ear(what: &str) {
    tell(if what == "asks" { News::Asks } else { News::Listens });
}

/// For the page: the words so far, while somebody speaks.
#[wasm_bindgen]
pub fn cc_words(text: String) {
    tell(News::Words(text));
}

/// For the page: a sentence is over. The likeliest hearing comes first;
/// `volume`: 0 whispered, 1 said, 2 yelled, anything else where nobody can tell.
#[wasm_bindgen]
pub fn cc_said(heard: Vec<String>, volume: u8) {
    let short = heard.first().is_some_and(|h| h.split(' ').count() < 4);
    tell(News::Said(heard, match volume {
        0 => Volume::Whispered,
        1 => Volume::Said,
        2 => Volume::Yelled,
        // On a phone. The button says "Yell", so what is short was yelled.
        _ if short => Volume::Yelled,
        _ => Volume::Said,
    }));
}

/// For the page: nobody is listened to any more.
#[wasm_bindgen]
pub fn cc_ear_over(why: String) {
    tell(News::Over(why));
}

pub struct BrowserEarPlugin;

impl Plugin for BrowserEarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, wake)
            .add_systems(Update, (hold_to_talk, take_news).chain().in_set(VoiceSet::Input));
    }
}

fn wake(mut status: ResMut<VoiceStatus>, mut notice: ResMut<TalkNotice>) {
    let maker = js_maker().unwrap_or_default();
    if !maker.is_empty() {
        if !js_told().unwrap_or(false) {
            notice.goes_to = Some(maker.clone());
        }
        status.availability = Availability::Ready { model: maker, gpu: false };
        status.mode = MicMode::PushToTalk;
    }
}

/// So long nobody says a word to an open ear, and it shuts.
const FORGOTTEN_SECS: f32 = 90.0;

/// Listen while the button or the key is held, or from one tap to the next.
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
    mut last_word: Local<f32>,
    mut stays: Local<bool>,
) {
    if !matches!(status.availability, Availability::Ready { .. }) {
        return;
    }
    let key = !blocked.0 && keys.pressed(config.push_to_talk_key);
    let held = *scene != VoiceScene::Off && (button.held || key);
    if held {
        *stays = key || button.stays;
    }
    let now = time.elapsed_secs();
    let open = status.mode == MicMode::OpenMic;
    if status.partial.as_ref().is_some_and(|p| !p.is_empty()) || !open {
        *last_word = now;
    }
    if open && !held && (*scene == VoiceScene::Off || now > *last_word + FORGOTTEN_SECS) {
        status.mode = MicMode::PushToTalk;
        let _ = js_stop();
        return;
    }
    match (held, *held_since) {
        (true, None) if open => {
            // The second tap. Letting go of it means nothing more.
            status.mode = MicMode::PushToTalk;
            *held_since = Some(f32::INFINITY);
            let _ = js_stop();
        }
        (true, None) => {
            *held_since = Some(now);
            notice.failed = None;
            if js_start().is_ok() {
                status.activity = Activity::Listening;
                status.partial = None;
            }
        }
        (false, Some(since)) => {
            *held_since = None;
            let short = now - since <= TAP_SECS;
            let tap = short && *stays;
            // Among people one says one thing and waits for the answer.
            let once = *scene != VoiceScene::Rts;
            if since.is_finite() {
                notice.tapped = short;
                let _ = if tap { js_keep(once) } else { js_stop() };
                if tap && !once {
                    status.mode = MicMode::OpenMic;
                }
            }
        }
        _ => {}
    }
    let loud = if status.activity == Activity::Listening { js_loudness().unwrap_or(-1.0) } else { -1.0 };
    let loud = (loud >= 0.0).then_some(loud);
    if status.loudness != loud {
        status.loudness = loud;
    }
}

fn take_news(
    mut status: ResMut<VoiceStatus>,
    mut notice: ResMut<TalkNotice>,
    mut said: MessageWriter<VoiceCommandEvent>,
) {
    for news in NEWS.with_borrow_mut(std::mem::take) {
        match news {
            News::Asks => notice.asks = true,
            News::Listens => {
                notice.asks = false;
                notice.goes_to = None;
            }
            News::Words(text) => status.partial = Some(text),
            News::Said(mut heard, volume) => {
                status.partial = None;
                let text = heard.remove(0);
                let overheard = status.mode == MicMode::OpenMic;
                said.write(VoiceCommandEvent { or: heard, volume, overheard, ..VoiceCommandEvent::heard(text) });
            }
            News::Over(why) => {
                status.activity = Activity::Idle;
                status.mode = MicMode::PushToTalk;
                status.partial = None;
                notice.asks = false;
                notice.over(&why);
            }
        }
    }
}
