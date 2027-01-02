//! Integration tests for the voice intent system.
//!
//! These tests run `hear_words` against a headless Bevy World with
//! spawned entities, injected voice events, and verify the resulting GameCommands.
//!
//! Voice events now carry full transcription text (e.g. "all attack", "hisser stop")
//! instead of individual keywords. Each event is parsed in one tick.

use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::unit_stats::base_stats;
use cc_sim::resources::{CommandQueue, ControlGroups, MapResource, VoiceOverride};
use cc_voice::events::{Heard, VoiceCommandEvent, VoiceOutcome, VoicePingRequest};
use cc_voice::grammar::VoiceScene;
use cc_voice::words::world::{LeChat, hear_words};

// ---------------------------------------------------------------------------
// Test helpers
// ---------------------------------------------------------------------------

/// Minimal resource to queue voice text for injection.
#[derive(Resource, Default)]
struct VoiceInjectionQueue {
    texts: Vec<String>,
}

/// System that drains VoiceInjectionQueue into VoiceCommandEvent messages.
fn inject_voice_events(
    mut queue: ResMut<VoiceInjectionQueue>,
    mut writer: MessageWriter<VoiceCommandEvent>,
) {
    for text in queue.texts.drain(..) {
        writer.write(VoiceCommandEvent::heard(text));
    }
}

/// Create a headless World + Schedule with the voice intent system wired up.
fn make_voice_sim(map: GameMap) -> (World, Schedule) {
    let mut world = World::new();
    world.insert_resource(CommandQueue::default());
    world.insert_resource(ControlGroups::default());
    world.insert_resource(VoiceOverride::default());
    world.insert_resource(MapResource { map });
    world.insert_resource(CursorGridPos::default());
    world.insert_resource(VoiceInjectionQueue::default());
    world.init_resource::<Messages<VoiceCommandEvent>>();
    world.init_resource::<Messages<VoicePingRequest>>();
    world.init_resource::<Messages<VoiceOutcome>>();
    world.insert_resource(VoiceScene::Rts);
    world.init_resource::<LeChat>();

    let mut schedule = Schedule::new(Update);
    schedule.add_systems((inject_voice_events, hear_words).chain());

    (world, schedule)
}

fn spawn_owned_unit(world: &mut World, grid: GridPos, player_id: u8, kind: UnitKind) -> Entity {
    let stats = base_stats(kind);
    world
        .spawn((
            Position {
                world: WorldPos::from_grid(grid),
            },
            Velocity::zero(),
            GridCell { pos: grid },
            Owner { player_id },
            UnitType { kind },
            Health {
                current: stats.health,
                max: stats.health,
            },
            MovementSpeed { speed: stats.speed },
            AttackStats {
                damage: stats.damage,
                range: stats.range,
                attack_speed: stats.attack_speed,
                cooldown_remaining: 0,
            },
            AttackTypeMarker {
                attack_type: stats.attack_type,
            },
            StatModifiers::default(),
        ))
        .id()
}

fn spawn_building(world: &mut World, grid: GridPos, player_id: u8, kind: BuildingKind) -> Entity {
    world
        .spawn((
            Position {
                world: WorldPos::from_grid(grid),
            },
            Owner { player_id },
            Building { kind },
        ))
        .id()
}

/// Say a full transcription phrase (e.g. "all attack", "hisser stop").
fn say(world: &mut World, text: &str) {
    world
        .resource_mut::<VoiceInjectionQueue>()
        .texts
        .push(text.into());
}

fn drain_commands(world: &mut World) -> Vec<GameCommand> {
    world
        .resource_mut::<CommandQueue>()
        .commands
        .drain(..)
        .map(|qc| qc.command)
        .collect()
}

fn tick(world: &mut World, schedule: &mut Schedule) {
    schedule.run(world);
}

// ---------------------------------------------------------------------------
// Tests: Stop / Hold / Defend
// ---------------------------------------------------------------------------

#[test]
fn voice_stop_issues_stop_command() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    let _u1 = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    let _u2 = spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Hisser);

    say(&mut world, "stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1, "should produce exactly one command");
    assert!(
        matches!(&cmds[0], GameCommand::Stop { unit_ids } if unit_ids.len() == 2),
        "should be a Stop command with 2 units, got: {:?}",
        cmds[0]
    );
}

#[test]
fn voice_hold_issues_hold_position() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);

    say(&mut world, "hold");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    assert!(matches!(&cmds[0], GameCommand::HoldPosition { .. }));
}

#[test]
fn voice_defend_maps_to_hold_position() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);

    say(&mut world, "defend");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    assert!(matches!(&cmds[0], GameCommand::HoldPosition { .. }));
}

// ---------------------------------------------------------------------------
// Tests: Unit filter (full text — "hisser stop" in one event)
// ---------------------------------------------------------------------------

#[test]
fn voice_unit_filter_then_stop() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Hisser);
    spawn_owned_unit(&mut world, GridPos::new(7, 7), 0, UnitKind::Hisser);

    // "hisser stop" — should only stop hissers (2 units), not the chonk
    say(&mut world, "hisser stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(unit_ids.len(), 2, "should target only the 2 hissers");
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Selector keywords
// ---------------------------------------------------------------------------

#[test]
fn voice_army_selector_excludes_workers() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Pawdler);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Pawdler);
    spawn_owned_unit(&mut world, GridPos::new(7, 7), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(8, 8), 0, UnitKind::Hisser);

    say(&mut world, "army stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(unit_ids.len(), 2, "army = non-workers: chonk + hisser");
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

#[test]
fn voice_workers_selector_includes_only_workers() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Pawdler);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(7, 7), 0, UnitKind::Hisser);

    say(&mut world, "workers stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(unit_ids.len(), 1, "workers = only pawdler");
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Nearby selector
// ---------------------------------------------------------------------------

#[test]
fn voice_nearby_filters_by_cursor_distance() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));

    // Near cursor (within 10 tiles of (10,10))
    spawn_owned_unit(&mut world, GridPos::new(8, 8), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(12, 12), 0, UnitKind::Hisser);
    // Far from cursor
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 0, UnitKind::Chonk);

    world.resource_mut::<CursorGridPos>().pos = Some(GridPos::new(10, 10));

    say(&mut world, "nearby stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(
                unit_ids.len(),
                2,
                "nearby should include 2 units within 10 tiles, not the far one"
            );
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

