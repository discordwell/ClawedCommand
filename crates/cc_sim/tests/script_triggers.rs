//! RTS mission triggers speak the explore vocabulary: counters, If, Choice,
//! EndMission, and presentation effects forwarded to the client.

use bevy::ecs::message::Messages;
use bevy::prelude::*;

use cc_core::map::GameMap;
use cc_core::mission::*;
use cc_sim::campaign::mutator_state::MutatorState;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, MissionResult};
use cc_sim::campaign::triggers::{
    DialogueEvent, ObjectiveCompleteEvent, ScriptEffectEvent, TriggerFiredEvent,
    trigger_check_system,
};
use cc_sim::campaign::wave_spawner::WaveTracker;
use cc_sim::resources::{MapResource, SimClock};

fn mission(triggers: &str) -> MissionDefinition {
    ron::from_str(&format!(
        r#"(id: "m", name: "m", act: 0, mission_index: 0,
            map: Generated(seed: 1, width: 8, height: 8),
            player_setup: (heroes: [], units: [], buildings: [], starting_food: 0, starting_gpu: 0, starting_nfts: 0),
            enemy_waves: [], objectives: [(id: "o", description: "o", primary: true, condition: Manual)],
            triggers: {triggers}, dialogue: [], briefing_text: "", debrief_text: "")"#
    ))
    .unwrap()
}

fn world_with(m: MissionDefinition) -> (World, Schedule) {
    let mut world = World::new();
    world.insert_resource(SimClock::default());
    world.insert_resource(MapResource { map: GameMap::new(8, 8) });
    world.init_resource::<WaveTracker>();
    world.init_resource::<MutatorState>();
    world.init_resource::<Messages<DialogueEvent>>();
    world.init_resource::<Messages<TriggerFiredEvent>>();
    world.init_resource::<Messages<ObjectiveCompleteEvent>>();
    world.init_resource::<Messages<ScriptEffectEvent>>();
    assert_eq!(m.validate(), Ok(()));
    let mut campaign = CampaignState::default();
    campaign.load_mission(m);
    campaign.phase = CampaignPhase::InMission;
    world.insert_resource(campaign);
    let mut schedule = Schedule::new(FixedUpdate);
    schedule.add_systems(trigger_check_system);
    (world, schedule)
}

fn forwarded(world: &mut World) -> Vec<TriggerAction> {
    let mut msgs = world.resource_mut::<Messages<ScriptEffectEvent>>();
    msgs.drain().flat_map(|e| e.effects).collect()
}

#[test]
fn store_effects_apply_in_sim_and_presentation_is_forwarded_in_order() {
    let (mut world, mut schedule) = world_with(mission(
        r#"[(id: "t", condition: Always, once: true, actions: [
            AddCounter("strait_tries", 2),
            AddPersistentCounter("dream_strait.failures", 1),
            Say("hello"),
            If(when: Counter(name: "strait_tries", op: Ge, value: 2),
               then: [SetFlag("tried"), Card(text: "ELEVEN DAYS LATER", seconds: 2.0)],
               otherwise: [SetFlag("wrong")]),
            Choice(id: "boat", prompt: "Which?", options: [(id: "a", label: "A")]),
        ])]"#,
    ));
    schedule.run(&mut world);
    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.counters["strait_tries"], 2);
    assert_eq!(campaign.persistent.counters["dream_strait.failures"], 1);
    assert!(campaign.flags.contains("tried"));
    assert!(!campaign.flags.contains("wrong"));
    let effects = forwarded(&mut world);
    assert!(matches!(&effects[0], TriggerAction::Say(t) if t == "hello"));
    assert!(matches!(&effects[1], TriggerAction::Card { .. }));
    assert_eq!(effects.len(), 2);
    // A question stands at the edge, and the mission goes on meanwhile.
    let asked = &world.resource::<CampaignState>().questions;
    assert!(matches!(&asked[..], [q] if q.id == "boat" && q.until.is_none()));
}

#[test]
fn end_mission_effect_ends_the_mission_with_its_result() {
    let (mut world, mut schedule) = world_with(mission(
        r#"[(id: "t", condition: Not(FlagSet("never")), once: true, actions: [
            EndMission(result: Failure, reason: "The convoy was lost."),
        ])]"#,
    ));
    schedule.run(&mut world);
    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.phase, CampaignPhase::Debriefing);
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Failure));
    assert_eq!(campaign.last_failure_reason.as_deref(), Some("The convoy was lost."));
}

#[test]
fn explore_only_effects_are_rejected_in_rts_triggers() {
    let m = mission(r#"[(id: "t", condition: Always, once: true, actions: [MoveNpc(npc: "rex", to: (x: 1, y: 1))])]"#);
    assert!(m.validate().is_err());
}

#[test]
fn persistent_counters_survive_mission_loads() {
    let mut campaign = CampaignState::default();
    campaign.persistent.counters.insert("dream_strait.failures".into(), 3);
    campaign.counters.insert("local".into(), 1);
    campaign.load_mission(mission("[]"));
    assert_eq!(campaign.persistent.counters["dream_strait.failures"], 3);
    assert!(campaign.counters.is_empty());
    // Old saves without counters still load.
    let old: cc_sim::campaign::state::PersistentCampaignState = ron::from_str(
        "(act3_choice: None, gemineye_fabrication_rate: 0, patches_status: Free, murder_alliance: false, \
         flicker_subplot_progress: 0, ponderer_fragment_found: false, ending_d_eligible: false, flags: [])",
    )
    .unwrap();
    assert!(old.counters.is_empty());
}
