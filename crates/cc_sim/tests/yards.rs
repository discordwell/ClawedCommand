//! Regressions on bases in missions. In Junkyard Fortification a raid ticked
//! off goals nobody had done and a razed yard was never mentioned; a builder who
//! fell took the price of the house along; in The Long Retreat a box around the
//! army led Zip away from where the story waited for him.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{BuildOrder, Building, BuildingKind, Dead, Health, Owner, Position, UnitKind, UnitType};
use cc_core::coords::GridPos;
use cc_core::math::FIXED_ZERO;
use cc_core::mission::MissionDefinition;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, StepEnd};
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, mission_map, step};
use cc_sim::resources::{CommandQueue, PlayerResources};

/// A field with a yard at 6,4 that one heap holds, and a far home.
fn base(more: &str, waves: &str, triggers: &str, guide: &str) -> App {
    let rows = "\"..............................\",".repeat(9);
    let ron = format!(
        r#"(id: "yards", name: "yards", act: 4, mission_index: 1, map: Drawn(rows: [{rows}]),
        player_setup: (heroes: [(hero_id: Kelpie, position: (x: 26, y: 2), mission_critical: false)],
            units: [(kind: Scrounger, position: (x: 20, y: 4), player_id: 0)],
            buildings: [(kind: TheDumpster, position: (x: 24, y: 4), player_id: 0, pre_built: true),
                        (kind: ScrapHeap, position: (x: 6, y: 4), player_id: 0, pre_built: true)],
            starting_food: 200, starting_gpu: 100, starting_nfts: 0),
        yards: [(id: "west", name: "The West", at: (x: 6, y: 4), radius: 3)],
        guide: [{guide}], {more}
        enemy_waves: [{waves}],
        objectives: [(id: "open", description: "open", primary: true, condition: Manual)], triggers: [{triggers}], dialogue: [],
        briefing_text: "", debrief_text: "")"#
    );
    let mission: MissionDefinition = ron::from_str(&ron).expect("mission RON");
    let mut app = headless_sim_app(mission_map(&mission.map), 1);
    for purse in app.world_mut().resource_mut::<PlayerResources>().players.iter_mut() {
        purse.food = mission.player_setup.starting_food;
        purse.gpu_cores = mission.player_setup.starting_gpu;
    }
    app.world_mut().resource_mut::<CampaignState>().load_mission(mission);
    app.world_mut().run_system_once(mission_setup_system).expect("mission setup");
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
    step(&mut app);
    step(&mut app);
    app
}

fn find(app: &mut App, kind: UnitKind) -> Entity {
    let mut units = app.world_mut().query_filtered::<(Entity, &UnitType, &Owner), Without<Dead>>();
    units.iter(app.world()).find(|(_, u, o)| u.kind == kind && o.player_id == 0).expect("is there").0
}

fn build(app: &mut App, builder: Entity, x: i32) {
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(
        0,
        GameCommand::Build {
            builder: EntityId::from_entity(builder),
            building_kind: BuildingKind::TetanusTower,
            position: GridPos::new(x, 4),
        },
    );
}

#[test]
fn a_yard_is_lost_with_its_last_house_and_won_back_with_a_new_one() {
    let mut app = base("", "", "", "");
    let lost = |app: &App| {
        let campaign = app.world().resource::<CampaignState>();
        (campaign.flags.contains("lost.west"), campaign.counters["yards.held"])
    };
    assert_eq!(lost(&app), (false, 1));
    let mut houses = app.world_mut().query::<(&Building, &mut Health)>();
    for (house, mut health) in houses.iter_mut(app.world_mut()) {
        if house.kind == BuildingKind::ScrapHeap {
            health.current = FIXED_ZERO;
        }
    }
    step(&mut app);
    step(&mut app);
    assert_eq!(lost(&app), (true, 0));
    let worker = find(&mut app, UnitKind::Scrounger);
    build(&mut app, worker, 8);
    for _ in 0..300 {
        step(&mut app);
    }
    assert_eq!(lost(&app), (false, 1), "a tower stands in the yard again");
}

#[test]
fn a_raid_ends_a_step_without_ticking_it_off() {
    let mut app = base(
        "",
        "",
        r#"(id: "raid", condition: AtTick(20), actions: [], once: true)"#,
        r#"(text: "More hands", done: Has(kinds: [Scrounger], at_least: 9), over: Some(TriggerFired("raid"))),
           (text: "Already done", done: Has(kinds: [Scrounger], at_least: 1)),
           (text: "More hands again", done: Has(kinds: [Scrounger], at_least: 9))"#,
    );
    for _ in 0..30 {
        step(&mut app);
    }
    let campaign = app.world().resource::<CampaignState>();
    assert_eq!(campaign.guide_step, 2);
    assert_eq!(campaign.guide_end, Some((0, StepEnd::Over)));
}

#[test]
fn a_builder_who_falls_gives_the_price_back() {
    let mut app = base("", "", "", "");
    let worker = find(&mut app, UnitKind::Scrounger);
    build(&mut app, worker, 8);
    step(&mut app);
    step(&mut app);
    assert!(app.world().get::<BuildOrder>(worker).is_some());
    assert_eq!(app.world().resource::<PlayerResources>().players[0].food, 130);
    app.world_mut().get_mut::<Health>(worker).expect("lives").current = FIXED_ZERO;
    step(&mut app);
    step(&mut app);
    assert_eq!(app.world().resource::<PlayerResources>().players[0].food, 200);
}

#[test]
fn who_carries_for_the_story_cannot_be_led_away() {
    let mut app = base(
        "",
        r#"(wave_id: "zip", trigger: Immediate, ai_behavior: Idle,
            units: [(kind: Ironhide, position: (x: 15, y: 6), player_id: 0)])"#,
        r#"(id: "load", condition: AtTick(3), actions: [Load(wave: "zip", picture: Some("prototype_3"))], once: true)"#,
        "",
    );
    for _ in 0..5 {
        step(&mut app);
    }
    let (zip, kelpie) = (find(&mut app, UnitKind::Ironhide), find(&mut app, UnitKind::Nuisance));
    let unit_ids = [zip, kelpie].map(EntityId::from_entity).to_vec();
    app.world_mut()
        .resource_mut::<CommandQueue>()
        .push_for_player(0, GameCommand::Move { unit_ids, target: GridPos::new(20, 2) });
    for _ in 0..60 {
        step(&mut app);
    }
    let at = |e: Entity| app.world().get::<Position>(e).expect("lives").world.to_grid();
    assert_eq!(at(zip), GridPos::new(15, 6));
    assert!(at(kelpie).x <= 22, "Kelpie goes");
}
