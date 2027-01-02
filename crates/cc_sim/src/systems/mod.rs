pub mod ability_effect_system;
pub mod ability_system;
pub mod aura_system;
pub mod builder_system;
pub mod cleanup_system;
pub mod combat_system;
pub mod command_system;
pub mod damage;
pub mod elbow_room_system;
pub mod grid_sync_system;
pub mod movement_system;
pub mod parcel_system;
pub mod patrol_system;
pub mod production_system;
pub mod projectile_system;
pub mod research_system;
pub mod resource_system;
pub mod stat_modifier_system;
pub mod stationary_timer_system;
pub mod status_effect_system;
pub mod target_acquisition_system;
pub mod tick_system;
pub mod tower_combat_system;
pub mod victory_system;

use bevy::prelude::*;

use crate::resources::{
    CombatStats, CommandQueue, ControlGroups, GameState, MapResource, PlayerResources, SimClock,
    SimRng, SpawnPositions, VoiceOverride,
};
use crate::tricks;
use cc_core::components::Births;
use cc_core::map::GameMap;

pub struct SimSystemsPlugin;

/// Run condition: only run the main sim chain while the game is still playing
/// and the campaign is in a phase that simulates (skirmish or in a mission;
/// never on the title screen, world map, briefing or debrief).
pub fn game_is_playing(
    state: Res<GameState>,
    campaign: Option<Res<crate::campaign::state::CampaignState>>,
) -> bool {
    *state == GameState::Playing && crate::campaign::state::phase_allows_sim(campaign.as_deref())
}

/// Run condition of the simulation itself: [`game_is_playing`], and no scene
/// or question on the screen holds the fight.
pub fn sim_advances(
    state: Res<GameState>,
    campaign: Option<Res<crate::campaign::state::CampaignState>>,
    talk: Option<Res<crate::campaign::state::Talk>>,
) -> bool {
    game_is_playing(state, campaign) && !talk.is_some_and(|t| t.holds)
}

/// Run condition for the skirmish HQ victory rule: only in a skirmish. In a
/// campaign mission the objective system decides victory and failure.
fn is_skirmish(campaign: Option<Res<crate::campaign::state::CampaignState>>) -> bool {
    campaign.is_none_or(|c| c.current_mission.is_none())
}

impl Plugin for SimSystemsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<projectile_system::ProjectileHit>()
            .add_message::<tricks::TrickShown>()
            .add_message::<parcel_system::ParcelNews>()
            .add_message::<tricks::TrickDone>()
            .init_resource::<CommandQueue>()
            .init_resource::<SimClock>()
            .init_resource::<ControlGroups>()
            .init_resource::<PlayerResources>()
            .init_resource::<GameState>()
            .init_resource::<SpawnPositions>()
            .init_resource::<SimRng>()
            .init_resource::<CombatStats>()
            .init_resource::<VoiceOverride>()
            .init_resource::<Births>()
            .insert_resource(MapResource {
                map: GameMap::new(64, 64),
            })
            .add_systems(
                FixedUpdate,
                (
                    tick_system::tick_system,
                    (tricks::errand_system, command_system::process_commands).chain(),
                    ability_system::ability_cooldown_system,
                    ability_effect_system::ability_effect_system,
                    (status_effect_system::status_effect_system, status_effect_system::give_back_system).chain(),
                    aura_system::aura_system,
                    stat_modifier_system::stat_modifier_system,
                    production_system::production_system,
                    research_system::research_system,
                    resource_system::gathering_system,
                    target_acquisition_system::target_acquisition_system,
                    (combat_system::combat_system, target_acquisition_system::carry_on_system).chain(),
                    tower_combat_system::tower_combat_system,
                    projectile_system::projectile_system,
                    (movement_system::movement_system, elbow_room_system::elbow_room_system)
                        .chain(),
                    (patrol_system::patrol_system, stationary_timer_system::stationary_timer_system).chain(),
                    (
                        builder_system::builder_system,
                        parcel_system::parcel_system.run_if(resource_exists::<parcel_system::Parcels>),
                    )
                        .chain(),
                    (tricks::fur_system, tricks::fruit_system, tricks::trap_system, tricks::override_system).chain(),
                    grid_sync_system::grid_sync_system,
                    cleanup_system::cleanup_system,
                )
                    .chain()
                    .run_if(sim_advances),
            )
            .add_systems(
                FixedUpdate,
                victory_system::victory_system
                    .after(cleanup_system::cleanup_system)
                    .run_if(is_skirmish),
            );
    }
}
