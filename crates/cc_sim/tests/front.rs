//! An army sent at a distant enemy gathers before the fight and comes as a
//! front: for the player, and for the computer.

use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    AttackTarget, Building, BuildingKind, Dead, GridCell, Health, HeroIdentity, HoldPosition, MoveTarget, MovementSpeed, Owner,
    Position, UnitKind, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::hero::HeroId;
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_core::terrain::TerrainType;
use cc_sim::campaign::front::Marches;
use cc_sim::campaign::state::Talk;
use cc_sim::harness::{headless_sim_app, spawn_combat_unit, step};
use cc_sim::resources::{CommandQueue, PlayerResources};

const MIXED: [UnitKind; 14] = {
    use UnitKind::*;
    [
        Nuisance, Nuisance, Nuisance, Nuisance, Nuisance, Hisser, Hisser, Hisser, Hisser, Hisser, Chonk, Chonk, Chonk,
        Chonk,
    ]
};

struct Field {
    app: App,
    army: Vec<Entity>,
    side: u8,
    nest: GridPos,
}

/// A house at each end of a field, eight who hold the far one, and an army that
/// stands about before its own.
fn field(map: GameMap, side: u8, kinds: &[UnitKind]) -> Field {
    let far = map.width as i32 - 6;
    let mut app = headless_sim_app(map, 1);
    let world = app.world_mut();
    world.insert_resource(PlayerResources::default());
    world.init_resource::<Talk>();
    let nest = GridPos::new(far, 10);
    for (at, player_id) in [(GridPos::new(3, 10), side), (nest, 1 - side)] {
        let health = Fixed::from_num(900);
        world.spawn((
            Position { world: WorldPos::from_grid(at) },
            GridCell { pos: at },
            Owner { player_id },
            Building { kind: BuildingKind::TheBox },
            Health { current: health, max: health },
        ));
    }
    for i in 0..8 {
        let at = GridPos::new(far - 4, 6 + i);
        let guard = spawn_combat_unit(world, at, 1 - side, UnitKind::Chonk);
        world.entity_mut(guard).insert(HoldPosition);
    }
    let army = (0i32..)
        .zip(kinds)
        .map(|(i, kind)| spawn_combat_unit(world, GridPos::new(12 - i / 3 * 2, 9 + i % 3), side, *kind))
        .collect();
    Field { app, army, side, nest }
}

impl Field {
    fn order(&mut self, command: GameCommand) {
        self.app.world_mut().resource_mut::<CommandQueue>().push_for_player(self.side, command);
    }

    fn ids(&self) -> Vec<EntityId> {
        self.army.iter().map(|e| EntityId::from_entity(*e)).collect()
    }

    fn attack(&mut self) {
        let command = GameCommand::AttackMove { unit_ids: self.ids(), target: self.nest };
        self.order(command);
    }

    /// How many are in their place, if the army gathers.
    fn gathers(&self) -> Option<(usize, GridPos)> {
        self.app.world().resource::<Marches>().gathering(self.side).next().map(|g| (g.there, g.middle))
    }

    /// Steps until it is so, and how many.
    fn until(&mut self, what: &str, so: impl Fn(&Field) -> bool) -> u32 {
        for tick in 1..1500 {
            step(&mut self.app);
            if so(self) {
                return tick;
            }
        }
        panic!("never: {what}");
    }

    fn fights(&self) -> bool {
        self.army.iter().any(|e| self.app.world().get::<AttackTarget>(*e).is_some())
    }

    fn at(&self, unit: Entity) -> GridPos {
        self.app.world().get::<Position>(unit).unwrap().world.to_grid()
    }

    /// How far those of a kind are from the enemy's house, on average.
    fn far(&self, kind: UnitKind) -> f32 {
        let of_kind = |e: &&Entity| self.app.world().get::<UnitType>(**e).unwrap().kind == kind;
        let far: Vec<i32> = self.army.iter().filter(of_kind).map(|e| self.nest.x - self.at(*e).x).collect();
        far.iter().sum::<i32>() as f32 / far.len() as f32
    }
}

