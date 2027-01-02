//! Skirmish: pick who to fight and how hard, then one base each against the
//! built-in AI. Also its end screen.

mod foes_come;
mod parcels;

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map_format::{MapDefinition, MapSymmetry, ResourceKind, ResourcePlacement, SpawnPoint};
use cc_core::mission::MissionMap;
use cc_core::unit_stats::base_stats;
use cc_sim::ai::fsm::{AiDifficulty, AiState, faction_map};
use cc_sim::ai::head_start::{army_to_beat, room_for_one, temper, who_begins};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_core::commands::{EntityId, GameCommand};
use cc_core::math::Fixed;
use cc_sim::resources::{CommandQueue, GameState, MapResource, PlayerResources, SimClock, SpawnPositions};
use cc_sim::systems::production_system::spawn_unit;
use cc_voice::words::world::NextStep;

use crate::LOCAL_PLAYER;
use crate::content;
use crate::input::orders::food_word;
use crate::mission_loader::{MissionRequest, PendingMissionRequest};
use crate::moments;
use crate::renderer::minimap::{picture_of, to_minimap};
use crate::ui::goals::{FreeGoal, FreeStep};
use crate::ui::kit;
use crate::ui::under_attack::{Loss, Losses};

/// The skirmish the player picked last; PLAY AGAIN starts it anew.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SkirmishSetup {
    pub mine: Faction,
    pub enemy: Faction,
    pub difficulty: AiDifficulty,
    /// Which of the files in `assets/skirmish`, in the order of their names.
    pub map: usize,
}

impl Default for SkirmishSetup {
    fn default() -> Self {
        Self {
            mine: Faction::CatGpt,
            enemy: Faction::TheClawed,
            difficulty: AiDifficulty::Easy,
            map: 0,
        }
    }
}

/// Whether the picker is open (over the title screen).
#[derive(Resource, Default)]
pub struct SkirmishMenuOpen(pub bool);

struct Army {
    faction: Faction,
    portrait: &'static str,
    name: &'static str,
    line: &'static str,
}

const ARMIES: [Army; 6] = [
    Army {
        faction: Faction::CatGpt,
        portrait: "hero_felix_nine",
        name: "CATGPT",
        line: "Cats. They said yes.",
    },
    Army {
        faction: Faction::TheClawed,
        portrait: "hero_thimble",
        name: "THE CLAWED",
        line: "Mice. So many mice.",
    },
    Army {
        faction: Faction::SeekersOfTheDeep,
        portrait: "hero_mother_granite",
        name: "THE SEEKERS",
        line: "Badgers. Slow, then sudden.",
    },
    Army {
        faction: Faction::TheMurder,
        portrait: "hero_rex_solstice",
        name: "THE MURDER",
        line: "Crows. They saw this coming.",
    },
    Army {
        faction: Faction::Llama,
        portrait: "hero_king_ringtail",
        name: "LLAMA",
        line: "Raccoons. Hide your bins.",
    },
    Army {
        faction: Faction::Croak,
        portrait: "hero_the_eternal",
        name: "CROAK",
        line: "Frogs. They grow back.",
    },
];

/// As the picker writes it.
pub fn army_name(faction: Faction) -> &'static str {
    ARMIES.iter().find(|a| a.faction == faction).map_or("?", |a| a.name)
}

const LEVELS: [(&str, AiDifficulty); 3] = [
    ("EASY", AiDifficulty::Easy),
    ("NORMAL", AiDifficulty::Medium),
    ("HARD", AiDifficulty::Hard),
];

/// Lines take turns from one game to the next, so that none wears out before
/// the others were heard.
#[derive(Resource, Default)]
struct Turns(HashMap<&'static str, usize>);

impl Turns {
    fn next<'a>(&mut self, of: &'static str, lines: &[&'a str]) -> &'a str {
        let turn = self.0.entry(of).or_default();
        *turn += 1;
        lines[(*turn - 1) % lines.len()]
    }
}

pub struct SkirmishPlugin;

impl Plugin for SkirmishPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkirmishSetup>()
            .init_resource::<SkirmishMenuOpen>()
            .init_resource::<FreeGoal>()
            .init_resource::<NextStep>()
            .init_resource::<Raid>()
            .init_resource::<Most>()
            .init_resource::<Fallen>()
            .init_resource::<Turns>()
            .init_resource::<foes_come::OnTheWay>()
            .add_systems(Startup, (spawn_menu, spawn_end_screen))
            .add_systems(
                Update,
                (
                    (update_menu, squeeze_menu.run_if(resource_exists::<kit::Fit>)),
                    press_menu,
                    look_at_the_end,
                    update_end_screen,
                    press_end_screen,
                    (watch_the_base, foes_come::hear_them_come, name_the_next_step).chain(),
                    (parcels::draw_parcels, parcels::tell_of_parcels),
                    (count_people, count_fallen, tell_what_is_empty, tell_the_army_is_gone),
                    back_to_work,
                    where_needed,
                ),
            );
    }
}

/// A file in `assets/skirmish`.
#[derive(serde::Deserialize)]
struct SkirmishMap {
    name: String,
    map: MissionMap,
    /// Where each player's house stands, the human's first.
    homes: Vec<GridPos>,
    deposits: Vec<(ResourceKind, GridPos)>,
}

fn read_map(file: &str) -> Result<SkirmishMap, String> {
    let text = content::read(&format!("skirmish/{file}.ron"))?;
    ron::from_str(&text).map_err(|e| format!("{file}: {e}"))
}