#[test]
fn voice_nearby_without_cursor_falls_back_to_all() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(25, 25), 0, UnitKind::Hisser);

    // No cursor position set (default is None)
    say(&mut world, "nearby stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(unit_ids.len(), 2, "no cursor → fallback to all units");
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

#[test]
fn voice_nearby_boundary_distance_10_included() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));

    // Exactly at Chebyshev distance 10 — should be included
    spawn_owned_unit(&mut world, GridPos::new(20, 10), 0, UnitKind::Chonk);
    // At distance 11 — should be excluded
    spawn_owned_unit(&mut world, GridPos::new(21, 10), 0, UnitKind::Hisser);

    world.resource_mut::<CursorGridPos>().pos = Some(GridPos::new(10, 10));

    say(&mut world, "nearby stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(
                unit_ids.len(),
                1,
                "distance 10 included, distance 11 excluded"
            );
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Enemy filtering (voice commands only affect player's units)
// ---------------------------------------------------------------------------

#[test]
fn voice_commands_exclude_enemy_units() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(10, 10), 1, UnitKind::Chonk); // enemy

    say(&mut world, "stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(unit_ids.len(), 1, "should only include player 0's unit");
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Attack command
// ---------------------------------------------------------------------------

#[test]
fn voice_attack_targets_the_nearest_enemy() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);

    // The nearest of the two, not the empty ground between them.
    spawn_owned_unit(&mut world, GridPos::new(40, 40), 1, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    say(&mut world, "attack");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::AttackMove { unit_ids, target } => {
            assert_eq!(unit_ids.len(), 1);
            assert_eq!(
                *target,
                GridPos::new(40, 40),
                "should target the nearest enemy"
            );
        }
        other => panic!("expected AttackMove, got: {other:?}"),
    }
}

#[test]
fn voice_attack_with_no_enemies_sends_nobody_anywhere() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);

    say(&mut world, "attack");
    tick(&mut world, &mut schedule);

    assert!(drain_commands(&mut world).is_empty());
}

// ---------------------------------------------------------------------------
// Tests: Retreat command
// ---------------------------------------------------------------------------

/// Home is a few steps before the house: on top of it an army hides it, and is
/// clicked for it.
fn before_the_house(at: GridPos, house: GridPos) -> bool {
    (2..=7).contains(&(at.x - house.x).abs().max((at.y - house.y).abs()))
}

#[test]
fn voice_retreat_targets_player_hq() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(30, 30), 0, UnitKind::Hisser);
    spawn_building(&mut world, GridPos::new(5, 5), 0, BuildingKind::TheBox);

    say(&mut world, "retreat");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Move { target, .. } => {
            assert!(before_the_house(*target, GridPos::new(5, 5)), "should retreat to HQ, not {target:?}");
        }
        other => panic!("expected Move, got: {other:?}"),
    }
}

#[test]
fn voice_retreat_targets_non_catgpt_hq() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(30, 30), 0, UnitKind::Hisser);
    // Non-catGPT HQ + a non-HQ building — should retreat to HQ, not the other building
    spawn_building(&mut world, GridPos::new(20, 20), 0, BuildingKind::CatTree);
    spawn_building(&mut world, GridPos::new(5, 5), 0, BuildingKind::TheGrotto);

    say(&mut world, "retreat");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Move { target, .. } => {
            assert!(
                before_the_house(*target, GridPos::new(5, 5)),
                "should retreat to TheGrotto HQ, not CatTree: {target:?}"
            );
        }
        other => panic!("expected Move, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Move with direction (full text)
// ---------------------------------------------------------------------------

/// North is up on the screen: toward smaller x and y. It is counted from
/// where they stand, not from the middle of the map, which once sent a unit
/// in the north-west corner south when told to go north.
#[test]
fn voice_directions_lead_away_from_where_they_stand() {
    for (word, dx, dy) in [("north", -1, -1), ("south", 1, 1), ("east", 1, -1), ("west", -1, 1)] {
        for start in [GridPos::new(30, 30), GridPos::new(14, 14), GridPos::new(50, 50)] {
            let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
            spawn_owned_unit(&mut world, start, 0, UnitKind::Chonk);
            say(&mut world, &format!("move {word}"));
            tick(&mut world, &mut schedule);
            let cmds = drain_commands(&mut world);
            let [GameCommand::Move { target, .. }] = &cmds[..] else { panic!("{word}: {cmds:?}") };
            let (x, y) = (target.x - start.x, target.y - start.y);
            assert!(x * dx > 4 && y * dy > 4, "{word} from {start:?} led to {target:?}");
        }
    }
}

#[test]
fn voice_move_without_direction_goes_toward_enemy() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    say(&mut world, "move");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::AttackMove { target, .. } => {
            assert_eq!(*target, GridPos::new(50, 50), "forward, with claws out");
        }
        other => panic!("expected Move, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Charge (attack-move)
// ---------------------------------------------------------------------------

#[test]
fn voice_charge_issues_attack_move() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    say(&mut world, "charge");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    assert!(
        matches!(&cmds[0], GameCommand::AttackMove { .. }),
        "charge should produce AttackMove, got: {:?}",
        cmds[0]
    );
}

// ---------------------------------------------------------------------------
// Tests: Build command (full text — "tower build" in one event)
// ---------------------------------------------------------------------------

#[test]
fn voice_build_tower_finds_worker_and_site() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    // Player's HQ (needed for faction inference)
    spawn_building(&mut world, GridPos::new(5, 5), 0, BuildingKind::TheBox);
    // Player's worker
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Pawdler);

    world.resource_mut::<CursorGridPos>().pos = Some(GridPos::new(10, 10));

    say(&mut world, "tower build");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Build {
            building_kind,
            position,
            ..
        } => {
            assert_eq!(
                *building_kind,
                BuildingKind::LaserPointer,
                "tower → LaserPointer for catGPT"
            );
            // Should be near cursor (10,10)
            let dist = (position.x - 10).abs().max((position.y - 10).abs());
            assert!(
                dist <= 1,
                "build site should be near cursor, got {position:?}"
            );
        }
        other => panic!("expected Build, got: {other:?}"),
    }
}

#[test]
fn voice_build_without_building_keyword_is_ignored() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_building(&mut world, GridPos::new(5, 5), 0, BuildingKind::TheBox);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Pawdler);

    // Just "build" with no building name
    say(&mut world, "build");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert!(
        cmds.is_empty(),
        "build without building keyword should produce no command"
    );
}

