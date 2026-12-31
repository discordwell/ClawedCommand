//! The strait sim inside a Bevy App, the way the client runs it.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use cc_core::mission::MissionDefinition;
use cc_core::strait::*;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, MissionResult};
use cc_sim::strait_sim::*;

fn app(frame: Duration) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Time::<Fixed>::from_hz(10.0))
        .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
        .add_plugins(StraitSimPlugin);
    app
}

/// A fixed, state-driven policy: bomb the soldiers it can see, airstrike the
/// first launcher it sees, launch the convoy at tick 200.
fn policy(
    state: Option<Res<StraitState>>,
    mut cmds: ResMut<StraitCommands>,
    soldiers: Query<&StraitPos, With<StraitSoldier>>,
    launchers: Query<(&StraitLauncher, &StraitPos)>,
    drones: Query<&StraitDrone>,
) {
    let Some(state) = state else { return };
    let t = state.mission_tick;
    if t % 40 == 0 {
        let mut ready = drones.iter().filter(|d| d.alive && d.bomb_ready).map(|d| d.drone_id);
        for s in soldiers.iter() {
            let Some(id) = ready.next() else { break };
            cmds.0.push(StraitCommand::DroneBomb { drone_id: id, target_x: s.x as i32, target_y: s.y as i32 });
        }
        if let Some((_, p)) = launchers.iter().find(|(l, _)| l.phase != LauncherPhase::Hidden) {
            cmds.0.push(StraitCommand::CallAirstrike { x: p.x as i32, y: p.y as i32 });
        }
    }
    if t == 200 {
        cmds.0.push(StraitCommand::LaunchAllBoats);
    }
}

#[derive(Debug, PartialEq)]
struct Result {
    outcome: Option<StraitOutcome>,
    tick: u64,
    arrived: u32,
    destroyed: u32,
    drones: u32,
    patriots: u32,
    base: u32,
}

fn play(frame: Duration, seed: u64) -> Result {
    let mut app = app(frame);
    app.add_systems(FixedUpdate, policy.before(StraitSimSet));
    let config = StraitConfig { seed, total_tankers: 6, min_tankers_win: 4, ..StraitConfig::default() };
    start_strait(app.world_mut(), config);
    for _ in 0..2_000_000 {
        app.update();
        if app.world().resource::<StraitState>().mission_complete {
            break;
        }
    }
    let s = app.world().resource::<StraitState>();
    Result {
        outcome: s.outcome,
        tick: s.mission_tick,
        arrived: s.tankers_arrived,
        destroyed: s.tankers_destroyed,
        drones: s.drones_alive,
        patriots: s.patriot_count,
        base: s.base_hp,
    }
}

/// Regression: the old client sim moved units per frame and timed launchers
/// per second, so 15 fps lost and 120 fps won the same game.
#[test]
fn outcome_does_not_depend_on_frame_rate() {
    for seed in [3, 11] {
        let slow = play(Duration::from_secs_f64(1.0 / 15.0), seed);
        assert!(slow.outcome.is_some(), "game finished: {slow:?}");
        let normal = play(Duration::from_secs_f64(1.0 / 60.0), seed);
        let fast = play(Duration::from_secs_f64(1.0 / 144.0), seed);
        assert_eq!(slow, normal, "15 fps vs 60 fps, seed {seed}");
        assert_eq!(normal, fast, "60 fps vs 144 fps, seed {seed}");
    }
}

/// The sim runs at 10 ticks per second of game time at any frame rate. The
/// test above cannot see a sim moved off FixedUpdate (no strait system reads
/// Time); this one can.
#[test]
fn the_sim_ticks_ten_times_per_second() {
    for fps in [15.0, 60.0, 144.0] {
        let mut app = app(Duration::from_secs_f64(1.0 / fps));
        start_strait(app.world_mut(), StraitConfig::default());
        for _ in 0..(10.0 * fps) as usize {
            app.update();
        }
        let t = app.world().resource::<StraitState>().mission_tick;
        assert!((99..=101).contains(&t), "{fps} fps: {t} ticks in 10 s of game time");
    }
}