/// The map of that number, ready for the loader.
pub fn load_map(number: usize) -> Result<MapDefinition, String> {
    let files = content::ron_names("skirmish");
    let file = files.get(number).ok_or(format!("there is no map {number}"))?;
    let SkirmishMap { name, map, homes, deposits } = read_map(file)?;
    let MissionMap::Inline { width, height, tiles, elevation } = map else {
        return Err(format!("{file}: a skirmish map is drawn"));
    };
    Ok(MapDefinition {
        name,
        width,
        height,
        tiles: tiles.iter().map(|t| *t as u8).zip(elevation).collect(),
        spawn_points: (0..)
            .zip(homes)
            .map(|(player, at)| SpawnPoint { player, pos: (at.x, at.y) })
            .collect(),
        resources: deposits
            .into_iter()
            .map(|(kind, at)| ResourcePlacement { kind, pos: (at.x, at.y) })
            .collect(),
        neutral_camps: Vec::new(),
        symmetry: MapSymmetry::Rotational180,
        template: None,
        map_size: None,
    })
}

// ---------------------------------------------------------------------------
// The bases
// ---------------------------------------------------------------------------

/// Give the AI its side's buildings and temper, and every spawn point an HQ,
/// workers and a few fighters. The player's workers go for the nearest food
/// at once. Pictures follow by themselves
/// (`spawn_unit_visuals`, `spawn_building_visuals`).
pub fn spawn_bases(
    In(spawn_points): In<Vec<SpawnPoint>>,
    mut commands: Commands,
    setup: Res<SkirmishSetup>,
    map: Res<MapResource>,
    mut ai: ResMut<AiState>,
    mut resources: ResMut<PlayerResources>,
    mut spawns: ResMut<SpawnPositions>,
    mut queue: ResMut<CommandQueue>,
    deposits: Query<(Entity, &Position, &ResourceDeposit)>,
) {
    ai.difficulty = setup.difficulty;
    ai.profile = temper(setup.enemy, setup.difficulty);
    ai.fmap = faction_map(setup.enemy);

    for spawn in spawn_points {
        let faction = if spawn.player == LOCAL_PLAYER { setup.mine } else { setup.enemy };
        let sides = faction_map(faction);
        let base = GridPos::new(spawn.pos.0, spawn.pos.1);
        let owner = Owner { player_id: spawn.player };
        spawns.positions.push((spawn.player, base));

        let hq = building_stats(sides.hq);
        commands.spawn((
            Position { world: WorldPos::from_grid(base) },
            Velocity::zero(),
            GridCell { pos: base },
            owner,
            Building { kind: sides.hq },
            Health { current: hq.health, max: hq.health },
            Producer,
            ProductionQueue::default(),
        ));

        let mut supply = 0;
        let mut workers = Vec::new();
        // In front of the house, where it does not hide them nor they it.
        for (dx, dy, kind) in who_begins(&sides) {
            let at = GridPos::new(base.x + dx, base.y + dy);
            if !map.map.is_passable(at) {
                continue;
            }
            supply += base_stats(kind).supply_cost;
            let unit = spawn_unit(&mut commands, kind, spawn.player, at, &HashSet::new());
            if kind == sides.worker {
                workers.push(EntityId::from_entity(unit));
            }
        }
        let home = WorldPos::from_grid(base);
        let food = deposits
            .iter()
            .filter(|(.., d)| d.resource_type == ResourceType::Food)
            .min_by_key(|(_, at, _)| at.world.distance_squared(home));
        if let Some((food, ..)) = food.filter(|_| spawn.player == LOCAL_PLAYER) {
            queue.push(GameCommand::GatherResource {
                unit_ids: workers,
                deposit: EntityId::from_entity(food),
            });
        }
        if let Some(player) = resources.players.get_mut(spawn.player as usize) {
            player.supply_cap += hq.supply_provided;
            player.supply = supply;
        }
    }
}

/// A worker of the player with nothing to do for a few seconds, as after it
/// placed a house, goes for the nearest food.
fn back_to_work(
    time: Res<Time>,
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    idle: Query<
        (Entity, &UnitType, &Owner, &Position),
        (
            Without<MoveTarget>,
            Without<Gathering>,
            Without<BuildOrder>,
            Without<AttackTarget>,
            Without<HoldPosition>,
            Without<Dead>,
        ),
    >,
    deposits: Query<(Entity, &Position, &ResourceDeposit)>,
    houses: Query<(&Position, &Owner), (With<Building>, Without<Dead>)>,
    mut queue: ResMut<CommandQueue>,
    mut next_look: Local<f32>,
    mut before: Local<Vec<Entity>>,
) {
    let plays = *game == GameState::Playing && campaign.phase == CampaignPhase::Inactive;
    *next_look -= time.delta_secs();
    if !plays || *next_look > 0.0 {
        return;
    }
    *next_look = 2.0;
    let mut now = Vec::new();
    for (worker, unit, owner, at) in &idle {
        if owner.player_id != LOCAL_PLAYER || !unit.kind.is_worker() {
            continue;
        }
        now.push(worker);
        let food = deposits
            .iter()
            .filter(|(_, pond, d)| {
                d.resource_type == ResourceType::Food && d.remaining > 0 && on_our_side(pond.world, &houses)
            })
            .min_by_key(|(_, pond, _)| pond.world.distance_squared(at.world));
        if let Some((food, ..)) = food.filter(|_| before.contains(&worker)) {
            queue.push(GameCommand::GatherResource {
                unit_ids: vec![EntityId::from_entity(worker)],
                deposit: EntityId::from_entity(food),
            });
        }
    }
    *before = now;
}

/// Nobody walks to the enemy's pond without being told.
fn on_our_side(at: WorldPos, houses: &Query<(&Position, &Owner), (With<Building>, Without<Dead>)>) -> bool {
    let nearest = |ours: bool| {
        let of_side = houses.iter().filter(|(_, o)| (o.player_id == LOCAL_PLAYER) == ours);
        of_side.map(|(house, _)| house.world.distance_squared(at)).min()
    };
    nearest(false).is_none_or(|theirs| nearest(true).is_some_and(|ours| ours <= theirs))
}