#[test]
fn voice_build_uses_faction_buildings() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    // Croak HQ → should use Croak buildings
    spawn_building(&mut world, GridPos::new(5, 5), 0, BuildingKind::TheGrotto);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Ponderer);

    world.resource_mut::<CursorGridPos>().pos = Some(GridPos::new(10, 10));

    say(&mut world, "barracks build");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Build { building_kind, .. } => {
            assert_eq!(
                *building_kind,
                BuildingKind::SpawningPools,
                "barracks → SpawningPools for Croak"
            );
        }
        other => panic!("expected Build, got: {other:?}"),
    }
}

#[test]
fn voice_build_selects_nearest_worker() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_building(&mut world, GridPos::new(5, 5), 0, BuildingKind::TheBox);
    let far_worker = spawn_owned_unit(&mut world, GridPos::new(25, 25), 0, UnitKind::Pawdler);
    let near_worker = spawn_owned_unit(&mut world, GridPos::new(9, 9), 0, UnitKind::Pawdler);

    world.resource_mut::<CursorGridPos>().pos = Some(GridPos::new(10, 10));

    say(&mut world, "tower build");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Build { builder, .. } => {
            assert_eq!(
                *builder,
                EntityId(near_worker.to_bits()),
                "should pick the nearest worker (9,9), not the far one (25,25)"
            );
            assert_ne!(*builder, EntityId(far_worker.to_bits()));
        }
        other => panic!("expected Build, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Cancel clears pending state (within one utterance)
// ---------------------------------------------------------------------------

#[test]
fn voice_cancel_clears_pending_state() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Hisser);

    // "hisser cancel stop" — cancel should clear the hisser filter,
    // so stop targets all units
    say(&mut world, "hisser cancel stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(unit_ids.len(), 2, "cancel should clear filter → all units");
        }
        other => panic!("expected Stop, got: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Tests: Full text phrases (Whisper-style output)
// ---------------------------------------------------------------------------

#[test]
fn voice_all_attack_in_one_phrase() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    say(&mut world, "all attack");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    assert!(matches!(&cmds[0], GameCommand::AttackMove { .. }));
}

#[test]
fn voice_army_move_south_in_one_phrase() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Pawdler);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);

    say(&mut world, "army move south");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Move { unit_ids, target } => {
            assert_eq!(unit_ids.len(), 1, "army excludes workers (pawdler)");
            assert!(target.x > 6 && target.y > 6, "south is down the screen: {target:?}");
        }
        other => panic!("expected Move, got: {other:?}"),
    }
}

#[test]
fn voice_no_action_keyword_produces_nothing() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);

    // No action keyword in the text
    say(&mut world, "hisser north");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert!(cmds.is_empty(), "no action keyword → no command");
}

#[test]
fn voice_whisper_filler_words_ignored() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);

    // Whisper might add filler — unrecognized words should be skipped
    say(&mut world, "um uh stop please");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    assert!(matches!(&cmds[0], GameCommand::Stop { .. }));
}

// ---------------------------------------------------------------------------
// Tests: No units = no command
// ---------------------------------------------------------------------------

#[test]
fn voice_command_with_no_units_produces_nothing() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    // No units spawned

    say(&mut world, "stop");
    tick(&mut world, &mut schedule);

    let cmds = drain_commands(&mut world);
    assert!(cmds.is_empty(), "no units → no command");
}

// ---------------------------------------------------------------------------
// Tests: Player ID tagging
// ---------------------------------------------------------------------------

#[test]
fn voice_commands_tagged_with_player_0() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);

    say(&mut world, "stop");
    tick(&mut world, &mut schedule);

    let raw = &world.resource::<CommandQueue>().commands;
    assert_eq!(raw.len(), 1);
    assert_eq!(
        raw[0].player_id,
        Some(0),
        "voice commands should be tagged with player_id 0"
    );
}

// ---------------------------------------------------------------------------
// Tests: Multiple commands in separate events
// ---------------------------------------------------------------------------

#[test]
fn voice_consecutive_commands_are_independent() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Hisser);

    // First command: filter to hissers
    say(&mut world, "hisser stop");
    tick(&mut world, &mut schedule);
    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => assert_eq!(unit_ids.len(), 1),
        _ => panic!("expected Stop"),
    }

    // Second command: no filter — targets all units
    // (no cross-tick accumulation anymore)
    say(&mut world, "stop");
    tick(&mut world, &mut schedule);
    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        GameCommand::Stop { unit_ids } => {
            assert_eq!(unit_ids.len(), 2, "second command should target all units");
        }
        _ => panic!("expected Stop"),
    }
}

// ---------------------------------------------------------------------------
// Regressions: what the 2026-12-05 voice audit found
// ---------------------------------------------------------------------------

fn unit_ids_of(cmd: &GameCommand) -> Vec<EntityId> {
    match cmd {
        GameCommand::AttackMove { unit_ids, .. }
        | GameCommand::Move { unit_ids, .. }
        | GameCommand::Stop { unit_ids }
        | GameCommand::HoldPosition { unit_ids }
        | GameCommand::Select { unit_ids }
        | GameCommand::SetControlGroup { unit_ids, .. } => unit_ids.clone(),
        GameCommand::Deselect => Vec::new(),
        other => panic!("command has no unit list: {other:?}"),
    }
}

fn id(e: Entity) -> EntityId {
    EntityId(e.to_bits())
}

#[test]
fn plural_unit_name_commands_only_that_kind() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    let hisser = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    for text in ["hissers attack", "Hisser's, attack!", "hisers attack"] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert_eq!(cmds.len(), 1, "{text}");
        assert_eq!(
            unit_ids_of(&cmds[0]),
            vec![id(hisser)],
            "{text}: only the hisser"
        );
    }
}

