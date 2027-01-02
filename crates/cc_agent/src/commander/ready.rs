//! Lieutenants that stand ready: written once, for every army, and steered with
//! flags. A commander takes one in a second, and reads and changes it later.

use std::fmt::Write;

use bevy::prelude::World;

use cc_core::building_stats::building_stats;
use cc_core::unit_stats::base_stats;
use cc_sim::resources::SpawnPositions;

use super::orders::side_of;
use crate::snapshot::GameStateSnapshot;

/// Name, what it does, how often it looks (ticks), and its text.
pub const READY: [(&str, &str, u32, &str); 2] = [
    (
        "quartermaster",
        "runs the base: workers on food and chips, room in time, barracks, towers, fighters one after the other. \
         Flags: workers, chips, barracks, towers, train (\"Hisser,Chonk\"), save",
        10,
        include_str!("../../../../assets/scripts/lieutenants/quartermaster.lua"),
    ),
    (
        "captain",
        "leads the fighters as one body: all at the same enemy, back to the towers when they are too many. \
         Flags: mode (\"defend\", \"attack\", \"hold\"), rally_x, rally_y, goal_x, goal_y; the squad \"own\" it leaves to you",
        4,
        include_str!("../../../../assets/scripts/lieutenants/captain.lua"),
    ),
];

/// The text of one, with the kinds and costs of this army before it.
pub fn text(world: &World, snap: &GameStateSnapshot, name: &str) -> Option<String> {
    let (.., every, lua) = READY.iter().find(|(n, ..)| *n == name)?;
    let side = side_of(snap);
    let fighters: Vec<_> = building_stats(side.barracks).can_produce.to_vec();
    let mut costs = String::new();
    for kind in fighters.iter().chain([&side.worker]) {
        let s = base_stats(*kind);
        let _ = write!(costs, "{kind}={{{},{}}},", s.food_cost, s.gpu_cost);
    }
    for kind in [side.barracks, side.supply, side.defense_tower] {
        let s = building_stats(kind);
        let _ = write!(costs, "{kind}={{{},{}}},", s.food_cost, s.gpu_cost);
    }
    let fighters: Vec<String> = fighters.iter().map(|k| format!("{:?}", k.to_string())).collect();
    let enemy = world
        .get_resource::<SpawnPositions>()
        .and_then(|s| s.positions.iter().find(|(p, _)| *p != snap.player_id).map(|(_, at)| *at));
    let enemy = enemy.map_or("{}".into(), |at| format!("{{x={},y={}}}", at.x, at.y));
    Some(format!(
        "-- @interval: {every}\nlocal SIDE={{hq={:?},barracks={:?},supply={:?},tower={:?},worker={:?},fighters={{{}}}}}\n\
         local COST={{{costs}}}\nlocal ENEMY={enemy}\n{lua}",
        side.hq.to_string(), side.barracks.to_string(), side.supply.to_string(), side.defense_tower.to_string(),
        side.worker.to_string(), fighters.join(","),
    ))
}
