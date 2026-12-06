use bevy::prelude::*;

use cc_core::coords::GridPos;

/// One transcribed utterance from the voice pipeline ("all attack", "hisser
/// stop", "move north"). Write one yourself to inject text without audio.
#[derive(Message, Debug, Clone)]
pub struct VoiceCommandEvent {
    pub text: String,
}

/// What a voice command became, for the HUD. Every consumer of
/// [`VoiceCommandEvent`] writes exactly one per command it handles.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct VoiceOutcome {
    /// What Whisper heard.
    pub text: String,
    /// `Ok(summary)` of the command it became ("Hissers: attack"), or
    /// `Err(reason)` it did nothing ("didn't catch that").
    pub result: Result<String, String>,
    /// True when the words held no order the grammar knows (no verb): talk,
    /// not a refused order. Only these reach intent scripts and a connected
    /// commander; a refused order ("no hissers to command") stays refused.
    pub free_speech: bool,
}

impl VoiceOutcome {
    pub fn understood(text: &str, summary: impl Into<String>) -> Self {
        Self {
            text: text.to_string(),
            result: Ok(summary.into()),
            free_speech: false,
        }
    }

    pub fn refused(text: &str, reason: impl Into<String>) -> Self {
        Self {
            text: text.to_string(),
            result: Err(reason.into()),
            free_speech: false,
        }
    }

    pub fn not_caught(text: &str) -> Self {
        Self::not_caught_because(text, NOT_CAUGHT)
    }

    /// Words with no order in them, with what the HUD should say
    /// (`didn't catch "word"`).
    pub fn not_caught_because(text: &str, reason: impl Into<String>) -> Self {
        Self {
            free_speech: true,
            ..Self::refused(text, reason)
        }
    }
}

/// The HUD line for words that made no command.
pub const NOT_CAUGHT: &str = "didn't catch that";

/// Emitted when a voice command resolves to a target position.
/// The renderer spawns a visual sonar-ping at this location.
#[derive(Message, Debug, Clone)]
pub struct VoicePingRequest {
    pub target: GridPos,
    /// Terrain elevation at the target tile (for vertical offset).
    pub elevation: u8,
}