#[test]
fn misheard_unit_name_never_widens_to_all_units() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    // Whisper's real mishearings of "pawdlers gather" and "army attack",
    // a made-up name, and a unit of a faction the player has none of.
    // Then names Whisper turned into small words: "hissers attack" heard as
    // "This is attack." by both models, "yowlers attack" as "your attack",
    // "chonks" as a building ("junk"), and bare pronouns.
    for text in [
        "toddlers attack",
        "i'll be attacked",
        "blorps stop",
        "nibblets attack",
        "This is attack.",
        "these are attack",
        "they attack",
        "it retreats",
        "your attack",
        "you, fall back",
        "junk attack",
        // Recorded mishearings: "yowlers move east" as "Now let's move
        // east.", "yowlers retreat" as "North,
        // retreat.", "yowlers attack" as "Now is attack.", "group one" as
        // "Go one.", "pawdlers gather" as "Hold. Let's gather." (the second
        // verb is the order: workers gather, no unit command) and "all
        // attack" as "Hold attack.". Then "group two attack" with "group"
        // dropped, a direction, a meta word, a lone conjunction, and lead-ins
        // Whisper writes for names ("let's" for the "-lers" of yowlers).
        "North, retreat.",
        "Go one.",
        "Hold. Let's gather.",
        "Hold attack.",
        "Two attack.",
        "2 attack",
        "20 attack",
        "North, attack!",
        "Base attack.",
        "Not attack.",
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        // It may be taken for the name it sounds like, and never for everybody.
        let sent: usize = cmds.iter().map(|c| unit_ids_of(c).len()).sum();
        assert!(sent <= 1, "{text:?} must not be an order for all, got {cmds:?}");
    }
    // What one says before an order is no name, unless it may be yowlers.
    for text in ["let's attack", "now let's move east", "so attack", "yeah, fall back", "the attack", "oh my god, run", "Now, move, move!"] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert_eq!(cmds.iter().map(|c| unit_ids_of(c).len()).sum::<usize>(), 2, "{text:?}: {cmds:?}");
    }
    spawn_owned_unit(&mut world, GridPos::new(7, 7), 0, UnitKind::Yowler);
    for text in ["let's attack", "Now let's move east."] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert!(cmds.is_empty(), "{text:?} may be the yowlers, got {cmds:?}");
    }
}

#[test]
fn whisper_split_plural_still_names_the_units() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    let nuisance = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Nuisance);
    let hisser = spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Hisser);
    let chonk = spawn_owned_unit(&mut world, GridPos::new(7, 7), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);
    spawn_building(&mut world, GridPos::new(10, 12), 0, BuildingKind::TheBox);

    // Whisper writes "nuisances fall back" as "Nuisance is fall back." about
    // half the time with base.en, and every time with tiny.en.
    for (text, unit) in [
        ("Nuisance is fall back.", nuisance),
        ("Nuisance is full back.", nuisance),
        ("Hissers is attack.", hisser),
        ("Chonks are charging.", chonk),
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert_eq!(cmds.len(), 1, "{text:?}: {cmds:?}");
        assert_eq!(unit_ids_of(&cmds[0]), vec![id(unit)], "{text:?}");
    }
}

#[test]
fn except_never_turns_into_the_units_it_excludes() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    let hisser = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    let chonk = spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    // "everyone except hissers" used to send the hissers.
    for (text, sent) in [
        ("everyone except hissers attack", chonk),
        ("everyone attack except the hissers", chonk),
        ("attack with everyone except the chonks", hisser),
        ("all not chonks retreat", hisser),
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert_eq!(cmds.len(), 1, "{text:?}: {cmds:?}");
        assert_eq!(unit_ids_of(&cmds[0]), vec![id(sent)], "{text:?}");
    }
    // An exception nobody understands keeps everyone home.
    for text in ["everyone attack except the zebras", "everyone except blorps attack"] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert!(cmds.is_empty(), "{text:?} must do nothing, got {cmds:?}");
    }
}

#[test]
fn compound_orders_keep_their_meaning() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    // Two verbs usually mean Whisper turned a name into a verb, so a second
    // verb stops the command. These pairs are one order.
    let hold = |c: &GameCommand| matches!(c, GameCommand::HoldPosition { .. });
    let stop = |c: &GameCommand| matches!(c, GameCommand::Stop { .. });
    let attack = |c: &GameCommand| matches!(c, GameCommand::AttackMove { .. });
    let cases: [(&str, &dyn Fn(&GameCommand) -> bool); 6] = [
        ("hold your fire", &hold),
        ("hold fire", &hold),
        ("cease fire", &stop),
        ("stop moving", &stop),
        ("stop attacking", &stop),
        ("attack move", &attack),
    ];
    for (text, want) in cases {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert!(matches!(&cmds[..], [c] if want(c)), "{text:?}: {cmds:?}");
    }
}

#[test]
fn lead_in_words_still_address_everyone() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    let hisser = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    let chonk = spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    for text in [
        "hey guys, attack",
        "okay everyone, fall back now",
        "you guys retreat",
        "no no no, fall back!",
        "uh, please stop",
        "come on, attack",
        "all right, charge",
        "alright, charge",
        "your troops, hold the line",
        "oh no, fall back!",
        "quick, retreat",
        "everyone is attacking",
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert_eq!(cmds.len(), 1, "{text:?}: {cmds:?}");
        let mut ids = unit_ids_of(&cmds[0]);
        ids.sort_by_key(|e| e.0);
        let mut want = vec![id(hisser), id(chonk)];
        want.sort_by_key(|e| e.0);
        assert_eq!(ids, want, "{text:?}: all own units");
    }
    for text in [
        "the hissers attack",
        "those hissers, retreat",
        "okay my hissers attack",
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert_eq!(cmds.len(), 1, "{text:?}: {cmds:?}");
        assert_eq!(
            unit_ids_of(&cmds[0]),
            vec![id(hisser)],
            "{text:?}: only the hisser"
        );
    }
}

#[test]
fn group_number_commands_only_that_group() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    let first = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    let second = spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Hisser);
    let chonk = spawn_owned_unit(&mut world, GridPos::new(7, 7), 0, UnitKind::Chonk);
    let enemy = spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);
    world.resource_mut::<ControlGroups>().groups[1] = vec![id(first), id(chonk), id(enemy)];

    for text in [
        "group one attack",
        "group 1, attack",
        "control group one fall back",
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert_eq!(cmds.len(), 1, "{text:?}: {cmds:?}");
        let mut ids = unit_ids_of(&cmds[0]);
        ids.sort_by_key(|e| e.0);
        let mut want = vec![id(first), id(chonk)];
        want.sort_by_key(|e| e.0);
        assert_eq!(
            ids,
            want,
            "{text:?}: group 1's own units, not {:?}",
            id(second)
        );
    }

    // A unit name narrows the group.
    say(&mut world, "group one hissers attack");
    tick(&mut world, &mut schedule);
    let cmds = drain_commands(&mut world);
    assert_eq!(cmds.len(), 1, "{cmds:?}");
    assert_eq!(unit_ids_of(&cmds[0]), vec![id(first)]);

    // An empty group, or no number, commands nobody.
    for text in ["group two attack", "group attack"] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert!(cmds.is_empty(), "{text:?} must do nothing, got {cmds:?}");
    }

    // Assigning still takes all units, and recall still recalls.
    say(&mut world, "set group two");
    tick(&mut world, &mut schedule);
    let cmds = drain_commands(&mut world);
    assert!(
        matches!(&cmds[..], [GameCommand::SetControlGroup { group: 2, unit_ids }] if unit_ids.len() == 3),
        "{cmds:?}"
    );
}

