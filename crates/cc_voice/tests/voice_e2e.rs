//! End to end: TTS clips -> file input -> endpointer -> Whisper -> RTS parser
//! -> GameCommands, through the real `VoicePlugin` threads and systems.
//!
//! Needs a Whisper model in `assets/voice/` (`scripts/fetch_voice_model.sh`).
//! Without one the test says so and passes, so CI without the model stays green.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_sim::resources::{CommandQueue, ControlGroups, MapResource, VoiceOverride};
use cc_voice::events::VoiceOutcome;
use cc_voice::status::Availability;
use cc_voice::{VoiceAssetRoot, VoiceConfig, VoiceInput, VoicePlugin, VoiceScene, VoiceStatus};

fn repo_assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[derive(Resource, Default)]
struct Seen {
    outcomes: Vec<VoiceOutcome>,
    commands: Vec<GameCommand>,
}

fn collect(
    mut outcomes: MessageReader<VoiceOutcome>,
    mut queue: ResMut<CommandQueue>,
    mut seen: ResMut<Seen>,
) {
    seen.outcomes.extend(outcomes.read().cloned());
    seen.commands
        .extend(queue.commands.drain(..).map(|q| q.command));
}

fn spawn_unit(app: &mut App, grid: GridPos, player_id: u8, kind: UnitKind) -> Entity {
    app.world_mut()
        .spawn((
            Position {
                world: WorldPos::from_grid(grid),
            },
            Owner { player_id },
            UnitType { kind },
        ))
        .id()
}

#[test]
fn tts_clips_become_commands_through_the_real_pipeline() {
    let assets = repo_assets();
    let Some(model) = VoiceConfig::default().find_model(&assets) else {
        eprintln!("SKIPPED: no Whisper model in assets/voice; run scripts/fetch_voice_model.sh");
        return;
    };
    eprintln!("model: {}", model.display());

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::input::InputPlugin));
    app.insert_resource(VoiceAssetRoot(assets));
    app.insert_resource(VoiceConfig {
        input: VoiceInput::Files {
            paths: vec![
                fixture("hissers_attack.wav"),
                fixture("fall_back.wav"),
                fixture("chonks_hold_the_line.wav"),
            ],
            realtime: false,
            delay_secs: 0.0,
        },
        ..VoiceConfig::default()
    });
    app.insert_resource(CommandQueue::default())
        .insert_resource(ControlGroups::default())
        .insert_resource(VoiceOverride::default())
        .insert_resource(MapResource {
            map: GameMap::new(64, 64),
        })
        .insert_resource(CursorGridPos::default())
        .init_resource::<Seen>();
    app.add_plugins(VoicePlugin);
    app.insert_resource(VoiceScene::Rts);
    app.add_systems(Last, collect);

    let hisser = spawn_unit(&mut app, GridPos::new(30, 30), 0, UnitKind::Hisser);
    let chonk = spawn_unit(&mut app, GridPos::new(31, 30), 0, UnitKind::Chonk);
    spawn_unit(&mut app, GridPos::new(55, 55), 1, UnitKind::Nuisance);
    app.world_mut().spawn((
        Position {
            world: WorldPos::from_grid(GridPos::new(8, 9)),
        },
        Owner { player_id: 0 },
        Building {
            kind: BuildingKind::TheBox,
        },
    ));

    let deadline = Instant::now() + Duration::from_secs(120);
    while app.world().resource::<Seen>().outcomes.len() < 3 && Instant::now() < deadline {
        app.update();
        std::thread::sleep(Duration::from_millis(5));
    }

    let status = app.world().resource::<VoiceStatus>();
    assert!(
        matches!(status.availability, Availability::Ready { .. }),
        "pipeline not ready: {:?}",
        status.availability
    );
    let seen = app.world().resource::<Seen>();
    for outcome in &seen.outcomes {
        eprintln!("heard {:?} -> {:?}", outcome.text, outcome.result);
    }
    let results: Vec<_> = seen.outcomes.iter().map(|o| o.result.clone()).collect();
    assert_eq!(
        results,
        vec![
            Ok("Hissers: attack".to_string()),
            Ok("All units: retreat".to_string()),
            Ok("Chonks: hold".to_string()),
        ]
    );

    let id = |e: Entity| EntityId(e.to_bits());
    assert_eq!(seen.commands.len(), 3, "{:?}", seen.commands);
    assert!(
        matches!(&seen.commands[0], GameCommand::AttackMove { unit_ids, target }
            if *unit_ids == vec![id(hisser)] && *target == GridPos::new(55, 55)),
        "{:?}",
        seen.commands[0]
    );
    assert!(
        matches!(&seen.commands[1], GameCommand::Move { unit_ids, target }
            if unit_ids.len() == 2 && *target == GridPos::new(8, 9)),
        "{:?}",
        seen.commands[1]
    );
    assert!(
        matches!(&seen.commands[2], GameCommand::HoldPosition { unit_ids }
            if *unit_ids == vec![id(chonk)]),
        "{:?}",
        seen.commands[2]
    );
}
