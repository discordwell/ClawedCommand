use bevy::asset::AssetPlugin;
use bevy::prelude::*;
#[cfg(any(feature = "native", feature = "wasm-agent"))]
use cc_agent::AgentPlugin;
use cc_client::mission_loader::{
    MissionEntry, MissionLoaderPlugin, MissionRequest, MissionSource, PendingMissionRequest,
};
use cc_client::{
    audio, cutscene, dream, explore, input, loading, renderer, setup, showcase, skirmish, ui, voice_demo,
};
use cc_sim::SimPlugin;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_voice::VoicePlugin;

/// Parsed demo mode from CLI arguments.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
enum DemoMode {
    /// Canyon battle (original --demo behavior).
    Canyon(u8),
    /// Building showcase (original --showcase).
    Showcase,
    /// Cutscene dialogue demo (1, 2, or 3).
    Cutscene(u8),
    /// Voice command demo.
    Voice,
    /// AI mirror match — two scripted AI armies fight each other.
    Match,
    /// Dream sequence (office, lake, strait, prelude) or any mission id.
    Dream(String),
    /// `--mission <id> [--no-briefing]`: start any campaign mission directly.
    Mission { id: String, skip_briefing: bool },
}

/// Parse `--demo <mode>` from the launch args (a scenario's own args under `--script`).
/// Supports: `--demo` (canyon 1), `--demo canyon [N]`, `--demo showcase`,
/// `--demo cutscene [N]`, `--demo N` (canyon N for backward compat),
/// `--showcase` (legacy alias for `--demo showcase`).
#[cfg(not(target_arch = "wasm32"))]
fn parse_demo_mode(args: &[String]) -> Option<DemoMode> {
    for (i, arg) in args.iter().enumerate() {
        if arg == "--demo" {
            let next = args.get(i + 1).map(|s| s.as_str());
            return Some(match next {
                Some("canyon") => {
                    let n = args
                        .get(i + 2)
                        .and_then(|s| s.parse::<u8>().ok())
                        .unwrap_or(1);
                    DemoMode::Canyon(n.clamp(1, 3))
                }
                Some("showcase") => DemoMode::Showcase,
                Some("cutscene") => {
                    let n = args
                        .get(i + 2)
                        .and_then(|s| s.parse::<u8>().ok())
                        .unwrap_or(1);
                    DemoMode::Cutscene(n.clamp(1, 3))
                }
                Some("voice") => DemoMode::Voice,
                Some("match") => DemoMode::Match,
                Some("4") => DemoMode::Match,
                Some("dream") => {
                    let scene = args
                        .get(i + 2)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "office".to_string());
                    DemoMode::Dream(scene)
                }
                Some(n) if n.parse::<u8>().is_ok() => {
                    DemoMode::Canyon(n.parse::<u8>().unwrap().clamp(1, 3))
                }
                _ => DemoMode::Canyon(1),
            });
        }
        if arg == "--showcase" {
            return Some(DemoMode::Showcase);
        }
        if arg == "--mission" {
            let Some(id) = args.get(i + 1) else {
                eprintln!("--mission needs a mission id (a file stem in assets/campaign)");
                std::process::exit(2);
            };
            return Some(DemoMode::Mission {
                id: id.clone(),
                skip_briefing: args.iter().any(|a| a == "--no-briefing"),
            });
        }
    }

    None
}

