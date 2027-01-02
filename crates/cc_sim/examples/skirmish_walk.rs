//! Play skirmishes without a screen, the way the goal line tells a newcomer to
//! (`name_the_next_step` in the client's `skirmish.rs`): a barracks, room, an
//! army, then everybody at the enemy's house, again and again.
//!
//!     cargo run --example skirmish_walk --features harness             # every map, enemy and level
//!     cargo run --example skirmish_walk --features harness -- ford easy
//!     cargo run --example skirmish_walk --features harness -- as=murder easy
//!     cargo run --example skirmish_walk --features harness -- as=murder cats hard
//!
//! `--slow` plays like a newcomer: looks less often, and sends one full army after the other instead of everybody
//! as they come; `--every=80` is how many ticks lie between two looks. `--log` adds a line every half minute. One line per match: who won and when, when the enemy first came to the
//! player's house, how many units each side lost, when the first blow fell and the longest time without one after
//! 1:30. `--rush` begins with a tower beside the enemy's house.

use std::collections::HashMap;

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map_format::ResourceKind;
use cc_core::math::Fixed;
use cc_core::mission::MissionMap;
use cc_core::unit_stats::base_stats;
use cc_sim::ai::MultiAiState;
use cc_sim::ai::fsm::{AiDifficulty, AiState, FactionMap, faction_map};
use cc_sim::ai::head_start::{army_to_beat, as_good_as, give_head_start, room_for_one, temper, who_begins};
use cc_sim::campaign::front::Marches;
use cc_sim::harness::{headless_sim_app, mission_map, spawn_combat_unit, step};
use cc_sim::resources::{CommandQueue, GameState, PlayerResources, SpawnPositions};
use cc_sim::systems::parcel_system::Parcel;

const MAPS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/skirmish");
const MAX_TICKS: u64 = 12_000;
/// A person looks at the base about this often.
const LOOK: u64 = 30;
const SLOW_LOOK: u64 = 90;

#[derive(serde::Deserialize)]
struct Map {
    map: MissionMap,
    homes: Vec<GridPos>,
    deposits: Vec<(ResourceKind, GridPos)>,
}

/// So many of the player's go for a parcel at once: at least, and at most.
const FETCH: (usize, usize) = (3, 5);

/// When somebody was hit.
#[derive(Default)]
struct Blows {
    health: HashMap<Entity, Fixed>,
    first: Option<u64>,
    last: u64,
    quiet: u64,
}

/// Before this nobody expects a fight.
const QUIET_COUNTS: u64 = 900;

impl Blows {
    fn watch(&mut self, world: &mut World, tick: u64) {
        let now: HashMap<Entity, Fixed> =
            world.query::<(Entity, &Health)>().iter(world).map(|(e, h)| (e, h.current)).collect();
        let hit = now.iter().any(|(e, h)| self.health.get(e).is_some_and(|before| h < before));
        self.health = now;
        if hit {
            self.first.get_or_insert(tick);
            self.last = tick;
        }
        self.quiet = self.quiet.max(tick.saturating_sub(self.last.max(QUIET_COUNTS)));
    }
}

struct Walk {
    app: App,
    /// Still to do: a tower beside the enemy's house.
    rush: bool,
    built: u32,
    marching: bool,
    /// Goes for the parcels (not with `--no-parcels`).
    fetches: bool,
    /// Looks at the base this often (ticks).
    every: u64,
    /// Who marches now, for who sends one army after the other.
    wave: Option<Vec<Entity>>,
    /// The goal line asks for so many.
    army: usize,
    side: FactionMap,
}

