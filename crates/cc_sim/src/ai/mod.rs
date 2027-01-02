pub mod fsm;
pub mod head_start;
pub mod parties;
pub mod tricks;

use bevy::prelude::*;

use crate::campaign::state::CampaignState;
use crate::systems::game_is_playing;

/// Run condition for the built-in single-player AI: in a skirmish, or in a
/// mission that names a `skirmish_ai_player`. Story missions run no
/// background AI.
fn skirmish_ai_enabled(campaign: Option<Res<CampaignState>>) -> bool {
    campaign.is_none_or(|c| {
        c.current_mission
            .as_ref()
            .is_none_or(|m| m.skirmish_ai_player.is_some())
    })
}

/// The computer player thinks: alone, or several of them in a match.
fn somebody_thinks(several: Res<MultiAiState>, campaign: Option<Res<CampaignState>>) -> bool {
    !several.players.is_empty() || skirmish_ai_enabled(campaign)
}

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<fsm::AiState>()
            .init_resource::<MultiAiState>()
            .add_systems(
                FixedUpdate,
                // One after the other and at one place: whatever else the page
                // runs, they give their orders in the same order.
                (
                    parties::parties_system.run_if(resource_exists::<parties::Parties>),
                    tricks::ai_tricks_system.run_if(somebody_thinks),
                    fsm::multi_ai_decision_system
                        .run_if(|multi: Res<MultiAiState>| !multi.players.is_empty()),
                    fsm::ai_decision_system
                        .run_if(|multi: Res<MultiAiState>| multi.players.is_empty())
                        .run_if(skirmish_ai_enabled),
                )
                    .chain()
                    .after(crate::systems::cleanup_system::cleanup_system)
                    .after(crate::campaign::instincts::stand_up_system)
                    .before(crate::campaign::wave_spawner::wave_spawner_system)
                    .run_if(game_is_playing),
            );
    }
}

/// Multi-player AI state resource for AI-vs-AI matches.
/// Each entry is an independent FSM controlling one player.
#[derive(Resource, Default)]
pub struct MultiAiState {
    pub players: Vec<fsm::AiState>,
}
