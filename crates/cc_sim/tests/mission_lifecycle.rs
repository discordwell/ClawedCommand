//! Mission lifecycle rules: what wins a mission, what fails it, and what a
//! retry does. Missions are written as RON (the shipping format), so these
//! tests read the same way the game does.

use bevy::ecs::message::Messages;
use bevy::prelude::*;

use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::mission::{EnemyWave, MissionDefinition, UnitSpawn, WaveTrigger};
use cc_core::unit_stats::base_stats;
use cc_sim::campaign::mutator_state::MutatorState;
use cc_sim::campaign::state::{
    CampaignPhase, CampaignState, MissionFailedEvent, MissionResult, MissionVictoryEvent, Talk,
    mission_objective_system,
};
use cc_sim::campaign::triggers::{
    DialogueEvent, ObjectiveCompleteEvent, TriggerFiredEvent, trigger_check_system,
};
use cc_sim::campaign::wave_spawner::{
    MissionStarted, WaveTracker, wave_spawner_system, wave_tracking_system,
};
use cc_sim::resources::{
    CommandQueue, ControlGroups, MapResource, PlayerResources, SimClock, SimRng, VoiceOverride,
};
use cc_sim::systems::tick_system::tick_system;

fn make_sim() -> (World, Schedule) {
    let mut world = World::new();
    world.insert_resource(CommandQueue::default());
    world.insert_resource(SimClock::default());
    world.insert_resource(ControlGroups::default());
    world.insert_resource(PlayerResources::default());
    world.insert_resource(SimRng::default());
    world.insert_resource(VoiceOverride::default());
    world.insert_resource(MapResource {
        map: GameMap::new(16, 16),
    });
    world.init_resource::<CampaignState>();
    world.init_resource::<WaveTracker>();
    world.init_resource::<MissionStarted>();
    world.init_resource::<MutatorState>();
    world.init_resource::<Messages<DialogueEvent>>();
    world.init_resource::<Messages<TriggerFiredEvent>>();
    world.init_resource::<Messages<ObjectiveCompleteEvent>>();
    world.init_resource::<Messages<MissionFailedEvent>>();
    world.init_resource::<Messages<MissionVictoryEvent>>();

    let mut schedule = Schedule::new(FixedUpdate);
    schedule.add_systems(
        (
            tick_system,
            wave_tracking_system,
            trigger_check_system,
            wave_spawner_system,
            mission_objective_system,
        )
            .chain(),
    );
    (world, schedule)
}

/// 16x16 grass mission with Kelpie, one enemy, and the objective list given.
/// `extra` is spliced in as extra top-level RON fields.
fn mission_ron(id: &str, objectives: &str, triggers: &str, extra: &str) -> MissionDefinition {
    let ron = format!(
        r#"(
    id: "{id}",
    name: "{id}",
    act: 1,
    mission_index: 1,
    map: Inline(width: 16, height: 16, tiles: [{tiles}], elevation: [{elev}]),
    player_setup: (
        heroes: [(hero_id: Kelpie, position: (x: 2, y: 2), mission_critical: false, player_id: 0)],
        units: [],
        buildings: [],
        starting_food: 0,
        starting_gpu: 0,
        starting_nfts: 0,
    ),
    enemy_waves: [
        (wave_id: "foes", trigger: Immediate, ai_behavior: Idle, units: [
            (kind: Nuisance, position: (x: 12, y: 12), player_id: 1),
        ]),
    ],
    objectives: [{objectives}],
    triggers: [{triggers}],
    dialogue: [(speaker: "A", text: "hi", voice_style: Normal, portrait: "")],
    briefing_text: "",
    debrief_text: "",
    {extra}
)"#,
        tiles = vec!["Grass"; 256].join(","),
        elev = vec!["0"; 256].join(","),
    );
    ron::from_str(&ron).unwrap_or_else(|e| panic!("bad test RON: {e}"))
}

/// The 23 story missions use exactly this pair: a real goal plus
/// `kelpie_survives: HeroDied(Kelpie)` marked primary.
const GOAL_PLUS_HERO_DIED: &str = r#"
    (id: "goal", description: "Win", primary: true, condition: Manual),
    (id: "kelpie_survives", description: "Kelpie must survive", primary: true, condition: HeroDied(Kelpie)),
"#;

fn start(world: &mut World, mission: MissionDefinition) {
    let mut campaign = world.resource_mut::<CampaignState>();
    campaign.load_mission(mission);
    campaign.phase = CampaignPhase::InMission;
}

/// What the client's start-mission path does before every load.
fn teardown(world: &mut World) {
    let all: Vec<Entity> = world
        .query_filtered::<Entity, With<Position>>()
        .iter(world)
        .collect();
    for e in all {
        world.despawn(e);
    }
}

