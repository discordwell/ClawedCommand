//! Regression: at the last choice of the campaign somebody said "Not yet" at the
//! machine, and the question never came back. Who was there already could send
//! Kelpie to it again and again, and nothing happened until they walked away.

use bevy::ecs::message::Messages;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{HeroIdentity, Position};
use cc_core::coords::WorldPos;
use cc_core::hero::HeroId;
use cc_core::mission::{MissionDefinition, TriggerAction};
use cc_sim::campaign::levers::PATIENCE;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::ScriptEffectEvent;
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, mission_map, step};
use cc_sim::resources::CommandQueue;

/// Whether a question comes up within so many ticks. Nobody answers it here,
/// which is as good as "Not yet".
fn asks(app: &mut App, ticks: u32) -> bool {
    (0..ticks).any(|_| {
        step(app);
        let mut events = app.world_mut().resource_mut::<Messages<ScriptEffectEvent>>();
        let asked = |e: ScriptEffectEvent| e.effects.iter().any(|a| matches!(a, TriggerAction::Choice { .. }));
        // All of them, or what is left over would be taken for the next question.
        events.drain().map(asked).fold(false, |a, b| a | b)
    })
}

#[test]
fn the_last_question_comes_back_as_often_as_one_likes() {
    let text = include_str!("../../../assets/campaign/act5_m4_threshold.ron");
    let mission: MissionDefinition = ron::from_str(text).expect("the Threshold");
    let stations = mission.stations.clone();
    assert_eq!(stations.len(), 4);
    for station in stations {
        let mut app = headless_sim_app(mission_map(&mission.map), 1);
        let mut campaign = app.world_mut().resource_mut::<CampaignState>();
        for flag in ["helped_rex", "ponderer_memory", "flicker.witness"] {
            campaign.persistent.set_flag(flag.into());
        }
        campaign.load_mission(mission.clone());
        app.world_mut().run_system_once(mission_setup_system).expect("mission setup");
        app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
        assert!(!asks(&mut app, 5));
        // Kelpie is in the last hall, and the talk there is over.
        app.world_mut().resource_mut::<CampaignState>().fired_triggers.insert("choose".into());
        let world = app.world_mut();
        let mut heroes = world.query::<(Entity, &HeroIdentity, &mut Position)>();
        let (kelpie, _, mut at) = heroes
            .iter_mut(world)
            .find(|(_, hero, _)| hero.hero_id == HeroId::Kelpie)
            .expect("Kelpie");
        at.world = WorldPos::from_grid(station.at);
        let order = GameCommand::Move { unit_ids: vec![EntityId::from_entity(kelpie)], target: station.at };
        for round in 0..3 {
            app.world_mut().resource_mut::<CommandQueue>().push_for_player(0, order.clone());
            assert!(asks(&mut app, 20), "{}: order {round} asks nothing", station.word);
        }
        assert!(asks(&mut app, PATIENCE + 20), "{}: standing there asks nothing", station.word);
    }
}