/// A new worker of the player goes for fish, or for chips once there is fish
/// enough. By itself it would take the nearest heap, and a newcomer ends up
/// with chips and no fish.
fn where_needed(
    campaign: Res<CampaignState>,
    purses: Res<PlayerResources>,
    new: Query<(Entity, &UnitType, &Owner, &Position, &Gathering), Added<Gathering>>,
    mut known: Local<HashSet<Entity>>,
    deposits: Query<(Entity, &Position, &ResourceDeposit)>,
    mut queue: ResMut<CommandQueue>,
) {
    if campaign.phase != CampaignPhase::Inactive {
        known.clear();
        return;
    }
    for (worker, unit, owner, at, job) in &new {
        // Only when it is trained: later the player may have sent it there.
        let first = owner.player_id == LOCAL_PLAYER && unit.kind.is_worker() && known.insert(worker);
        let Some(purse) = purses.players.get(LOCAL_PLAYER as usize).filter(|_| first) else { continue };
        let rich = purse.food > 400 && purse.gpu_cores < 100;
        let needed = if rich { ResourceType::GpuCores } else { ResourceType::Food };
        let nearest = deposits
            .iter()
            .filter(|(.., d)| d.resource_type == needed && d.remaining > 0)
            .min_by_key(|(_, pile, _)| pile.world.distance_squared(at.world));
        if let Some((pile, ..)) = nearest.filter(|_| job.carried_type != needed) {
            queue.push(GameCommand::GatherResource {
                unit_ids: vec![EntityId::from_entity(worker)],
                deposit: EntityId::from_entity(pile),
            });
        }
    }
}

/// The enemies at the player's base: now, and the first time.
#[derive(Resource, Default)]
struct Raid {
    now: usize,
    at: Option<WorldPos>,
    /// When they first came, in seconds, how many they were, and how many
    /// fighters there were to meet them.
    first: Option<(u32, usize, usize)>,
}

/// So near to a building of the player's (tiles) an enemy is at the base.
const AT_THE_BASE: i32 = 7;

fn watch_the_base(
    time: Res<Time>,
    clock: Res<SimClock>,
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    houses: Query<(&Position, &Owner), (With<Building>, Without<Dead>)>,
    units: Query<(&Position, &Owner, &UnitType), Without<Dead>>,
    mut raid: ResMut<Raid>,
    mut next_look: Local<f32>,
) {
    if campaign.phase != CampaignPhase::Inactive || clock.tick < 10 {
        *raid = Raid::default();
        return;
    }
    *next_look -= time.delta_secs();
    if *next_look > 0.0 || *game != GameState::Playing {
        return;
    }
    *next_look = 0.5;
    let near = Fixed::from_num(AT_THE_BASE * AT_THE_BASE);
    let at_the_base = |at: &Position| {
        houses.iter().any(|(h, o)| o.player_id == LOCAL_PLAYER && h.world.distance_squared(at.world) <= near)
    };
    let foes: Vec<WorldPos> = units
        .iter()
        .filter(|(at, o, _)| o.player_id != LOCAL_PLAYER && at_the_base(at))
        .map(|(at, ..)| at.world)
        .collect();
    raid.now = foes.len();
    raid.at = foes.first().copied();
    let mine = units.iter().filter(|(_, o, u)| o.player_id == LOCAL_PLAYER && !u.kind.is_worker()).count();
    match &mut raid.first {
        // The rest of them come a moment later.
        Some((when, many, _)) if clock.tick as u32 / 10 < *when + 15 => *many = foes.len().max(*many),
        None if foes.len() >= 3 => raid.first = Some((clock.tick as u32 / 10, foes.len(), mine)),
        _ => {}
    }
}

/// The most the player had at once: what fell at the end counts as well.
#[derive(Resource, Default)]
struct Most {
    workers: usize,
    fighters: usize,
    barracks: usize,
    towers: usize,
    idle: Idle,
}

/// For how many looks at it a barracks stood there, and trained nobody: for
/// want of food, of beds, or of an order.
#[derive(Default)]
struct Idle {
    stood: u32,
    poor: u32,
    full: u32,
    forgotten: u32,
    last_look: u64,
}

/// Ticks between two looks.
const IDLE_LOOK: u64 = 10;

fn count_people(
    clock: Res<SimClock>,
    setup: Res<SkirmishSetup>,
    purses: Res<PlayerResources>,
    queues: Query<(&Owner, &Building, &ProductionQueue), Without<Dead>>,
    units: Query<(&Owner, &UnitType), Without<Dead>>,
    houses: Query<(&Owner, &Building), Without<Dead>>,
    mut most: ResMut<Most>,
) {
    if clock.tick < 10 {
        *most = Most::default();
    }
    let mine = || units.iter().filter(|(o, _)| o.player_id == LOCAL_PLAYER);
    let workers = mine().filter(|(_, u)| u.kind.is_worker()).count();
    most.workers = most.workers.max(workers);
    most.fighters = most.fighters.max(mine().count() - workers);
    let side = faction_map(setup.mine);
    let have = |kind: BuildingKind| houses.iter().filter(|(o, b)| o.player_id == LOCAL_PLAYER && b.kind == kind).count();
    most.barracks = most.barracks.max(have(side.barracks));
    most.towers = most.towers.max(have(side.defense_tower));

    let mut barracks = queues.iter().filter(|(o, b, _)| o.player_id == LOCAL_PLAYER && b.kind == side.barracks);
    let Some(purse) = purses.players.get(LOCAL_PLAYER as usize) else { return };
    if clock.tick < most.idle.last_look + IDLE_LOOK || barracks.clone().next().is_none() {
        return;
    }
    let idle = &mut most.idle;
    idle.last_look = clock.tick;
    idle.stood += 1;
    if barracks.all(|(.., queue)| queue.queue.is_empty()) {
        let cheapest = building_stats(side.barracks).can_produce.iter().map(|k| base_stats(*k).food_cost).min();
        idle.full += u32::from(purse.supply + room_for_one(&side) > purse.supply_cap);
        idle.poor += u32::from(purse.food < cheapest.unwrap_or(0));
        idle.forgotten += 1;
    }
}

