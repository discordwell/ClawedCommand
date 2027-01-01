//! Regressions on who gets where and how near to a target. In The Dead Drop the player's
//! own walked through the rock into the camp they only looked at, and a
//! Cragback sent at a tower walked on until it stood under it.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{Building, Owner, Position, UnitKind, UnitType};
use cc_core::coords::GridPos;
use cc_core::map::GameMap;
use cc_core::mission::MissionDefinition;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, mission_map, spawn_combat_unit, step};
use cc_sim::resources::CommandQueue;

/// A field 24 wide, with a wall of rock right across at 12 if `wall`.
fn field(wall: bool, units: &str, buildings: &str, waves: &str) -> App {
    let row = if wall { "............##.........." } else { "........................" };
    let rows = format!("\"{row}\",").repeat(9);
    let ron = format!(
        r#"(id: "reach", name: "reach", act: 1, mission_index: 1, map: Drawn(rows: [{rows}]),
        player_setup: (heroes: [(hero_id: Kelpie, position: (x: 2, y: 4), mission_critical: false)],
            units: [{units}], buildings: [{buildings}],
            starting_food: 0, starting_gpu: 0, starting_nfts: 0),
        enemy_waves: [{waves}],
        // Without a goal the mission would be won, and over, at once.
        objectives: [(id: "open", description: "open", primary: true, condition: Manual)], triggers: [], dialogue: [],
        briefing_text: "", debrief_text: "")"#
    );
    let mission: MissionDefinition = ron::from_str(&ron).expect("mission RON");
    let mut app = headless_sim_app(mission_map(&mission.map), 1);
    app.world_mut().resource_mut::<CampaignState>().load_mission(mission);
    app.world_mut().run_system_once(mission_setup_system).expect("mission setup");
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
    step(&mut app);
    app
}

fn mine(app: &mut App) -> Vec<(Entity, GridPos)> {
    app.world_mut()
        .query_filtered::<(Entity, &Owner, &Position), With<UnitType>>()
        .iter(app.world())
        .filter(|(_, owner, _)| owner.player_id == 0)
        .map(|(e, _, pos)| (e, pos.world.to_grid()))
        .collect()
}

#[test]
fn nobody_walks_through_rock_at_an_enemy() {
    let mut app = field(
        true,
        "(kind: Nuisance, position: (x: 10, y: 3), player_id: 0), (kind: Hisser, position: (x: 10, y: 5), player_id: 0)",
        "",
        r#"(wave_id: "behind", trigger: Immediate, ai_behavior: Defend,
            units: [(kind: Chonk, position: (x: 15, y: 4), player_id: 1)])"#,
    );
    let everybody = mine(&mut app).iter().map(|(e, _)| EntityId::from_entity(*e)).collect();
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(
        0,
        GameCommand::AttackMove { unit_ids: everybody, target: GridPos::new(11, 4) },
    );
    for _ in 0..200 {
        step(&mut app);
        assert_eq!(app.world().resource::<CampaignState>().phase, CampaignPhase::InMission);
        for (_, at) in mine(&mut app) {
            assert!(at.x < 12, "somebody of the player's stands in the rock at {at:?}");
        }
    }
}

#[test]
fn a_cragback_stops_where_it_can_reach_the_tower() {
    let mut app = field(
        false,
        "(kind: Cragback, position: (x: 4, y: 4), player_id: 0)",
        "(kind: Watchtower, position: (x: 20, y: 4), player_id: 1, pre_built: true, health: Some(900))",
        "",
    );
    let guns: Vec<Entity> = mine(&mut app).iter().filter(|(_, at)| at.x == 4).map(|(e, _)| *e).collect();
    let tower = app
        .world_mut()
        .query_filtered::<Entity, With<Building>>()
        .iter(app.world())
        .next()
        .expect("the tower");
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(
        0,
        GameCommand::Attack {
            unit_ids: guns.iter().map(|e| EntityId::from_entity(*e)).collect(),
            target: EntityId::from_entity(tower),
        },
    );
    for _ in 0..400 {
        step(&mut app);
    }
    let at = app.world().get::<Position>(guns[0]).expect("the Cragback").world.to_grid();
    assert!((12..=13).contains(&at.x), "the Cragback stands at {at:?}, the tower at 20,4");
}

/// Somebody who stopped on the corner of a rock, as one does who cuts it, could
/// not be moved any more: no way led off the rock.
#[test]
fn nobody_is_stuck_on_the_corner_of_a_rock() {
    let mut app = field(true, "(kind: Cragback, position: (x: 12, y: 4), player_id: 0)", "", "");
    let gun = mine(&mut app).iter().find(|(_, at)| at.x == 12).expect("the Cragback").0;
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(
        0,
        GameCommand::Move { unit_ids: vec![EntityId::from_entity(gun)], target: GridPos::new(8, 4) },
    );
    for _ in 0..200 {
        step(&mut app);
    }
    let at = app.world().get::<Position>(gun).expect("the Cragback").world.to_grid();
    assert_eq!(at, GridPos::new(8, 4));
}