#[test]
fn spoken_and_written_group_numbers_are_the_same() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);

    for (text, want) in [
        ("set group 2", 2),
        ("set group two", 2),
        ("Set group to.", 2),
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert!(
            matches!(&cmds[..], [GameCommand::SetControlGroup { group, .. }] if *group == want),
            "{text}: {cmds:?}"
        );
    }
    let hisser = world.query_filtered::<Entity, With<UnitType>>().single(&world).unwrap();
    world.resource_mut::<ControlGroups>().groups[1] = vec![id(hisser)];
    for text in ["group 1", "group one", "Group 1."] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert!(
            matches!(&cmds[..], [GameCommand::RecallControlGroup { group: 1 }]),
            "{text}: {cmds:?}"
        );
    }
}

#[test]
fn retreat_synonyms_retreat() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(30, 30), 0, UnitKind::Hisser);
    spawn_building(&mut world, GridPos::new(10, 12), 0, BuildingKind::TheBox);

    for text in ["fall back", "Pull back!", "fallback", "everyone retreat"] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        assert!(
            matches!(&cmds[..], [GameCommand::Move { target, .. }] if before_the_house(*target, GridPos::new(10, 12))),
            "{text}: {cmds:?}"
        );
    }
}

#[test]
fn voice_buff_refreshes_instead_of_stacking() {
    use cc_core::status_effects::{StatusEffectId, StatusEffects};

    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    let hisser = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    for _ in 0..3 {
        say(&mut world, "all attack");
        tick(&mut world, &mut schedule);
    }
    let effects = world.get::<StatusEffects>(hisser).expect("buffed");
    let speed_buffs = effects
        .effects
        .iter()
        .filter(|e| e.effect == StatusEffectId::SpeedBuff)
        .count();
    assert_eq!(speed_buffs, 1, "three attack calls, one buff: {effects:?}");
}

#[test]
fn rts_commands_only_act_in_rts_scenes() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(20, 20), 1, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);

    // In the dream office Kell is a player-0 unit; RTS voice must not move him.
    for scene in [VoiceScene::Explore, VoiceScene::Strait, VoiceScene::Off] {
        world.insert_resource(scene);
        say(&mut world, "all attack");
        tick(&mut world, &mut schedule);
        assert!(drain_commands(&mut world).is_empty(), "{scene:?}");
    }
    world.insert_resource(VoiceScene::Rts);
    say(&mut world, "all attack");
    tick(&mut world, &mut schedule);
    assert_eq!(drain_commands(&mut world).len(), 1);
}

/// Found by the commander verifier: "selected attack" with nothing selected
/// was refused by the grammar, then treated as free speech, so the starter
/// basic_attack (intent "attack") sent the whole army. A refused order is not
/// talk; only words with no order in them are.
///
/// Found by the second verifier: speech addressed to the commander that holds
/// an order verb ("claude please attack the left flank") was refused, so it
/// never reached the commander. An order the grammar could not finish is
/// passed on as unparsed speech.
#[test]
fn each_utterance_is_an_order_talk_or_unparsed() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(20, 20), 1, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Chonk);

    let texts = [
        "selected attack",
        "hissers attack",
        "good morning how are you",
        "all attack",
        "claude please attack the left flank",
        "claude build more hissers",
    ];
    for text in texts {
        say(&mut world, text);
    }
    tick(&mut world, &mut schedule);
    let outcomes: Vec<VoiceOutcome> = world
        .resource_mut::<Messages<VoiceOutcome>>()
        .drain()
        .collect();
    let kinds: Vec<(&str, bool, Heard)> = outcomes
        .iter()
        .map(|o| (o.text.as_str(), o.result.is_ok(), o.heard))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("selected attack", false, Heard::Order),
            ("hissers attack", false, Heard::Order),
            ("good morning how are you", true, Heard::Talk),
            ("all attack", true, Heard::Order),
            ("claude please attack the left flank", false, Heard::Unparsed),
            ("claude build more hissers", false, Heard::Unparsed),
        ]
    );
}

#[test]
fn voice_off_missions_refuse_rather_than_chat() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    world.insert_resource(cc_sim::campaign::mutator_state::ControlRestrictions {
        voice_enabled: false,
        ..Default::default()
    });
    say(&mut world, "everyone attack");
    say(&mut world, "hello there");
    tick(&mut world, &mut schedule);
    let outcomes: Vec<VoiceOutcome> = world
        .resource_mut::<Messages<VoiceOutcome>>()
        .drain()
        .collect();
    assert_eq!(outcomes.len(), 2);
    assert!(outcomes.iter().all(|o| o.result.is_err() && o.heard == Heard::Order), "{outcomes:?}");
}

/// Regression (wave-1 voice verifier): after the verb, "all <name>" with the
/// name misheard became an order for every unit. Whisper's real output for
/// "attack with all chonks", "select all hissers" and friends, then the same
/// shape for other verbs. None may command anyone.
#[test]
fn misheard_name_after_the_verb_never_widens() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(7, 7), 0, UnitKind::Nuisance);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);

    for text in [
        "Attack with all shots.",
        "Attack with all monsters.",
        "Attack with all your senses.",
        "Select all yamas.",
        "Select all hitters.",
        "Select all hisons.",
        "Attack with all hisons.",
        "Retreat all hisons.",
        "Move all hisons north.",
        "Set all hisons to group one.",
        "attack with idle hisons",
        "attack with the nearby hisons",
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        let sent: usize = cmds.iter().map(|c| unit_ids_of(c).len()).sum();
        assert!(sent <= 1, "{text:?} must not be an order for all, got {cmds:?}");
    }
}

