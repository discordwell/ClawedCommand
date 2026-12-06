//! Every explore scene in assets/campaign/scenes is checked against its
//! mission: ids resolve, everything is reachable from the hero spawn,
//! overlapping prompts have priorities, portraits and sprites exist.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cc_core::coords::GridPos;
use cc_core::explore::{
    Ctx, ExploreOutput, ExploreRuntime, ExploreScene, MemoryStore, ScriptStore, inline_map,
    validate_scene,
};
use cc_core::mission::MissionDefinition;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Whether an asset exists. A portrait key with an entry in `assets/portraits/portraits.ron`
/// counts when the file that entry names exists (the client resolves keys through it).
fn asset_exists(path: &str) -> bool {
    if assets().join(path).exists() {
        return true;
    }
    let Some(key) = path.strip_prefix("portraits/").and_then(|p| p.strip_suffix(".png")) else {
        return false;
    };
    let manifest: HashMap<String, String> =
        ron::from_str(&std::fs::read_to_string(assets().join("portraits/portraits.ron")).unwrap()).unwrap();
    manifest.get(key).is_some_and(|file| assets().join("portraits").join(file).exists())
}

fn scenes() -> Vec<(String, ExploreScene, MissionDefinition)> {
    let dir = assets().join("campaign/scenes");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("scenes dir") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "ron") {
            continue;
        }
        let id = path.file_stem().unwrap().to_string_lossy().to_string();
        let scene: ExploreScene = ron::from_str(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mission_path = assets().join(format!("campaign/{id}.ron"));
        let mission: MissionDefinition = ron::from_str(
            &std::fs::read_to_string(&mission_path)
                .unwrap_or_else(|_| panic!("scene {id} has no mission {}", mission_path.display())),
        )
        .unwrap_or_else(|e| panic!("{}: {e}", mission_path.display()));
        out.push((id, scene, mission));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn every_explore_scene_validates() {
    let all = scenes();
    assert!(all.len() >= 3, "expected the office, the lake and the test fixture");
    let mut failures = Vec::new();
    for (id, scene, mission) in &all {
        if let Err(e) = mission.validate() {
            failures.push(format!("{id}: mission: {e:?}"));
        }
        let map = inline_map(mission)
            .unwrap_or_else(|| panic!("{id}: explore missions need an inline map"));
        for e in validate_scene(scene, mission, &map, &asset_exists) {
            failures.push(format!("{id}: {e}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The operator's lines from the old Rust office, verbatim (dated comments
/// sit beside them in the RON).
const OPERATOR_LINES: &[&str] = &[
    "I miss her, but I can't afford the distraction",
    "Plenty of time when I'm dead.",
    "I'm not hungry",
    "Not interested.",
    "My code is my weapon",
    "I'm not thirsty I just need the caffeine",
    "He's busy; no need to interrupt.",
    "I'm fine",
    "My unit.",
    "I feel like I should feel something here, but I don't.",
    "I don't sit unless there's a screen in front of me.",
    "I drive a desk. It gets better mileage.",
    "That's transport's problem. My war happens at a keyboard.",
    "I have the clearance. I don't have the time.",
    "I used to come here when I felt overwhelmed. I'd spend my break just watching the lights blinking.",
    "Then I realized that I could heapsort my priorities. Never did it, but knowing was enough.",
    "If I wanted to eat, I'd eat. The vending machine is faster.",
    "I don't need anything that comes in a box.",
    "We've built wonders. There are Gods everywhere. Sometimes I think that it's the most religious who are the real atheists.",
    "I don't play games that don't have a win condition.",
    "Waste of quarters.",
    "Same uniform every day. It's fine.",
    "Chicken, steak, or mystery. Same answer: not hungry.",
    "They talk about home. I don't want to think about home.",
    "That's not mine to read. And I don't want to.",
    "I get my exercise in the gym. Controlled. Efficient. Done.",
];

#[test]
fn office_keeps_every_operator_line_with_a_dated_marker() {
    let text = std::fs::read_to_string(assets().join("campaign/scenes/dream_office.ron")).unwrap();
    for line in OPERATOR_LINES {
        let quoted = format!("\"{line}\"");
        let row = text
            .lines()
            .find(|l| l.contains(&quoted))
            .unwrap_or_else(|| panic!("missing operator line: {line}"));
        assert!(
            row.contains("// human-requested text (2026-04-06)"),
            "operator line without its dated marker: {line}"
        );
    }
}

#[test]
fn the_lake_ends_only_after_claude_speaks_and_gives_the_sword() {
    let (_, scene, _) = scenes().into_iter().find(|s| s.0 == "dream_lake").unwrap();
    let mut rt = ExploreRuntime::new(scene);
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let at = |rt: &mut ExploreRuntime, store: &mut MemoryStore, p: (i32, i32)| {
        let mut c = Ctx {
            store,
            hero_pos: Some(GridPos::new(p.0, p.1)),
            npc_pos: &npcs,
        };
        rt.tick(0.1, &mut c);
    };
    at(&mut rt, &mut store, (10, 16));
    assert!(rt.take_outputs().is_empty(), "nothing happens at the shore");
    at(&mut rt, &mut store, (10, 11));
    let outs = rt.take_outputs();
    assert!(
        outs.contains(&ExploreOutput::MissionDialogue(vec![0, 1, 2, 3, 4])),
        "{outs:?}"
    );
    for _ in 0..50 {
        at(&mut rt, &mut store, (10, 11));
    }
    assert!(!rt.ended(), "waits for the dialogue");
    assert!(!store.persistent_flag("code_sword_acquired"));
    let mut c = Ctx {
        store: &mut store,
        hero_pos: Some(GridPos::new(10, 11)),
        npc_pos: &npcs,
    };
    rt.dialogue_closed(&mut c);
    for _ in 0..40 {
        rt.tick(0.1, &mut c);
    }
    assert!(c.store.persistent_flag("code_sword_acquired"));
    assert!(rt.ended());
    let outs = rt.take_outputs();
    assert!(matches!(outs.last(), Some(ExploreOutput::EndMission { .. })));
}

/// The full office grind, driven through the real scene data: work whenever
/// allowed, otherwise do what Kell needs. It must pass out at 20 sessions
/// after the forced drinks and workouts.
#[test]
fn office_grind_forces_drinks_and_workouts_then_passes_out_at_twenty() {
    let (_, scene, _) = scenes().into_iter().find(|s| s.0 == "dream_office").unwrap();
    let mut rt = ExploreRuntime::new(scene);
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let (mut work, mut drinks, mut workouts) = (0, 0, 0);
    let mut first_forced_at = None;
    for _ in 0..20_000 {
        if rt.ended() {
            break;
        }
        let mut c = Ctx {
            store: &mut store,
            hero_pos: Some(GridPos::new(47, 30)),
            npc_pos: &npcs,
        };
        // Skip the opening conversation as soon as it shows.
        if rt.take_outputs().iter().any(|o| matches!(o, ExploreOutput::MissionDialogue(_))) {
            rt.dialogue_closed(&mut c);
        }
        let need_drink = c.store.flag("need_drink");
        let need_workout = c.store.flag("need_workout");
        if (need_drink || need_workout) && first_forced_at.is_none() {
            first_forced_at = Some(c.store.counter("work_sessions"));
        }
        let target = if need_drink {
            "vending"
        } else if need_workout {
            "gym"
        } else {
            "desk"
        };
        if rt.interact(target, &mut c) {
            match target {
                "vending" => drinks += 1,
                "gym" => workouts += 1,
                _ => work += 1,
            }
        }
        rt.tick(0.25, &mut c);
    }
    assert!(rt.ended(), "never passed out");
    assert_eq!(work, 20);
    assert_eq!(store.counter("work_sessions"), 20);
    assert_eq!(first_forced_at, Some(6), "forcing starts after six sessions");
    assert!((4..=7).contains(&drinks), "drinks every 2-3 sessions: {drinks}");
    assert!((2..=5).contains(&workouts), "workouts every 3-4 sessions: {workouts}");
    // Every action costs four hours: 8:00 + 4h * actions.
    let actions = work + drinks + workouts;
    let hours = 8 + 4 * actions;
    assert_eq!(rt.day, 1 + hours / 24);
}
