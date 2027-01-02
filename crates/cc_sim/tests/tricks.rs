//! The six tricks that are aimed, played in the whole simulation.

use bevy::prelude::*;

use cc_core::abilities::AbilityId;
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::terrain::TerrainType;
use cc_sim::harness::{headless_sim_app, spawn_combat_unit, step};
use cc_sim::resources::{CommandQueue, MapResource, PlayerResources};

const fn at(x: i32, y: i32) -> GridPos {
    GridPos::new(x, y)
}

/// A river from north to south at x 15, with one bridge three tiles wide.
fn field() -> App {
    let mut map = GameMap::new(32, 32);
    for y in (0..32).filter(|y| !(14..17).contains(y)) {
        map.get_mut(at(15, y)).unwrap().terrain = TerrainType::Water;
    }
    let mut app = headless_sim_app(map, 1);
    for purse in &mut app.world_mut().resource_mut::<PlayerResources>().players {
        purse.gpu_cores = 500;
    }
    app
}

fn spawn(app: &mut App, kind: UnitKind, place: GridPos, player: u8) -> Entity {
    spawn_combat_unit(app.world_mut(), place, player, kind)
}

fn order(app: &mut App, player: u8, command: GameCommand) {
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(player, command);
}

fn cast(app: &mut App, unit: Entity, id: AbilityId, target: AbilityTarget) {
    let world = app.world();
    let slots = &world.get::<AbilitySlots>(unit).unwrap().slots;
    let slot = slots.iter().position(|s| s.id == id).unwrap() as u8;
    let player = world.get::<Owner>(unit).unwrap().player_id;
    order(app, player, GameCommand::ActivateAbility { unit_id: EntityId::from_entity(unit), slot, target });
}

fn steps(app: &mut App, n: usize) {
    for _ in 0..n {
        step(app);
    }
}

fn tile(app: &App, unit: Entity) -> GridPos {
    app.world().get::<Position>(unit).unwrap().world.to_grid()
}

fn health(app: &App, unit: Entity) -> f32 {
    app.world().get::<Health>(unit).unwrap().current.to_num()
}

#[test]
fn fur_on_a_bridge_holds_an_army_up_and_then_lets_it_pass() {
    let mut app = field();
    let cat = spawn(&mut app, UnitKind::Nuisance, at(11, 15), 0);
    let mouse = spawn(&mut app, UnitKind::Swarmer, at(24, 15), 1);
    cast(&mut app, cat, AbilityId::Hairball, AbilityTarget::Position(at(15, 15)));
    order(&mut app, 1, GameCommand::AttackMove { unit_ids: vec![EntityId::from_entity(mouse)], target: at(3, 3) });
    steps(&mut app, 2);
    let map = &app.world().resource::<MapResource>().map;
    assert!((14..17).all(|y| !map.is_passable(at(15, y))), "the whole bridge is shut");
    steps(&mut app, 90);
    assert!(tile(&app, mouse).x >= 15, "held up at {:?}", tile(&app, mouse));
    app.world_mut().entity_mut(cat).despawn();
    steps(&mut app, 130);
    assert!(tile(&app, mouse).x < 15, "went on to {:?}", tile(&app, mouse));
}

#[test]
fn who_is_too_far_away_goes_there_first_and_another_order_ends_that() {
    let mut app = field();
    let fox = spawn(&mut app, UnitKind::FlyingFox, at(3, 15), 0);
    let chonk = spawn(&mut app, UnitKind::Chonk, at(10, 15), 1);
    cast(&mut app, fox, AbilityId::FruitDrop, AbilityTarget::Position(at(10, 15)));
    steps(&mut app, 5);
    let full = health(&app, chonk);
    let gpu = |app: &App| app.world().resource::<PlayerResources>().players[0].gpu_cores;
    assert_eq!(gpu(&app), 500, "it pays where it drops");
    steps(&mut app, 45);
    assert!(gpu(&app) < 500 && health(&app, chonk) < full - 30.0);

    app.world_mut().entity_mut(chonk).despawn();
    steps(&mut app, 150);
    cast(&mut app, fox, AbilityId::FruitDrop, AbilityTarget::Position(at(28, 15)));
    steps(&mut app, 2);
    assert!(app.world().get::<AbilityErrand>(fox).is_some());
    order(&mut app, 0, GameCommand::Stop { unit_ids: vec![EntityId::from_entity(fox)] });
    steps(&mut app, 2);
    assert!(app.world().get::<AbilityErrand>(fox).is_none());
}

#[test]
fn three_bombs_wait_for_a_foot() {
    let mut app = field();
    let ferret = spawn(&mut app, UnitKind::FerretSapper, at(5, 5), 0);
    for x in 4..7 {
        cast(&mut app, ferret, AbilityId::BoobyTrap, AbilityTarget::Position(at(x, 6)));
        steps(&mut app, 12);
    }
    let mut bombs = app.world_mut().query::<&BuriedBomb>();
    assert_eq!(bombs.iter(app.world()).count(), 3, "three charges, one after the other");
    app.world_mut().entity_mut(ferret).despawn();
    let chonk = spawn(&mut app, UnitKind::Chonk, at(5, 9), 1);
    let full = health(&app, chonk);
    order(&mut app, 1, GameCommand::Move { unit_ids: vec![EntityId::from_entity(chonk)], target: at(5, 3) });
    steps(&mut app, 120);
    assert!(health(&app, chonk) < full);
    let mut bombs = app.world_mut().query::<&BuriedBomb>();
    assert!(bombs.iter(app.world()).count() < 3);
}