/// Somebody who was pushed to the edge of a tile could not be hit any more: who
/// came for them stopped in the middle of it, just too far away.
#[test]
fn who_stands_at_the_edge_of_a_tile_is_hit_as_well() {
    let mut app = field(
        false,
        "(kind: Gulper, position: (x: 9, y: 4), player_id: 0)",
        "",
        r#"(wave_id: "gun", trigger: Immediate, ai_behavior: Defend,
            units: [(kind: Cragback, position: (x: 12, y: 4), player_id: 1)])"#,
    );
    let gun = app
        .world_mut()
        .query_filtered::<(Entity, &Owner), With<UnitType>>()
        .iter(app.world())
        .find(|(_, owner)| owner.player_id == 1)
        .expect("the Cragback")
        .0;
    let edge = cc_core::math::Fixed::from_num(0.9);
    let mut at = app.world_mut().get_mut::<Position>(gun).expect("a place");
    at.world.x += edge;
    at.world.y += edge;
    let gulper = mine(&mut app).iter().find(|(_, at)| at.x == 9).expect("the Gulper").0;
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(
        0,
        GameCommand::Attack { unit_ids: vec![EntityId::from_entity(gulper)], target: EntityId::from_entity(gun) },
    );
    let health = |app: &App| app.world().get::<cc_core::components::Health>(gun).map(|h| h.current);
    let before = health(&app);
    for _ in 0..120 {
        step(&mut app);
    }
    assert!(health(&app) < before, "the Cragback has not lost a hair");
}

/// Regression: a hero who fell while only an onlooker of the player's was left
/// neither got up nor died, and the mission had no end.
#[test]
fn an_onlooker_helps_nobody_up() {
    let mut app = field(
        false,
        "",
        "",
        r#"(wave_id: "watches", trigger: Immediate, ai_behavior: Backdrop,
            units: [(kind: Chonk, position: (x: 20, y: 7), player_id: 0)]),
        (wave_id: "strong", trigger: Immediate, ai_behavior: Hunt,
            units: [(kind: Ironhide, position: (x: 5, y: 3), player_id: 1),
                    (kind: Ironhide, position: (x: 5, y: 5), player_id: 1),
                    (kind: Ironhide, position: (x: 6, y: 4), player_id: 1)])"#,
    );
    for _ in 0..600 {
        step(&mut app);
    }
    assert_eq!(mine(&mut app).len(), 1, "Kelpie lies there for ever");
}

/// Regression: an army sent on the attack stopped for good where it had met
/// somebody on its way.
#[test]
fn an_attack_goes_on_after_a_fight_on_the_way() {
    let mut app = headless_sim_app(GameMap::new(40, 12), 1);
    let world = app.world_mut();
    let army: Vec<Entity> =
        (0..4).map(|i| spawn_combat_unit(world, GridPos::new(3, 4 + i), 0, UnitKind::Nuisance)).collect();
    spawn_combat_unit(world, GridPos::new(14, 6), 1, UnitKind::Swarmer);
    world.resource_mut::<CommandQueue>().push(GameCommand::AttackMove {
        unit_ids: army.iter().map(|e| EntityId::from_entity(*e)).collect(),
        target: GridPos::new(34, 6),
    });
    for _ in 0..600 {
        step(&mut app);
    }
    let living = army.iter().filter_map(|e| app.world().get::<Position>(*e));
    let places: Vec<i32> = living.map(|p| p.world.to_grid().x).collect();
    assert!(!places.is_empty() && places.iter().all(|x| *x >= 29), "they stand at {places:?}");
}

/// Regression: in a skirmish mice ate the workers for half a minute while ten
/// hissers sat eight tiles away. The player's army comes; the other side has
/// an AI for that.
#[test]
fn in_a_skirmish_the_army_comes_when_a_worker_is_hit() {
    let mut app = headless_sim_app(GameMap::new(40, 40), 1);
    app.init_resource::<cc_sim::campaign::state::Talk>();
    let world = app.world_mut();
    let worker = spawn_combat_unit(world, GridPos::new(10, 10), 0, UnitKind::Pawdler);
    let hisser = spawn_combat_unit(world, GridPos::new(20, 10), 0, UnitKind::Hisser);
    let mouse = spawn_combat_unit(world, GridPos::new(10, 11), 1, UnitKind::Swarmer);
    let health = |app: &App, e: Entity| app.world().get::<cc_core::components::Health>(e).map(|h| h.current);
    let (whole, unhurt) = (health(&app, mouse), health(&app, worker));
    for _ in 0..160 {
        step(&mut app);
    }
    assert!(health(&app, worker) < unhurt, "the mouse never bit");
    let at = app.world().get::<Position>(hisser).unwrap().world.to_grid();
    assert!(at.x < 18 || health(&app, mouse) < whole, "the hisser sat at {at:?} and watched");
}