/// How many each side has lost: the player's, the others'.
#[derive(Resource, Default)]
struct Fallen {
    ours: usize,
    theirs: usize,
}

fn count_fallen(clock: Res<SimClock>, dead: Query<&Owner, (Added<Dead>, With<UnitType>)>, mut fallen: ResMut<Fallen>) {
    if clock.tick < 10 {
        *fallen = Fallen::default();
    }
    for owner in &dead {
        let side = if owner.player_id == LOCAL_PLAYER { &mut fallen.ours } else { &mut fallen.theirs };
        *side += 1;
    }
}

/// Says so when an army went and nearly nobody is left of it.
fn tell_the_army_is_gone(
    clock: Res<SimClock>,
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    units: Query<(&Owner, &UnitType), Without<Dead>>,
    houses: Query<(&Owner, &Building, &Position), Without<Dead>>,
    mut most: Local<usize>,
    mut losses: ResMut<Losses>,
) {
    if clock.tick < 10 || campaign.phase != CampaignPhase::Inactive || *game != GameState::Playing {
        *most = 0;
        if campaign.phase == CampaignPhase::Inactive {
            // Of the game before.
            losses.0.clear();
        }
        return;
    }
    let army = units.iter().filter(|(o, u)| o.player_id == LOCAL_PLAYER && !u.kind.is_worker()).count();
    *most = army.max(*most);
    let home = houses.iter().find(|(o, b, _)| o.player_id == LOCAL_PLAYER && b.kind.is_hq());
    if let Some((.., home)) = home
        && *most >= 8
        && army * 4 <= *most
    {
        losses.0.push(Loss { told: "The army is gone. Raise another".into(), at: home.world, good: false });
        *most = army;
    }
}

/// Says so when a pond the player's workers stand at has nothing left.
fn tell_what_is_empty(
    deposits: Query<(&ResourceDeposit, &Position, Has<Berries>), Changed<ResourceDeposit>>,
    workers: Query<(&Owner, &UnitType, &Position), Without<Dead>>,
    setup: Res<SkirmishSetup>,
    mut losses: ResMut<Losses>,
) {
    for (deposit, at, berries) in deposits.iter().filter(|(d, ..)| d.remaining == 0) {
        let near = |p: &Position| p.world.distance_squared(at.world) < Fixed::from_num(25);
        if !workers.iter().any(|(o, u, p)| o.player_id == LOCAL_PLAYER && u.kind.is_worker() && near(p)) {
            continue;
        }
        let told = match deposit.resource_type {
            ResourceType::Food if setup.mine == Faction::Llama => "No scrap left here",
            ResourceType::Food if berries => "The berries are all eaten",
            ResourceType::Food => "The pond is empty",
            ResourceType::GpuCores => "No chips left here",
            ResourceType::Nft => "No monkeys left here",
        };
        losses.0.push(Loss { told: told.into(), at: at.world, good: false });
    }
}

/// What a beaten player would do otherwise, by what was missing most.
fn what_helps(
    setup: &SkirmishSetup,
    raid: &Raid,
    most: &Most,
) -> String {
    let side = faction_map(setup.mine);
    let (barracks, tower) = (side.barracks.display_name(), side.defense_tower.display_name());
    let idle = &most.idle;
    // An army that is gone before they come was lost at their place.
    let lost = raid.first.filter(|(.., mine)| most.fighters >= 8 && mine * 2 < most.fighters);
    let help = if lost.is_some() {
        format!("Keep them together at home until you have {}.", army_to_beat(setup.difficulty, &side).max(most.fighters + 2))
    } else if most.workers < 7 {
        format!("More workers from the start: click {}, press Q.", side.hq.display_name())
    } else if idle.full * 4 > idle.stood {
        format!("The {barracks} had no bed for one more. Build a {} in time.", side.supply.display_name())
    } else if idle.poor * 4 > idle.stood {
        format!("The {barracks} waited for {}. More workers, or the next parcel.", food_word(setup.mine))
    } else if idle.forgotten * 4 > idle.stood {
        format!("The {barracks} had nothing to do. Order several at once.")
    } else if most.barracks < 2 {
        format!("A second {barracks} trains twice as fast.")
    } else if most.towers == 0 {
        format!("A {tower} beside the base shoots for you.")
    } else {
        "Meet them all together, close to your houses.".into()
    };
    let help = if kit::by_finger() { kit::finger_words(&help) } else { help };
    match raid.first {
        Some((when, many, mine)) => {
            let time = format!("{}:{:02}", when / 60, when % 60);
            let before = if lost.is_some() { format!(", of {} before", most.fighters) } else { String::new() };
            format!("They came at {time}, {many} of them. You had {mine} to fight{before}.\n{help}")
        }
        None => help,
    }
}

