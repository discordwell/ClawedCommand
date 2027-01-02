//! The voice pipeline: audio source -> endpointer -> Whisper -> Bevy.
//!
//! Threads:
//!   1. **Audio**: cpal's callback thread, or a file feeder, fills a ring buffer.
//!   2. **Inference** (`voice-inference`): loads the model, then reads 32 ms
//!      chunks, runs the [`Endpointer`], and transcribes each utterance.
//!   3. **Bevy main thread**: [`voice_keys`] tells the inference thread when
//!      the push-to-talk key is held; [`poll_pipeline`] turns its events into
//!      [`VoiceStatus`] changes and [`VoiceCommandEvent`]s.

#[cfg(feature = "voice")]
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;

use crate::config::VoiceConfig;
#[cfg(feature = "voice")]
use crate::config::{VoiceAssetRoot, VoiceInput};
#[cfg(feature = "voice")]
use crate::events::VoiceCommandEvent;
use crate::events::VoiceOutcome;
use crate::grammar::VoiceScene;
#[cfg(feature = "voice")]
use crate::status::Activity;
use crate::status::{Availability, Heard, MicMode, VoiceOff, VoiceStatus};

/// Shared between Bevy and the inference thread.
#[derive(Debug, Default)]
pub struct PipelineControl {
    /// The push-to-talk key is down.
    pub ptt_held: AtomicBool,
    /// Listen without a key.
    pub open_mic: AtomicBool,
    /// False while the scene ignores voice (menus): nothing is recorded.
    pub enabled: AtomicBool,
    /// Whisper's initial prompt: the active scene's vocabulary.
    pub prompt: Mutex<String>,
}

/// Messages from the inference thread.
#[derive(Debug, Clone, PartialEq)]
pub enum PipelineEvent {
    Ready {
        gpu: bool,
    },
    /// The model would not load (the thread logs why).
    Failed,
    Started,
    Transcribing,
    Transcript {
        text: String,
        ms: u32,
    },
    NoSpeech,
}

/// The running pipeline's control block and event channel.
#[derive(Resource)]
pub struct VoicePipeline {
    pub control: Arc<PipelineControl>,
    #[cfg(feature = "voice")]
    events: crossbeam_channel::Receiver<PipelineEvent>,
}

/// Set by the client while a text field has the keyboard, so typing a
/// backquote into a prompt does not open the mic.
#[derive(Resource, Default)]
pub struct VoiceKeysBlocked(pub bool);

/// Set by the client while its talk button is held; the same as holding the
/// push-to-talk key.
#[derive(Resource, Default, PartialEq)]
pub struct TalkButton {
    pub held: bool,
    /// A short press leaves the ear open. Not every key that is held may do that.
    pub stays: bool,
}

/// Without Whisper the client may have another ear (the browser's); until
/// then voice is off.
#[cfg(not(feature = "voice"))]
pub fn start_voice_pipeline(mut status: ResMut<VoiceStatus>) {
    status.availability = Availability::Unavailable(VoiceOff::NotBuilt);
}

/// Startup: find the model, open the audio source and start the inference
/// thread. Every failure becomes [`Availability::Unavailable`] with a fix;
/// none of them stops the game.
#[cfg(feature = "voice")]
pub fn start_voice_pipeline(
    mut commands: Commands,
    config: Res<VoiceConfig>,
    root: Res<VoiceAssetRoot>,
    mut status: ResMut<VoiceStatus>,
) {
    let Some(model) = config.find_model(&root.0) else {
        let looked = config
            .model_path
            .clone()
            .unwrap_or_else(|| root.0.join("voice").join(&config.model_file));
        log::warn!("Voice off: no Whisper model at {}", looked.display());
        status.availability = Availability::Unavailable(VoiceOff::NoModel);
        return;
    };
    status.mode = match (&config.input, config.start_in_open_mic) {
        (VoiceInput::Files { .. }, _) => MicMode::File,
        (VoiceInput::Microphone, true) => MicMode::OpenMic,
        (VoiceInput::Microphone, false) => MicMode::PushToTalk,
    };
    start_inference(&mut commands, &config, model, &mut status);
}

