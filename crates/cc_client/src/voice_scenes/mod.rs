//! Voice outside RTS missions: the explore scenes (the dream office, the
//! lake, any scene RON) and the Strait. Each registers a grammar
//! ([`cc_voice::grammar`]), acts on the [`VoiceIntent`]s it hears through the
//! same seams the keys and mouse use, and says on the HUD what it did.
//! VOICE.md lists every phrase.

mod explore;
mod strait;

use bevy::prelude::*;

use cc_sim::resources::GameState;
use cc_voice::VoiceSet;
use cc_voice::events::VoiceOutcome;
use cc_voice::grammar::VoiceIntent;

use crate::ui::pause_menu::{PauseMenuOpen, open_pause_menu};

pub use explore::{Listening, explore_grammar};
pub use strait::strait_grammar;

pub struct VoiceScenesPlugin;

impl Plugin for VoiceScenesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<explore::VoiceWalk>()
            .add_systems(Startup, strait::register_strait_grammar)
            .add_systems(
                Update,
                (
                    explore::sync_explore_grammar.before(VoiceSet::Consume),
                    (
                        explore::explore_voice,
                        explore::voice_walk_arrive,
                        strait::strait_voice,
                    )
                        .chain()
                        .after(VoiceSet::Consume)
                        .before(VoiceSet::Report),
                ),
            );
    }
}

/// "pause": open the pause menu, as Esc does.
fn pause(open: &mut PauseMenuOpen, game_state: &mut GameState) -> Result<String, String> {
    open_pause_menu(open, game_state);
    Ok("Paused".into())
}

/// Write what an intent did (or why it did nothing) for the HUD.
fn report(outcomes: &mut MessageWriter<VoiceOutcome>, intent: &VoiceIntent, did: Result<String, String>) {
    outcomes.write(match did {
        Ok(summary) => VoiceOutcome::understood(&intent.text, summary),
        Err(reason) => VoiceOutcome::refused(&intent.text, reason),
    });
}