impl Walk {
    fn new(map: &Map, mine: Faction, enemy: Faction, difficulty: AiDifficulty, slow: bool) -> Self {
        let mut app = headless_sim_app(mission_map(&map.map), 42);
        let world = app.world_mut();
        world.insert_resource(PlayerResources::default());
        // Somebody sits at the screen: the player's army has its instincts.
        world.init_resource::<cc_sim::campaign::state::Talk>();
        world.insert_resource(MultiAiState {
            players: vec![AiState {
                player_id: 1,
                difficulty,
                profile: temper(enemy, difficulty),
                fmap: faction_map(enemy),
                ..Default::default()
            }],
        });
        for (kind, at) in &map.deposits {
            let (resource_type, remaining) = match kind {
                ResourceKind::FishPond => (ResourceType::Food, 1500),
                ResourceKind::BerryBush => (ResourceType::Food, 800),
                ResourceKind::GpuDeposit => (ResourceType::GpuCores, 1000),
                ResourceKind::MonkeyMine => (ResourceType::Nft, 500),
            };
            let deposit = ResourceDeposit { resource_type, remaining };
            world.spawn((Position { world: WorldPos::from_grid(*at) }, GridCell { pos: *at }, deposit));
        }
        let mut positions = Vec::new();
        for (player, home) in (0u8..).zip(&map.homes) {
            let side = faction_map(if player == 0 { mine } else { enemy });
            let house = building_stats(side.hq);
            positions.push((player, *home));
            world.spawn((
                Position { world: WorldPos::from_grid(*home) },
                GridCell { pos: *home },
                Owner { player_id: player },
                Building { kind: side.hq },
                Health { current: house.health, max: house.health },
                Producer,
                ProductionQueue::default(),
            ));
            let people = who_begins(&side);
            let room = people.iter().map(|(.., kind)| base_stats(*kind).supply_cost).sum();
            for (dx, dy, kind) in people {
                spawn_combat_unit(world, GridPos::new(home.x + dx, home.y + dy), player, kind);
            }
            let purse = &mut world.resource_mut::<PlayerResources>().players[player as usize];
            purse.supply_cap += house.supply_provided;
            purse.supply = room;
        }
        world.insert_resource(SpawnPositions { positions });
        give_head_start(world, 1, map.homes[1], &faction_map(enemy), difficulty);
        let every = std::env::args().find_map(|a| a.strip_prefix("--every=")?.parse().ok());
        Self { app, rush: std::env::args().any(|a| a == "--rush"), built: 0, marching: false, fetches: !std::env::args().any(|a| a == "--no-parcels"), every: every.unwrap_or(if slow { SLOW_LOOK } else { LOOK }), wave: slow.then(Vec::new), army: army_to_beat(difficulty, &faction_map(mine)), side: faction_map(mine) }
    }

    fn push(&mut self, command: GameCommand) {
        self.app.world_mut().resource_mut::<CommandQueue>().push(command);
    }

    fn units(&mut self, player: u8, workers: bool) -> Vec<(Entity, GridPos, bool)> {
        let world = self.app.world_mut();
        let mut all = world.query_filtered::<(
            Entity,
            &UnitType,
            &Owner,
            &Position,
            (Has<Gathering>, Has<BuildOrder>, Has<MoveTarget>, Has<AttackMoveTarget>, Has<AttackTarget>),
        ), Without<Dead>>();
        all.iter(world)
            .filter(|(_, u, o, ..)| o.player_id == player && u.kind.is_worker() == workers)
            .map(|(e, _, _, p, busy)| {
                (e, p.world.to_grid(), busy.0 || busy.1 || busy.2 || busy.3 || busy.4)
            })
            .collect()
    }

    /// Mine of that kind: standing and rising.
    fn houses(&mut self, kind: BuildingKind) -> (Option<(Entity, usize)>, bool) {
        let world = self.app.world_mut();
        let mut all = world.query_filtered::<(
            Entity,
            &Building,
            &Owner,
            Has<UnderConstruction>,
            Option<&ProductionQueue>,
        ), Without<Dead>>();
        let mine: Vec<_> = all
            .iter(world)
            .filter(|(_, b, o, ..)| o.player_id == 0 && b.kind == kind)
            .map(|(e, _, _, rises, q)| (e, rises, q.map_or(0, |q| q.queue.len())))
            .collect();
        let stands = mine.iter().find(|(_, rises, _)| !rises).map(|(e, _, waiting)| (*e, *waiting));
        let rises = mine.iter().any(|(_, rises, _)| *rises);
        let mut plans = world.query::<(&BuildOrder, &Owner)>();
        let planned = plans.iter(world).any(|(p, o)| o.player_id == 0 && p.building_kind == kind);
        (stands, rises || planned)
    }

