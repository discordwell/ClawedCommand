//! What the voice system is doing, for the HUD.

use bevy::prelude::*;

/// Whether voice can work at all, and if not, why and how to fix it.
#[derive(Debug, Clone, PartialEq)]
pub enum Availability {
    /// The model is loading on the inference thread.
    Starting,
    /// Listening is possible. `gpu`: Whisper runs on Metal.
    Ready { model: String, gpu: bool },
    /// Voice is off for this session.
    Unavailable { reason: String, fix: String },
}

/// How the player talks to the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicMode {
    /// Hold the push-to-talk key while speaking (the default).
    PushToTalk,
    /// Speech is picked up without a key.
    OpenMic,
    /// Audio comes from WAV files (`CC_VOICE_INPUT=file:...`).
    File,
}

/// What the pipeline is doing right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    /// Recording an utterance.
    Listening,
    /// Whisper is working on it.
    Transcribing,
}

/// The last thing heard and what it became.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub text: String,
    /// `Ok(command summary)` or `Err(why nothing happened)`.
    pub result: Result<String, String>,
    /// `Time::elapsed_secs` when it arrived.
    pub at: f32,
}

/// Live voice status. The HUD draws this; tests read it.
#[derive(Resource, Debug, Clone)]
pub struct VoiceStatus {
    pub availability: Availability,
    pub mode: MicMode,
    pub activity: Activity,
    pub last: Option<Heard>,
    /// Transcription time of the last utterance, in milliseconds.
    pub last_latency_ms: Option<u32>,
}

impl Default for VoiceStatus {
    fn default() -> Self {
        Self {
            availability: Availability::Starting,
            mode: MicMode::PushToTalk,
            activity: Activity::Idle,
            last: None,
            last_latency_ms: None,
        }
    }
}

impl VoiceStatus {
    pub fn is_ready(&self) -> bool {
        matches!(self.availability, Availability::Ready { .. })
    }

    pub fn is_unavailable(&self) -> bool {
        matches!(self.availability, Availability::Unavailable { .. })
    }
}
