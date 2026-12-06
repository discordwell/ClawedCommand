#![allow(clippy::too_many_arguments)]
//! Voice control: hold a key, say "hissers attack", and the game obeys.
//!
//! Audio ([`audio`]) -> endpointing ([`endpoint`]) -> Whisper
//! ([`transcriber`]) -> [`events::VoiceCommandEvent`] -> the consumer for the
//! active [`grammar::VoiceScene`]: the RTS parser ([`intent`]) or a scene
//! grammar ([`grammar`]). [`status::VoiceStatus`] says what is going on, for
//! the HUD. See VOICE.md.

pub mod audio;
pub mod config;
pub mod endpoint;
pub mod events;
pub mod grammar;
pub mod intent;
pub mod normalize;
pub mod pipeline;
pub mod scene;
pub mod status;
pub mod transcriber;

use bevy::prelude::*;

pub use config::{VoiceAssetRoot, VoiceConfig, VoiceInput};
pub use grammar::{VoiceGrammars, VoiceIntent, VoiceScene};
pub use status::VoiceStatus;

/// System sets, for ordering consumers against the pipeline.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum VoiceSet {
    /// Keys and pipeline polling: [`events::VoiceCommandEvent`]s appear here.
    Input,
    /// The RTS parser and grammar router consume commands.
    Consume,
    /// Outcomes land in [`VoiceStatus`].
    Report,
}

/// Bevy plugin for voice commands.
///
/// Uses the [`VoiceConfig`] resource if one is inserted first, else
/// [`VoiceConfig::from_env`]. Never fails the app: a missing model or mic
/// shows up as [`status::Availability::Unavailable`].
pub struct VoicePlugin;

impl Plugin for VoicePlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<VoiceConfig>() {
            app.insert_resource(VoiceConfig::from_env());
        }
        if !app.world().contains_resource::<VoiceAssetRoot>() {
            let root = VoiceAssetRoot::from_app(app);
            app.insert_resource(root);
        }
        app.init_resource::<VoiceStatus>()
            .init_resource::<VoiceScene>()
            .init_resource::<VoiceGrammars>()
            .init_resource::<pipeline::VoiceKeysBlocked>()
            .init_resource::<scene::VoiceOnlyMission>();

        app.add_message::<events::VoiceCommandEvent>()
            .add_message::<events::VoiceOutcome>()
            .add_message::<events::VoicePingRequest>()
            .add_message::<grammar::VoiceIntent>();

        app.configure_sets(
            Update,
            (VoiceSet::Input, VoiceSet::Consume, VoiceSet::Report).chain(),
        );
        app.add_systems(Startup, pipeline::start_voice_pipeline);
        app.add_systems(
            Update,
            (
                (pipeline::voice_keys, pipeline::poll_pipeline)
                    .chain()
                    .in_set(VoiceSet::Input),
                (intent::voice_intent_system, grammar::route_voice_intents)
                    .in_set(VoiceSet::Consume),
                (
                    pipeline::record_outcomes,
                    scene::sync_voice_prompt,
                    scene::voice_only_fallback,
                    intent::expire_voice_buff_marker,
                )
                    .in_set(VoiceSet::Report),
            ),
        );
    }
}
