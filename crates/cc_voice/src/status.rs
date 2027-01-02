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
    Unavailable(VoiceOff),
}

/// Why voice is off. The HUD shows a short reason and the fix on one line;
/// paths and driver errors go to the log, never on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceOff {
    /// No Whisper model under `assets/voice/` (or at `CC_VOICE_MODEL`).
    NoModel,
    /// The model file is there but Whisper rejects it (truncated, corrupt).
    ModelWontLoad,
    /// No input device, or it refused the stream.
    NoMicrophone,
    /// The `CC_VOICE_INPUT=file:` audio could not be read.
    BadTestAudio,
    /// The inference thread could not start.
    CouldNotStart,
    /// Built without the `voice` feature.
    NotBuilt,
}

impl VoiceOff {
    pub const ALL: [VoiceOff; 6] = [
        VoiceOff::NoModel,
        VoiceOff::ModelWontLoad,
        VoiceOff::NoMicrophone,
        VoiceOff::BadTestAudio,
        VoiceOff::CouldNotStart,
        VoiceOff::NotBuilt,
    ];

    pub fn reason(self) -> &'static str {
        match self {
            VoiceOff::NoModel => "no speech model",
            VoiceOff::ModelWontLoad => "speech model won't load",
            VoiceOff::NoMicrophone => "no working microphone",
            VoiceOff::BadTestAudio => "test audio unreadable",
            VoiceOff::CouldNotStart => "could not start",
            VoiceOff::NotBuilt => "this build has no voice",
        }
    }

    pub fn fix(self) -> &'static str {
        match self {
            // A re-run replaces a file that fails its checksum.
            VoiceOff::NoModel | VoiceOff::ModelWontLoad => "Run scripts/fetch_voice_model.sh",
            VoiceOff::NoMicrophone => "Connect a microphone and restart",
            VoiceOff::BadTestAudio => "Check the CC_VOICE_INPUT paths",
            VoiceOff::CouldNotStart => "Restart the game",
            VoiceOff::NotBuilt => "Build with the voice feature",
        }
    }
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
    /// The words so far, while somebody is still speaking. Only the browser's
    /// ear gives them; Whisper waits for the end.
    pub partial: Option<String>,
    /// How loud somebody speaks right now, 0 to 1, where that is known.
    pub loudness: Option<f32>,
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
            partial: None,
            loudness: None,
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
