//! Regression: The Oath-Breaker's exit and two rings of the Rat King's Maze
//! lay behind ledges without a ramp, and in Triangulation no enemy could reach
//! the player. Three missions nobody could play to the end.

use std::collections::{HashSet, VecDeque};

use cc_core::coords::GridPos;
use cc_core::map::GameMap;
use cc_core::mission::{MissionDefinition, ObjectiveCondition};
use cc_core::terrain::FactionId;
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
        let open = reachable(&mission_map(&mission.map), hero.position);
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
        for wave in &mission.enemy_waves {
            let cut_off = wave.units.iter().filter(|u| !open.contains(&u.position)).count();
            if cut_off > 0 {
                faults.push(format!("{}: {cut_off} of wave {} cut off", mission.id, wave.wave_id));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