fn heroes(world: &mut World) -> Vec<(Entity, u8)> {
    world
        .query::<(Entity, &HeroIdentity, &Owner)>()
        .iter(world)
        .map(|(e, _, o)| (e, o.player_id))
        .collect()
}

fn complete(world: &mut World, objective: &str) {
    world
        .resource_mut::<Messages<ObjectiveCompleteEvent>>()
        .write(ObjectiveCompleteEvent {
            objective_id: objective.into(),
        });
}

/// Regression (B3): no RTS mission could be won because `HeroDied` was listed
/// as a primary objective and never completes.
#[test]
fn hero_died_objective_does_not_block_victory() {
    let (mut world, mut schedule) = make_sim();
    start(&mut world, mission_ron("m", GOAL_PLUS_HERO_DIED, "", ""));
    schedule.run(&mut world);
    assert_eq!(world.resource::<CampaignState>().phase, CampaignPhase::InMission);

    complete(&mut world, "goal");
    schedule.run(&mut world);

    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.phase, CampaignPhase::Debriefing);
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Victory));
    assert!(campaign.completed_missions.contains("m"));
}

#[test]
fn hero_died_objective_fails_the_mission_when_the_hero_dies() {
    let (mut world, mut schedule) = make_sim();
    start(&mut world, mission_ron("m", GOAL_PLUS_HERO_DIED, "", ""));
    schedule.run(&mut world);

    let (kelpie, _) = heroes(&mut world)[0];
    world.entity_mut(kelpie).insert(Dead);
    schedule.run(&mut world);

    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.phase, CampaignPhase::Debriefing);
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Failure));
    assert!(!campaign.completed_missions.contains("m"));
}

/// Regression (M2): Retry reloads the same mission id, and the spawner keyed
/// "already started" on the id, so the hero and waves never came back.
#[test]
fn retry_of_the_same_mission_spawns_its_setup_again() {
    let (mut world, mut schedule) = make_sim();
    let mission = mission_ron("m", GOAL_PLUS_HERO_DIED, "", "");
    start(&mut world, mission.clone());
    schedule.run(&mut world);
    assert_eq!(heroes(&mut world).len(), 1);

    teardown(&mut world);
    start(&mut world, mission);
    schedule.run(&mut world);

    assert_eq!(heroes(&mut world).len(), 1, "retry must respawn the hero");
    let tracker = world.resource::<WaveTracker>();
    assert_eq!(tracker.waves.get("foes"), Some(&(1, 1)), "retry must respawn waves");
}

/// Regression (M5): EliminateAll counted enemy buildings and leftovers, so a
/// single enemy building kept the objective open forever.
#[test]
fn eliminate_all_counts_hostile_units_not_buildings() {
    let (mut world, mut schedule) = make_sim();
    start(
        &mut world,
        mission_ron(
            "m",
            r#"(id: "wipe", description: "Wipe", primary: true, condition: EliminateAll),"#,
            "",
            "",
        ),
    );
    schedule.run(&mut world);
    world.spawn((
        Position {
            world: WorldPos::from_grid(GridPos::new(8, 8)),
        },
        Owner { player_id: 1 },
        Building {
            kind: BuildingKind::TheBox,
        },
        Health {
            current: base_stats(UnitKind::Nuisance).health,
            max: base_stats(UnitKind::Nuisance).health,
        },
    ));
    let foes: Vec<Entity> = world
        .query::<(Entity, &Owner, &UnitType)>()
        .iter(&world)
        .filter(|(_, o, _)| o.player_id == 1)
        .map(|(e, _, _)| e)
        .collect();
    assert_eq!(foes.len(), 1);
    world.entity_mut(foes[0]).insert(Dead);
    schedule.run(&mut world);

    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Victory));
}

/// A mission whose only primary objective is HeroDied can never be won;
/// validation rejects it, and also rejects HeroDied on a hero never spawned.
#[test]
fn validation_rejects_unwinnable_hero_died_setups() {
    let only_hero_died = mission_ron(
        "m",
        r#"(id: "k", description: "Kelpie lives", primary: true, condition: HeroDied(Kelpie)),"#,
        "",
        "",
    );
    let errs = only_hero_died.validate().unwrap_err();
    assert!(errs.iter().any(|e| e.contains("no primary objectives")), "{errs:?}");

    let unspawned = mission_ron(
        "m",
        r#"(id: "goal", description: "Win", primary: true, condition: Manual),
           (id: "rex", description: "Rex lives", primary: false, condition: HeroDied(RexHarmon)),"#,
        "",
        "",
    );
    let errs = unspawned.validate().unwrap_err();
    assert!(errs.iter().any(|e| e.contains("spawns no such hero")), "{errs:?}");
}

