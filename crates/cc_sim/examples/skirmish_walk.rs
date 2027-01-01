//! Play skirmishes without a screen, the way the goal line tells a newcomer to
//! (`name_the_next_step` in the client's `skirmish.rs`): a barracks, room, an
//! army, then everybody at the enemy's house, again and again.
//!
//!     cargo run --example skirmish_walk --features harness             # every map, enemy and level
//!     cargo run --example skirmish_walk --features harness -- ford easy
//!     cargo run --example skirmish_walk --features harness -- as=murder easy
//!
//! `--slow` plays like a newcomer: looks less often, and sends one full army after the other instead of everybody
//! as they come. `--log` adds a line every half minute. One line per match: who won and when, when the enemy first came to the
//! player's house, and how many units each side lost.

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map_format::ResourceKind;
use cc_core::mission::MissionMap;
use cc_core::unit_stats::base_stats;
use cc_sim::ai::MultiAiState;
use cc_sim::ai::fsm::{AiDifficulty, AiState, FactionMap, faction_map};
use cc_sim::ai::head_start::{army_to_beat, give_head_start, room_for_one, temper};
use cc_sim::harness::{headless_sim_app, mission_map, spawn_combat_unit, step};
use cc_sim::resources::{CommandQueue, GameState, PlayerResources, SpawnPositions};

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

struct Walk {
    app: App,
    built: u32,
    marching: bool,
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
            let fighter = building_stats(side.barracks).can_produce[0];
            for (dx, dy, kind) in [
                (2, 0, side.worker),
                (2, 1, side.worker),
                (1, 2, side.worker),
                (0, 2, side.worker),
                (3, 2, fighter),
                (2, 3, fighter),
            ] {
                spawn_combat_unit(world, GridPos::new(home.x + dx, home.y + dy), player, kind);
            }
            let purse = &mut world.resource_mut::<PlayerResources>().players[player as usize];
            purse.supply_cap += house.supply_provided;
            purse.supply = 6;
        }
        world.insert_resource(SpawnPositions { positions });
        give_head_start(world, 1, map.homes[1], &faction_map(enemy), difficulty);
        Self { app, built: 0, marching: false, every: if slow { SLOW_LOOK } else { LOOK }, wave: slow.then(Vec::new), army: army_to_beat(difficulty, &faction_map(mine)), side: faction_map(mine) }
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
                if food >= base_stats(kind).food_cost {
                    self.push(GameCommand::TrainUnit { building: EntityId::from_entity(tree), unit_kind: kind });
                }
            }
            _ => {}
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
        for (foe, faction) in foes.iter().filter(|(f, _)| picked(f, &foes.map(|f| f.0))) {
            for (level, difficulty) in levels.iter().filter(|(l, _)| picked(l, &levels.map(|l| l.0))) {
                let mut walk = Walk::new(&map, mine, *faction, *difficulty, slow);
                let (home, nest) = (map.homes[0], map.homes[1]);
                let (mut came, mut marched, mut strongest) = (None, None, 0);
                let (mut lost, mut killed, mut before) = (0, 0, [0usize; 2]);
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
                    "{file:9} {foe:8} {level:7} {result:26} marched {:6} they came {:6} lost {lost:3} killed {killed:3} their army up to {strongest}",
                    marched.map_or("never".into(), time),
                    came.map_or("never".into(), time),
                );
            }
        }
    }
}