fn main() {
    // `--script <scenario.ron>` swaps in the scenario's args and adds the scenario runner.
    #[cfg(not(target_arch = "wasm32"))]
    let launch = cc_client::automation::Launch::from_env();

    let mut app = App::new();
    // Somebody plays this page. An order that comes too late for a unit that
    // has gone is written down there and does not stop the game for good.
    #[cfg(target_arch = "wasm32")]
    app.set_error_handler(bevy::ecs::error::error);
    #[cfg(not(target_arch = "wasm32"))]
    let background = cc_client::background::requested() || launch.runs_hidden();
    #[cfg(target_arch = "wasm32")]
    let background = false;
    if background {
        cc_client::background::install();
    }

    #[cfg(not(target_arch = "wasm32"))]
    let demo_mode = parse_demo_mode(&launch.args);

    #[allow(unused_mut)]
    let mut window = Window {
        title: "ClawedCommand".into(),
        resolution: (1280u32, 720u32).into(),
        visible: !background,
        #[cfg(target_arch = "wasm32")]
        canvas: Some("#game-canvas".into()),
        // Fill the page, whatever its size, and follow it when it changes.
        #[cfg(target_arch = "wasm32")]
        fit_canvas_to_parent: true,
        ..default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    launch.configure_window(&mut window);

    #[cfg(target_arch = "wasm32")]
    loading::queue_pictures(&mut app);
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            })
            .set(AssetPlugin {
                #[cfg(not(target_arch = "wasm32"))]
                file_path: "../../assets".to_string(),
                // The game has no .meta files; looking for them doubles the requests.
                meta_check: bevy::asset::AssetMetaCheck::Never,
                ..default()
            })
            .set(ImagePlugin::default_nearest())
            .set(bevy::log::LogPlugin {
                // The browser's log notes every span in the page's timeline and never forgets one, and
                // bevy_render opens one each picture.
                #[cfg(target_arch = "wasm32")]
                filter: "wgpu=error,naga=warn,bevy_render=warn".to_string(),
                ..default()
            }),
    )
    .insert_resource(ClearColor(Color::srgb(0.085, 0.105, 0.140)));

    #[cfg(not(target_arch = "wasm32"))]
    match &demo_mode {
        Some(DemoMode::Canyon(scenario)) => {
            setup_canyon(&mut app, *scenario);
        }
        Some(DemoMode::Showcase) => {
            setup_showcase(&mut app);
        }
        Some(DemoMode::Cutscene(scenario)) => {
            setup_cutscene(&mut app, *scenario);
        }
        Some(DemoMode::Voice) => {
            setup_voice_demo(&mut app);
        }
        Some(DemoMode::Match) => {
            setup_match(&mut app);
        }
        Some(DemoMode::Dream(scene)) => {
            setup_dream(&mut app, scene);
        }
        Some(DemoMode::Mission { id, skip_briefing }) => {
            let entry = if *skip_briefing {
                MissionEntry::InMission
            } else {
                MissionEntry::Briefing
            };
            request(
                &mut app,
                MissionRequest::Start {
                    source: MissionSource::Id(id.clone()),
                    entry,
                },
            );
        }
        None => title_screen(&mut app),
    }
    // `/play/?mission=<id>` opens a mission directly, with `&no-briefing`
    // straight into play.
    #[cfg(target_arch = "wasm32")]
    match cc_client::web::query_value("mission") {
        Some(id) => {
            let entry = if cc_client::web::query_value("no-briefing").is_some() {
                MissionEntry::InMission
            } else {
                MissionEntry::Briefing
            };
            request(&mut app, MissionRequest::Start { source: MissionSource::Id(id), entry });
        }
        None => title_screen(&mut app),
    }

    app.add_plugins(SimPlugin)
        .add_plugins(MissionLoaderPlugin)
        .add_plugins(renderer::RenderPlugin)
        .add_plugins(input::InputPlugin)
        .add_plugins(ui::UiPlugin)
        .add_plugins(dream::DreamPlugin)
        .add_plugins(explore::ExplorePlugin)
        .add_plugins(loading::LoadingPlugin)
        .add_plugins(skirmish::SkirmishPlugin)
        .add_plugins(cc_client::watch::WatchPlugin)
        .add_plugins(audio::SoundPlugin)
        .add_systems(
            PreStartup,
            setup::setup_game
                .after(renderer::resource_nodes::load_resource_sprites),
        );

    #[cfg(any(feature = "native", feature = "wasm-agent"))]
    app.add_plugins((AgentPlugin, cc_client::said_to_claude::SaidToClaudePlugin));

    // `--mcp`: serve the game to an outside commander (Claude) over MCP.
    #[cfg(feature = "native")]
    match cc_client::commander::parse_mcp_args(&launch.args) {
        Ok(mcp) => {
            app.add_plugins((cc_client::commander::CommanderPlugin, cc_client::commander::CommanderServer { mcp }));
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }

    app.add_plugins((
        VoicePlugin,
        ui::voice_hud::VoiceHudPlugin,
        ui::command_line::CommandLinePlugin,
        ui::shout::ShoutPlugin,
        cc_client::voice_scenes::VoiceScenesPlugin,
    ));
    #[cfg(target_arch = "wasm32")]
    app.add_plugins((cc_client::browser_ear::BrowserEarPlugin, cc_client::moments::MomentsPlugin));
    // A Claude may command from the page.
    #[cfg(all(target_arch = "wasm32", feature = "wasm-agent"))]
    app.add_plugins((cc_client::commander::CommanderPlugin, cc_client::commander::tab::TabPlugin));

    #[cfg(not(target_arch = "wasm32"))]
    launch.install(&mut app);
    #[cfg(target_arch = "wasm32")]
    app.add_systems(Last, cc_client::web::answer_state_request);
    // `/play/?watch=<name>` shows a battle that Claude played, `?watch` the list.
    #[cfg(target_arch = "wasm32")]
    if let Some(name) = cc_client::web::query_value("watch") {
        let mut watch = app.world_mut().resource_mut::<cc_client::watch::Watch>();
        watch.list = name.is_empty();
        watch.wanted = Some(name).filter(|name| !name.is_empty());
    }
    #[cfg(all(target_arch = "wasm32", feature = "wasm-agent", debug_assertions))]
    app.add_systems(First, cc_client::web::play_claude);
    // `&film=30`: every picture is a thirtieth of a second after the one before,
    // however long it takes to draw (tools/film.mjs). Only in --fast builds.
    #[cfg(all(target_arch = "wasm32", debug_assertions))]
    if let Some(rate) = cc_client::web::query_value("film").and_then(|rate| rate.parse::<f64>().ok()) {
        let step = std::time::Duration::from_secs_f64(1.0 / rate);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(step));
    }

    let exit = app.run();
    #[cfg(not(target_arch = "wasm32"))]
    std::process::exit(cc_client::automation::exit_code(&exit));
    #[cfg(target_arch = "wasm32")]
    let _ = exit;
}