/// The fix for the test above must not stop the ways players address
/// everyone after the verb.
#[test]
fn selectors_after_the_verb_still_address_everyone() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(64, 64));
    let hisser = spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    let chonk = spawn_owned_unit(&mut world, GridPos::new(6, 6), 0, UnitKind::Chonk);
    spawn_owned_unit(&mut world, GridPos::new(50, 50), 1, UnitKind::Chonk);
    let mut everyone = vec![id(hisser), id(chonk)];
    everyone.sort_by_key(|e| e.0);

    for text in [
        "attack with everyone",
        "attack with everyone now",
        "charge, everyone",
        "attack with all",
        "attack with all of them",
        "retreat all units",
        "move all north",
        "select all",
        "Select all units.",
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        let cmds = drain_commands(&mut world);
        let order = cmds
            .iter()
            .find(|c| !matches!(c, GameCommand::Deselect))
            .unwrap_or_else(|| panic!("{text:?}: no order in {cmds:?}"));
        let mut ids = unit_ids_of(order);
        ids.sort_by_key(|e| e.0);
        assert_eq!(ids, everyone, "{text:?}: {cmds:?}");
    }
    say(&mut world, "attack with all hissers");
    tick(&mut world, &mut schedule);
    let cmds = drain_commands(&mut world);
    assert!(
        matches!(&cmds[..], [c] if unit_ids_of(c) == vec![id(hisser)]),
        "{cmds:?}"
    );
}

/// Regression (wave-1 voice verifier): the second-verb rule took "attack",
/// "guard" and "scout" in the object of build, train and research for a
/// misheard name and refused the order.
#[test]
fn verbs_inside_an_object_keep_the_first_verb() {
    use cc_voice::intent::parse_voice_text;
    for (text, want) in [
        ("research attack damage", "Research damage"),
        ("upgrade attack damage", "Research damage"),
        ("research attack speed", "Research speed"),
        ("upgrade attack", "Research damage"),
        ("build a guard tower", "Build defense tower"),
        ("build a guard", "Build defense tower"),
        ("train a scout", "Train mouser"),
        ("train scouts", "Train mouser"),
        // Unchanged: a second verb after a unit order is still a misheard name.
        ("Hold. Let's gather.", "Workers: gather"),
    ] {
        assert_eq!(
            parse_voice_text(text).describe().as_deref(),
            Some(want),
            "{text:?}"
        );
    }
    for text in ["Hold attack.", "go attack", "Build attack."] {
        assert_eq!(parse_voice_text(text).describe(), None, "{text:?}");
    }
    // A roster with no scout trains nothing, not a worker.
    let mice = [UnitKind::Nibblet, UnitKind::Swarmer, UnitKind::Shrieker];
    let parsed = cc_voice::intent::parse_voice_command("train a scout", &mice);
    assert_eq!(parsed.unheard_word(), Some("scout"), "{parsed:?}");
}

/// Full unit names parse, and labels read right ("Mechs", not "Meches").
#[test]
fn full_unit_names_and_plural_labels() {
    use cc_voice::intent::parse_voice_text;
    for (text, want) in [
        ("flying foxes attack", "Foxes: attack"),
        ("mech commander, hold", "Mechs: hold"),
        ("ferret sappers retreat", "Sappers: retreat"),
        ("mech attack", "Mechs: attack"),
    ] {
        assert_eq!(
            parse_voice_text(text).describe().as_deref(),
            Some(want),
            "{text:?}"
        );
    }
}

/// Words that made no command are answered with the closest one.
#[test]
fn no_command_names_the_closest_one() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    spawn_owned_unit(&mut world, GridPos::new(5, 5), 0, UnitKind::Hisser);
    for (text, want) in [
        ("Hold my bag.", "Try \"hold position\"."),
        ("Full bag of it.", "Try \"fall back\"."),
    ] {
        say(&mut world, text);
        tick(&mut world, &mut schedule);
        assert!(drain_commands(&mut world).is_empty(), "{text:?}");
        let outcomes: Vec<VoiceOutcome> = world
            .resource_mut::<Messages<VoiceOutcome>>()
            .drain()
            .collect();
        assert_eq!(outcomes.len(), 1, "{text:?}: {outcomes:?}");
        let said = outcomes[0].result.as_ref().expect_err(text);
        assert!(said.ends_with(want), "{text:?}: {said}");
    }
}

/// A verb said twice is a yell, not a misheard name: it orders everyone.
/// (Documented in VOICE.md as the one deliberate widening.)
#[test]
fn a_repeated_verb_is_a_yell() {
    use cc_voice::intent::parse_voice_text;
    for (text, want) in [
        ("Charge, charge!", "All units: charge"),
        ("attack attack attack", "All units: attack"),
    ] {
        assert_eq!(
            parse_voice_text(text).describe().as_deref(),
            Some(want),
            "{text:?}"
        );
    }
}

/// Regression (a player in Triangulation): people listed before a verb went to
/// the order before, where they were dropped without a word, and "the other
/// hissers" were all hissers.
#[test]
fn a_split_army_goes_where_each_part_was_sent() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    for i in 0..4 {
        spawn_owned_unit(&mut world, GridPos::new(10 + i, 10), 0, UnitKind::Hisser);
    }
    for i in 0..2 {
        spawn_owned_unit(&mut world, GridPos::new(10 + i, 12), 0, UnitKind::Chonk);
    }
    let sent = |world: &mut World| -> Vec<usize> {
        let orders = drain_commands(world);
        orders.iter().filter_map(|o| o.unit_ids().map(Vec::len)).collect()
    };
    let type_in = |world: &mut World, text: &str| {
        world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed(text));
    };
    type_in(&mut world, "two hissers go north, two hissers and the chonks go south");
    tick(&mut world, &mut schedule);
    assert_eq!(sent(&mut world), [2, 4]);
    type_in(&mut world, "two hissers go north, the other hissers go south");
    tick(&mut world, &mut schedule);
    assert_eq!(sent(&mut world), [2, 2]);
}