#[test]
fn a_taken_over_one_fights_for_us_and_goes_back() {
    let mut app = field();
    let mech = spawn(&mut app, UnitKind::MechCommander, at(5, 5), 0);
    let chonk = spawn(&mut app, UnitKind::Chonk, at(9, 5), 1);
    app.world_mut().resource_mut::<PlayerResources>().players[1].supply = 3;
    cast(&mut app, mech, AbilityId::Override, AbilityTarget::Entity(EntityId::from_entity(chonk)));
    steps(&mut app, 2);
    let owner = |app: &App| app.world().get::<Owner>(chonk).unwrap().player_id;
    assert_eq!(owner(&app), 0);
    let gone = GameCommand::Move { unit_ids: vec![EntityId::from_entity(chonk)], target: at(9, 9) };
    order(&mut app, 0, gone);
    steps(&mut app, 50);
    assert!(tile(&app, chonk).y > 5, "it listens to us");
    app.world_mut().entity_mut(mech).despawn();
    steps(&mut app, 60);
    assert_eq!(owner(&app), 1);
    assert_eq!(app.world().resource::<PlayerResources>().players[1].supply, 3);
}

/// Regression: whoever was hitting it when it came over to us went on until it
/// was dead.
#[test]
fn nobody_goes_on_hitting_the_one_who_came_over() {
    let mut app = field();
    let mech = spawn(&mut app, UnitKind::MechCommander, at(5, 5), 0);
    let hisser = spawn(&mut app, UnitKind::Hisser, at(6, 6), 0);
    let chonk = spawn(&mut app, UnitKind::Chonk, at(9, 5), 1);
    let id = EntityId::from_entity;
    order(&mut app, 0, GameCommand::Attack { unit_ids: vec![id(mech), id(hisser)], target: id(chonk) });
    steps(&mut app, 20);
    cast(&mut app, mech, AbilityId::Override, AbilityTarget::Entity(id(chonk)));
    steps(&mut app, 15);
    let then = health(&app, chonk);
    steps(&mut app, 60);
    assert_eq!(health(&app, chonk), then);
}

#[test]
fn a_scream_blows_those_in_its_line_back_and_nobody_else() {
    let mut app = field();
    let mouse = spawn(&mut app, UnitKind::Shrieker, at(4, 25), 0);
    let (hit, beside) = (spawn(&mut app, UnitKind::Chonk, at(8, 25), 1), spawn(&mut app, UnitKind::Chonk, at(6, 29), 1));
    let before = app.world().get::<Position>(hit).unwrap().world;
    cast(&mut app, mouse, AbilityId::SonicBarrage, AbilityTarget::Position(at(10, 25)));
    steps(&mut app, 1);
    let now = app.world().get::<Position>(hit).unwrap().world;
    assert!(now.x > before.x + cc_core::math::Fixed::from_num(1), "{before:?} -> {now:?}");
    assert_eq!(app.world().get::<Position>(beside).unwrap().world, WorldPos::from_grid(at(6, 29)));
}

/// Regression: what is over at once stayed switched on for good, and whoever
/// asked for it a second time in words heard that it was not ready.
#[test]
fn a_trick_that_is_over_at_once_is_ready_again() {
    let mut app = field();
    let hisser = spawn(&mut app, UnitKind::Hisser, at(5, 5), 0);
    cast(&mut app, hisser, AbilityId::DisgustMortar, AbilityTarget::SelfCast);
    steps(&mut app, 100);
    let slots = &app.world().get::<AbilitySlots>(hisser).unwrap().slots;
    assert!(slots.iter().find(|s| s.id == AbilityId::DisgustMortar).unwrap().is_ready());
}

/// Regression: nobody in the campaign could do anything, units of a mission
/// came without abilities. And what the mission does with a unit's modifiers
/// has to hold again once a trick is over.
#[test]
fn in_a_mission_they_have_their_tricks_too() {
    use cc_core::status_effects::StatusEffects;
    use cc_sim::campaign::instincts::DugIn;
    use cc_sim::campaign::wave_spawner::spawn_unit;

    let mut app = field();
    let mut place = |kind, tile, player| {
        let world = app.world_mut();
        let unit = spawn_unit(&mut world.commands(), kind, tile, player, None, None);
        world.flush();
        unit
    };
    let mouser = place(UnitKind::Mouser, at(5, 5), 0);
    let badger = place(UnitKind::Ironhide, at(9, 5), 1);
    app.world_mut().entity_mut(badger).insert((DugIn, DugIn::modifiers()));
    let taken = |app: &App| app.world().get::<StatModifiers>(badger).map_or(1.0, |m| m.damage_reduction.to_num::<f32>());
    let dug_in = taken(&app);
    cast(&mut app, mouser, AbilityId::Tag, AbilityTarget::Entity(EntityId::from_entity(badger)));
    steps(&mut app, 3);
    assert!((taken(&app) - dug_in * 1.5).abs() < 0.01, "{dug_in} -> {}", taken(&app));
    app.world_mut().entity_mut(mouser).despawn();
    steps(&mut app, 130);
    assert!(app.world().get::<StatusEffects>(badger).is_none());
    assert_eq!(taken(&app), dug_in);
}