#[cfg(feature = "voice")]
fn start_inference(
    commands: &mut Commands,
    config: &VoiceConfig,
    model: PathBuf,
    status: &mut VoiceStatus,
) {
    let feed = match &config.input {
        VoiceInput::Microphone => crate::audio::start_capture(),
        VoiceInput::Files {
            paths,
            realtime,
            delay_secs,
        } => crate::audio::start_file_feed(paths, *realtime, *delay_secs),
    };
    let feed = match feed {
        Ok(feed) => feed,
        Err(reason) => {
            log::warn!("Voice off: {reason}");
            status.availability = Availability::Unavailable(match config.input {
                VoiceInput::Microphone => VoiceOff::NoMicrophone,
                VoiceInput::Files { .. } => VoiceOff::BadTestAudio,
            });
            return;
        }
    };
    log::info!("Voice: loading {} for {}", model.display(), feed.label);

    let control = Arc::new(PipelineControl::default());
    control
        .open_mic
        .store(status.mode != MicMode::PushToTalk, Ordering::Relaxed);
    control.enabled.store(true, Ordering::Relaxed);
    let (tx, rx) = crossbeam_channel::unbounded();
    let thread_control = control.clone();
    let silence_ms = config.silence_duration_ms;
    let spawned = std::thread::Builder::new()
        .name("voice-inference".into())
        .spawn(move || inference_loop(feed, model, thread_control, tx, silence_ms));
    if let Err(e) = spawned {
        log::error!("Voice off: could not start the inference thread: {e}");
        status.availability = Availability::Unavailable(VoiceOff::CouldNotStart);
        return;
    }
    commands.insert_resource(VoicePipeline {
        control,
        events: rx,
    });
}