/// Regression: after the prelude, the strait mission loaded with the
/// prelude's finished state and never started.
#[test]
fn a_new_attempt_starts_fresh() {
    let mut app = app(Duration::from_millis(100));
    start_strait(app.world_mut(), StraitConfig::prelude());
    for _ in 0..5_000 {
        app.update();
        if app.world().resource::<StraitState>().mission_complete {
            break;
        }
    }
    assert!(app.world().resource::<StraitState>().mission_complete);

    start_strait(app.world_mut(), StraitConfig::default());
    {
        let s = app.world().resource::<StraitState>();
        assert_eq!(s.scenario, StraitScenario::Convoy);
        assert!(!s.mission_complete);
        assert_eq!(s.mission_tick, 0);
        assert_eq!(s.drones_alive, 20);
    }
    let mut allies = app.world_mut().query::<&AlliedDrone>();
    assert_eq!(allies.iter(app.world()).count(), 0, "prelude allies are gone");
    for _ in 0..20 {
        app.update();
    }
    assert!(app.world().resource::<StraitState>().mission_tick > 0, "the new attempt runs");

    stop_strait(app.world_mut());
    app.update();
    assert!(app.world().get_resource::<StraitState>().is_none());
}

fn campaign_app(mission_ron: &str) -> App {
    let mut app = app(Duration::from_millis(100));
    let mission: MissionDefinition = ron::from_str(mission_ron).expect("mission parses");
    let mut campaign = CampaignState::default();
    campaign.load_mission(mission);
    campaign.phase = CampaignPhase::InMission;
    app.insert_resource(campaign);
    app
}

#[test]
fn a_loss_ends_the_mission_with_a_reason() {
    let mut app = campaign_app(include_str!("../../../assets/campaign/dream_strait.ron"));
    start_strait(app.world_mut(), StraitConfig::default());
    app.update();
    app.world_mut().resource_mut::<StraitState>().tankers_destroyed = 5;
    for _ in 0..(END_BANNER_TICKS + 10) {
        app.update();
    }
    let campaign = app.world().resource::<CampaignState>();
    assert_eq!(campaign.phase, CampaignPhase::Debriefing);
    assert_eq!(campaign.last_mission_result, Some(MissionResult::Failure));
    let reason = campaign.last_failure_reason.clone().unwrap_or_default();
    assert!(reason.contains("5 tankers lost"), "reason: {reason}");
}

/// The wake scene picks Kell's first line from how he lost.
#[test]
fn a_loss_records_how_it_was_lost() {
    use cc_core::strait::{LastLoss, STRAIT_LAST_LOSS};
    let lose = |tankers_destroyed: u32, base_hp: Option<u32>, spawned: u32| -> i64 {
        let mut app = campaign_app(include_str!("../../../assets/campaign/dream_strait.ron"));
        start_strait(app.world_mut(), StraitConfig::default());
        app.update();
        {
            let mut s = app.world_mut().resource_mut::<StraitState>();
            s.tankers_destroyed = tankers_destroyed;
            s.tankers_spawned = spawned;
            if let Some(hp) = base_hp {
                s.base_hp = hp;
            }
        }
        for _ in 0..(END_BANNER_TICKS + 10) {
            app.update();
        }
        app.world().resource::<CampaignState>().persistent.counter(STRAIT_LAST_LOSS)
    };
    assert_eq!(lose(5, None, 6), LastLoss::Tankers as i64);
    assert_eq!(lose(0, Some(0), 3), LastLoss::Base as i64);
    assert_eq!(lose(0, Some(0), 0), LastLoss::Waiting as i64);
}

#[test]
fn a_win_completes_the_convoy_objective() {
    let mut app = campaign_app(include_str!("../../../assets/campaign/dream_strait.ron"));
    let config = StraitConfig {
        deployed_launchers: 0,
        deployed_aa: 0,
        deployed_soldiers: 0,
        deployed_shaheeds: 0,
        reinforcement_interval: 0,
        ..StraitConfig::default()
    };
    start_strait(app.world_mut(), config);
    app.world_mut().resource_mut::<StraitCommands>().0.push(StraitCommand::LaunchAllBoats);
    for _ in 0..10_000 {
        app.update();
        if app.world().resource::<StraitState>().reported {
            break;
        }
    }
    assert!(matches!(app.world().resource::<StraitState>().outcome, Some(StraitOutcome::Win { .. })));
    let campaign = app.world().resource::<CampaignState>();
    assert!(campaign.all_primary_complete(), "protect_convoy complete");
}

#[test]
fn the_prelude_completes_its_objective() {
    let mut app = campaign_app(include_str!("../../../assets/campaign/dream_strait_prelude.ron"));
    start_strait(app.world_mut(), StraitConfig::prelude());
    for _ in 0..10_000 {
        app.update();
        if app.world().resource::<StraitState>().reported {
            break;
        }
    }
    assert_eq!(app.world().resource::<StraitState>().outcome, Some(StraitOutcome::PreludeOver));
    assert!(app.world().resource::<CampaignState>().all_primary_complete());
}
