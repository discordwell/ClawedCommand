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
}

impl VoiceOutcome {
    pub fn understood(text: &str, summary: impl Into<String>) -> Self {
        Self {
            text: text.to_string(),
            result: Ok(summary.into()),
        }
    }

    pub fn refused(text: &str, reason: impl Into<String>) -> Self {
        Self {
            text: text.to_string(),
            result: Err(reason.into()),
        }
    }

    pub fn not_caught(text: &str) -> Self {
        Self::refused(text, NOT_CAUGHT)
    }

    /// "didn't catch that", with the closest command when there is one:
    /// `didn't catch that. Try "talk to Rex"`.
    pub fn not_caught_try(text: &str, closest: Option<&str>) -> Self {
        match closest {
            Some(phrase) => Self::refused(text, format!("{NOT_CAUGHT}. Try \"{phrase}\"")),
            None => Self::not_caught(text),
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