/// Failure follows `next_on_failure`, victory follows `next_mission`, and
/// every failure bumps the persistent `<id>.failures` counter.
#[test]
fn failure_routes_and_counts() {
    let (mut world, mut schedule) = make_sim();
    let mission = mission_ron(
        "strait",
        GOAL_PLUS_HERO_DIED,
        "",
        r#"next_mission: Fixed("act4"), next_on_failure: Some(Fixed("office")),"#,
    );

    for attempt in 1..=2 {
        teardown(&mut world);
        start(&mut world, mission.clone());
        schedule.run(&mut world);
        let (kelpie, _) = heroes(&mut world)[0];
        world.entity_mut(kelpie).insert(Dead);
        schedule.run(&mut world);

        let mut campaign = world.resource_mut::<CampaignState>();
        assert_eq!(campaign.last_mission_result, Some(MissionResult::Failure));
        assert_eq!(campaign.persistent.counter("strait.failures"), attempt);
        assert_eq!(campaign.route_after_end().as_deref(), Some("office"));
        // Booking is idempotent: the debrief may call it again.
        campaign.record_mission_end();
        assert_eq!(campaign.persistent.counter("strait.failures"), attempt);
    }

    teardown(&mut world);
    start(&mut world, mission);
    schedule.run(&mut world);
    complete(&mut world, "goal");
    schedule.run(&mut world);
    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Victory));
    assert_eq!(campaign.route_after_end().as_deref(), Some("act4"));
    assert_eq!(campaign.persistent.counter("strait.failures"), 2);
}

/// A failure with no `next_on_failure` routes nowhere (the caller retries).
#[test]
fn failure_without_route_resolves_to_none() {
    let (mut world, mut schedule) = make_sim();
    start(
        &mut world,
        mission_ron("m", GOAL_PLUS_HERO_DIED, "", r#"next_mission: Fixed("n"),"#),
    );
    schedule.run(&mut world);
    let (kelpie, _) = heroes(&mut world)[0];
    world.entity_mut(kelpie).insert(Dead);
    schedule.run(&mut world);
    assert_eq!(world.resource::<CampaignState>().route_after_end(), None);
}

/// RON can read the failure counter through a trigger condition.
#[test]
fn persistent_counter_condition_fires_at_threshold() {
    let (mut world, mut schedule) = make_sim();
    let triggers = r#"(id: "hint", condition: PersistentCounter(name: "strait.failures", op: Ge, value: 2),
                       actions: [SetFlag("hinted")], once: true),"#;
    let mission = mission_ron("office", GOAL_PLUS_HERO_DIED, triggers, "");

    world
        .resource_mut::<CampaignState>()
        .persistent
        .add_to_counter("strait.failures", 1);
    start(&mut world, mission.clone());
    schedule.run(&mut world);
    assert!(!world.resource::<CampaignState>().flags.contains("hinted"));

    world
        .resource_mut::<CampaignState>()
        .persistent
        .add_to_counter("strait.failures", 1);
    schedule.run(&mut world);
    assert!(world.resource::<CampaignState>().flags.contains("hinted"));
}

/// Old saves have no `counters`; they must still load.
#[test]
fn persistent_state_without_counters_deserializes() {
    let old = r#"(act3_choice: None, gemineye_fabrication_rate: 0, patches_status: Free,
                  murder_alliance: true, flicker_subplot_progress: 0, ponderer_fragment_found: false,
                  ending_d_eligible: false, flags: ["helped_rex"])"#;
    let state: cc_sim::campaign::state::PersistentCampaignState = ron::from_str(old).unwrap();
    assert!(state.has_flag("helped_rex"));
    assert_eq!(state.counter("anything"), 0);
}

/// The real plugin stack, headless, with FixedUpdate stepped by hand.
fn plugin_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).add_plugins(cc_sim::SimPlugin);
    app
}

fn step_fixed(app: &mut App, n: usize) {
    for _ in 0..n {
        app.world_mut().run_schedule(FixedUpdate);
    }
}

/// Regression (M1): the sim clock ran during the briefing (and every other
/// menu), so `AtTick` openings like the office's AtTick(5) had already passed
/// when the player pressed BEGIN.
#[test]
fn clock_does_not_advance_during_briefing() {
    let mut app = plugin_app();
    let mission = mission_ron("m", GOAL_PLUS_HERO_DIED, "", "");
    app.world_mut()
        .resource_mut::<CampaignState>()
        .load_mission(mission);
    assert_eq!(
        app.world().resource::<CampaignState>().phase,
        CampaignPhase::Briefing
    );
    step_fixed(&mut app, 10);
    assert_eq!(app.world().resource::<SimClock>().tick, 0);

    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
    step_fixed(&mut app, 5);
    assert_eq!(app.world().resource::<SimClock>().tick, 5);
}

