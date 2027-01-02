use bevy::prelude::*;

use cc_core::commands::EntityId;
use cc_core::coords::GridPos;

/// How loud something was said. Typed in capitals is yelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Volume {
    Whispered,
    #[default]
    Said,
    Yelled,
}

/// One sentence for the game: transcribed speech ("all attack", "hisser
/// stop", "move north") or a line somebody typed. Write one yourself to
/// inject text without audio.
#[derive(Message, Debug, Clone)]
pub struct VoiceCommandEvent {
    pub text: String,
    /// What else it may have been, the likeliest first.
    pub or: Vec<String>,
    pub volume: Volume,
    /// The ear was simply open: what is no order may not have been for us.
    pub overheard: bool,
    /// Typed words say what they say; heard ones may be misheard names, so
    /// they are read with care ([`crate::words::careful`]).
    pub typed: bool,
}

impl VoiceCommandEvent {
    pub fn heard(text: impl Into<String>) -> Self {
        Self { text: text.into(), or: Vec::new(), volume: Volume::Said, overheard: false, typed: false }
    }

    pub fn typed(text: impl Into<String>) -> Self {
        let text: String = text.into();
        let yelled = text.chars().filter(|c| c.is_alphabetic()).count() > 2 && !text.chars().any(char::is_lowercase);
        let volume = if yelled { Volume::Yelled } else { Volume::Said };
        Self { text, or: Vec::new(), volume, overheard: false, typed: true }
    }
}

/// What they do for fun when they are told to, or spoken to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Antic {
    Jump,
    Dance,
    Purr,
    PlayDead,
    Meow,
    /// Nobody understood a word of it.
    Puzzled,
}

/// What can be seen and heard of a sentence, besides its answer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Echo {
    /// What it was taken for, where a microphone had written other words.
    pub meant: Option<String>,
    pub volume: Volume,
    pub typed: bool,
    /// Who does something now.
    pub who: Vec<EntityId>,
    pub antic: Option<Antic>,
}

/// What a voice command became, for the HUD. Every consumer of
/// [`VoiceCommandEvent`] writes exactly one per command it handles.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct VoiceOutcome {
    /// What Whisper heard.
    pub text: String,
    /// `Ok(what was done or answered)`, or `Err(why nothing happened)`
    /// ("didn't catch that").
    pub result: Result<String, String>,
    /// What kind of speech it was, which decides where the words go next.
    pub heard: Heard,
    pub echo: Echo,
    /// The Claude that commands has these words ([`crate::words::world::ClaudeListens`]).
    pub told: bool,
}

/// What kind of speech a [`VoiceOutcome`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// An order the grammar understood, carried out or refused ("no hissers
    /// to command", "voice is off in this mission"). A refused order stays
    /// refused: it runs no script and is not passed on.
    Order,
    /// Words with no order verb in them: talk. Runs any lieutenant whose
    /// intent the words contain, and reaches a connected commander.
    Talk,
    /// An order verb the grammar could not finish: a word it does not know
    /// ("claude please attack the left flank") or a missing object ("build
    /// more hissers"). Reaches a connected commander, who may understand it;
    /// runs no script, since the words may not mean what the intent says.
    Unparsed,
}

impl VoiceOutcome {
    pub fn understood(text: &str, summary: impl Into<String>) -> Self {
        Self {
            text: text.to_string(),
            result: Ok(summary.into()),
            heard: Heard::Order,
            echo: Echo::default(),
            told: false,
        }
    }

    pub fn refused(text: &str, reason: impl Into<String>) -> Self {
        Self::heard(text, reason, Heard::Order)
    }

    pub fn not_caught(text: &str) -> Self {
        Self::heard(text, NOT_CAUGHT, Heard::Talk)
    }

    /// Words that made no command, with what the HUD should say
    /// (`didn't catch "word"`) and what kind of speech they were.
    pub fn heard(text: &str, reason: impl Into<String>, heard: Heard) -> Self {
        Self {
            text: text.to_string(),
            result: Err(reason.into()),
            heard,
            echo: Echo::default(),
            told: false,
        }
    }

    /// "didn't catch that", with the closest command when there is one:
    /// `didn't catch that. Try "talk to Rex"`.
    pub fn not_caught_try(text: &str, closest: Option<&str>) -> Self {
        match closest {
            Some(phrase) => {
                Self::heard(text, format!("{NOT_CAUGHT}. Try \"{phrase}\""), Heard::Talk)
            }
            None => Self::not_caught(text),
        }
    }
}

/// The HUD line for words that made no command.
pub const NOT_CAUGHT: &str = "didn't catch that";

/// An order in words with no place of its own ("hold", "spread out") was
/// taken: the renderer rings those who heard it.
#[derive(Message, Debug, Clone)]
pub struct VoicePingRequest {
    pub target: GridPos,
    /// Terrain elevation at the target tile (for vertical offset).
    pub elevation: u8,
}
