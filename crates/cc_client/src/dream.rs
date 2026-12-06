//! Dream sequence glue.
//!
//! The office and the lake are explore scenes (`assets/campaign/scenes/`,
//! run by `crate::explore`). The Strait and its prelude are their own game
//! mode in `dream_strait.rs`; this module registers it and cleans up its
//! entities when the dream ends.

use bevy::prelude::*;

use cc_core::mutator::is_dream_mission;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

/// Marker for dream-specific entities (cleaned up when the dream ends).
#[derive(Component)]
pub struct DreamEntity;

pub struct DreamPlugin;

impl Plugin for DreamPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, dream_cleanup_system);
        crate::dream_strait::register_strait_systems(app);
    }
}

fn in_dream(campaign: &CampaignState) -> bool {
    campaign.phase == CampaignPhase::InMission
        && campaign
            .current_mission
            .as_ref()
            .is_some_and(|m| is_dream_mission(&m.mutators))
}

/// Despawn dream entities when a dream mission stops playing.
fn dream_cleanup_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    mut was_dreaming: Local<bool>,
    dream_entities: Query<Entity, With<DreamEntity>>,
) {
    let dreaming = in_dream(&campaign);
    if *was_dreaming && !dreaming {
        for entity in dream_entities.iter() {
            commands.entity(entity).despawn();
        }
    }
    *was_dreaming = dreaming;
}
