//! Voice in the Strait. Every phrase becomes the `StraitCommand`s (or the
//! click mode) its key or click makes, through `StraitCommands` and
//! `StraitInput`, so voice plays exactly the game the hint ladder measures.

use bevy::prelude::*;

use cc_core::strait::{
    DroneMode, LauncherPhase, StraitCommand, StraitScenario, group_bomb, group_guard,
};
use cc_sim::resources::GameState;
use cc_sim::strait_sim::{
    AlliedDrone, StraitCommands, StraitConfigRes, StraitDrone, StraitLauncher,
    StraitPos, StraitSoldier, StraitState, StraitVision,
};
use cc_voice::events::VoiceOutcome;
use cc_voice::grammar::{SceneGrammar, VoiceGrammars, VoiceIntent, VoiceScene};

use crate::dream_strait::{ClickMode, StraitInput};
use crate::ui::dialogue::DialogueState;
use crate::ui::pause_menu::PauseMenuOpen;

/// The Strait's phrases. VOICE.md lists them.
pub fn strait_grammar() -> SceneGrammar {
    let mut g = SceneGrammar::default();
    g.slot(
        "group",
        &[
            ("all", &["all", "everything", "every drone", "all drones", "the drones"]),
            ("guards", &["guards", "guard drones", "base drones"]),
            ("patrols", &["patrols", "patrol drones", "hunters"]),
        ],
    )
    .slot(
        "target",
        &[
            (
                "launcher",
                &["launcher", "launchers", "missile launcher", "launch pad", "pad", "truck"],
            ),
            ("soldier", &["soldiers", "soldier", "infantry", "red cross", "cross", "men"]),
        ],
    )
    .slot(
        "patriots",
        &[
            ("missiles", &["missiles only", "only missiles", "missiles"]),
            ("auto", &["auto", "automatic", "all targets"]),
        ],
    )
    .intent(
        "select",
        &[
            "select {group}",
            "select {number} drones",
            "select {number}",
            "{number} drones",
            "all drones",
        ],
    )
    .intent("deselect", &["deselect", "clear selection", "cancel", "never mind"])
    // A target named alone ("Launcher!") is a bomb order: "launcher" must not
    // launch the convoy.
    .intent("bomb", &["bomb", "bomb {target}", "drop on {target}", "{target}"])
    .intent(
        "airstrike",
        &[
            "airstrike",
            "air strike",
            "airstrike {target}",
            "air strike {target}",
            "strike {target}",
            "call an airstrike",
        ],
    )
    // Said alone: an early launch can lose the mission, so "launch the
    // drones" launches nothing.
    .intent_alone(
        "launch",
        &[
            "launch",
            "launch the convoy",
            "launch the tankers",
            "launch the boats",
            "convoy launch",
            "send the convoy",
            "send the tankers",
            "send the boats",
            "convoy go",
            "sail",
        ],
    )
    .intent("hold", &["hold", "hold the convoy", "hold the tankers", "convoy hold", "wait"])
    .intent(
        "guard",
        &["guard the base", "guard", "defend the base", "protect the base", "guard dubai"],
    )
    .intent(
        "patriots",
        &["patriots {patriots}", "patriot {patriots}", "patriots on {patriots}", "missiles only"],
    )
    .intent(
        "rebuild",
        &["rebuild", "rebuild a drone", "build a drone", "new drone", "replace the drone"],
    )
    .intent("satellite", &["satellite", "satellite scan", "scan", "orbit"])
    .intent("next", &["next", "continue", "skip"])
    .intent("pause", &["pause", "pause the game"]);
    g
}

pub fn register_strait_grammar(mut grammars: ResMut<VoiceGrammars>) {
    grammars.set(VoiceScene::Strait, strait_grammar());
}

/// What the player can see on the ground, by kind.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ground {
    Launcher,
    Soldier,
}

