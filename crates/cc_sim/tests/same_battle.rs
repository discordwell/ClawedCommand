//! The same orders give the same battle, whatever else lives in the world. The
//! page hangs pictures on the units, takes its time to bury the dead and runs
//! systems of its own beside the simulation: none of it may change a fight, or a
//! battle that somebody played cannot be shown again.
//!
//! A system that takes turns or breaks a tie by the order of a query fails here.
//! Let it go by `Born` instead.

use bevy::prelude::*;

use cc_core::commands::{AbilityTarget, CommandSource, EntityId, GameCommand};
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_sim::ai::MultiAiState;
use cc_sim::ai::fsm::{AiDifficulty, AiState, faction_map};
use cc_sim::ai::head_start::temper;
use cc_sim::harness::battle::{SkirmishMap, mission, skirmish};
use cc_sim::harness::{TheDeadStay, step};
use cc_sim::resources::{CommandQueue, GameState, PlayerResources, SimRng};

/// What the page might hang on somebody.
#[derive(Component)]
struct Picture;
/// Nobody the simulation knows.
#[derive(Component)]
struct Stranger;
#[derive(Component)]
struct Shadow(#[allow(dead_code)] u64);
#[derive(Component)]
#[component(storage = "SparseSet")]
struct Glow;

/// Both sides are the computer's, with the instincts of a player's army too.
fn battle(map: &str, sides: [Faction; 2], level: AiDifficulty) -> App {
    let path = format!("{}/../../assets/skirmish/{map}.ron", env!("CARGO_MANIFEST_DIR"));
    let map: SkirmishMap = ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut app = skirmish(&map, sides[0], sides[1], level);
    let players = (0..).zip(sides).map(|(player_id, side)| AiState {
        player_id,
        difficulty: level,
        profile: temper(side, level),
        fmap: faction_map(side),
        ..default()
    });
    app.insert_resource(MultiAiState { players: players.collect() });
    app
}

/// Everybody by their number: who, whose, where, and how well. And the shots in
/// the air, and the purses.
fn account(world: &mut World) -> Vec<(u32, String)> {
    type Everybody<'a> =
        (&'a Born, &'a Position, Option<&'a Owner>, Option<&'a Health>, Option<&'a UnitType>, Option<&'a ResourceDeposit>);
    let mut all: Vec<(u32, String)> = world
        .query_filtered::<Everybody, Without<Dead>>()
        .iter(world)
        .map(|(born, at, owner, health, unit, heap)| {
            let (owner, left) = (owner.map(|o| o.player_id), heap.map(|h| h.remaining));
            (born.0, format!("{:?} {owner:?} {:?} {:?} {left:?}", unit.map(|u| u.kind), at.world, health.map(|h| h.current)))
        })
        .collect();
    let mut shots = world.query::<(&Position, &Projectile)>();
    all.extend(shots.iter(world).map(|(at, shot)| (u32::MAX - 1, format!("{:?} {}", at.world, shot.damage))));
    all.sort();
    let purses = world.resource::<PlayerResources>().players.iter();
    all.extend(purses.map(|p| (u32::MAX, format!("{} {} {} {}/{}", p.food, p.gpu_cores, p.nfts, p.supply, p.supply_cap))));
    all
}

/// Between two ticks, as if somebody drew it.
fn disturb(world: &mut World, dice: &mut SimRng) {
    let everybody: Vec<(Entity, bool)> =
        world.query_filtered::<(Entity, Has<Dead>), (With<Born>, Without<Stranger>)>().iter(world).collect();
    for (who, dead) in everybody {
        let mut who = world.entity_mut(who);
        match dice.next_bounded(24) {
            0 => drop(who.insert(Picture)),
            1 => drop(who.remove::<Picture>()),
            2 => drop(who.insert(Shadow(1))),
            3 => drop(who.remove::<Shadow>()),
            4 => drop(who.insert(Glow)),
            5 => drop(who.remove::<Glow>()),
            6 | 7 if dead => who.despawn(),
            _ => {}
        }
    }
    let strangers: Vec<Entity> = world.query_filtered::<Entity, With<Stranger>>().iter(world).collect();
    for stranger in strangers {
        if dice.next_bounded(3) == 0 {
            world.despawn(stranger);
        }
    }
    for _ in 0..dice.next_bounded(4) {
        let there = Position { world: WorldPos::zero() };
        if dice.next_bounded(2) == 0 { world.spawn((Stranger, there)) } else { world.spawn(Stranger) };
    }
}

/// Somebody gives player 0 an order now and then, by the numbers of those it is for.
fn order(calm: &mut World, noisy: &mut World, dice: &mut SimRng) {
    let mut ours = Vec::new();
    let mut theirs = Vec::new();
    let mut heaps = Vec::new();
    type Anybody<'a> = (&'a Born, Option<&'a Owner>, Has<UnitType>);
    for (born, owner, unit) in calm.query_filtered::<Anybody, Without<Dead>>().iter(calm).sort::<&Born>() {
        match owner.map(|o| o.player_id) {
            Some(0) if unit => ours.push(*born),
            Some(0) => {}
            Some(_) => theirs.push(*born),
            None => heaps.push(*born),
        }
    }
    if ours.is_empty() || theirs.is_empty() {
        return;
    }
    // Where there is nothing to fetch they are sent at somebody.
    if heaps.is_empty() {
        heaps.clone_from(&theirs);
    }
    let mut some = |from: &[Born]| from[dice.next_bounded(from.len() as u32) as usize];
    let (who, foe, heap): (Vec<Born>, _, _) = ((0..6).map(|_| some(&ours)).collect(), some(&theirs), some(&heaps));
    let target = GridPos::new(4 + dice.next_bounded(40) as i32, 4 + dice.next_bounded(40) as i32);
    let what = dice.next_bounded(7);
    let source = [CommandSource::PlayerInput, CommandSource::AiAgent, CommandSource::Script][what as usize % 3];
    for world in [calm, noisy] {
        let id = |born: &Born| EntityId::from_entity(world.resource::<Births>().entity(*born).unwrap());
        let unit_ids: Vec<EntityId> = who.iter().map(id).collect();
        let order = match what {
            0 => GameCommand::Move { unit_ids, target },
            1 | 2 => GameCommand::AttackMove { unit_ids, target },
            3 => GameCommand::Attack { unit_ids, target: id(&foe) },
            4 => GameCommand::GatherResource { unit_ids, deposit: id(&heap) },
            5 => GameCommand::ActivateAbility { unit_id: unit_ids[0], slot: 0, target: AbilityTarget::Entity(id(&foe)) },
            _ => GameCommand::Stop { unit_ids },
        };
        world.resource_mut::<CommandQueue>().push_sourced(Some(0), source, order);
    }
}

fn plays_the_same(map: &str, sides: [Faction; 2], level: AiDifficulty, ticks: u32) {
    same(&format!("{sides:?} on {map}"), || battle(map, sides, level), ticks);
}

fn same(name: &str, battle: impl Fn() -> App, ticks: u32) {
    let mut calm = battle();
    let mut noisy = battle();
    noisy.insert_resource(TheDeadStay);
    let mut dice = SimRng::new(7);
    let mut orders = SimRng::new(11);
    for tick in 1..=ticks {
        disturb(noisy.world_mut(), &mut dice);
        if tick % 40 == 0 {
            order(calm.world_mut(), noisy.world_mut(), &mut orders);
        }
        step(&mut calm);
        step(&mut noisy);
        let (a, b) = (account(calm.world_mut()), account(noisy.world_mut()));
        if a != b {
            let differs: Vec<_> = a.iter().zip(&b).filter(|(a, b)| a != b).take(6).collect();
            panic!("{name}: not the same battle from tick {tick} on, {} and {} there: {differs:#?}", a.len(), b.len());
        }
        if *calm.world().resource::<GameState>() != GameState::Playing {
            break;
        }
    }
}

#[test]
fn cats_and_mice() {
    plays_the_same("ford", [Faction::CatGpt, Faction::TheClawed], AiDifficulty::Hard, 6000);
}

#[test]
fn badgers_and_crows() {
    plays_the_same("terraces", [Faction::SeekersOfTheDeep, Faction::TheMurder], AiDifficulty::Hard, 6000);
}

#[test]
fn raccoons_and_frogs() {
    plays_the_same("woods", [Faction::Llama, Faction::Croak], AiDifficulty::Medium, 6000);
}

/// The first five minutes of every mission: `cargo test -p cc_sim --test same_battle -- --ignored`.
#[test]
#[ignore]
fn missions() {
    let folder = format!("{}/../../assets/campaign", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.is_file()).collect();
    files.sort();
    let mut bad = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let Ok(def) = ron::from_str::<cc_core::mission::MissionDefinition>(&text) else { continue };
        let name = file.file_stem().unwrap().to_string_lossy().to_string();
        if std::panic::catch_unwind(|| same(&name, || mission(def.clone()).unwrap(), 3000)).is_err() {
            bad += 1;
        }
    }
    assert_eq!(bad, 0);
}

/// Every pair of armies to the end, about a minute.
#[test]
#[ignore]
fn everybody_and_everybody() {
    use Faction::*;
    let all = [CatGpt, TheClawed, SeekersOfTheDeep, TheMurder, Llama, Croak];
    for (i, mine) in all.into_iter().enumerate() {
        for (j, enemy) in all.into_iter().enumerate() {
            let map = ["ford", "terraces", "woods"][(i + j) % 3];
            for level in [AiDifficulty::Medium, AiDifficulty::Hard] {
                plays_the_same(map, [mine, enemy], level, 6000);
            }
        }
    }
}
