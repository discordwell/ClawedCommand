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

/// The operator's lines (every **[OP]** line in story/interlude_dream_base.md),
/// verbatim, each with its dated comment in the RON. Most were recorded on
/// 2026-04-06; the exceptions are in `OPERATOR_LINES_DATED`.
const OPERATOR_LINES: &[&str] = &[
    "The Colonel's asleep. Smart man. Wrong priorities, but smart.",
    "Henderson just relieved the night shift. He looks worse than they did.",
    "Henderson's been on gate duty for six hours. At least he gets to sit.",
    "Henderson's been on gate duty for nine hours. At least he gets to sit.",
    "Dobbs is on gate now. He's reading a paperback. That's regulation-adjacent.",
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

/// Operator lines recorded on other days: (file under assets/campaign, line, date).
const OPERATOR_LINES_DATED: &[(&str, &str, &str)] = &[
    ("scenes/dream_office.ron", "I am assuming direct control.", "2026-05-02"),
    (
        "dream_office.ron",
        "They look up. Maybe they hear a whistle. Then they're just... gone. Shows them they're just arrogant sacks of monkey.",
        "2026-04-04",
    ),
];

#[test]
fn office_keeps_every_operator_line_with_a_dated_marker() {
    let lines = OPERATOR_LINES
        .iter()
        .map(|l| ("scenes/dream_office.ron", *l, "2026-04-06"))
        .chain(OPERATOR_LINES_DATED.iter().copied());
    for (file, line, date) in lines {
        let text = std::fs::read_to_string(assets().join("campaign").join(file)).unwrap();
        let quoted = format!("\"{line}\"");
        let rows: Vec<&str> = text.lines().filter(|l| l.contains(&quoted)).collect();
        assert!(!rows.is_empty(), "missing operator line in {file}: {line}");
        for row in rows {
            assert!(
                row.contains(&format!("// human-requested text ({date})")),
                "operator line without its dated marker in {file}: {row}"
            );
        }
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
        outs.contains(&ExploreOutput::MissionDialogue(vec![0, 1, 2, 3, 4, 5])),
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
    // The card, then the last two lines.
    for _ in 0..40 {
        rt.tick(0.1, &mut c);
    }
    assert!(rt.take_outputs().contains(&ExploreOutput::MissionDialogue(vec![6, 7])));
    assert!(!c.store.persistent_flag("code_sword_acquired"), "waits for the last lines");
    rt.dialogue_closed(&mut c);
    for _ in 0..40 {
        rt.tick(0.1, &mut c);
    }
    assert!(c.store.persistent_flag("code_sword_acquired"));
    assert!(rt.ended());
    let outs = rt.take_outputs();
    assert!(matches!(outs.last(), Some(ExploreOutput::EndMission { .. })));
}

fn office() -> ExploreScene {
    scenes().into_iter().find(|s| s.0 == "dream_office").unwrap().1
}

/// Close every dialogue the runtime opens and count lines; returns the texts.
fn drain(rt: &mut ExploreRuntime, c: &mut Ctx) -> Vec<String> {
    let mut said = Vec::new();
    for o in rt.take_outputs() {
        match o {
            ExploreOutput::Say { text, .. } => said.push(text),
            ExploreOutput::Dialogue(lines) => {
                said.extend(lines.into_iter().map(|l| l.text));
                rt.dialogue_closed(c);
            }
            ExploreOutput::MissionDialogue(_) => rt.dialogue_closed(c),
            ExploreOutput::MoveHero { .. } => rt.hero_arrived(c),
            _ => {}
        }
    }
    said
}

/// The full office grind, driven through the real scene data: work whenever
/// allowed, otherwise do what Kell needs. It must pass out at 20 sessions
/// after the forced drinks and workouts.
#[test]
fn office_grind_forces_drinks_and_workouts_then_passes_out_at_twenty() {
    let mut rt = ExploreRuntime::new(office());
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let (mut work, mut trips) = (0, 0);
    let mut first_forced_at = None;
    for _ in 0..20_000 {
        if rt.ended() {
            break;
        }
        let mut c = Ctx {
            store: &mut store,
            hero_pos: Some(GridPos::new(57, 28)),
            npc_pos: &npcs,
        };
        drain(&mut rt, &mut c);
        let need_drink = c.store.flag("need_drink");
        let need_workout = c.store.flag("need_workout");
        if (need_drink || need_workout) && first_forced_at.is_none() {
            first_forced_at = Some(c.store.counter("work_sessions"));
        }
        let target = if need_drink {
            "energy_drink"
        } else if need_workout {
            "work_out"
        } else {
            "work"
        };
        if rt.interact(target, &mut c) {
            match target {
                "work" => work += 1,
                _ => trips += 1,
            }
        }
        rt.tick(0.25, &mut c);
    }
    assert!(rt.ended(), "never passed out");
    assert_eq!(work, 20);
    assert_eq!(trips, 2, "one walk to the machine and one to the gym, then cuts");
    let (drinks, workouts) = (store.counter("drinks"), store.counter("workouts"));
    assert_eq!(store.counter("work_sessions"), 20);
    assert_eq!(first_forced_at, Some(6), "forcing starts after six sessions");
    assert!((4..=7).contains(&drinks), "drinks every 2-3 sessions: {drinks}");
    assert!((2..=5).contains(&workouts), "workouts every 3-4 sessions: {workouts}");
    // A session is four hours, a drink half an hour, a workout one.
    let hours = 8.0 + 4.0 * work as f32 + 0.5 * drinks as f32 + 1.0 * workouts as f32;
    assert_eq!(rt.day, 1 + (hours / 24.0).floor() as u32);
}

/// Every interactable the script lists (`- **`id`** ·` rows) is in the scene.
#[test]
fn office_has_every_interactable_in_the_script() {
    let script = std::fs::read_to_string(assets().join("../story/interlude_dream_base.md")).unwrap();
    let scene = office();
    let ids: Vec<&str> = scene.interactables.iter().map(|i| i.id.as_str()).collect();
    let listed: Vec<&str> = script
        .lines()
        .filter_map(|l| l.strip_prefix("- **`"))
        .filter_map(|l| l.split('`').next())
        .collect();
    assert!(listed.len() >= 70, "script rows: {}", listed.len());
    let missing: Vec<&&str> = listed.iter().filter(|id| !ids.contains(id)).collect();
    assert!(missing.is_empty(), "script interactables missing from the scene: {missing:?}");
}

/// The scene quotes the hint file word for word: Rex's clear line in his
/// wake, each owner's vague and explicit lines in that owner's talk.
#[test]
fn office_quotes_every_hint_from_the_hint_file() {
    use cc_core::strait::{STRAIT_HINTS_ASSET, parse_strait_hints};
    let hints = parse_strait_hints(&std::fs::read_to_string(assets().join(STRAIT_HINTS_ASSET)).unwrap()).unwrap();
    let scene = office();
    let ron = |v: &dyn std::fmt::Debug| format!("{v:?}");
    for (n, hint) in hints.iter().enumerate() {
        let wake = scene
            .cutscenes
            .iter()
            .find(|c| c.id == format!("wake_{}", n + 1))
            .unwrap_or_else(|| panic!("no wake_{}", n + 1));
        assert!(ron(&wake.steps).contains(&ron(&hint.clear)), "wake_{} lacks Rex's line for {}", n + 1, hint.id);
        for owner in &hint.owners {
            let theirs: Vec<_> = scene
                .npcs
                .iter()
                .filter(|p| p.id == owner.npc || p.id.starts_with(&format!("{}_", owner.npc)))
                .collect();
            assert!(!theirs.is_empty(), "no npc {}", owner.npc);
            for p in theirs {
                let talk = ron(&p.talk);
                assert!(talk.contains(&ron(&owner.vague)), "{} lacks the vague {} line", p.id, hint.id);
                assert!(talk.contains(&ron(&owner.explicit)), "{} lacks the explicit {} line", p.id, hint.id);
            }
        }
    }
}

fn wake(f: i64, last_loss: i64) -> (ExploreRuntime, MemoryStore, Vec<String>) {
    let mut rt = ExploreRuntime::new(office());
    let mut store = MemoryStore::default();
    store.set_persistent_counter("dream_strait.failures", f);
    store.set_persistent_counter("dream_strait.last_loss", last_loss);
    let npcs = HashMap::new();
    let mut said = Vec::new();
    for _ in 0..400 {
        let mut c = Ctx {
            store: &mut store,
            hero_pos: Some(GridPos::new(57, 28)),
            npc_pos: &npcs,
        };
        rt.tick(0.1, &mut c);
        said.extend(drain(&mut rt, &mut c));
        if !rt.is_busy() {
            break;
        }
    }
    (rt, store, said)
}

/// A failed Strait wakes Kell at 03:40 on day 4 at session 19, Rex gives the
/// hint for that failure, and each wake is a different scene.
#[test]
fn each_failure_wakes_kell_with_the_next_hint() {
    use cc_core::explore::format_clock;
    use cc_core::strait::{STRAIT_HINTS_ASSET, parse_strait_hints};
    let hints = parse_strait_hints(&std::fs::read_to_string(assets().join(STRAIT_HINTS_ASSET)).unwrap()).unwrap();
    let mut previous: Option<Vec<String>> = None;
    for f in 1..=hints.len() as i64 {
        let (rt, store, said) = wake(f, 1);
        assert_eq!((rt.day, format_clock(rt.hour).as_str()), (4, "03:40"), "f={f}");
        assert_eq!(store.counter("work_sessions"), 19);
        assert!(store.persistent_flag("dream_strait.looping"), "the base routes back to the Strait");
        assert!(!rt.is_busy(), "f={f}: the wake ends and the player can walk");
        let hint = &hints[f as usize - 1];
        assert!(said.contains(&hint.clear), "f={f}: Rex never said {:?}; said {said:?}", hint.id);
        for later in &hints[f as usize..] {
            assert!(!said.contains(&later.clear), "f={f}: Rex gave {} early", later.id);
        }
        assert_ne!(previous.as_ref(), Some(&said), "f={f}: same wake as before");
        previous = Some(said);
    }
    // Every trick told: Rex lists them and ends on the one for how Kell lost.
    let (_, _, said) = wake(9, 3);
    assert!(said.iter().any(|l| l.starts_with("Soldiers on the beach.")), "{said:?}");
    assert!(said.iter().any(|l| l.starts_with("Don't press Enter at the start.")), "{said:?}");
    // Kell's first line follows how he lost.
    let (_, _, said) = wake(1, 2);
    assert!(said.contains(&"They hit the base. Not the boats. The base.".to_string()), "{said:?}");
}

/// On a loop the C2 console runs the short C2 beat with the operator's line
/// and wins the base mission, which routes to the Strait.
#[test]
fn the_c2_console_takes_kell_back_to_the_strait() {
    for (f, keeps) in [(2, false), (6, true)] {
        let (mut rt, mut store, _) = wake(f, 1);
        let npcs = HashMap::new();
        let mut said = Vec::new();
        let mut ended = None;
        let mut c = Ctx {
            store: &mut store,
            hero_pos: Some(GridPos::new(90, 27)),
            npc_pos: &npcs,
        };
        assert!(rt.interact("c2_console", &mut c));
        for _ in 0..400 {
            rt.tick(0.1, &mut c);
            for o in rt.take_outputs() {
                match o {
                    ExploreOutput::Dialogue(lines) => {
                        said.extend(lines.into_iter().map(|l| l.text));
                        rt.dialogue_closed(&mut c);
                    }
                    ExploreOutput::MoveHero { .. } => rt.hero_arrived(&mut c),
                    ExploreOutput::EndMission { result, .. } => ended = Some(result),
                    _ => {}
                }
            }
        }
        assert_eq!(ended, Some(cc_core::mission::MissionOutcome::Victory), "f={f}");
        assert!(said.contains(&"I am assuming direct control.".to_string()), "f={f}: {said:?}");
        assert_eq!(said.iter().any(|l| l.contains("Park, Ortiz, Vance")), keeps, "f={f}: {said:?}");
    }
    // The first pass has no C2 beat at the console yet.
    let mut rt = ExploreRuntime::new(office());
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = Ctx { store: &mut store, hero_pos: Some(GridPos::new(90, 27)), npc_pos: &npcs };
    rt.tick(0.1, &mut c);
    drain(&mut rt, &mut c);
    assert!(rt.interact("c2_console", &mut c));
    assert!(drain(&mut rt, &mut c).contains(&"Not yet. Harmon has the watch.".to_string()));
}

/// The base empties a little with every failure, and the ops floor fills and
/// empties with the clock.
#[test]
fn the_base_empties_with_failures_and_the_ops_floor_follows_the_clock() {
    let scene = office();
    let present = |f: i64, hour: f32, prefix: &str| -> usize {
        let mut rt = ExploreRuntime::new(scene.clone());
        rt.hour = hour;
        let mut store = MemoryStore::default();
        store.set_persistent_counter("dream_strait.failures", f);
        scene
            .npcs
            .iter()
            // Henderson stays on at night once nobody is left to relieve him.
            .filter(|n| n.id != "henderson")
            .filter(|n| n.id.starts_with(prefix) && rt.is_visible(&n.id, &store, None))
            .count()
    };
    let at_night: Vec<usize> = (1..=8).map(|f| present(f, 3.67, "")).collect();
    assert!(at_night.windows(2).all(|w| w[1] <= w[0]), "{at_night:?}");
    assert!(at_night[7] + 8 <= at_night[0], "f=8 should be clearly emptier: {at_night:?}");
    let ops = |hour| present(0, hour, "ops_");
    assert!(ops(8.0) >= 6 && ops(12.0) >= 6, "day shift");
    assert!(ops(20.0) < ops(12.0) && ops(0.5) < ops(20.0) && ops(4.0) == 0, "{} {} {}", ops(20.0), ops(0.5), ops(4.0));
    assert!(present(6, 12.0, "ops_") < ops(12.0), "a desk empties per two failures");

    // What the player sees from Kell's desk: the day shift sits around him, the
    // night shift further out (regression: the day shift sat off screen, so the
    // floor looked fuller at 22:00 than at noon).
    let near_desk = |f: i64, hour: f32| -> Vec<&str> {
        let mut rt = ExploreRuntime::new(scene.clone());
        rt.hour = hour;
        let mut store = MemoryStore::default();
        store.set_persistent_counter("dream_strait.failures", f);
        scene
            .npcs
            .iter()
            .filter(|n| (n.home.x - 57).abs() <= 8 && (n.home.y - 27).abs() <= 8)
            .filter(|n| rt.is_visible(&n.id, &store, None))
            .map(|n| n.id.as_str())
            .collect()
    };
    let (noon, late) = (near_desk(0, 12.0), near_desk(0, 22.0));
    assert!(near_desk(0, 8.0).len() >= 9, "Rex, Park, Ortiz and six more at 08:00: {:?}", near_desk(0, 8.0));
    assert!(noon.len() > late.len() + 2, "noon {noon:?} should be fuller than 22:00 {late:?}");
    // Failures empty the desks furthest from Kell first.
    let dist = |id: &str| {
        let n = scene.npcs.iter().find(|n| n.id == id).unwrap();
        (n.home.x - 57).abs().max((n.home.y - 27).abs())
    };
    let day: Vec<i32> = (1..=6).map(|i| dist(&format!("ops_d{i}"))).collect();
    assert!(day.windows(2).all(|w| w[1] <= w[0]), "ops_d1..d6 leave furthest first: {day:?}");
}

/// A straight first pass (work whenever allowed, walk to the drink or the
/// gym when forced) takes about three minutes: the rant, the walks at walk speed
/// along the shortest path, and every progress bar. It took five to seven, and a
/// player would have closed the tab in the third.
#[test]
fn a_straight_first_pass_takes_about_three_minutes() {
    let (_, scene, mission) = scenes().into_iter().find(|s| s.0 == "dream_office").unwrap();
    let map = inline_map(&mission).unwrap();
    // Shortest 8-way walk in tiles (a diagonal step is 1.41).
    let walk = |from: GridPos, to: GridPos| -> f32 {
        use std::cmp::Reverse;
        // Dijkstra in thousandths of a tile.
        let mut best: HashMap<GridPos, u32> = HashMap::from([(from, 0)]);
        let mut open = std::collections::BinaryHeap::from([(Reverse(0u32), from.x, from.y)]);
        while let Some((Reverse(d), x, y)) = open.pop() {
            let p = GridPos::new(x, y);
            if p == to {
                return d as f32 / 1000.0;
            }
            if best.get(&p).is_some_and(|&b| d > b) {
                continue;
            }
            for n in map.neighbors(p) {
                if !map.can_move_between(p, n) {
                    continue;
                }
                let nd = d + if n.x != p.x && n.y != p.y { 1414 } else { 1000 };
                if best.get(&n).is_none_or(|&b| nd < b) {
                    best.insert(n, nd);
                    open.push((Reverse(nd), n.x, n.y));
                }
            }
        }
        panic!("no path to {to:?}");
    };
    let pos = |id: &str| scene.interactables.iter().find(|i| i.id == id).unwrap().pos;
    let desk = GridPos::new(57, 28);
    let drink_trip = 2.0 * walk(desk, pos("energy_drink")) / scene.walk_speed;
    let gym_trip = 2.0 * walk(desk, pos("work_out")) / scene.walk_speed;
    // Reading the rant: about 15 characters a second.
    let rant: usize = mission.dialogue.iter().map(|l| l.text.len()).sum();
    let read = rant as f32 / 15.0;

    // Count the forced trips by playing the grind.
    let mut rt = ExploreRuntime::new(scene.clone());
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let (mut drinks, mut workouts, mut played) = (0, 0, 0.0);
    for _ in 0..20_000 {
        if rt.ended() {
            break;
        }
        let mut c = Ctx { store: &mut store, hero_pos: Some(desk), npc_pos: &npcs };
        drain(&mut rt, &mut c);
        let target = if c.store.flag("need_drink") {
            "energy_drink"
        } else if c.store.flag("need_workout") {
            "work_out"
        } else {
            "work"
        };
        if rt.interact(target, &mut c) {
            match target {
                "energy_drink" => drinks += 1,
                "work_out" => workouts += 1,
                _ => {}
            }
        }
        rt.tick(0.25, &mut c);
        played += 0.25;
    }
    let total = read + played + drinks as f32 * drink_trip + workouts as f32 * gym_trip;
    eprintln!(
        "straight run: {total:.0} s (rant {read:.0} s, at work {played:.0} s, {drinks} walks to the machine of {drink_trip:.1} s, {workouts} to the gym of {gym_trip:.1} s)"
    );
    assert!((140.0..=220.0).contains(&total), "straight run takes {total:.0} s");
}
