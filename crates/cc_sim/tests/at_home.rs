//! Who stands at home in a skirmish: the player's guards, and the computer's
//! people when somebody comes to their house.

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::commands::EntityId;
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_core::mission::MissionDefinition;
use cc_core::tuning;
use cc_sim::ai::MultiAiState;
use cc_sim::ai::fsm::{AiPhase, AiState, faction_map};
use cc_sim::campaign::state::{CampaignPhase, CampaignState, Talk};
use cc_sim::harness::{headless_sim_app, spawn_combat_unit, step};
use cc_sim::resources::PlayerResources;

fn field() -> App {
    let mut app = headless_sim_app(GameMap::new(40, 20), 1);
    let world = app.world_mut();
    world.insert_resource(PlayerResources::default());
    world.init_resource::<Talk>();
    for (x, player_id, kind) in [(4, 0, BuildingKind::TheBox), (34, 1, BuildingKind::TheGrotto)] {
        house(world, GridPos::new(x, 10), player_id, kind);
    }
    app
}

fn house(world: &mut World, at: GridPos, player_id: u8, kind: BuildingKind) -> Entity {
    let health = building_stats(kind).health;
    let place = (Position { world: WorldPos::from_grid(at) }, GridCell { pos: at }, Owner { player_id });
    world.spawn((place, Building { kind }, Health { current: health, max: health })).id()
}

/// How far to the east the foremost of three guards goes while so many crows
/// stand seven tiles from them for five seconds.
fn guards_go(crows: i32) -> i32 {
    let mut app = field();
    let guards: Vec<Entity> =
        (0..3).map(|i| spawn_combat_unit(app.world_mut(), GridPos::new(10, 9 + i), 0, UnitKind::Nuisance)).collect();
    for i in 0..crows {
        let at = GridPos::new(15 + i / 8, 6 + i % 8);
        let crow = spawn_combat_unit(app.world_mut(), at, 1, UnitKind::Rookclaw);
        app.world_mut().entity_mut(crow).insert(HoldPosition);
    }
    let mut farthest = 0;
    for _ in 0..50 {
        step(&mut app);
        let at = guards.iter().filter_map(|g| app.world().get::<Position>(*g)).map(|p| p.world.to_grid().x);
        farthest = farthest.max(at.max().unwrap_or(0));
    }
    farthest
}

/// Regression: fighters who stood by their tower ran out one by one to meet
/// sixteen crows and were dead before these had reached the houses.
#[test]
fn guards_go_for_two_and_wait_for_sixteen() {
    assert!(guards_go(2) >= 13, "nobody went for two crows");
    assert!(guards_go(16) <= 11, "the guards ran out to meet sixteen");
}

/// Regression: where one sneaks, Patches ran by herself after the guard who had
/// seen her, and into the next patrol.
#[test]
fn who_sneaks_does_not_run_after_a_guard() {
    let text = include_str!("../../../assets/campaign/act1_m2_dead_drop.ron");
    let mut mission: MissionDefinition = ron::from_str(text).expect("the mission reads");
    (mission.enemy_waves, mission.triggers) = (Vec::new(), Vec::new());
    assert!(mission.sneaks);
    let mut app = field();
    let world = app.world_mut();
    let patches = spawn_combat_unit(world, GridPos::new(10, 10), 0, UnitKind::Mouser);
    let guard = spawn_combat_unit(world, GridPos::new(16, 10), 1, UnitKind::Swarmer);
    let mut campaign = world.resource_mut::<CampaignState>();
    campaign.load_mission(mission);
    campaign.phase = CampaignPhase::InMission;
    let mut farthest = 0;
    for x in 0..60 {
        // He runs away, and has an eye on her.
        let at = WorldPos::from_grid(GridPos::new((16 + x / 4).min(30), 10));
        let sees = AttackTarget { target: EntityId::from_entity(patches) };
        app.world_mut().entity_mut(guard).insert((Position { world: at }, sees));
        step(&mut app);
        farthest = farthest.max(app.world().get::<Position>(patches).map_or(0, |p| p.world.to_grid().x));
    }
    assert!(farthest <= 16, "ran after him to {farthest}");
}

/// Regression: a tower beside the computer's house shot whoever came out, one
/// after the other, and nobody lifted a paw against it. That won the game in
/// the third minute.
#[test]
fn a_tower_beside_the_computers_house_is_torn_down() {
    let mut app = field();
    let world = app.world_mut();
    world.insert_resource(MultiAiState {
        players: vec![AiState {
            player_id: 1,
            phase: AiPhase::MidGame,
            fmap: faction_map(Faction::Croak),
            ..Default::default()
        }],
    });
    let tower = house(world, GridPos::new(29, 10), 0, BuildingKind::LaserPointer);
    let gun = AttackStats {
        damage: tuning::TOWER_DAMAGE_LASER_POINTER,
        range: tuning::TOWER_RANGE_LASER_POINTER,
        attack_speed: tuning::TOWER_ATTACK_SPEED_LASER_POINTER,
        cooldown_remaining: 0,
    };
    world.entity_mut(tower).insert((gun, AttackTypeMarker { attack_type: AttackType::Ranged }));
    for i in 0..4 {
        spawn_combat_unit(world, GridPos::new(36, 8 + i), 1, UnitKind::Regeneron);
    }
    for _ in 0..300 {
        step(&mut app);
    }
    let health = app.world().get::<Health>(tower).map_or(Fixed::ZERO, |h| h.current);
    assert!(health <= Fixed::ZERO, "the tower still stands, with {health} health");
}