/// Say what a newcomer would do next: a barracks, room, an army, the enemy.
fn name_the_next_step(
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    setup: Res<SkirmishSetup>,
    purses: Res<PlayerResources>,
    spawns: Res<SpawnPositions>,
    buildings: Query<(&Building, &Owner, Has<UnderConstruction>), Without<Dead>>,
    plans: Query<(&BuildOrder, &Owner)>,
    units: Query<(&UnitType, &Owner), Without<Dead>>,
    (raid, fallen, way): (Res<Raid>, Res<Fallen>, Res<foes_come::OnTheWay>),
    mut advice: ResMut<NextStep>,
    mut goal: ResMut<FreeGoal>,
    mut strong: Local<bool>,
) {
    let plays = *game == GameState::Playing && campaign.phase == CampaignPhase::Inactive;
    let enemy = spawns.positions.iter().find(|(player, _)| *player != LOCAL_PLAYER);
    let purse = purses.players.get(LOCAL_PLAYER as usize);
    let (Some((_, nest)), Some(purse), true) = (enemy, purse, plays) else {
        goal.set_if_neq(FreeGoal(None));
        advice.set_if_neq(NextStep::default());
        *strong = false;
        return;
    };
    let side = faction_map(setup.mine);
    // Some(true) when one stands, Some(false) while it rises or a worker walks there.
    let have = |kind: BuildingKind| {
        let mine = buildings.iter().filter(|(b, o, _)| o.player_id == LOCAL_PLAYER && b.kind == kind);
        let planned = plans
            .iter()
            .any(|(plan, o)| o.player_id == LOCAL_PLAYER && plan.building_kind == kind);
        mine.map(|(.., rises)| !rises).max().or(planned.then_some(false))
    };
    let room_comes = plans.iter().any(|(p, o)| {
        o.player_id == LOCAL_PLAYER && p.building_kind == side.supply
    }) || buildings.iter().any(|(b, o, rises)| {
        o.player_id == LOCAL_PLAYER && b.kind == side.supply && rises
    });
    let army = units
        .iter()
        .filter(|(u, o)| o.player_id == LOCAL_PLAYER && !u.kind.is_worker())
        .count();
    let theirs = units.iter().filter(|(u, o)| o.player_id != LOCAL_PLAYER && !u.kind.is_worker()).count();
    // After a battle that cost them their army, the rest of ours is enough.
    let enough = army_to_beat(setup.difficulty, &side);
    let beaten = fallen.theirs >= 6 && army * 2 >= enough && army >= 2 * theirs;
    let enough = if beaten { army } else { enough };
    // One who falls on the way does not call the others back.
    *strong = army >= enough || *strong && army * 3 >= enough * 2;
    let full = purse.supply + room_for_one(&side) > purse.supply_cap && !room_comes;
    let price = |kind: BuildingKind| building_stats(kind).food_cost;
    let short = |kind: BuildingKind| purse.food < price(kind);
    let step = |text: String, hint: String| FreeStep { text, hint, mark: None };
    let wait_for = |kind: BuildingKind| {
        let food = if setup.mine == Faction::Llama { "Scrap" } else { "Food" };
        let text = format!("{food} for a {}  {}/{}", kind.display_name(), purse.food, price(kind));
        step(text, "Your workers fetch it".into())
    };
    let (home, barracks, room) =
        (side.hq.display_name(), side.barracks.display_name(), side.supply.display_name());
    let coming = way.army.filter(|_| raid.now < 2).map(|army| FreeStep {
        text: format!("{} {} are coming from the {}!", army.many, foes_come::beasts(setup.enemy), army.from),
        hint: "Press V for everybody, then G, and click the arrow".into(),
        mark: Some(WorldPos::from_grid(army.meet_at)),
    });
    let next = coming.unwrap_or_else(|| match have(side.barracks) {
        _ if raid.now > 1 => FreeStep {
            text: format!("They are at your base!  {}", raid.now),
            hint: "Press V for everybody, then G, and click them".into(),
            mark: raid.at,
        },
        _ if *strong => FreeStep {
            text: if beaten {
                format!("They have few left. Break {}", faction_map(setup.enemy).hq.display_name())
            } else {
                format!("Break {}", faction_map(setup.enemy).hq.display_name())
            },
            hint: "Press V for everybody, then G, and click the arrow".into(),
            mark: Some(WorldPos::from_grid(*nest)),
        },
        None if short(side.barracks) => wait_for(side.barracks),
        None => step(format!("Build a {barracks}"), "Press B, then T, and click a free spot".into()),
        Some(false) => {
            step(format!("More workers, more {}", food_word(setup.mine)), format!("Click {home}, press Q"))
        }
        Some(true) if full && short(side.supply) => wait_for(side.supply),
        Some(true) if full => {
            step(format!("Make room: a {room}"), "Press B, then L, and click a free spot".into())
        }
        Some(true) => step(
            format!("Raise an army  {army}/{enough}"),
            format!("Click the {barracks}, press Q or W"),
        ),
    });
    advice.set_if_neq(NextStep(format!("{}. {}", next.text.trim_end_matches('!'), next.hint)));
    goal.set_if_neq(FreeGoal(Some(next)));
}

// ---------------------------------------------------------------------------
// The picker
// ---------------------------------------------------------------------------

const START: Color = Color::srgb(0.13, 0.47, 0.42);
const START_HOVER: Color = Color::srgb(0.17, 0.60, 0.53);
const PANEL: Color = Color::srgba(0.12, 0.16, 0.22, 0.92);
const PANEL_HOVER: Color = Color::srgba(0.18, 0.30, 0.36, 0.96);
const ACCENT: Color = Color::srgb(0.45, 0.85, 0.78);
const PALE: Color = Color::srgb(0.92, 0.94, 0.96);

#[derive(Component)]
struct MenuRoot;

#[derive(Component, Clone, Copy)]
enum MenuButton {
    /// Play as this army.
    Be(usize),
    Fight(usize),
    Level(usize),
    Map(usize),
    Start,
    Back,
}

fn label(text: &str, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextColor(color), TextFont { font_size: size, ..default() })
}