    fn build(&mut self, kind: BuildingKind, home: GridPos, food: u32) {
        let price = building_stats(kind).food_cost;
        let Some((builder, ..)) = self.units(0, true).first().copied() else { return };
        if food < price {
            return;
        }
        // Somewhere free around the house, as a person clicks.
        const SPOTS: [(i32, i32); 8] =
            [(4, 1), (1, 4), (-3, 2), (4, -3), (5, 4), (-3, -2), (0, 6), (6, 0)];
        let map = &self.app.world().resource::<cc_sim::resources::MapResource>().map;
        let free: Vec<GridPos> = SPOTS
            .iter()
            .map(|(x, y)| GridPos::new(home.x + x, home.y + y))
            .filter(|at| map.is_passable(*at))
            .collect();
        let position = free[self.built as usize % free.len()];
        self.built += 1;
        self.push(GameCommand::Build {
            builder: EntityId::from_entity(builder),
            building_kind: kind,
            position,
        });
    }

    /// What the goal line says now.
    fn look(&mut self, home: GridPos, nest: GridPos, ponds: &[(Entity, GridPos)]) {
        let purse = &self.app.world().resource::<PlayerResources>().players[0];
        let (food, full) = (purse.food, purse.supply + room_for_one(&self.side) > purse.supply_cap);
        for (worker, at, busy) in self.units(0, true) {
            let near = ponds.iter().min_by_key(|(_, p)| (p.x - at.x).abs().max((p.y - at.y).abs()));
            if let Some((pond, _)) = near.filter(|_| !busy) {
                self.push(GameCommand::GatherResource {
                    unit_ids: vec![EntityId::from_entity(worker)],
                    deposit: EntityId::from_entity(*pond),
                });
            }
        }
        if self.rush {
            let kind = self.side.defense_tower;
            let (stands, comes) = self.houses(kind);
            self.rush = stands.is_none() && !comes;
            let map = &self.app.world().resource::<cc_sim::resources::MapResource>().map;
            let (x, y) = ((home.x - nest.x).signum(), (home.y - nest.y).signum());
            let position = (3..8).map(|n| GridPos::new(nest.x + x * n, nest.y + y * n)).find(|at| map.is_passable(*at));
            let builder = self.units(0, true).first().copied();
            if let (Some(position), Some((builder, ..)), true) = (position, builder, self.rush) {
                if food >= building_stats(kind).food_cost {
                    self.push(GameCommand::Build { builder: EntityId::from_entity(builder), building_kind: kind, position });
                }
                return;
            }
        }
        let army = self.units(0, false);
        let (barracks, supply, hq, pawdler) =
            (self.side.barracks, self.side.supply, self.side.hq, self.side.worker);
        let (tree, tree_comes) = self.houses(barracks);
        let (_, room_comes) = self.houses(supply);
        let (house, _) = self.houses(hq);
        let workers = self.units(0, true).len();
        match (tree, house) {
            (None, _) if !tree_comes => self.build(barracks, home, food),
            _ if full && !room_comes => self.build(supply, home, food),
            (_, Some((house, 0))) if workers < 7 && !full && food >= 50 => {
                self.push(GameCommand::TrainUnit {
                    building: EntityId::from_entity(house),
                    unit_kind: pawdler,
                });
            }
            (Some((tree, waiting)), _) if waiting < 2 && !full => {
                let kind = if self.app.world().resource::<cc_sim::resources::SimClock>().tick / self.every % 2 == 0 {
                    building_stats(barracks).can_produce[0]
                } else {
                    building_stats(barracks).can_produce[1]
                };
                // Mice are ordered by the pair: one is no fighter.
                let pair = if barracks == BuildingKind::NestingBox { 2 } else { 1 };
                for _ in 0..pair.min(food / base_stats(kind).food_cost) {
                    self.push(GameCommand::TrainUnit { building: EntityId::from_entity(tree), unit_kind: kind });
                }
            }
            _ => {}
        }
        // A few of those at home go for a parcel.
        let gone: Vec<Entity> = self.wave.iter().flatten().copied().collect();
        let world = self.app.world_mut();
        let parcel = world.query_filtered::<&Position, With<Parcel>>().iter(world).next().map(|at| at.world.to_grid());
        if let Some(at) = parcel.filter(|_| self.fetches && (self.wave.is_some() || !self.marching)) {
            let mut free: Vec<_> = army.iter().filter(|(e, _, busy)| !busy && !gone.contains(e)).collect();
            free.sort_by_key(|(_, p, _)| (p.x - at.x).abs().max((p.y - at.y).abs()));
            let (least, most) = if self.side.worker == UnitKind::Nibblet { (5, 8) } else { FETCH };
            free.truncate(most);
            if free.len() >= least {
                let unit_ids = free.iter().map(|(e, ..)| EntityId::from_entity(*e)).collect();
                self.push(GameCommand::AttackMove { unit_ids, target: at });
                return;
            }
        }
        if let Some(mut wave) = self.wave.take() {
            wave.retain(|e| army.iter().any(|(a, ..)| a == e));
            if wave.len() <= 2 && army.len() >= self.army {
                wave = army.iter().map(|(e, ..)| *e).collect();
                self.marching = true;
            }
            let foes = self.units(1, false);
            let near = |at: &GridPos| (at.x - home.x).abs().max((at.y - home.y).abs()) <= 9;
            let raided = foes.iter().find(|(_, at, _)| near(at)).map(|(_, at, _)| *at);
            let ids = |gone: bool| -> Vec<EntityId> {
                let who = army.iter().filter(|(e, _, busy)| !busy && wave.contains(e) == gone);
                who.map(|(e, ..)| EntityId::from_entity(*e)).collect()
            };
            let (away, here) = (ids(true), ids(false));
            self.wave = Some(wave);
            if !away.is_empty() {
                self.push(GameCommand::AttackMove { unit_ids: away, target: nest });
            }
            if let (Some(target), false) = (raided, here.is_empty()) {
                self.push(GameCommand::AttackMove { unit_ids: here, target });
            }
            return;
        }
        if army.len() >= self.army {
            self.marching = true;
        } else if army.len() <= 2 {
            self.marching = false;
        }
        let idle: Vec<EntityId> =
            army.iter().filter(|(.., busy)| !busy).map(|(e, ..)| EntityId::from_entity(*e)).collect();
        if self.marching && !idle.is_empty() {
            self.push(GameCommand::AttackMove { unit_ids: idle, target: nest });
        }
    }
}