fn dist2(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

/// The nearest of `targets` to `from`.
fn nearest(targets: &[(Ground, (f32, f32))], from: (f32, f32)) -> Option<(Ground, (f32, f32))> {
    targets.iter().copied().min_by(|a, b| dist2(a.1, from).total_cmp(&dist2(b.1, from)))
}

fn ground_word(kind: Ground) -> &'static str {
    match kind {
        Ground::Launcher => "the launcher",
        Ground::Soldier => "the soldiers",
    }
}

fn kind_of(slot: Option<&str>) -> Option<Ground> {
    match slot {
        Some("launcher") => Some(Ground::Launcher),
        Some("soldier") => Some(Ground::Soldier),
        _ => None,
    }
}

fn round(p: (f32, f32)) -> (i32, i32) {
    (p.0.round() as i32, p.1.round() as i32)
}

/// Act on what the player said in the Strait.
pub fn strait_voice(
    mut intents: MessageReader<VoiceIntent>,
    mut outcomes: MessageWriter<VoiceOutcome>,
    state: Option<Res<StraitState>>,
    config: Option<Res<StraitConfigRes>>,
    vision: Option<Res<StraitVision>>,
    mut input: ResMut<StraitInput>,
    mut orders: Option<ResMut<StraitCommands>>,
    drones: Query<(&StraitDrone, &StraitPos), Without<AlliedDrone>>,
    launchers: Query<(&StraitLauncher, &StraitPos)>,
    soldiers: Query<&StraitPos, With<StraitSoldier>>,
    mut pause_open: ResMut<PauseMenuOpen>,
    mut game_state: ResMut<GameState>,
    mut dialogue: ResMut<DialogueState>,
) {
    for intent in intents.read() {
        if intent.scene != VoiceScene::Strait {
            continue;
        }
        if intent.intent == "next" {
            let did = if dialogue.active {
                dialogue.next_line();
                Ok(if dialogue.active { "Next line" } else { "Close" }.into())
            } else {
                Err("no one is talking".into())
            };
            super::report(&mut outcomes, intent, did);
            continue;
        }
        let (Some(state), Some(config), Some(vision), Some(orders)) =
            (state.as_ref(), config.as_ref(), vision.as_ref(), orders.as_mut())
        else {
            super::report(&mut outcomes, intent, Err("the Strait isn't running".into()));
            continue;
        };
        let alive: Vec<(u32, (f32, f32), bool, bool)> = drones
            .iter()
            .filter(|(d, _)| d.alive)
            .map(|(d, p)| {
                let guarding = matches!(d.mode, DroneMode::GuardBase);
                (d.drone_id, (p.x, p.y), d.bomb_ready, guarding)
            })
            .collect();
        input.selected.retain(|id| alive.iter().any(|(a, ..)| a == id));
        let convoy = state.scenario == StraitScenario::Convoy;
        let base = (config.0.base_x as f32, config.0.base_y as f32);
        // Ground targets the player can see: launchers in the open (hidden
        // ones only under the satellite) and soldiers.
        let seen = |with_hidden: bool| -> Vec<(Ground, (f32, f32))> {
            let mut out: Vec<(Ground, (f32, f32))> = launchers
                .iter()
                .filter(|(l, p)| {
                    let hidden = l.phase == LauncherPhase::Hidden;
                    (with_hidden || !hidden) && vision.sees(p, hidden)
                })
                .map(|(_, p)| (Ground::Launcher, (p.x, p.y)))
                .collect();
            out.extend(
                soldiers
                    .iter()
                    .filter(|p| vision.sees(p, false))
                    .map(|p| (Ground::Soldier, (p.x, p.y))),
            );
            out
        };

        let did: Result<String, String> = match intent.intent.as_str() {
            "pause" => super::pause(&mut pause_open, &mut game_state),
            _ if state.mission_complete => Err("the mission is over".into()),
            "select" => {
                let pick: Vec<u32> = match (intent.slot("group"), intent.slot("number")) {
                    (Some("guards"), _) => alive.iter().filter(|d| d.3).map(|d| d.0).collect(),
                    (Some("patrols"), _) => alive.iter().filter(|d| !d.3).map(|d| d.0).collect(),
                    (_, Some(n)) => {
                        let n = n.parse::<usize>().unwrap_or(0);
                        // Drones not guarding the base first.
                        let mut free: Vec<_> = alive.iter().filter(|d| !d.3).collect();
                        free.extend(alive.iter().filter(|d| d.3));
                        free.into_iter().take(n).map(|d| d.0).collect()
                    }
                    _ => alive.iter().map(|d| d.0).collect(),
                };
                if pick.is_empty() {
                    Err("no drones like that".into())
                } else {
                    input.selected = pick;
                    input.mode = ClickMode::Select;
                    Ok(format!("{} drones selected", input.selected.len()))
                }
            }
            "deselect" => {
                input.mode = ClickMode::Select;
                input.selected.clear();
                Ok("Deselect".into())
            }
            "bomb" => {
                let want = kind_of(intent.slot("target"));
                let targets: Vec<_> = seen(false)
                    .into_iter()
                    .filter(|(k, _)| want.is_none_or(|w| w == *k))
                    .collect();
                let chosen: Vec<&(u32, (f32, f32), bool, bool)> = alive
                    .iter()
                    .filter(|d| input.selected.contains(&d.0) && d.2)
                    .collect();
                if chosen.is_empty() && !input.selected.is_empty() {
                    Err("no bombs ready".into())
                } else if chosen.is_empty() {
                    // Nothing selected: the ready drone nearest a target goes.
                    let pair = alive
                        .iter()
                        .filter(|d| d.2)
                        .filter_map(|d| nearest(&targets, d.1).map(|t| (d, t)))
                        .min_by(|a, b| dist2(a.0.1, a.1.1).total_cmp(&dist2(b.0.1, b.1.1)));
                    match pair {
                        Some((drone, (kind, at))) => {
                            orders.0.extend(group_bomb(&[drone.0], round(at)));
                            Ok(format!("1 drone: bomb {}", ground_word(kind)))
                        }
                        None if targets.is_empty() => Err("no target in sight".into()),
                        None => Err("no bombs ready".into()),
                    }
                } else {
                    let n = chosen.len() as f32;
                    let centre = chosen
                        .iter()
                        .fold((0.0, 0.0), |acc, d| (acc.0 + d.1.0 / n, acc.1 + d.1.1 / n));
                    let ids: Vec<u32> = chosen.iter().map(|d| d.0).collect();
                    match nearest(&targets, centre) {
                        Some((kind, at)) => {
                            orders.0.extend(group_bomb(&ids, round(at)));
                            input.mode = ClickMode::Select;
                            Ok(format!("{} drones: bomb {}", ids.len(), ground_word(kind)))
                        }
                        None => {
                            input.mode = ClickMode::Bomb;
                            Ok("Bomb: click a target".into())
                        }
                    }
                }
            }
            _ if !convoy => Err("not in the prelude".into()),
            "airstrike" => {
                if state.airstrike_charges == 0 {
                    Err("no airstrikes left".into())
                } else {
                    let want = kind_of(intent.slot("target"));
                    let from = state
                        .satellite_focal
                        .map_or(base, |(x, y)| (x as f32, y as f32));
                    let targets: Vec<_> = seen(true)
                        .into_iter()
                        .filter(|(k, _)| want.is_none_or(|w| w == *k))
                        .collect();
                    match nearest(&targets, from) {
                        Some((kind, at)) => {
                            let (x, y) = round(at);
                            orders.0.push(StraitCommand::CallAirstrike { x, y });
                            input.mode = ClickMode::Select;
                            Ok(format!("Airstrike on {}", ground_word(kind)))
                        }
                        None => {
                            input.mode = ClickMode::Airstrike;
                            Ok("Airstrike: click a target".into())
                        }
                    }
                }
            }
            "launch" if state.convoy_hold => {
                orders.0.push(StraitCommand::LaunchAllBoats);
                Ok("Convoy: launch".into())
            }
            "launch" => Err("the convoy is already sailing".into()),
            "hold" if !state.convoy_hold => {
                orders.0.push(StraitCommand::HoldBoats);
                Ok("Convoy: hold".into())
            }
            "hold" => Err("the convoy is already holding".into()),
            "guard" => {
                let mut ids: Vec<u32> = alive
                    .iter()
                    .filter(|d| input.selected.contains(&d.0))
                    .map(|d| d.0)
                    .collect();
                if ids.is_empty() {
                    // Nothing selected: the three drones nearest the base.
                    let mut by_distance: Vec<_> = alive.iter().collect();
                    by_distance.sort_by(|a, b| dist2(a.1, base).total_cmp(&dist2(b.1, base)));
                    ids = by_distance.into_iter().take(3).map(|d| d.0).collect();
                }
                if ids.is_empty() {
                    Err("no drones left".into())
                } else {
                    orders.0.extend(group_guard(&ids));
                    Ok(format!("{} drones: guard the base", ids.len()))
                }
            }
            "patriots" => {
                let missiles_only = intent.slot("patriots") != Some("auto");
                orders.0.push(StraitCommand::SetPatriotMode { missiles_only });
                Ok(if missiles_only {
                    "Patriots: missiles only"
                } else {
                    "Patriots: all targets"
                }
                .into())
            }
            "rebuild" if state.drone_rebuild_charges > 0 => {
                orders.0.push(StraitCommand::RebuildDrone);
                Ok("Rebuilding a drone".into())
            }
            "rebuild" => Err("no rebuilds left".into()),
            "satellite" => {
                input.mode = ClickMode::Satellite;
                Ok("Satellite: click where to look".into())
            }
            _ => Err(cc_voice::events::NOT_CAUGHT.into()),
        };
        super::report(&mut outcomes, intent, did);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::coords::GridPos;
    use cc_core::strait::{SoldierPhase, StraitConfig};

    /// A started Strait (20 drones at the base) with the voice consumer.
    fn strait_world() -> (World, Schedule) {
        let mut world = World::new();
        cc_sim::strait_sim::start_strait(&mut world, StraitConfig::default());
        world.init_resource::<StraitInput>();
        world.init_resource::<PauseMenuOpen>();
        world.init_resource::<GameState>();
        world.init_resource::<DialogueState>();
        world.init_resource::<Messages<VoiceIntent>>();
        world.init_resource::<Messages<VoiceOutcome>>();
        let mut schedule = Schedule::default();
        schedule.add_systems(strait_voice);
        (world, schedule)
    }

    /// Say `text` through the real grammar; the orders queued and the HUD line.
    fn say(world: &mut World, schedule: &mut Schedule, text: &str) -> (Vec<StraitCommand>, Result<String, String>) {
        let m = strait_grammar().match_text(text).expect(text);
        world.write_message(VoiceIntent {
            scene: VoiceScene::Strait,
            intent: m.intent,
            slots: m.slots,
            text: text.into(),
        });
        schedule.run(world);
        let orders = std::mem::take(&mut world.resource_mut::<StraitCommands>().0);
        let outcome = world
            .resource_mut::<Messages<VoiceOutcome>>()
            .drain()
            .last()
            .expect("one outcome per intent");
        (orders, outcome.result)
    }

    fn soldier_at(world: &mut World, x: f32, y: f32) {
        world.spawn((
            StraitSoldier { phase: SoldierPhase::Advancing, hp: 1, entity_id: 900, attack_cooldown: 0 },
            StraitPos::new(x, y),
        ));
        world.resource_mut::<StraitVision>().reveal(x as i32, y as i32, 3);
    }

    #[test]
    fn bomb_sends_the_nearest_ready_drone_at_the_nearest_target() {
        let (mut world, mut schedule) = strait_world();
        // Nothing seen yet: nothing to bomb.
        let (orders, did) = say(&mut world, &mut schedule, "bomb the soldiers");
        assert!(orders.is_empty());
        assert_eq!(did, Err("no target in sight".into()));

        soldier_at(&mut world, 60.0, 40.0);
        let (orders, did) = say(&mut world, &mut schedule, "Bomb the soldiers!");
        assert!(
            matches!(&orders[..], [StraitCommand::DroneBomb { target_x: 60, target_y: 40, .. }]),
            "{orders:?}"
        );
        assert_eq!(did, Ok("1 drone: bomb the soldiers".into()));

        // With drones selected, they all go.
        let (_, did) = say(&mut world, &mut schedule, "select four drones");
        assert_eq!(did, Ok("4 drones selected".into()));
        let (orders, did) = say(&mut world, &mut schedule, "bomb");
        assert_eq!(orders.len(), 4, "{orders:?}");
        assert_eq!(did, Ok("4 drones: bomb the soldiers".into()));
    }

    #[test]
    fn bomb_with_nothing_in_sight_arms_the_click() {
        let (mut world, mut schedule) = strait_world();
        let (_, did) = say(&mut world, &mut schedule, "select all");
        assert_eq!(did, Ok("20 drones selected".into()));
        let (orders, did) = say(&mut world, &mut schedule, "Bomb!");
        assert!(orders.is_empty());
        assert_eq!(did, Ok("Bomb: click a target".into()));
        assert_eq!(world.resource::<StraitInput>().mode, ClickMode::Bomb);
    }

    #[test]
    fn convoy_base_and_logistics_orders() {
        let (mut world, mut schedule) = strait_world();
        let (orders, did) = say(&mut world, &mut schedule, "Launch the convoy.");
        assert!(matches!(&orders[..], [StraitCommand::LaunchAllBoats]), "{orders:?}");
        assert_eq!(did, Ok("Convoy: launch".into()));
        let (orders, did) = say(&mut world, &mut schedule, "hold the convoy");
        assert!(orders.is_empty(), "already held: {orders:?}");
        assert_eq!(did, Err("the convoy is already holding".into()));

        let (orders, did) = say(&mut world, &mut schedule, "Guard the base.");
        assert_eq!(orders.len(), 3, "the three drones nearest the base: {orders:?}");
        assert!(orders.iter().all(|o| matches!(o, StraitCommand::DroneGuardBase { .. })));
        assert_eq!(did, Ok("3 drones: guard the base".into()));

        let (orders, _) = say(&mut world, &mut schedule, "Patriots missiles only.");
        assert!(matches!(&orders[..], [StraitCommand::SetPatriotMode { missiles_only: true }]));
        let (orders, _) = say(&mut world, &mut schedule, "patriots auto");
        assert!(matches!(&orders[..], [StraitCommand::SetPatriotMode { missiles_only: false }]));
        let (orders, _) = say(&mut world, &mut schedule, "Rebuild a drone.");
        assert!(matches!(&orders[..], [StraitCommand::RebuildDrone]));
        let (_, did) = say(&mut world, &mut schedule, "Satellite.");
        assert_eq!(did, Ok("Satellite: click where to look".into()));
        assert_eq!(world.resource::<StraitInput>().mode, ClickMode::Satellite);
        world.resource_mut::<DialogueState>().push_lines(&[cc_core::mission::DialogueLine {
            speaker: "Cmdr. Kell Fisher".into(),
            text: "What's on the board?".into(),
            voice_style: Default::default(),
            portrait: String::new(),
        }]);
        let (_, did) = say(&mut world, &mut schedule, "Next.");
        assert_eq!(did, Ok("Close".into()));
        assert!(!world.resource::<DialogueState>().active);
        let (_, did) = say(&mut world, &mut schedule, "pause");
        assert_eq!(did, Ok("Paused".into()));
        assert!(world.resource::<PauseMenuOpen>().0);
        assert_eq!(*world.resource::<GameState>(), GameState::Paused);
    }

    #[test]
    fn airstrike_hits_a_launcher_the_satellite_sees() {
        let (mut world, mut schedule) = strait_world();
        world.spawn((
            StraitLauncher {
                phase: LauncherPhase::Hidden,
                phase_timer: 0,
                hidden_pos: GridPos::new(120, 4),
                firing_pos: GridPos::new(120, 9),
                salvo_count: 0,
                has_fired_this_phase: false,
            },
            StraitPos::new(120.0, 4.0),
        ));
        let (orders, did) = say(&mut world, &mut schedule, "airstrike the launcher");
        assert!(orders.is_empty(), "hidden and unseen: {orders:?}");
        assert_eq!(did, Ok("Airstrike: click a target".into()));

        world.resource_mut::<StraitVision>().satellite = Some((118, 5, 10));
        world.resource_mut::<StraitState>().satellite_focal = Some((118, 5));
        let (orders, did) = say(&mut world, &mut schedule, "Air strike the launcher!");
        assert!(matches!(&orders[..], [StraitCommand::CallAirstrike { x: 120, y: 4 }]), "{orders:?}");
        assert_eq!(did, Ok("Airstrike on the launcher".into()));
    }

    fn hit(text: &str) -> (String, Vec<(String, String)>) {
        let m = strait_grammar()
            .match_text(text)
            .unwrap_or_else(|| panic!("{text:?} matched nothing"));
        (m.intent, m.slots)
    }

    #[test]
    fn strait_phrases_map_to_their_orders() {
        let s = |n: &str, v: &str| vec![(n.to_string(), v.to_string())];
        assert_eq!(hit("Select all."), ("select".into(), s("group", "all")));
        assert_eq!(hit("select all drones"), ("select".into(), s("group", "all")));
        assert_eq!(hit("Select four drones."), ("select".into(), s("number", "4")));
        assert_eq!(hit("select the guards"), ("select".into(), s("group", "guards")));
        assert_eq!(hit("Launch the convoy!"), ("launch".into(), vec![]));
        assert_eq!(hit("launch"), ("launch".into(), vec![]));
        assert_eq!(hit("Hold the convoy."), ("hold".into(), vec![]));
        assert_eq!(hit("Bomb the launcher!"), ("bomb".into(), s("target", "launcher")));
        assert_eq!(hit("Launcher!"), ("bomb".into(), s("target", "launcher")));
        assert_eq!(hit("bomb"), ("bomb".into(), vec![]));
        assert_eq!(hit("Bomb the soldiers."), ("bomb".into(), s("target", "soldier")));
        assert_eq!(hit("Airstrike!"), ("airstrike".into(), vec![]));
        assert_eq!(hit("air strike the launcher"), ("airstrike".into(), s("target", "launcher")));
        assert_eq!(hit("Guard the base."), ("guard".into(), vec![]));
        assert_eq!(hit("Patriots missiles only."), ("patriots".into(), s("patriots", "missiles")));
        assert_eq!(hit("missiles only"), ("patriots".into(), vec![]));
        assert_eq!(hit("Patriots auto."), ("patriots".into(), s("patriots", "auto")));
        assert_eq!(hit("Rebuild a drone."), ("rebuild".into(), vec![]));
        assert_eq!(hit("Satellite."), ("satellite".into(), vec![]));
        assert_eq!(hit("pause"), ("pause".into(), vec![]));
        assert_eq!(hit("continue"), ("next".into(), vec![]));
        assert_eq!(hit("Launch! Launch the convoy!"), ("launch".into(), vec![]));
        assert_eq!(hit("Convoy, launch."), ("launch".into(), vec![]));
    }

    /// Regression (wave-2 voicewire verifier, round 2): "Don't launch" and
    /// "launch the drones" sent the convoy out, and an early launch can lose
    /// the mission.
    #[test]
    fn launch_said_with_anything_else_does_not_launch() {
        for text in ["Don't launch", "do not launch the convoy", "launch the drones", "launch the satellite"] {
            let m = strait_grammar().match_text(text);
            assert!(m.as_ref().is_none_or(|m| m.intent != "launch"), "{text:?}: {m:?}");
        }
    }
}
