//! Regression: The Oath-Breaker's exit and two rings of the Rat King's Maze
//! lay behind ledges without a ramp, and in Triangulation no enemy could reach
//! the player. Three missions nobody could play to the end.

use std::collections::{HashSet, VecDeque};

use cc_core::coords::GridPos;
use cc_core::map::GameMap;
use cc_core::mission::{EnemyWave, MissionDefinition, ObjectiveCondition, UnitSpawn, WaveAiBehavior};
use cc_core::terrain::FactionId;
use cc_sim::campaign::birds::has_wings;
use cc_sim::campaign::water::swims;
use cc_sim::harness::mission_map;

fn reachable(map: &GameMap, from: GridPos) -> HashSet<GridPos> {
    let mut seen = HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        for next in map.neighbors_for_faction(at, FactionId::CatGPT) {
            if map.can_move_between(at, next) && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    seen
}

#[test]
fn goals_and_enemies_can_be_reached() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/campaign");
    let mut faults = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "ron") {
            continue;
        }
        let mission: MissionDefinition =
            ron::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        // Scenes and the Strait move by rules of their own.
        let Some(hero) = mission.player_setup.heroes.first() else { continue };
        if mission.enemy_waves.is_empty() {
            continue;
        }
        let map = mission_map(&mission.map);
        let open = reachable(&map, hero.position);
        for goal in &mission.objectives {
            if let ObjectiveCondition::HeroReachesPos { position, radius, .. } = &goal.condition {
                let near = open.iter().any(|p| {
                    (p.x - position.x).abs() <= *radius && (p.y - position.y).abs() <= *radius
                });
                if !near {
                    faults.push(format!("{}: goal {} is out of reach", mission.id, goal.id));
                }
            }
        }
        let fighting = |w: &&EnemyWave| !matches!(w.ai_behavior, WaveAiBehavior::Backdrop);
        for wave in mission.enemy_waves.iter().filter(fighting) {
            let walks = |u: &&UnitSpawn| {
                !(mission.birds_fly && has_wings(u.kind, None)) && !(mission.swim && swims(u.kind, None))
            };
            for unit in wave.units.iter().filter(walks).filter(|u| !open.contains(&u.position)) {
                let at = unit.position;
                // Birds get at who stands on a rock.
                if mission.birds_fly && map.is_passable_for(at, FactionId::CatGPT) {
                    continue;
                }
                let near = open
                    .iter()
                    .min_by_key(|p| ((p.x - at.x).pow(2) + (p.y - at.y).pow(2), p.y, p.x))
                    .unwrap();
                faults.push(format!(
                    "{}: {:?} of wave {} at {},{} is cut off; {},{} is the nearest open tile",
                    mission.id, unit.kind, wave.wave_id, at.x, at.y, near.x, near.y
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