fn time(ticks: u64) -> String {
    format!("{}:{:02}", ticks / 600, ticks / 10 % 60)
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).map(|a| a.to_lowercase()).collect();
    let picked = |name: &str, all: &[&str]| {
        !wanted.iter().any(|w| all.contains(&w.as_str())) || wanted.iter().any(|w| w == name)
    };
    let files = ["ford", "terraces", "woods"];
    let foes = [
        ("clawed", Faction::TheClawed),
        ("seekers", Faction::SeekersOfTheDeep),
        ("murder", Faction::TheMurder),
        ("llama", Faction::Llama),
        ("croak", Faction::Croak),
        // Only when named: the others are who a newcomer's cats meet.
        ("cats", Faction::CatGpt),
    ];
    let levels = [
        ("easy", AiDifficulty::Easy),
        ("normal", AiDifficulty::Medium),
        ("hard", AiDifficulty::Hard),
    ];
    // `as=murder` plays the crows.
    let mine = wanted
        .iter()
        .find_map(|w| w.strip_prefix("as="))
        .and_then(|w| foes.iter().find(|(name, _)| *name == w))
        .map_or(Faction::CatGpt, |(_, f)| *f);
    let log = wanted.iter().any(|w| w == "--log");
    let slow = wanted.iter().any(|w| w == "--slow");
    for file in files.into_iter().filter(|f| picked(f, &files)) {
        let text = std::fs::read_to_string(format!("{MAPS}/{file}.ron")).expect("map file");
        let map: Map = ron::from_str(&text).expect("map");
        for (foe, faction) in foes.iter().filter(|(f, _)| picked(f, &foes.map(|f| f.0)) && (*f != "cats" || wanted.iter().any(|w| w == "cats"))) {
            for (level, difficulty) in levels.iter().filter(|(l, _)| picked(l, &levels.map(|l| l.0))) {
                let mut walk = Walk::new(&map, mine, *faction, *difficulty, slow);
                let (home, nest) = (map.homes[0], map.homes[1]);
                let (mut came, mut marched, mut strongest) = (None, None, 0);
                let (army, mut army_came) = (as_good_as(5, &faction_map(*faction)), None);
                let (mut lost, mut killed, mut before) = (0, 0, [0usize; 2]);
                let mut gathers = [None; 2];
                let mut blows = Blows::default();
                let result = loop {
                    step(&mut walk.app);
                    let world = walk.app.world_mut();
                    let tick = world.resource::<cc_sim::resources::SimClock>().tick;
                    if let GameState::Victory { winner } = *world.resource::<GameState>() {
                        break format!("{} at {}", if winner == 0 { "WON " } else { "LOST" }, time(tick));
                    }
                    if tick >= MAX_TICKS {
                        break "nobody won in 20 minutes".into();
                    }
                    if tick % 10 == 0 {
                        blows.watch(walk.app.world_mut(), tick);
                        let theirs = walk.units(1, false);
                        let mine = walk.units(0, false).len();
                        strongest = strongest.max(theirs.len());
                        lost += before[0].saturating_sub(mine);
                        killed += before[1].saturating_sub(theirs.len());
                        before = [mine, theirs.len()];
                        let near = |p: &GridPos| (p.x - home.x).abs().max((p.y - home.y).abs()) <= 9;
                        if came.is_none() && theirs.iter().any(|(_, at, _)| near(at)) {
                            came = Some(tick);
                        }
                        if army_came.is_none() && theirs.iter().filter(|(_, at, _)| near(at)).count() >= army {
                            army_came = Some(tick);
                        }
                    }
                    if log {
                        for player in 0..2 {
                            let now = walk.app.world().resource::<Marches>().gathering(player).next().map(|g| (g.middle, g.there, g.of));
                            if now.is_some() != gathers[player as usize].is_some() {
                                let (what, (at, there, of)) = match now {
                                    Some(now) => ("gathers", now),
                                    None => ("goes in", gathers[player as usize].unwrap()),
                                };
                                println!("    {} player {player} {what} at {},{}, {there} of {of} there", time(tick), at.x, at.y);
                            }
                            gathers[player as usize] = now;
                        }
                    }
                    if log && tick % 300 == 0 {
                        let (army, workers) = (walk.units(0, false).len(), walk.units(0, true).len());
                        let barracks = walk.houses(faction_map(mine).barracks);
                        let purse = &walk.app.world().resource::<PlayerResources>().players[0];
                        println!(
                            "    {} food {} gpu {} supply {}/{} workers {workers} army {army} barracks {barracks:?}",
                            time(tick), purse.food, purse.gpu_cores, purse.supply, purse.supply_cap
                        );
                    }
                    if tick % walk.every == 0 {
                        let world = walk.app.world_mut();
                        let mut ponds = world.query::<(Entity, &Position, &ResourceDeposit)>();
                        let ponds: Vec<_> = ponds
                            .iter(world)
                            .filter(|(.., d)| d.resource_type == ResourceType::Food && d.remaining > 0)
                            .map(|(e, p, _)| (e, p.world.to_grid()))
                            .collect();
                        walk.look(home, nest, &ponds);
                        if walk.marching && marched.is_none() {
                            marched = Some(tick);
                        }
                    }
                };
                println!(
                    "{file:9} {foe:8} {level:7} {result:26} marched {:6} they came {:6} lost {lost:3} killed {killed:3} their army up to {strongest} first blow {} quiet {} army came {}",
                    marched.map_or("never".into(), time),
                    came.map_or("never".into(), time),
                    blows.first.map_or("never".into(), time),
                    blows.quiet / 10,
                    army_came.map_or("never".into(), time),
                );
            }
        }
    }
}
