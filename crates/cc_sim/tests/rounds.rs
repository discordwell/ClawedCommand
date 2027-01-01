//! Regression: the crows over the south pond in Four Talks sat still over deep
//! water for ever. Their round was planned for feet, which cannot get there, and
//! who waited under water for them to pass waited in vain.

use std::collections::BTreeMap;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::components::{PatrolWaypoints, Position};
use cc_core::mission::MissionDefinition;
use cc_sim::campaign::birds::Flies;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, mission_map, step};

#[test]
fn birds_go_their_round_over_water() {
    let text = include_str!("../../../assets/campaign/act5_m3_hero_confrontations.ron");
    let mission: MissionDefinition = ron::from_str(text).expect("Four Talks");
    let mut app = headless_sim_app(mission_map(&mission.map), 1);
    let mut campaign = app.world_mut().resource_mut::<CampaignState>();
    // Three talks are behind them: the crows are out.
    campaign.persistent.set_counter("four_talks.heard", 3);
    campaign.load_mission(mission);
    app.world_mut().run_system_once(mission_setup_system).expect("mission setup");
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;

    // Where each of them was seen, from the west most to the east most and so on.
    let mut seen: BTreeMap<Entity, [i32; 4]> = BTreeMap::new();
    for _ in 0..400 {
        step(&mut app);
        let world = app.world_mut();
        let mut crows = world.query_filtered::<(Entity, &Position), (With<PatrolWaypoints>, With<Flies>)>();
        for (crow, at) in crows.iter(world) {
            let at = at.world.to_grid();
            let [west, east, north, south] = seen.entry(crow).or_insert([at.x, at.x, at.y, at.y]);
            (*west, *east) = ((*west).min(at.x), (*east).max(at.x));
            (*north, *south) = ((*north).min(at.y), (*south).max(at.y));
        }
    }
    assert_eq!(seen.len(), 4, "two pairs");
    for [west, east, north, south] in seen.into_values() {
        assert!(east - west >= 6 || south - north >= 6, "one stays between {west},{north} and {east},{south}");
    }
}