fn spawn_menu(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    commands
        .spawn((
            MenuRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(12.0)),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            kit::Scrolls,
            BackgroundColor(Color::srgb(0.035, 0.05, 0.08)),
            bevy::ui::FocusPolicy::Block,
            Visibility::Hidden,
            ZIndex(160),
        ))
        .with_children(|screen| {
            // In the middle of the window, and from its top where that is too low.
            let middle = Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                margin: UiRect::vertical(Val::Auto),
                flex_shrink: 0.0,
                ..default()
            };
            screen.spawn((Squeezed::Rows, middle)).with_children(|root| spawn_choices(root, &assets, &mut images));
        });
}

/// What a phone makes smaller, so that START stands in its window.
#[derive(Component, Clone, Copy)]
enum Squeezed {
    Rows,
    Picture,
    Line,
    Map,
}

fn squeeze_menu(fit: Res<kit::Fit>, mut parts: Query<(&Squeezed, &mut Node)>) {
    if !fit.is_changed() {
        return;
    }
    for (part, mut node) in &mut parts {
        match part {
            Squeezed::Rows => node.row_gap = Val::Px(if fit.low { 8.0 } else { 18.0 }),
            Squeezed::Picture => {
                let size = Val::Px(if fit.small() { 72.0 } else { 120.0 });
                (node.width, node.height) = (size, size);
            }
            Squeezed::Line => node.display = if fit.low { Display::None } else { Display::Flex },
            Squeezed::Map => node.display = if fit.small() { Display::None } else { Display::Flex },
        }
    }
}

/// Which army is the player's.
#[derive(Component)]
struct MyArmy;

fn spawn_choices(root: &mut ChildSpawnerCommands, assets: &AssetServer, images: &mut Assets<Image>) {
    root.spawn(Node {
        column_gap: Val::Px(8.0),
        align_items: AlignItems::Center,
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            label("YOU", 16.0, PALE),
            Node { margin: UiRect::right(Val::Px(8.0)), ..default() },
        ));
        for (i, army) in ARMIES.iter().enumerate() {
            row.spawn((
                MenuButton::Be(i),
                Button,
                Node {
                    padding: UiRect::all(Val::Px(4.0)),
                    border: UiRect::bottom(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(Color::NONE),
            ))
            .with_child((
                ImageNode::new(assets.load(format!("portraits/{}.png", army.portrait))),
                Node { width: Val::Px(54.0), height: Val::Px(54.0), ..default() },
            ));
        }
        row.spawn((
            MyArmy,
            label("", 14.0, PALE),
            // As wide as the longest, so that the faces stay where they are.
            Node { width: Val::Px(104.0), margin: UiRect::left(Val::Px(8.0)), ..default() },
        ));
    });
    root.spawn((kit::Letters(28.0, 20.0), label("WHO DO YOU FIGHT?", 28.0, PALE)));
    root.spawn(Node {
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(12.0),
        row_gap: Val::Px(12.0),
        ..default()
    })
    .with_children(|row| {
        for (i, foe) in ARMIES.iter().enumerate() {
            row.spawn((
                MenuButton::Fight(i),
                Button,
                Node {
                    width: Val::Px(168.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.0),
                    padding: UiRect::all(Val::Px(12.0)),
                    border: UiRect::bottom(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(Color::NONE),
            ))
            .with_children(|card| {
                card.spawn((
                    ImageNode::new(assets.load(format!("portraits/{}.png", foe.portrait))),
                    Squeezed::Picture,
                    Node::default(),
                ));
                card.spawn(label(foe.name, 16.0, PALE));
                card.spawn((
                    Squeezed::Line,
                    Node::default(),
                    label(foe.line, 12.0, Color::srgb(0.62, 0.70, 0.76)),
                    TextLayout::new_with_justify(Justify::Center),
                ));
            });
        }
    });
    root.spawn(Node { column_gap: Val::Px(10.0), ..default() }).with_children(|row| {
        for (i, (name, _)) in LEVELS.iter().enumerate() {
            row.spawn(small_button(MenuButton::Level(i))).with_child(label(name, 14.0, PALE));
        }
    });
    root.spawn(Node { column_gap: Val::Px(10.0), ..default() }).with_children(|row| {
        for (i, file) in content::ron_names("skirmish").iter().enumerate() {
            let Ok(map) = load_map(i).inspect_err(|e| warn!("{file}: {e}")) else {
                continue;
            };
            let size = Vec2::new(map.width as f32, map.height as f32);
            let picture = images.add(picture_of(&map.to_game_map()));
            row.spawn(small_button(MenuButton::Map(i))).with_children(|button| {
                button.spawn((Squeezed::Map, ImageNode::new(picture), map_picture())).with_children(|picture| {
                    for home in &map.spawn_points {
                        let at = to_minimap(size, WorldPos::from_grid(GridPos::new(home.pos.0, home.pos.1)));
                        picture.spawn(home_dot(at, home.player == 0));
                    }
                });
                button.spawn(label(&map.name, 14.0, PALE));
            });
        }
    });
    root.spawn(Node {
        column_gap: Val::Px(14.0),
        align_items: AlignItems::Center,
        margin: UiRect::top(Val::Px(10.0)),
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            MenuButton::Start,
            Button,
            Node {
                padding: UiRect::axes(Val::Px(56.0), Val::Px(13.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(START),
        ))
        .with_child(label("START", 20.0, PALE));
        row.spawn(small_button(MenuButton::Back)).with_child(label("BACK", 14.0, PALE));
    });
}

fn map_picture() -> Node {
    Node { width: Val::Px(144.0), height: Val::Px(72.0), ..default() }
}

/// Where a side starts, on the picture of a map.
fn home_dot(at: Vec2, mine: bool) -> impl Bundle {
    let color = if mine { ACCENT } else { Color::srgb(0.93, 0.27, 0.25) };
    (
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(at.x * 100.0),
            top: Val::Percent(at.y * 100.0),
            width: Val::Px(9.0),
            height: Val::Px(9.0),
            margin: UiRect { left: Val::Px(-4.5), top: Val::Px(-4.5), ..default() },
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(color),
    )
}

fn small_button(button: MenuButton) -> impl Bundle {
    (
        button,
        Button,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(6.0),
            padding: UiRect::axes(Val::Px(18.0), Val::Px(9.0)),
            border: UiRect::bottom(Val::Px(3.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(Color::NONE),
    )
}

fn update_menu(
    mut open: ResMut<SkirmishMenuOpen>,
    campaign: Res<CampaignState>,
    setup: Res<SkirmishSetup>,
    mut root: Single<&mut Visibility, With<MenuRoot>>,
    mut my_army: Single<&mut Text, With<MyArmy>>,
    mut buttons: Query<(
        &MenuButton,
        &Interaction,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
    )>,
) {
    if open.0 && campaign.phase != CampaignPhase::MainMenu {
        open.0 = false;
    }
    let wanted = if open.0 { Visibility::Inherited } else { Visibility::Hidden };
    root.set_if_neq(wanted);
    if !open.0 {
        return;
    }
    if let Some(army) = ARMIES.iter().find(|a| a.faction == setup.mine) {
        my_army.set_if_neq(Text::new(army.name));
    }
    for (button, interaction, mut color, mut border, mut node) in &mut buttons {
        // Nobody fights their own kind.
        if let MenuButton::Fight(i) = button {
            let display = if ARMIES[*i].faction == setup.mine { Display::None } else { Display::Flex };
            if node.display != display {
                node.display = display;
            }
        }
        color.0 = match (button, *interaction) {
            (MenuButton::Start, Interaction::None) => START,
            (MenuButton::Start, _) => START_HOVER,
            (_, Interaction::None) => PANEL,
            _ => PANEL_HOVER,
        };
        let chosen = match button {
            MenuButton::Be(i) => Some(ARMIES[*i].faction == setup.mine),
            MenuButton::Level(i) => Some(LEVELS[*i].1 == setup.difficulty),
            MenuButton::Map(i) => Some(*i == setup.map),
            MenuButton::Fight(i) => Some(ARMIES[*i].faction == setup.enemy),
            MenuButton::Start | MenuButton::Back => None,
        };
        if let Some(chosen) = chosen {
            *border = BorderColor::all(if chosen { ACCENT } else { Color::NONE });
        }
    }
}

fn press_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut open: ResMut<SkirmishMenuOpen>,
    mut setup: ResMut<SkirmishSetup>,
    mut requests: ResMut<PendingMissionRequest>,
    pressed: Query<(&MenuButton, &Interaction), Changed<Interaction>>,
) {
    if !open.0 {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        open.0 = false;
    }
    for (button, interaction) in &pressed {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match button {
            MenuButton::Be(i) => {
                let before = std::mem::replace(&mut setup.mine, ARMIES[*i].faction);
                // Nobody fights their own kind: they change places.
                if setup.enemy == setup.mine {
                    setup.enemy = before;
                }
            }
            MenuButton::Fight(i) => setup.enemy = ARMIES[*i].faction,
            MenuButton::Start => requests.set(MissionRequest::Skirmish),
            MenuButton::Level(i) => setup.difficulty = LEVELS[*i].1,
            MenuButton::Map(i) => setup.map = *i,
            MenuButton::Back => open.0 = false,
        }
    }
}

// ---------------------------------------------------------------------------
// The end screen
// ---------------------------------------------------------------------------

#[derive(Component)]
struct EndRoot;

#[derive(Component)]
enum EndText {
    Title,
    Reason,
}

#[derive(Component, Clone, Copy)]
enum EndButton {
    Again,
    /// The same once more, one level up after a victory and one down after a defeat.
    Other,
    Title,
}

fn spawn_end_screen(mut commands: Commands) {
    commands
        .spawn((
            EndRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                padding: UiRect::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.78)),
            bevy::ui::FocusPolicy::Block,
            Visibility::Hidden,
            ZIndex(130),
        ))
        .with_children(|root| {
            root.spawn(moments::poster_row()).with_children(|row| {
                row.spawn(moments::poster_place());
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    ..default()
                })
                .with_children(spawn_result);
            });
        });
}

