//! Campaign missions against the current unit data: a headless run of the
//! real mission RON, with the player's army attack-moving on the objective.
//! The December 2026 balance pass cut the Swarmer to about a quarter of its
//! old strength; the Rat King's Maze fields dozens of them.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{Dead, Owner, UnitType};
use cc_core::coords::GridPos;
use cc_core::map::GameMap;
use cc_core::mission::{MissionDefinition, MissionMap, ObjectiveCondition};
use cc_sim::campaign::state::{CampaignPhase, CampaignState, MissionResult};
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, step};
use cc_sim::resources::CommandQueue;

struct Run {
    result: Option<MissionResult>,
    tick: u64,
    player_fielded: usize,
    player_alive: usize,
    enemy_fielded: usize,
    enemy_alive: usize,
}

fn living(app: &mut App, player: u8) -> Vec<Entity> {
    app.world_mut()
        .query_filtered::<(Entity, &Owner), (With<UnitType>, Without<Dead>)>()
        .iter(app.world())
        .filter(|(_, o)| o.player_id == player)
        .map(|(e, _)| e)
        .collect()
}

/// Load `path`, send every player unit to `objective` every 50 ticks, and
/// play until the mission ends or `max_ticks` pass. The army is measured, so
/// the death of a hero does not end the mission here.
fn play(path: &str, objective: GridPos, max_ticks: u64) -> Run {
    let ron = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let mut mission: MissionDefinition = ron::from_str(&ron).expect("mission RON");
    mission.objectives.retain(|o| !matches!(o.condition, ObjectiveCondition::HeroDied(_)));
    for hero in &mut mission.player_setup.heroes {
        hero.mission_critical = false;
    }
    let MissionMap::Inline {
        width,
        height,
        tiles,
        elevation,
    } = &mission.map
    else {
        panic!("{path}: expected an inline map");
    };
    let mut map = GameMap::new(*width, *height);
    for (i, (t, e)) in tiles.iter().zip(elevation).enumerate() {
        let pos = GridPos::new((i as u32 % width) as i32, (i as u32 / width) as i32);
        let tile = map.get_mut(pos).unwrap();
        tile.terrain = *t;
        tile.elevation = *e;
    }
    let mut app = headless_sim_app(map, 1);
    app.world_mut()
        .resource_mut::<CampaignState>()
        .load_mission(mission);
    // The client spawns the setup before the briefing, so the first mission
    // tick already sees the enemy.
    app.world_mut()
        .run_system_once(mission_setup_system)
        .expect("mission setup");
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
    let mut seen = [
        std::collections::HashSet::new(),
        std::collections::HashSet::new(),
    ];
    let mut tick = 0;
    while tick < max_ticks {
        step(&mut app);
        tick += 1;
        for p in 0..2u8 {
            seen[p as usize].extend(living(&mut app, p));
        }
        if tick % 50 == 1 {
            let ids = living(&mut app, 0)
                .into_iter()
                .map(EntityId::from_entity)
                .collect();
            app.world_mut()
                .resource_mut::<CommandQueue>()
                .push_for_player(
                    0,
                    GameCommand::AttackMove {
                        unit_ids: ids,
                        target: objective,
                    },
                );
        }
        if app.world().resource::<CampaignState>().phase != CampaignPhase::InMission {
            break;
        }
    }
    Run {
        result: app.world().resource::<CampaignState>().last_mission_result,
        tick,
        player_fielded: seen[0].len(),
        player_alive: living(&mut app, 0).len(),
        enemy_fielded: seen[1].len(),
        enemy_alive: living(&mut app, 1).len(),
    }
}

/// The player's starting army (4 Chonks, 6 Hissers, 4 Nuisances, 2 Yowlers,
/// Kelpie and Patches) walking straight at the Rat King's Burrow must still
/// meet a fight: it may not win inside 3000 ticks, and it may not lose fewer
/// than a quarter of its units. Measured 2026-12-06 at 3000 ticks: pre-pass
/// data, 13 of 18 player units lost and 26 of 52 enemies killed; this pass,
/// 10 lost and 41 of 63 killed (the middle garrison spawns). See
/// docs/design/balance_2026-12.md.
#[test]
fn rat_kings_maze_is_still_a_fight() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/campaign/act2_rat_kings_maze.ron"
    );
    let run = play(path, GridPos::new(32, 4), 3000);
    println!(
        "Rat King's Maze: {:?} at tick {}; player {}/{} alive, enemy {}/{} alive",
        run.result,
        run.tick,
        run.player_alive,
        run.player_fielded,
        run.enemy_alive,
        run.enemy_fielded
    );
    assert_ne!(
        run.result,
        Some(MissionResult::Victory),
        "the army walked through the maze by tick {}",
        run.tick
    );
    let lost = run.player_fielded - run.player_alive;
    assert!(
        lost * 4 >= run.player_fielded,
        "the player lost only {lost} of {} units",
        run.player_fielded
    );
}