fn comes_as_a_front(mut field: Field, again_every: Option<u32>) {
    field.attack();
    for tick in 1..1500 {
        step(&mut field.app);
        if field.fights() {
            break;
        }
        if again_every.is_some_and(|n| tick % n == 0) {
            field.attack();
        }
    }
    assert!(field.fights(), "the army never came");
    let (thick, spitters) = (field.far(UnitKind::Chonk), field.far(UnitKind::Hisser));
    assert!(thick + 1.0 < spitters, "the thick ones are {thick} tiles away and the spitters {spitters}");
    let first = field.army.iter().map(|e| field.nest.x - field.at(*e).x).min().unwrap();
    for unit in &field.army {
        let behind = field.nest.x - field.at(*unit).x - first;
        assert!(behind <= 7, "one of them comes {behind} tiles behind the first");
    }
}

#[test]
fn the_players_army_comes_as_a_front() {
    comes_as_a_front(field(GameMap::new(48, 20), 0, &MIXED), None);
}

#[test]
fn a_hero_who_must_live_does_not_go_first() {
    let mut field = field(GameMap::new(48, 20), 0, &MIXED);
    let kelpie = field.army[0];
    let hero = HeroIdentity { hero_id: HeroId::Kelpie, mission_critical: true };
    field.app.world_mut().entity_mut(kelpie).insert(hero);
    field.attack();
    field.until("they fight", Field::fights);
    let far = field.nest.x - field.at(kelpie).x;
    assert!(far as f32 > field.far(UnitKind::Chonk) + 1.0, "Kelpie is {far} tiles away");
}

#[test]
fn the_computers_army_comes_as_a_front_though_it_repeats_its_order() {
    comes_as_a_front(field(GameMap::new(48, 20), 1, &MIXED), Some(50));
}

#[test]
fn they_gather_on_dry_ground() {
    let mut map = GameMap::new(48, 20);
    // A river with its fords, where they would stand otherwise.
    for y in 0..20 {
        for x in 21..28 {
            map.get_mut(GridPos::new(x, y)).unwrap().terrain = TerrainType::Shallows;
        }
    }
    let mut field = field(map, 0, &MIXED);
    field.attack();
    field.until("they gather", |f| f.gathers().is_some_and(|(there, _)| there >= 10));
    let wet = field.army.iter().filter(|e| (21..28).contains(&field.at(**e).x)).count();
    assert!(wet <= 4, "{wet} of them wait in the river");
}

#[test]
fn a_raid_and_a_walk_go_straight_there() {
    let mut raid = field(GameMap::new(48, 20), 0, &MIXED[..3]);
    raid.attack();
    let mut walk = field(GameMap::new(48, 20), 0, &MIXED);
    let command = GameCommand::Move { unit_ids: walk.ids(), target: GridPos::new(32, 10) };
    walk.order(command);
    for _ in 0..150 {
        for field in [&mut raid, &mut walk] {
            step(&mut field.app);
            assert!(field.gathers().is_none());
        }
    }
    assert!(walk.army.iter().all(|e| walk.at(*e).x > 14), "somebody stands still");
}

#[test]
fn nobody_holds_the_army_up_for_ever() {
    let mut field = field(GameMap::new(48, 20), 0, &MIXED);
    let last = *field.army.last().unwrap();
    field.app.world_mut().entity_mut(last).insert(MovementSpeed { speed: Fixed::from_num(0.004) });
    field.attack();
    field.until("the first one is in its place", |f| f.gathers().is_some_and(|(there, _)| there > 0));
    let waited = field.until("they go in", |f| f.gathers().is_none());
    assert!(waited <= 160, "they waited {waited} ticks for one of them");
}

#[test]
fn who_gathers_goes_when_hit_and_when_told() {
    let gathered = || {
        let mut field = field(GameMap::new(48, 20), 0, &MIXED);
        field.attack();
        field.until("they gather", |f| f.gathers().is_some_and(|(there, _)| there > 3));
        field
    };
    let mut hit = gathered();
    hit.app.world_mut().get_mut::<Health>(hit.army[0]).unwrap().current -= Fixed::from_num(5);
    assert!(hit.until("they go in when hit", |f| f.gathers().is_none()) <= 2);

    let mut told = gathered();
    told.attack();
    assert!(told.until("they go in when told again", |f| f.gathers().is_none()) <= 2);

    let mut back = gathered();
    let command = GameCommand::Move { unit_ids: back.ids(), target: GridPos::new(6, 10) };
    back.order(command);
    step(&mut back.app);
    assert!(back.gathers().is_none());
    back.until("they are home", |f| {
        f.army.iter().all(|e| f.at(*e).x <= 9 && f.app.world().get::<MoveTarget>(*e).is_none())
    });
    assert!(back.army.iter().all(|e| back.app.world().get::<Dead>(*e).is_none()));
}
