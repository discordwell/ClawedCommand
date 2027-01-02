pub mod air;
pub mod barriers;
pub mod birds;
pub mod chores;
pub mod contacts;
pub mod front;
pub mod instincts;
pub mod junk;
pub mod levers;
pub mod mutator_state;
pub mod mutator_systems;
pub mod polyglot;
pub mod script_store;
pub mod sides;
pub mod state;
pub mod thief;
pub mod triggers;
pub mod water;
pub mod wave_spawner;
pub mod yard;

use bevy::prelude::*;

use crate::systems::{
    cleanup_system, combat_system, command_system, grid_sync_system, movement_system, target_acquisition_system,
};

/// Campaign plugin — registers resources, messages, and systems for mission play.
pub struct CampaignPlugin;

impl Plugin for CampaignPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<state::CampaignState>()
            .init_resource::<wave_spawner::WaveTracker>()
            .init_resource::<wave_spawner::MissionStarted>()
            .init_resource::<mutator_state::ControlRestrictions>()
            .init_resource::<mutator_state::MutatorState>()
            .init_resource::<mutator_state::FogState>()
            .init_resource::<front::Marches>()
            .init_resource::<air::Air>()
            .init_resource::<air::Chatter>()
            .add_message::<triggers::DialogueEvent>()
            .add_message::<triggers::TriggerFiredEvent>()
            .add_message::<triggers::ObjectiveCompleteEvent>()
            .add_message::<triggers::ScriptEffectEvent>()
            .add_message::<contacts::ContactFaded>()
            .add_message::<thief::GlitterGone>()
            .add_message::<yard::Salvaged>()
            .add_message::<yard::YardTurned>()
            .add_message::<polyglot::Blast>()
            .add_message::<state::TimeLimitWarningEvent>()
            .add_message::<state::MissionFailedEvent>()
            .add_message::<state::MissionVictoryEvent>()
            .add_systems(
                FixedUpdate,
                (
                    wave_spawner::wave_tracking_system,
                    (yard::salvage_system, yard::refund_the_fallen_system, yard::yard_system).chain(),
                    triggers::trick_count_system,
                    triggers::trigger_check_system,
                    instincts::stand_up_system,
                    wave_spawner::wave_spawner_system,
                    wave_spawner::sandbox_system,
                    triggers::guide_system,
                    triggers::question_system,
                    state::mission_objective_system,
                    mutator_systems::environmental_hazard_system,
                    mutator_systems::wind_displacement_system,
                    mutator_systems::hazard_damage_system,
                    mutator_systems::mutator_tick_system,
                )
                    .chain()
                    .after(cleanup_system::cleanup_system)
                    .run_if(crate::systems::sim_advances),
            )
            .add_systems(
                FixedUpdate,
                air::air_system
                    .after(mutator_systems::mutator_tick_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(watched),
            )
            .add_systems(
                FixedUpdate,
                (
                    (
                        polyglot::channel_system,
                        polyglot::blast_system,
                        sides::bow_out_system,
                        yard::remember_base_system,
                    )
                        .chain(),
                    yard::back_to_work_system,
                    yard::sturdy_system,
                    yard::mend_system,
                    sides::change_side_system,
                    barriers::barrier_system,
                    barriers::nearest_piece_system,
                    contacts::contact_system,
                    instincts::leave_system,
                    instincts::wave_order_system,
                    instincts::lookout_system,
                    instincts::turn_round_system,
                    (instincts::fight_back_system, instincts::come_back_system).chain(),
                    instincts::stop_within_reach_system,
                    instincts::hunt_system,
                    instincts::dig_in_system,
                    instincts::recover_system,
                    instincts::hero_gets_up_system,
                )
                    .chain()
                    .after(mutator_systems::mutator_tick_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            )
            .add_systems(
                FixedUpdate,
                (
                    instincts::fight_back_system,
                    instincts::come_back_system,
                    chores::back_to_work_system,
                    chores::where_needed_system,
                )
                    .chain()
                    .after(mutator_systems::mutator_tick_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(watched.and(not(in_mission))),
            )
            .add_systems(
                FixedUpdate,
                instincts::no_step_through_rock_system
                    .after(combat_system::combat_system)
                    .before(movement_system::movement_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            )
            .add_systems(
                FixedUpdate,
                (
                    birds::take_wing_system,
                    birds::straight_on_system,
                    thief::stage_system,
                    thief::flit_system,
                    thief::glitter_system,
                    thief::jinx_scatters_system,
                    thief::dazed_system,
                    junk::grow_system,
                )
                    .chain()
                    .after(instincts::hero_gets_up_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            )
            .add_systems(
                FixedUpdate,
                junk::raise_fallen_system
                    .after(instincts::hero_falls_system)
                    .before(cleanup_system::cleanup_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            )
            .add_systems(
                FixedUpdate,
                (
                    water::learn_to_swim_system,
                    water::flood_system,
                    water::in_the_water_system,
                    levers::lever_system,
                )
                    .chain()
                    .after(mutator_systems::mutator_tick_system)
                    .before(sides::change_side_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            )
            .add_systems(
                FixedUpdate,
                (
                    yard::carriers_take_no_orders_system.before(front::start_marches_system),
                    levers::lever_orders_system.before(front::start_marches_system),
                    thief::chase_orders_system.before(front::start_marches_system),
                    instincts::sent_among_foes_system.before(front::start_marches_system),
                    water::swim_orders_system
                        .after(instincts::spread_orders_system)
                        .after(triggers::word_order_system)
                        .before(command_system::process_commands),
                    birds::fly_orders_system
                        .after(instincts::spread_orders_system)
                        .after(triggers::word_order_system)
                        .before(command_system::process_commands),
                )
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            )
            .add_systems(
                FixedUpdate,
                instincts::hero_falls_system
                    .after(grid_sync_system::grid_sync_system)
                    .before(cleanup_system::cleanup_system)
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            )
            .add_systems(
                FixedUpdate,
                (
                    (front::start_marches_system, instincts::spread_orders_system)
                        .chain()
                        .after(crate::tricks::errand_system)
                        .before(command_system::process_commands),
                    front::march_system
                        .after(grid_sync_system::grid_sync_system)
                        .before(cleanup_system::cleanup_system),
                    front::keep_behind_system
                        .after(combat_system::combat_system)
                        .before(target_acquisition_system::carry_on_system),
                    instincts::break_step_system.after(instincts::hunt_system),
                )
                    .run_if(crate::systems::sim_advances)
                    .run_if(watched),
            )
            .add_systems(
                FixedUpdate,
                triggers::word_order_system
                    .before(command_system::process_commands)
                    .run_if(crate::systems::sim_advances)
                    .run_if(in_mission),
            );
    }
}

/// Run condition: a mission is being played (not a skirmish).
fn in_mission(campaign: Res<state::CampaignState>) -> bool {
    campaign.phase == state::CampaignPhase::InMission
}

/// Run condition: a mission, or a skirmish with somebody at the screen.
fn watched(campaign: Res<state::CampaignState>, screen: Option<Res<state::Talk>>) -> bool {
    in_mission(campaign) || screen.is_some()
}