fn spawn_result(card: &mut ChildSpawnerCommands) {
    card.spawn((EndText::Title, kit::Letters(48.0, 34.0), label("", 48.0, PALE)));
    card.spawn((
        EndText::Reason,
        kit::Letters(18.0, 16.0),
        label("", 18.0, PALE),
        TextLayout::new_with_justify(Justify::Center),
    ));
    card.spawn(Node {
        column_gap: Val::Px(12.0),
        row_gap: Val::Px(10.0),
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        margin: UiRect::top(Val::Px(12.0)),
        ..default()
    })
    .with_children(|row| {
        for (button, text) in
            [(EndButton::Again, "PLAY AGAIN"), (EndButton::Other, "TRY ON EASY"), (EndButton::Title, "MAIN MENU")]
        {
            row.spawn((
                button,
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(22.0), Val::Px(12.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
            ))
            .with_child(label(text, 16.0, PALE));
        }
    });
}

/// Before the card comes up one sees the last house fall, for so long.
const LAST_LOOK_SECS: f32 = 2.2;

/// The view goes to where it was decided.
fn look_at_the_end(
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    spawns: Res<SpawnPositions>,
    map: Res<MapResource>,
    mut camera: Single<&mut Transform, With<Camera2d>>,
) {
    let GameState::Victory { winner } = *game else { return };
    if !game.is_changed() || campaign.phase != CampaignPhase::Inactive {
        return;
    }
    if let Some((_, home)) = spawns.positions.iter().find(|(player, _)| *player != winner) {
        let at = crate::renderer::ground::relief::on_ground(&map.map, WorldPos::from_grid(*home));
        camera.translation = at.extend(camera.translation.z);
    }
}

fn update_end_screen(
    time: Res<Time<Real>>,
    mut looked: Local<f32>,
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    setup: Res<SkirmishSetup>,
    clock: Res<SimClock>,
    raid: Res<Raid>,
    (most, fallen): (Res<Most>, Res<Fallen>),
    mut root: Single<&mut Visibility, With<EndRoot>>,
    mut texts: Query<(&EndText, &mut Text, &mut TextColor)>,
    mut buttons: Query<(&EndButton, &mut Node, &Children)>,
    mut labels: Query<&mut Text, Without<EndText>>,
) {
    // Missions end in their debrief; only a skirmish ends here.
    let winner = match *game {
        GameState::Victory { winner } if campaign.phase == CampaignPhase::Inactive => winner,
        _ => {
            *looked = 0.0;
            root.set_if_neq(Visibility::Hidden);
            return;
        }
    };
    *looked += time.delta_secs().min(0.1);
    if *looked < LAST_LOOK_SECS {
        return;
    }
    if !root.set_if_neq(Visibility::Inherited) {
        return;
    }
    let foe = ARMIES.iter().find(|o| o.faction == setup.enemy).map_or("The enemy", |o| o.name);
    let won = winner == LOCAL_PLAYER;
    for (button, mut node, children) in &mut buttons {
        let EndButton::Other = button else { continue };
        // Who has won on the highest level fights the next ones.
        let offer = match next_level(setup.difficulty, won) {
            Some((level, _)) => Some(format!("TRY ON {level}")),
            None => won.then(|| format!("NEXT: {}", next_foe(&setup).name)),
        };
        node.display = if offer.is_some() { Display::Flex } else { Display::None };
        for child in children.iter() {
            if let (Some(offer), Ok(mut text)) = (&offer, labels.get_mut(child)) {
                text.0.clone_from(offer);
            }
        }
    }
    for (which, mut text, mut color) in &mut texts {
        match which {
            EndText::Title => {
                text.0 = if won { "VICTORY" } else { "DEFEAT" }.into();
                color.0 = if won { Color::srgb(1.0, 0.84, 0.0) } else { Color::srgb(1.0, 0.35, 0.3) };
            }
            EndText::Reason => {
                let secs = clock.tick / 10;
                let time = format!("{}:{:02}", secs / 60, secs % 60);
                text.0 = if won {
                    let (theirs, ours) = (fallen.theirs, fallen.ours);
                    format!("{foe} lost their base. {time}\n\nFallen: {theirs} of theirs, {ours} of yours")
                } else {
                    format!("{} is gone. {time}\n\n{}", faction_map(setup.mine).hq.display_name(), what_helps(&setup, &raid, &most))
                };
            }
        }
    }
}

/// The level above, or the one below.
fn next_level(level: AiDifficulty, up: bool) -> Option<(&'static str, AiDifficulty)> {
    let at = LEVELS.iter().position(|(_, l)| *l == level)?;
    if up { LEVELS.get(at + 1).copied() } else { at.checked_sub(1).map(|i| LEVELS[i]) }
}

/// The army after the one that was fought, in the order of the picker.
fn next_foe(setup: &SkirmishSetup) -> &'static Army {
    let at = ARMIES.iter().position(|a| a.faction == setup.enemy).unwrap_or(0);
    let mut others = ARMIES.iter().cycle().skip(at + 1);
    others.find(|a| a.faction != setup.mine).unwrap_or(&ARMIES[0])
}

