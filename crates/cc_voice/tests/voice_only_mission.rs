//! A mission can be voice-only. Without voice the player must keep mouse and
//! keyboard; with voice the HUD tells them which key to hold.

use bevy::prelude::*;

use cc_sim::campaign::mutator_state::{ControlRestrictions, FogState, MutatorState};
use cc_sim::campaign::mutator_systems::mutator_init;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_voice::scene::{VoiceOnlyMission, voice_only_fallback};
use cc_voice::status::{Availability, VoiceOff, VoiceStatus};

fn voice_only_world(availability: Availability) -> World {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/campaign/prologue.ron"
    );
    let mut mission: cc_core::mission::MissionDefinition =
        ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    mission.mutators = vec![cc_core::mutator::MissionMutator::VoiceOnlyControl {
        ai_enabled: true,
        enemy_difficulty_multiplier: cc_core::math::FIXED_ONE,
    }];
    let mut campaign = CampaignState::default();
    campaign.load_mission(mission.clone());
    campaign.phase = CampaignPhase::InMission;

    let mut restrictions = ControlRestrictions::default();
    mutator_init(
        &campaign,
        &mission,
        &mut restrictions,
        &mut MutatorState::default(),
        &mut FogState::default(),
    );
    assert!(
        !restrictions.mouse_keyboard_enabled,
        "it starts voice-only"
    );

    let mut world = World::new();
    world.insert_resource(campaign);
    world.insert_resource(restrictions);
    world.insert_resource(VoiceStatus {
        availability,
        ..VoiceStatus::default()
    });
    world.init_resource::<VoiceOnlyMission>();
    world
}

fn run(world: &mut World) {
    let mut schedule = Schedule::default();
    schedule.add_systems(voice_only_fallback);
    schedule.run(world);
}

#[test]
fn without_voice_it_gives_back_mouse_and_keyboard() {
    let mut world = voice_only_world(Availability::Unavailable(VoiceOff::NoModel));
    run(&mut world);
    assert!(
        world
            .resource::<ControlRestrictions>()
            .mouse_keyboard_enabled
    );
    assert_eq!(
        *world.resource::<VoiceOnlyMission>(),
        VoiceOnlyMission {
            active: true,
            fallback: true
        }
    );
}

#[test]
fn with_voice_it_stays_voice_only() {
    let mut world = voice_only_world(Availability::Ready {
        model: "ggml-base.en.bin".into(),
        gpu: true,
    });
    run(&mut world);
    assert!(
        !world
            .resource::<ControlRestrictions>()
            .mouse_keyboard_enabled
    );
    assert_eq!(
        *world.resource::<VoiceOnlyMission>(),
        VoiceOnlyMission {
            active: true,
            fallback: false
        }
    );
}

#[test]
fn while_the_model_loads_it_waits() {
    let mut world = voice_only_world(Availability::Starting);
    run(&mut world);
    assert!(
        !world
            .resource::<ControlRestrictions>()
            .mouse_keyboard_enabled
    );
}