/// Regression: "No Jinx here", with Jinx on the perch in front of them, and
/// "pick up the glitter" only picked the magpies.
#[test]
fn a_hero_of_the_other_side_can_be_walked_up_to_and_glitter_is_for_magpies() {
    use cc_core::hero::HeroId;
    use cc_sim::campaign::thief::Glitter;
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    let crow = spawn_owned_unit(&mut world, GridPos::new(10, 10), 0, UnitKind::Rookclaw);
    let magpie = spawn_owned_unit(&mut world, GridPos::new(11, 10), 0, UnitKind::Magpike);
    let jinx = spawn_owned_unit(&mut world, GridPos::new(16, 10), 1, UnitKind::Magpike);
    world.entity_mut(jinx).insert(Look::Hero(HeroId::Jinx));
    world.spawn((Glitter { by: 1 }, Position { world: WorldPos::from_grid(GridPos::new(12, 14)) }));
    let mut order = |text: &str| {
        world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed(text));
        tick(&mut world, &mut schedule);
        drain_commands(&mut world)
    };

    let walk = order("go up to Jinx");
    let [GameCommand::Move { unit_ids, target }] = &walk[..] else { panic!("{walk:?}") };
    assert_eq!((unit_ids.len(), *target), (2, GridPos::new(16, 10)));

    let chase = order("catch Jinx");
    assert!(matches!(chase[..], [GameCommand::Attack { target, .. }] if target == id(jinx)), "{chase:?}");

    let sweep = order("pick up the glitter");
    let [GameCommand::Move { unit_ids, target }] = &sweep[..] else { panic!("{sweep:?}") };
    assert_eq!((&unit_ids[..], *target), (&[id(magpie)][..], GridPos::new(12, 14)));
    assert!(!unit_ids.contains(&id(crow)));
}

/// Regression: the hint was to send a hero who lay on the ground, and a walk
/// over to that hero, which gets them up again, was not understood. And
/// "everybody go" took Ironjaw along, who stays behind in the story.
#[test]
fn who_has_fallen_or_only_watches_gets_no_orders_but_can_be_walked_up_to() {
    use cc_core::hero::HeroId;
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    let frog = spawn_owned_unit(&mut world, GridPos::new(10, 10), 0, UnitKind::Gulper);
    let kelpie = spawn_owned_unit(&mut world, GridPos::new(16, 10), 0, UnitKind::Nuisance);
    world.entity_mut(kelpie).insert((
        HeroIdentity { hero_id: HeroId::Kelpie, mission_critical: true },
        Downed { help_needed: 20 },
    ));
    let ironjaw = spawn_owned_unit(&mut world, GridPos::new(20, 10), 0, UnitKind::Ironhide);
    world.entity_mut(ironjaw).insert((
        HeroIdentity { hero_id: HeroId::Ironjaw, mission_critical: false },
        Backdrop,
    ));
    let mut order = |text: &str| {
        world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed(text));
        tick(&mut world, &mut schedule);
        drain_commands(&mut world)
    };
    assert!(order("Kelpie, go north").is_empty());
    let all = order("everybody go north");
    assert_eq!(all[0].unit_ids(), Some(&vec![id(frog)]), "{all:?}");
    assert!(order("Ironjaw, come here").is_empty());
    for words in ["go to Kelpie", "protect Kelpie", "stay with Kelpie"] {
        let walk = order(words);
        assert!(
            matches!(&walk[..], [GameCommand::Move { target, .. }] if *target == GridPos::new(16, 10)),
            "{words}: {walk:?}"
        );
    }
}

/// Two chonks with fish for one: the second follows when there is enough, and
/// before what is trained without end.
#[test]
fn what_cannot_be_paid_now_is_bought_as_soon_as_it_can() {
    use cc_sim::resources::{PlayerResources, SimClock};
    use cc_voice::words::world::keep_duties;
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    world.init_resource::<SimClock>();
    world.init_resource::<PlayerResources>();
    schedule.add_systems(keep_duties.after(hear_words));
    spawn_owned_unit(&mut world, GridPos::new(10, 10), 0, UnitKind::Pawdler);
    let tree = spawn_building(&mut world, GridPos::new(14, 10), 0, BuildingKind::CatTree);
    world.entity_mut(tree).insert((Producer, ProductionQueue::default()));
    world.spawn((
        Position { world: WorldPos::from_grid(GridPos::new(6, 10)) },
        ResourceDeposit { resource_type: ResourceType::Food, remaining: 500 },
    ));
    let mut with_food = |food: u32, text: &str| {
        let purse = &mut world.resource_mut::<PlayerResources>().players[0];
        (purse.food, purse.gpu_cores, purse.supply, purse.supply_cap) = (food, 20, 1, 20);
        if !text.is_empty() {
            world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed(text));
        }
        let mut trained = Vec::new();
        for _ in 0..8 {
            world.resource_mut::<SimClock>().tick += 1;
            schedule.run(&mut world);
            for order in drain_commands(&mut world) {
                if let GameCommand::TrainUnit { unit_kind, .. } = order {
                    trained.push(unit_kind);
                    world.resource_mut::<PlayerResources>().players[0].food -= base_stats(unit_kind).food_cost;
                }
            }
        }
        trained
    };
    assert_eq!(with_food(160, "train two chonks"), [UnitKind::Chonk]);
    // One at once, and then the chonk has its turn first.
    assert_eq!(with_food(140, "keep training nuisances"), [UnitKind::Nuisance]);
    assert_eq!(with_food(140, ""), []);
    assert_eq!(with_food(155, ""), [UnitKind::Chonk]);
    assert_eq!(with_food(80, "").first(), Some(&UnitKind::Nuisance));
    // Regression: nobody fetched chips, and while a yowler waited for them nothing was trained.
    assert_eq!(with_food(90, "train a yowler"), [UnitKind::Nuisance]);
}

/// Regression: who was told to guard a pond got there, was put on hold, and
/// stood beside the hut while mice ate it.
#[test]
fn guards_are_sent_but_never_put_on_hold() {
    use cc_sim::resources::SimClock;
    use cc_voice::words::world::keep_duties;
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    world.init_resource::<SimClock>();
    schedule.add_systems(keep_duties.after(hear_words));
    spawn_owned_unit(&mut world, GridPos::new(10, 10), 0, UnitKind::Hisser);
    spawn_building(&mut world, GridPos::new(12, 10), 0, BuildingKind::FishMarket);
    world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed("guard the fish market"));
    let mut orders = Vec::new();
    for _ in 0..90 {
        world.resource_mut::<SimClock>().tick += 1;
        schedule.run(&mut world);
        orders.extend(drain_commands(&mut world));
    }
    assert!(matches!(orders[..], [GameCommand::AttackMove { .. }]), "{orders:?}");
}

/// Regression: "everyone back to the hollow" took Zip along, who walks by
/// himself with the prototype, and the mission stood still for ever.
#[test]
fn who_carries_something_for_the_story_goes_its_own_way() {
    use cc_sim::campaign::junk::Load;
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    let bandit = spawn_owned_unit(&mut world, GridPos::new(10, 10), 0, UnitKind::Bandit);
    let zip = spawn_owned_unit(&mut world, GridPos::new(12, 10), 0, UnitKind::GlitchRat);
    world.entity_mut(zip).insert(Load("prototype_3".into()));
    world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed("everyone go south"));
    tick(&mut world, &mut schedule);
    let orders = drain_commands(&mut world);
    assert_eq!(orders[0].unit_ids(), Some(&vec![id(bandit)]), "{orders:?}");
}