fn press_end_screen(
    game: Res<GameState>,
    mut setup: ResMut<SkirmishSetup>,
    mut requests: ResMut<PendingMissionRequest>,
    pressed: Query<(&EndButton, &Interaction), Changed<Interaction>>,
) {
    for (button, interaction) in &pressed {
        if *interaction == Interaction::Pressed {
            let won = matches!(*game, GameState::Victory { winner: LOCAL_PLAYER });
            if let EndButton::Other = button {
                match next_level(setup.difficulty, won) {
                    Some((_, level)) => setup.difficulty = level,
                    None => setup.enemy = next_foe(&setup).faction,
                }
            }
            requests.set(match button {
                EndButton::Again | EndButton::Other => MissionRequest::Skirmish,
                EndButton::Title => MissionRequest::QuitToTitle,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: when their pond was empty, the workers walked to the one in
    /// the enemy's base and died there.
    #[test]
    fn nobody_walks_to_the_enemys_pond_by_themselves() {
        let send_idle_worker = |full: i32| {
            let mut world = World::new();
            world.init_resource::<Time>();
            world.insert_resource(GameState::Playing);
            world.init_resource::<CampaignState>();
            world.init_resource::<CommandQueue>();
            let at = |x: i32| Position { world: WorldPos::from_grid(GridPos::new(x, 5)) };
            let house = |kind| Building { kind };
            world.spawn((at(5), Owner { player_id: LOCAL_PLAYER }, house(BuildingKind::TheBox)));
            world.spawn((at(50), Owner { player_id: 1 }, house(BuildingKind::TheGrotto)));
            world.spawn((at(6), Owner { player_id: LOCAL_PLAYER }, UnitType { kind: UnitKind::Pawdler }));
            for x in [8, 48] {
                let remaining = if x == full { 100 } else { 0 };
                world.spawn((at(x), ResourceDeposit { resource_type: ResourceType::Food, remaining }));
            }
            let mut schedule = Schedule::default();
            schedule.add_systems(back_to_work);
            for _ in 0..3 {
                world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs(3));
                schedule.run(&mut world);
            }
            !world.resource::<CommandQueue>().commands.is_empty()
        };
        assert!(send_idle_worker(8), "the pond at home is fished");
        assert!(!send_idle_worker(48), "the enemy's pond is left alone");
    }
}