/// Set up the canyon battle demo (original --demo behavior).
#[cfg(not(target_arch = "wasm32"))]
fn setup_canyon(app: &mut App, scenario: u8) {
    let ron_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/campaign/demo_canyon.ron");
    let ron_str = std::fs::read_to_string(&ron_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {e}", ron_path.display()));
    let mut mission: cc_core::mission::MissionDefinition =
        ron::from_str(&ron_str).unwrap_or_else(|e| panic!("Failed to parse demo_canyon.ron: {e}"));

    // Scenario 3: inject hero units for both players
    if scenario == 3 {
        use cc_core::coords::GridPos;
        use cc_core::hero::HeroId;
        use cc_core::mission::HeroSpawn;

        // The Eternal (Croak hero) — near P0's base
        mission.player_setup.heroes.push(HeroSpawn {
            hero_id: HeroId::TheEternal,
            position: GridPos::new(12, 12),
            mission_critical: false,
            player_id: 0,
            rides: None,
        });
        // King Ringtail (LLAMA hero) — near P1's base
        mission.player_setup.heroes.push(HeroSpawn {
            hero_id: HeroId::KingRingtail,
            position: GridPos::new(68, 36),
            mission_critical: false,
            player_id: 1,
            rides: None,
        });
    }

    load_demo_mission(app, mission, "Canyon demo");

    eprintln!("Demo scenario {scenario}");

    use cc_agent::events::ScriptRegistration;
    use cc_agent::runner::ScriptRegistry;

    let scripts_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scripts");
    let mut registry = ScriptRegistry::default();

    // P0 always gets cat_formation
    let p0_script_path = scripts_dir.join("cat_formation.lua");
    match std::fs::read_to_string(&p0_script_path) {
        Ok(source) => {
            let mut reg = ScriptRegistration::new(
                "cat_formation_p0".to_string(),
                source,
                vec!["on_tick".to_string()],
                0,
            );
            reg.tick_interval = 3;
            registry.register(reg);
        }
        Err(e) => {
            eprintln!("Warning: failed to load cat_formation.lua: {e}");
        }
    }

    // P1 script depends on scenario
    let p1_script_name = match scenario {
        1 => None,
        2 => Some("clawed_formation.lua"),
        3 => Some("clawed_advanced.lua"),
        _ => None,
    };

    if let Some(script_file) = p1_script_name {
        let p1_script_path = scripts_dir.join(script_file);
        match std::fs::read_to_string(&p1_script_path) {
            Ok(source) => {
                let mut reg = ScriptRegistration::new(
                    format!("{}_p1", script_file.trim_end_matches(".lua")),
                    source,
                    vec!["on_tick".to_string()],
                    1,
                );
                reg.tick_interval = 3;
                registry.register(reg);
            }
            Err(e) => {
                eprintln!("Warning: failed to load {script_file}: {e}");
            }
        }
    }

    app.insert_resource(registry);
}

/// Queue the first thing the game does once startup finishes.
fn request(app: &mut App, request: MissionRequest) {
    app.insert_resource(PendingMissionRequest(Some(request)));
}

/// No arguments: the title screen, with nothing simulating behind it.
fn title_screen(app: &mut App) {
    app.insert_resource(CampaignState {
        phase: CampaignPhase::MainMenu,
        ..Default::default()
    });
    request(app, MissionRequest::QuitToTitle);
}

/// Validate a code-built or demo mission and start it straight in play.
#[cfg(not(target_arch = "wasm32"))]
fn load_demo_mission(app: &mut App, mission: cc_core::mission::MissionDefinition, label: &str) {
    if let Err(errors) = mission.validate() {
        panic!("{label} mission validation failed: {errors:?}");
    }
    request(
        app,
        MissionRequest::Start {
            source: MissionSource::Definition(Box::new(mission)),
            entry: MissionEntry::InMission,
        },
    );
}

/// Set up the building showcase demo.
#[cfg(not(target_arch = "wasm32"))]
fn setup_showcase(app: &mut App) {
    let mission = showcase::build_showcase_mission();
    load_demo_mission(app, mission, "Showcase");

    // Focus on the catGPT neighborhood at close zoom so buildings read.
    app.insert_resource(cutscene::CutsceneCamera {
        focus: cc_core::coords::GridPos::new(13, 13),
        zoom: 0.5,
    });
}

/// Set up a cutscene dialogue demo.
#[cfg(not(target_arch = "wasm32"))]
fn setup_cutscene(app: &mut App, scenario: u8) {
    eprintln!("Cutscene scenario {scenario}");

    let mission = cutscene::build_cutscene_mission(scenario);
    load_demo_mission(app, mission, "Cutscene");

    // Insert camera override for tight cutscene framing
    app.insert_resource(cutscene::cutscene_camera());
}

/// Set up the dream sequence demo (office, lake, prelude or strait) through
/// the same start-mission path as the campaign.
#[cfg(not(target_arch = "wasm32"))]
fn setup_dream(app: &mut App, scene: &str) {
    let ron_name = match scene {
        "lake" => "dream_lake",
        "strait" => "dream_strait",
        "prelude" => "dream_strait_prelude",
        "office" => "dream_office",
        // Any other name is a mission id, e.g. `--demo dream test_explore_choice`.
        other => other,
    };
    eprintln!("Dream sequence: {ron_name}");

    // Missions get their briefing card (skipped when the RON says
    // skip_briefing). The Prelude wet-test path jumps straight into play.
    let entry = if scene == "prelude" {
        MissionEntry::InMission
    } else {
        MissionEntry::Briefing
    };
    request(
        app,
        MissionRequest::Start {
            source: MissionSource::Id(ron_name.to_string()),
            entry,
        },
    );
}

/// Set up the voice command demo.
#[cfg(not(target_arch = "wasm32"))]
fn setup_voice_demo(app: &mut App) {
    eprintln!("Voice command demo");

    let mission = voice_demo::build_voice_demo_mission();
    load_demo_mission(app, mission, "Voice demo");

    // Camera override for the voice demo
    app.insert_resource(voice_demo::voice_demo_camera());
    app.insert_resource(voice_demo::VoiceDemoState::default());

    // Register demo systems (buff tint registered globally)
    app.add_systems(Update, voice_demo::voice_demo_system);
}

/// Set up the AI mirror match demo — two CatGPT armies with Gen 42 scripts.
#[cfg(not(target_arch = "wasm32"))]
fn setup_match(app: &mut App) {
    eprintln!("AI Mirror Match demo");

    let ron_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/campaign/demo_match.ron");
    let ron_str = std::fs::read_to_string(&ron_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {e}", ron_path.display()));
    let mission: cc_core::mission::MissionDefinition =
        ron::from_str(&ron_str).unwrap_or_else(|e| panic!("Failed to parse demo_match.ron: {e}"));

    load_demo_mission(app, mission, "AI Mirror Match");

    // Load Gen 42 script for both players
    use cc_agent::events::ScriptRegistration;
    use cc_agent::runner::ScriptRegistry;

    let script_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/arena/gen_042/player_1/combat_micro.lua");
    let script_source = std::fs::read_to_string(&script_path)
        .unwrap_or_else(|e| panic!("Failed to read gen_042 combat_micro.lua: {e}"));

    let mut registry = ScriptRegistry::default();

    // Register for P0
    let mut p0_reg = ScriptRegistration::new(
        "combat_micro_p0".to_string(),
        script_source.clone(),
        vec!["on_tick".to_string()],
        0,
    );
    p0_reg.tick_interval = 3;
    registry.register(p0_reg);

    // Register for P1
    let mut p1_reg = ScriptRegistration::new(
        "combat_micro_p1".to_string(),
        script_source,
        vec!["on_tick".to_string()],
        1,
    );
    p1_reg.tick_interval = 3;
    registry.register(p1_reg);

    app.insert_resource(registry);

    // Populate MultiAiState with two CatGPT AIs so the FSM runs for both players
    use cc_core::components::Faction;
    use cc_core::coords::GridPos;
    use cc_sim::ai::MultiAiState;
    use cc_sim::ai::fsm::{AiState, faction_map};

    let multi_ai = MultiAiState {
        players: vec![
            AiState {
                player_id: 0,
                fmap: faction_map(Faction::CatGpt),
                enemy_spawn: Some(GridPos::new(70, 38)),
                ..Default::default()
            },
            AiState {
                player_id: 1,
                fmap: faction_map(Faction::CatGpt),
                enemy_spawn: Some(GridPos::new(10, 10)),
                ..Default::default()
            },
        ],
    };
    app.insert_resource(multi_ai);
}