/// Regression: "everybody attack the badger base" marched the player's raccoons into their own.
#[test]
fn the_base_of_an_enemy_by_its_animal_is_not_mine() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(48, 48));
    spawn_owned_unit(&mut world, GridPos::new(20, 10), 0, UnitKind::Bandit);
    spawn_building(&mut world, GridPos::new(5, 5), 0, BuildingKind::TheDumpster);
    spawn_building(&mut world, GridPos::new(40, 40), 1, BuildingKind::TheSett);
    let mut aims = |text: &str| {
        world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed(text));
        tick(&mut world, &mut schedule);
        drain_commands(&mut world)
    };
    for text in ["everybody attack the badger base together", "attack the badgers base"] {
        let orders = aims(text);
        // And they fight their way in: aimed at the house itself, they ran past
        // everybody who defended it and fell in a file.
        assert!(matches!(orders[0], GameCommand::AttackMove { target, .. } if target.x > 30), "{text}: {orders:?}");
    }
    let orders = aims("raccoons back to the raccoon base");
    assert!(matches!(orders[0], GameCommand::Move { target, .. } if target.x < 15), "{orders:?}");
}

/// Regression: "one gets gpu" took the worker who was on its way to build, and the house was gone.
#[test]
fn who_is_off_to_build_is_not_sent_for_food() {
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    for (x, resource_type) in [(8, ResourceType::Food), (12, ResourceType::GpuCores)] {
        let at = Position { world: WorldPos::from_grid(GridPos::new(x, 20)) };
        world.spawn((at, ResourceDeposit { resource_type, remaining: 500 }));
    }
    let builder = spawn_owned_unit(&mut world, GridPos::new(10, 18), 0, UnitKind::Pawdler);
    let position = WorldPos::from_grid(GridPos::new(10, 10));
    world.entity_mut(builder).insert(BuildOrder { building_kind: BuildingKind::CatTree, position: position.to_grid() });
    let other = spawn_owned_unit(&mut world, GridPos::new(20, 5), 0, UnitKind::Pawdler);
    world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed("one worker gets gpu"));
    tick(&mut world, &mut schedule);
    let orders = drain_commands(&mut world);
    assert_eq!(orders[0].unit_ids(), Some(&vec![id(other)]), "{orders:?}");
    // Nor for the next house: the first one was never built.
    world.insert_resource(cc_sim::resources::PlayerResources::default());
    world.resource_mut::<cc_sim::resources::PlayerResources>().players[0].food = 900;
    world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed("build a litter box"));
    tick(&mut world, &mut schedule);
    let orders = drain_commands(&mut world);
    let by = orders.iter().find_map(|c| if let GameCommand::Build { builder, .. } = c { Some(*builder) } else { None });
    assert_eq!(by, Some(id(other)), "{orders:?}");
}

/// Regression: a house that had to wait for food was built where the camera was by then, at the enemy's door.
#[test]
fn what_is_built_later_is_built_at_home() {
    use cc_sim::resources::{PlayerResources, SimClock};
    use cc_voice::words::world::{Sight, keep_duties};
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(48, 48));
    world.init_resource::<SimClock>();
    world.init_resource::<PlayerResources>();
    world.insert_resource(Sight { view: Some(GridPos::new(42, 42)), pointing: true, ..Default::default() });
    schedule.add_systems(keep_duties.after(hear_words));
    spawn_owned_unit(&mut world, GridPos::new(7, 9), 0, UnitKind::Pawdler);
    spawn_building(&mut world, GridPos::new(6, 6), 0, BuildingKind::TheBox);
    let at = Position { world: WorldPos::from_grid(GridPos::new(4, 12)) };
    world.spawn((at, ResourceDeposit { resource_type: ResourceType::Food, remaining: 500 }));
    let mut sites = Vec::new();
    for food in [0, 500] {
        world.resource_mut::<PlayerResources>().players[0].food = food;
        if food == 0 {
            world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed("build a cat tree"));
        }
        for _ in 0..8 {
            world.resource_mut::<SimClock>().tick += 1;
            schedule.run(&mut world);
            sites.extend(drain_commands(&mut world).into_iter().filter_map(|c| match c {
                GameCommand::Build { position, .. } => Some(position),
                _ => None,
            }));
        }
    }
    assert!(matches!(sites[..], [at, ..] if at.x < 20 && at.y < 20), "{sites:?}");
}

/// Regression: an upgrade that had to wait for food announced itself again and again.
#[test]
fn an_upgrade_that_waited_is_ordered_once() {
    use cc_sim::resources::{PlayerResources, SimClock};
    use cc_voice::words::world::keep_duties;
    let (mut world, mut schedule) = make_voice_sim(GameMap::new(32, 32));
    world.init_resource::<SimClock>();
    world.init_resource::<PlayerResources>();
    schedule.add_systems(keep_duties.after(hear_words));
    spawn_owned_unit(&mut world, GridPos::new(7, 9), 0, UnitKind::Pawdler);
    spawn_building(&mut world, GridPos::new(6, 6), 0, BuildingKind::ScratchingPost);
    let at = Position { world: WorldPos::from_grid(GridPos::new(4, 12)) };
    world.spawn((at, ResourceDeposit { resource_type: ResourceType::Food, remaining: 500 }));
    let mut ordered = 0;
    for food in [0, 500] {
        let purse = &mut world.resource_mut::<PlayerResources>().players[0];
        (purse.food, purse.gpu_cores) = (food, 500);
        if food == 0 {
            world.resource_mut::<Messages<VoiceCommandEvent>>().write(VoiceCommandEvent::typed("upgrade claws"));
        }
        for _ in 0..40 {
            world.resource_mut::<SimClock>().tick += 1;
            schedule.run(&mut world);
            let orders = drain_commands(&mut world);
            ordered += orders.iter().filter(|c| matches!(c, GameCommand::Research { .. })).count();
        }
    }
    assert_eq!(ordered, 1);
    // "At 100 food ...", and then that it is being done.
    let said = world.resource::<cc_voice::words::world::LeChat>().line.as_ref().map(|l| l.number);
    assert_eq!(said, Some(2));
}
