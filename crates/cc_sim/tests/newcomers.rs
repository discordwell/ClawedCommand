//! Regressions from the first people who played acts 1 and 2 without knowing
//! such games. In Counter-raid a whole army clawed at a tunnel, or walked by a
//! plain click among forty mice, and did not strike back; in The False Front an
//! owl shelled the Core Tap for ever while a ring of badgers waited for it, and
//! heroes held talks lying on the ground.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{AttackMoveTarget, Building, Dead, Downed, Health, HeroIdentity, Owner, Position, UnitType};
use cc_core::coords::GridPos;
use cc_core::math::FIXED_ZERO;
use cc_core::mission::MissionDefinition;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, mission_map, step};
use cc_sim::resources::CommandQueue;

/// An open field: what stands on it, who comes, and what happens when.
fn field(units: &str, houses: &str, waves: &str, triggers: &str) -> App {
    let rows = "\"........................................\",".repeat(13);
    let ron = format!(
        r#"(id: "field", name: "field", act: 1, mission_index: 1, map: Drawn(rows: [{rows}]),
        player_setup: (heroes: [(hero_id: Kelpie, position: (x: 2, y: 2), mission_critical: false)],
            units: [{units}], buildings: [{houses}], starting_food: 0, starting_gpu: 0, starting_nfts: 0),
        enemy_waves: [{waves}],
        objectives: [(id: "open", description: "open", primary: true, condition: Manual)], triggers: [{triggers}],
        dialogue: [(speaker: "Kelpie", text: "I am fine.")],
        briefing_text: "", debrief_text: "")"#
    );
    let mission: MissionDefinition = ron::from_str(&ron).expect("mission RON");
    let mut app = headless_sim_app(mission_map(&mission.map), 1);
    app.world_mut().resource_mut::<CampaignState>().load_mission(mission);
    app.world_mut().run_system_once(mission_setup_system).expect("mission setup");
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
    step(&mut app);
    step(&mut app);
    app
}

fn living(app: &mut App, player: u8) -> Vec<EntityId> {
    let mut units = app.world_mut().query_filtered::<(Entity, &Owner), (With<UnitType>, Without<Dead>, Without<HeroIdentity>)>();
    units.iter(app.world()).filter(|(_, o)| o.player_id == player).map(|(e, _)| EntityId::from_entity(e)).collect()
}

fn row(kind: &str, player: u8, at: &[(i32, i32)]) -> String {
    at.iter().map(|(x, y)| format!("(kind: {kind}, position: (x: {x}, y: {y}), player_id: {player}),")).collect()
}

/// Seven cats, and ten mice around a tunnel.
fn by_the_tunnel() -> App {
    let cats = row("Nuisance", 0, &[(6, 4), (6, 5), (6, 6), (6, 7), (7, 4), (7, 5), (7, 6)]);
    let mice = row("Swarmer", 1, &[(22, 3), (22, 5), (22, 7), (24, 2), (24, 8), (26, 2), (26, 8), (28, 3), (28, 5), (28, 7)]);
    let mice = format!("(wave_id: \"mice\", trigger: Immediate, units: [{mice}], ai_behavior: Idle)");
    field(&cats, "(kind: Mousehole, position: (x: 25, y: 5), player_id: 1, pre_built: true, health: Some(900))", &mice, "")
}

#[test]
fn who_claws_at_a_house_turns_round_to_who_bites() {
    let mut app = by_the_tunnel();
    let mut houses = app.world_mut().query_filtered::<Entity, With<Building>>();
    let target = EntityId::from_entity(houses.single(app.world()).expect("one tunnel"));
    let unit_ids = living(&mut app, 0);
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(0, GameCommand::Attack { unit_ids, target });
    for _ in 0..900 {
        step(&mut app);
    }
    assert!(living(&mut app, 1).is_empty(), "the mice are beaten first");
    assert!(houses.iter(app.world()).next().is_none(), "and then the tunnel falls, without another order");
}

#[test]
fn a_crowd_sent_among_enemies_by_a_plain_click_fights_on_the_way() {
    let cats = row("Nuisance", 0, &[(4, 4), (4, 5), (4, 6), (4, 7), (5, 4), (5, 5), (5, 6)]);
    let mice = row("Swarmer", 1, &[(14, 4), (15, 6), (16, 5), (18, 4), (19, 6), (36, 5)]);
    let mice = format!("(wave_id: \"mice\", trigger: Immediate, units: [{mice}], ai_behavior: Idle)");
    let mut app = field(&cats, "", &mice, "");
    let unit_ids = living(&mut app, 0);
    let target = GridPos::new(35, 5);
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(0, GameCommand::Move { unit_ids, target });
    for _ in 0..130 {
        step(&mut app);
    }
    assert!(living(&mut app, 1).len() < 6, "they walk by and let themselves be bitten");
}

#[test]
fn a_crowd_sent_away_from_a_fight_walks() {
    let cats = row("Nuisance", 0, &[(14, 5), (14, 6)]);
    let mice = row("Swarmer", 1, &[(16, 5), (16, 6)]);
    let mice = format!("(wave_id: \"mice\", trigger: Immediate, units: [{mice}], ai_behavior: Idle)");
    let mut app = field(&cats, "", &mice, "");
    let unit_ids = living(&mut app, 0);
    let target = GridPos::new(11, 5);
    app.world_mut().resource_mut::<CommandQueue>().push_for_player(0, GameCommand::Move { unit_ids, target });
    for _ in 0..3 {
        step(&mut app);
    }
    let mut fight = app.world_mut().query_filtered::<&Owner, With<AttackMoveTarget>>();
    assert!(fight.iter(app.world()).all(|o| o.player_id != 0), "one may step back from a fight");
}

#[test]
fn a_house_shelled_from_out_of_sight_is_heard() {
    let badgers = "(kind: Ironhide, position: (x: 12, y: 3), player_id: 0), (kind: Ironhide, position: (x: 12, y: 4), player_id: 0)";
    let tap = "(kind: CoreTap, position: (x: 18, y: 4), player_id: 0, pre_built: true, health: Some(3000))";
    let owl = "(wave_id: \"owl\", trigger: OnTrigger(\"owl\"), units: [(kind: Hootseer, position: (x: 30, y: 9), player_id: 1)], ai_behavior: Raid((x: 20, y: 6)))";
    let comes = "(id: \"owl\", condition: AtTick(80), actions: [SpawnWave(\"owl\")], once: true)";
    let mut app = field(badgers, tap, owl, comes);
    for _ in 0..350 {
        step(&mut app);
    }
    assert!(living(&mut app, 1).is_empty(), "the badgers sat and waited");
}

#[test]
fn who_speaks_in_a_scene_gets_up_for_it() {
    let cat = "(kind: Nuisance, position: (x: 30, y: 9), player_id: 0)";
    let scene = "(id: \"scene\", condition: AtTick(30), actions: [LastOrder, Scene([0])], once: true)";
    let mut app = field(cat, "", "", scene);
    let mut kelpie = app.world_mut().query_filtered::<(&mut Health, Has<Downed>, &Position), With<HeroIdentity>>();
    kelpie.single_mut(app.world_mut()).expect("Kelpie").0.current = FIXED_ZERO;
    for _ in 0..10 {
        step(&mut app);
    }
    assert!(kelpie.single(app.world()).unwrap().1, "the cat is too far away to help");
    for _ in 0..30 {
        step(&mut app);
    }
    assert!(!kelpie.single(app.world()).unwrap().1);
}