/// Regression (B2): the skirmish HQ rule ran inside campaign missions. A
/// mission where only the player has an HQ was declared a skirmish win, which
/// froze the whole sim under a "VICTORY!/DEFEAT!" overlay.
#[test]
fn skirmish_hq_rule_does_not_end_campaign_missions() {
    let mut app = plugin_app();
    let mission = mission_ron("m", GOAL_PLUS_HERO_DIED, "", "");
    {
        let mut campaign = app.world_mut().resource_mut::<CampaignState>();
        campaign.load_mission(mission);
        campaign.phase = CampaignPhase::InMission;
    }
    app.world_mut().spawn((
        Position {
            world: WorldPos::from_grid(GridPos::new(3, 3)),
        },
        Owner { player_id: 0 },
        Building {
            kind: BuildingKind::TheBox,
        },
        Health {
            current: base_stats(UnitKind::Nuisance).health,
            max: base_stats(UnitKind::Nuisance).health,
        },
    ));
    step_fixed(&mut app, 3);
    assert_eq!(
        *app.world().resource::<cc_sim::resources::GameState>(),
        cc_sim::resources::GameState::Playing
    );
}

/// A mission with one enemy now, one more at tick 5, and a cat for the player.
fn two_waves() -> MissionDefinition {
    let mut mission = mission_ron(
        "m",
        r#"(id: "wipe", description: "Wipe", primary: true, condition: EliminateAll),"#,
        "",
        "",
    );
    let wave = |id: &str, trigger, player_id| EnemyWave {
        wave_id: id.into(),
        trigger,
        units: vec![UnitSpawn {
            position: GridPos::new(10, 4),
            player_id,
            ..mission.enemy_waves[0].units[0].clone()
        }],
        ..mission.enemy_waves[0].clone()
    };
    let more = [wave("later", WaveTrigger::AtTick(5), 1), wave("cats", WaveTrigger::Immediate, 0)];
    mission.enemy_waves.extend(more);
    mission
}

fn kill_wave(world: &mut World, id: &str) {
    let members: Vec<Entity> = world
        .query::<(Entity, &WaveMember)>()
        .iter(world)
        .filter(|(_, m)| m.wave_id == id)
        .map(|(e, _)| e)
        .collect();
    assert!(!members.is_empty(), "wave {id} is not here");
    for e in members {
        world.entity_mut(e).insert(Dead);
    }
}

/// Regression: Pond Defense was won 18 seconds in, after the first of three
/// waves, because nobody hostile was alive in the pause between them.
#[test]
fn a_mission_is_not_won_while_a_wave_is_still_to_come() {
    let (mut world, mut schedule) = make_sim();
    start(&mut world, two_waves());
    schedule.run(&mut world);
    kill_wave(&mut world, "foes");
    schedule.run(&mut world);
    assert_eq!(world.resource::<CampaignState>().phase, CampaignPhase::InMission);

    for _ in 0..5 {
        schedule.run(&mut world);
    }
    kill_wave(&mut world, "later");
    schedule.run(&mut world);
    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Victory));
}

/// Regression: a reinforcement of the player's that died counted as a kill,
/// which set off the triggers and goals that wait for a number of kills.
#[test]
fn only_dead_enemies_are_kills() {
    let (mut world, mut schedule) = make_sim();
    start(&mut world, two_waves());
    schedule.run(&mut world);
    kill_wave(&mut world, "cats");
    schedule.run(&mut world);
    assert_eq!(world.resource::<CampaignState>().enemy_kill_count, 0);
    kill_wave(&mut world, "foes");
    schedule.run(&mut world);
    assert_eq!(world.resource::<CampaignState>().enemy_kill_count, 1);
}

/// Regression: a mission ended in the tick of its last goal, so the lines that
/// goal set off were never seen.
#[test]
fn a_won_mission_ends_after_its_last_words() {
    let (mut world, mut schedule) = make_sim();
    world.init_resource::<Talk>();
    start(&mut world, mission_ron("m", GOAL_PLUS_HERO_DIED, "", ""));
    schedule.run(&mut world);
    complete(&mut world, "goal");
    schedule.run(&mut world);
    world.resource_mut::<Talk>().speaking = true;
    for _ in 0..50 {
        schedule.run(&mut world);
    }
    assert_eq!(world.resource::<CampaignState>().phase, CampaignPhase::InMission);
    // What is won stays won.
    let (kelpie, _) = heroes(&mut world)[0];
    world.entity_mut(kelpie).insert(Dead);
    world.resource_mut::<Talk>().speaking = false;
    schedule.run(&mut world);
    let campaign = world.resource::<CampaignState>();
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Victory));
}