/// The inference thread: load Whisper, then endpoint and transcribe until
/// the source ends (files) or the process exits (microphone).
#[cfg(feature = "voice")]
fn inference_loop(
    mut feed: crate::audio::AudioFeed,
    model: PathBuf,
    control: Arc<PipelineControl>,
    tx: crossbeam_channel::Sender<PipelineEvent>,
    silence_ms: u32,
) {
    use crate::endpoint::{CHUNK_SAMPLES, EndpointEvent, Endpointer, Gate};
    use ringbuf::traits::{Consumer, Observer};

    let mut transcriber = match crate::transcriber::WhisperTranscriber::new(&model) {
        Ok(t) => t,
        Err(e) => {
            log::error!("Voice off: {e}");
            let _ = tx.send(PipelineEvent::Failed);
            return;
        }
    };
    log::info!(
        "Voice ready: {} ({})",
        model.display(),
        if transcriber.uses_gpu() { "GPU" } else { "CPU" }
    );
    let _ = tx.send(PipelineEvent::Ready {
        gpu: transcriber.uses_gpu(),
    });
    feed.start.store(true, Ordering::Release);

    let mut endpointer = Endpointer::new(silence_ms);
    let mut chunk = vec![0.0f32; CHUNK_SAMPLES];
    let mut filled = 0usize;
    let mut process = |chunk: &[f32], endpointer: &mut Endpointer| {
        let gate = if !control.enabled.load(Ordering::Relaxed) {
            Gate::PushToTalk { held: false }
        } else if control.open_mic.load(Ordering::Relaxed) {
            Gate::OpenMic
        } else {
            Gate::PushToTalk {
                held: control.ptt_held.load(Ordering::Relaxed),
            }
        };
        let event = match endpointer.feed(chunk, gate) {
            None => return true,
            Some(EndpointEvent::Started) => PipelineEvent::Started,
            Some(EndpointEvent::NoSpeech) => PipelineEvent::NoSpeech,
            Some(EndpointEvent::Utterance(audio)) => {
                if tx.send(PipelineEvent::Transcribing).is_err() {
                    return false;
                }
                let prompt = control.prompt.lock().map(|p| p.clone()).unwrap_or_default();
                let start = std::time::Instant::now();
                let text = transcriber.transcribe(&audio, &prompt).unwrap_or_else(|e| {
                    log::error!("Voice: {e}");
                    String::new()
                });
                let ms = start.elapsed().as_millis() as u32;
                log::info!(
                    "Voice heard \"{text}\" ({} ms of audio, {ms} ms to transcribe)",
                    audio.len() * 1000 / crate::endpoint::SAMPLE_RATE
                );
                PipelineEvent::Transcript { text, ms }
            }
        };
        tx.send(event).is_ok()
    };

    loop {
        filled += feed.consumer.pop_slice(&mut chunk[filled..]);
        if filled == CHUNK_SAMPLES {
            filled = 0;
            if !process(&chunk, &mut endpointer) {
                return;
            }
            continue;
        }
        if feed.finished.load(Ordering::Acquire) && feed.consumer.is_empty() {
            // Source done: a second of silence closes any open utterance.
            let silence = vec![0.0f32; CHUNK_SAMPLES];
            for _ in 0..32 {
                if !process(&silence, &mut endpointer) {
                    return;
                }
            }
            log::info!("Voice: input {} finished", feed.label);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Hold the push-to-talk key to talk; Shift + the key toggles open mic.
/// Keys do nothing while a text field has the keyboard or the scene is off.
pub fn voice_keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    config: Res<VoiceConfig>,
    pipeline: Option<Res<VoicePipeline>>,
    blocked: Option<Res<VoiceKeysBlocked>>,
    button: Option<Res<TalkButton>>,
    scene: Res<VoiceScene>,
    mut status: ResMut<VoiceStatus>,
) {
    let Some(pipeline) = pipeline else { return };
    let control = &pipeline.control;
    control
        .enabled
        .store(*scene != VoiceScene::Off, Ordering::Relaxed);
    if status.mode == MicMode::File {
        return;
    }
    let blocked = blocked.is_some_and(|b| b.0) || *scene == VoiceScene::Off;
    let key = config.push_to_talk_key;
    let shift = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if !blocked && shift && keyboard.just_pressed(key) {
        status.mode = match status.mode {
            MicMode::OpenMic => MicMode::PushToTalk,
            _ => MicMode::OpenMic,
        };
        control
            .open_mic
            .store(status.mode == MicMode::OpenMic, Ordering::Relaxed);
        log::info!("Voice: {:?}", status.mode);
    }
    let button = *scene != VoiceScene::Off && button.is_some_and(|b| b.held);
    let held = button || !blocked && !shift && keyboard.pressed(key);
    control.ptt_held.store(held, Ordering::Relaxed);
}

/// Turn pipeline events into status changes and voice commands.
#[cfg(feature = "voice")]
pub fn poll_pipeline(
    pipeline: Option<Res<VoicePipeline>>,
    config: Res<VoiceConfig>,
    root: Res<VoiceAssetRoot>,
    mut status: ResMut<VoiceStatus>,
    mut commands: MessageWriter<VoiceCommandEvent>,
    mut outcomes: MessageWriter<VoiceOutcome>,
) {
    let Some(pipeline) = pipeline else { return };
    while let Ok(event) = pipeline.events.try_recv() {
        match event {
            PipelineEvent::Ready { gpu } => {
                let model = config
                    .find_model(&root.0)
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .unwrap_or_default();
                status.availability = Availability::Ready { model, gpu };
            }
            // The inference thread logged the details.
            PipelineEvent::Failed => {
                status.availability = Availability::Unavailable(VoiceOff::ModelWontLoad);
            }
            PipelineEvent::Started => status.activity = Activity::Listening,
            PipelineEvent::Transcribing => status.activity = Activity::Transcribing,
            PipelineEvent::Transcript { text, ms } => {
                status.activity = Activity::Idle;
                status.last_latency_ms = Some(ms);
                if text.is_empty() {
                    outcomes.write(VoiceOutcome::not_caught(""));
                } else {
                    commands.write(VoiceCommandEvent::heard(text));
                }
            }
            PipelineEvent::NoSpeech => {
                status.activity = Activity::Idle;
                outcomes.write(VoiceOutcome::not_caught(""));
            }
        }
    }
}

#[cfg(not(feature = "voice"))]
pub fn poll_pipeline() {}

/// Record each outcome as the HUD's "heard" line.
pub fn record_outcomes(
    time: Res<Time>,
    mut outcomes: MessageReader<VoiceOutcome>,
    mut status: ResMut<VoiceStatus>,
) {
    for outcome in outcomes.read() {
        status.last = Some(Heard {
            text: outcome.text.clone(),
            result: outcome.result.clone(),
            at: time.elapsed_secs(),
        });
    }
}

#[cfg(all(test, feature = "voice"))]
mod tests {
    use super::*;

    fn world_with_pipeline() -> (World, Arc<PipelineControl>) {
        let control = Arc::new(PipelineControl::default());
        let (_tx, rx) = crossbeam_channel::unbounded();
        let mut world = World::new();
        world.insert_resource(VoicePipeline {
            control: control.clone(),
            events: rx,
        });
        world.insert_resource(ButtonInput::<KeyCode>::default());
        world.insert_resource(VoiceConfig::default());
        world.insert_resource(VoiceScene::Rts);
        world.insert_resource(VoiceStatus::default());
        world.init_resource::<VoiceKeysBlocked>();
        (world, control)
    }

    fn press(world: &mut World, keys: &[KeyCode]) {
        let mut input = world.resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        for key in keys {
            input.press(*key);
        }
    }

    fn run_keys(world: &mut World) {
        let mut schedule = Schedule::default();
        schedule.add_systems(voice_keys);
        schedule.run(world);
    }

    #[test]
    fn holding_backquote_holds_push_to_talk() {
        let (mut world, control) = world_with_pipeline();
        press(&mut world, &[KeyCode::Backquote]);
        run_keys(&mut world);
        assert!(control.ptt_held.load(Ordering::Relaxed));
        press(&mut world, &[]);
        run_keys(&mut world);
        assert!(!control.ptt_held.load(Ordering::Relaxed));
    }

    #[test]
    fn typing_in_a_prompt_or_a_menu_never_opens_the_mic() {
        let (mut world, control) = world_with_pipeline();
        world.resource_mut::<VoiceKeysBlocked>().0 = true;
        press(&mut world, &[KeyCode::Backquote]);
        run_keys(&mut world);
        assert!(!control.ptt_held.load(Ordering::Relaxed));

        world.resource_mut::<VoiceKeysBlocked>().0 = false;
        world.insert_resource(VoiceScene::Off);
        run_keys(&mut world);
        assert!(!control.ptt_held.load(Ordering::Relaxed));
        assert!(
            !control.enabled.load(Ordering::Relaxed),
            "menus record nothing"
        );
    }

    #[test]
    fn shift_backquote_toggles_open_mic() {
        let (mut world, control) = world_with_pipeline();
        press(&mut world, &[KeyCode::ShiftLeft, KeyCode::Backquote]);
        run_keys(&mut world);
        assert_eq!(world.resource::<VoiceStatus>().mode, MicMode::OpenMic);
        assert!(control.open_mic.load(Ordering::Relaxed));
        assert!(!control.ptt_held.load(Ordering::Relaxed));

        press(&mut world, &[KeyCode::ShiftLeft, KeyCode::Backquote]);
        run_keys(&mut world);
        assert_eq!(world.resource::<VoiceStatus>().mode, MicMode::PushToTalk);
        assert!(!control.open_mic.load(Ordering::Relaxed));
    }
}
