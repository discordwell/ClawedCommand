//! Every explore scene in assets/campaign/scenes is checked against its
//! mission: ids resolve, everything is reachable from the hero spawn,
//! overlapping prompts have priorities, portraits and sprites exist.

use std::collections::{HashMap, HashSet};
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
            ExploreOutput::WalkTogether { .. } => rt.walk_over(c),
            _ => {}
        }
    }
    said
}

/// Somebody who plays the first pass of the office, and who is where meanwhile.
struct Shift {
    rt: ExploreRuntime,
    store: MemoryStore,
    people: HashMap<String, GridPos>,
    said: Vec<String>,
    won: bool,
}

impl Shift {
    /// Nothing is asked of him but to work, whether the door is open or not.
    fn may_work(&self) -> bool {
        ["Work at your desk.", "Look around, or go back to work."].contains(&self.goal().as_str())
    }

    fn new() -> Self {
        let scene = office();
        let people = scene.npcs.iter().map(|n| (n.id.clone(), n.home)).collect();
        let mut shift =
            Self { rt: ExploreRuntime::new(scene), store: MemoryStore::default(), people, said: Vec::new(), won: false };
        shift.until_free();
        shift
    }

    fn tick(&mut self, dt: f32) {
        let people = self.people.clone();
        let mut c = Ctx { store: &mut self.store, hero_pos: Some(GridPos::new(57, 28)), npc_pos: &people };
        self.rt.tick(dt, &mut c);
        for o in self.rt.take_outputs() {
            match o {
                ExploreOutput::Say { text, .. } => self.said.push(text),
                ExploreOutput::Dialogue(lines) => {
                    self.said.extend(lines.into_iter().map(|l| l.text));
                    self.rt.dialogue_closed(&mut c);
                }
                ExploreOutput::MissionDialogue(_) => self.rt.dialogue_closed(&mut c),
                ExploreOutput::WalkTogether { .. } => self.rt.walk_over(&mut c),
                ExploreOutput::MoveHero { .. } => self.rt.hero_arrived(&mut c),
                ExploreOutput::MoveNpc { npc, to, .. } | ExploreOutput::Place { npc, at: to, .. } => {
                    self.people.insert(npc, to);
                }
                ExploreOutput::EndMission { result, .. } => {
                    self.won = result == cc_core::mission::MissionOutcome::Victory;
                }
                _ => {}
            }
        }
    }

    /// Until the player has Kell in hand again. Returns the seconds it took.
    fn until_free(&mut self) -> f32 {
        self.tick(0.05);
        let mut seconds = 0.0;
        while self.rt.is_busy() && !self.rt.ended() {
            self.tick(0.05);
            seconds += 0.05;
            assert!(seconds < 120.0, "stuck at {:?}", self.rt.wait());
        }
        seconds
    }

    /// Use something, standing beside it, and wait until Kell is free again.
    fn go(&mut self, id: &str) -> f32 {
        let people = self.people.clone();
        let at = self.rt.scene().interactables.iter().find(|i| i.id == id).unwrap().pos;
        let mut c = Ctx { store: &mut self.store, hero_pos: Some(at), npc_pos: &people };
        assert!(self.rt.interact(id, &mut c), "{id} does nothing");
        self.until_free()
    }

    fn sessions(&self) -> i64 {
        self.store.counter("work_sessions")
    }

    fn goal(&self) -> String {
        self.rt.goal(&self.store).expect("there is always something to do next").0
    }

    /// Who stands or sits on the ops floor.
    fn on_the_floor(&self) -> Vec<String> {
        let floor = |p: &GridPos| (38..76).contains(&p.x) && (16..37).contains(&p.y);
        let mut ids: Vec<String> = self.people.iter().filter(|(_, p)| floor(p)).map(|(id, _)| id.clone()).collect();
        ids.retain(|id| id != "kell_seated" && self.rt.is_visible(id, &self.store, None));
        ids.sort();
        ids
    }
}

/// Five sittings of 1, 2, 3, 4 and 10 sessions. The second, third and fourth end
/// with something Kell needs before the desk takes him again; after the last he
/// passes out.
#[test]
fn the_office_is_five_sittings_and_three_breaks_ask_for_one_thing() {
    let mut shift = Shift::new();
    assert_eq!(shift.goal(), "Work at your desk.");
    for (sessions, asks) in [(1, None), (3, Some("energy_drink")), (6, Some("work_out")), (10, Some("toilet"))] {
        shift.go("work");
        assert_eq!(shift.sessions(), sessions);
        let free = shift.may_work();
        assert_eq!(free, asks.is_none(), "after {sessions}: {}", shift.goal());
        let Some(what) = asks else { continue };
        let hour = (shift.rt.day, shift.rt.hour);
        shift.go("work");
        assert_eq!(shift.sessions(), sessions, "the desk does not take him before he has been there");
        shift.go(what);
        assert!(shift.may_work());
        assert_eq!((shift.rt.day, shift.rt.hour), hour, "time stands still in a break");
    }
    shift.go("work");
    assert_eq!((shift.sessions(), shift.store.counter("sittings")), (20, 5));
    assert!(shift.rt.ended() && shift.won);
    // Twenty times four hours after eight in the morning.
    assert_eq!((shift.rt.day, shift.rt.hour), (4, 16.0));
}

/// Whoever looks at everything and talks to everybody in every break: each
/// time everybody has something to say he has not heard, and so have most
/// things. `-- --nocapture` prints the table.
#[test]
fn every_break_has_something_new_to_say() {
    let scene = office();
    let names: Vec<(String, String)> =
        scene.npcs.iter().filter(|n| !n.talk.is_empty()).map(|n| (n.id.clone(), n.name.clone())).collect();
    let things: Vec<String> = scene.interactables.iter().map(|i| i.id.clone()).filter(|id| id != "work").collect();
    let mut shift = Shift::new();
    let mut heard = HashSet::new();
    println!("break | things there, with something new | people there, with something new | new lines");
    for sitting in 1..=4 {
        shift.go("work");
        let there = |id: &str| shift.rt.is_visible(id, &shift.store, None);
        let seen: Vec<&String> = things.iter().filter(|id| there(id)).collect();
        let met: Vec<&(String, String)> = names.iter().filter(|(id, _)| there(id)).collect();
        // Uses it until it has nothing else to say; how many of the lines are new.
        let mut ask = |id: &str| {
            let from = shift.said.len();
            for _ in 0..8 {
                let people = shift.people.clone();
                let at = people.get(id).copied().or_else(|| scene.interactables.iter().find(|i| i.id == id).map(|i| i.pos));
                shift.rt.interact(id, &mut Ctx { store: &mut shift.store, hero_pos: at, npc_pos: &people });
                shift.until_free();
            }
            shift.said[from..].iter().filter(|line| heard.insert(line.to_string())).count()
        };
        let new_things: Vec<usize> = seen.iter().map(|id| ask(id)).filter(|n| *n > 0).collect();
        let talks: Vec<(&str, usize)> = met.iter().map(|(id, name)| (name.as_str(), ask(id))).collect();
        let silent: Vec<&str> = talks.iter().filter(|(_, n)| *n == 0).map(|(name, _)| *name).collect();
        let lines = new_things.iter().sum::<usize>() + talks.iter().map(|(_, n)| n).sum::<usize>();
        println!("{sitting} | {}, {} | {}, {} | {lines}", seen.len(), new_things.len(), met.len(), met.len() - silent.len());
        assert!(silent.is_empty(), "break {sitting}: nothing new from {silent:?}");
        assert!(new_things.len() >= 40, "break {sitting}: only {} things have something new", new_things.len());
    }
}

/// Who has done it by himself is not asked for it any more.
#[test]
fn a_break_does_not_ask_for_what_was_done_already() {
    let mut shift = Shift::new();
    shift.go("work");
    for what in ["work_out", "toilet", "energy_drink"] {
        shift.go(what);
    }
    for sessions in [3, 6, 10, 20] {
        assert!(shift.may_work(), "before {sessions}");
        shift.go("work");
        assert_eq!(shift.sessions(), sessions);
    }
}

/// The first time the doors are shut and only the desk can be used.
#[test]
fn the_door_is_shut_until_the_first_session_is_over() {
    let mut shift = Shift::new();
    let scene = office();
    let shut = |shift: &Shift| (0..scene.doors.len()).filter(|i| shift.rt.door_shut(*i, &shift.store)).count();
    let usable = |shift: &Shift| {
        let ids = scene.interactables.iter().map(|i| (&i.id, i.pos)).chain(scene.npcs.iter().map(|n| (&n.id, n.home)));
        ids.filter(|(id, at)| shift.rt.focus_on(id, &shift.store, *at, &shift.people).is_some()).count()
    };
    assert_eq!((shut(&shift), usable(&shift)), (scene.doors.len(), 1));
    // No way out of the room past them.
    let (_, _, mission) = scenes().into_iter().find(|s| s.0 == "dream_office").unwrap();
    let mut map = inline_map(&mission).unwrap();
    for tile in scene.doors.iter().flat_map(|d| &d.tiles) {
        map.get_mut(*tile).unwrap().terrain = cc_core::terrain::TerrainType::Rock;
    }
    let inside = cc_core::explore::reachable_tiles(&map, GridPos::new(57, 28));
    assert!(inside.iter().all(|p| (38..76).contains(&p.x) && (16..37).contains(&p.y)), "a way out is open");
    shift.go("work");
    assert_eq!(shut(&shift), 0);
    assert!(usable(&shift) > 60);
}

/// A press passes a picture sooner, but a screen that flashes more than three
/// times a second can hurt somebody.
#[test]
fn pressing_on_hurries_the_sessions_and_never_flashes_too_fast() {
    let mut calm = Shift::new();
    let mut hasty = Shift::new();
    for shift in [&mut calm, &mut hasty] {
        for what in ["work", "work_out", "toilet", "energy_drink"] {
            shift.go(what);
        }
    }
    let seconds = calm.go("work") + calm.go("work") + calm.go("work");
    let (mut time, mut blinks) = (0.0, Vec::new());
    while hasty.sessions() < 10 {
        if !hasty.rt.is_busy() {
            let people = hasty.people.clone();
            let at = Some(GridPos::new(57, 28));
            hasty.rt.interact("work", &mut Ctx { store: &mut hasty.store, hero_pos: at, npc_pos: &people });
        }
        let before = hasty.sessions();
        hasty.rt.seen_enough();
        hasty.tick(0.02);
        time += 0.02;
        if hasty.sessions() > before {
            blinks.push(time);
        }
    }
    assert!(time < seconds * 0.6, "{time} against {seconds}");
    assert!(blinks.windows(2).all(|w| w[1] - w[0] > 0.34), "{blinks:?}");
}

/// After the last session it goes straight on into the lake.
#[test]
fn nothing_stands_between_the_desk_and_the_lake() {
    use cc_core::mission::NextMission;
    use cc_core::mutator::MissionMutator;
    let dream = |id: &str| {
        let (_, _, mission) = scenes().into_iter().find(|s| s.0 == id).unwrap();
        let skips = mission.mutators.iter().find_map(|m| match m {
            MissionMutator::DreamSequence { skip_briefing, skip_debrief, .. } => Some((*skip_briefing, *skip_debrief)),
            _ => None,
        });
        (mission, skips.unwrap())
    };
    let (office, (_, no_debrief)) = dream("dream_office");
    let (lake, (no_briefing, _)) = dream("dream_lake");
    assert!(matches!(office.next_mission, NextMission::Branching { ref on_false, .. } if on_false == "dream_lake"));
    assert!(no_debrief && office.debrief_text.is_empty());
    assert!(no_briefing && lake.briefing_text.is_empty());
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

/// A failed Strait wakes Kell at 03:40 on day 5 at session 19, Rex gives the
/// hint for that failure, and each wake is a different scene.
#[test]
fn each_failure_wakes_kell_with_the_next_hint() {
    use cc_core::explore::format_clock;
    use cc_core::strait::{STRAIT_HINTS_ASSET, parse_strait_hints};
    let hints = parse_strait_hints(&std::fs::read_to_string(assets().join(STRAIT_HINTS_ASSET)).unwrap()).unwrap();
    let mut previous: Option<Vec<String>> = None;
    for f in 1..=hints.len() as i64 {
        let (rt, store, said) = wake(f, 1);
        assert_eq!((rt.day, format_clock(rt.hour).as_str()), (5, "03:40"), "f={f}");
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

/// The base empties a little with every failure.
#[test]
fn the_base_empties_with_failures() {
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
    // Failures empty the desks furthest from Kell first.
    let dist = |id: &str| {
        let n = scene.npcs.iter().find(|n| n.id == id).unwrap();
        (n.home.x - 57).abs().max((n.home.y - 27).abs())
    };
    let day: Vec<i32> = (1..=6).map(|i| dist(&format!("ops_d{i}"))).collect();
    assert!(day.windows(2).all(|w| w[1] <= w[0]), "ops_d1..d6 leave furthest first: {day:?}");
}

/// The ops floor is full in the first picture and thins out in the last ten
/// until nobody but Kell is there.
#[test]
fn the_ops_floor_empties_until_kell_is_alone() {
    let mut shift = Shift::new();
    let mut floor = vec![shift.on_the_floor().len()];
    for what in ["energy_drink", "work_out", "toilet"] {
        shift.store.set_flag(match what { "energy_drink" => "drank", "work_out" => "trained", _ => "washed" }, true);
    }
    while !shift.rt.ended() {
        let people = shift.people.clone();
        let at = Some(GridPos::new(57, 28));
        shift.rt.interact("work", &mut Ctx { store: &mut shift.store, hero_pos: at, npc_pos: &people });
        let before = shift.sessions();
        shift.tick(0.05);
        if shift.sessions() > before {
            floor.push(shift.on_the_floor().len());
        }
    }
    eprintln!("on the floor after each session: {floor:?}");
    assert_eq!(floor.len(), 21);
    assert!(floor[0] >= 9, "{floor:?}");
    assert!(floor[12..].windows(2).all(|w| w[1] <= w[0]), "{floor:?}");
    assert_eq!(floor[20], 0, "{:?}", shift.on_the_floor());
}

/// Straight on, without a look at anything: what the scripts take and the three
/// ways at walking speed.
#[test]
fn a_straight_first_pass_takes_about_two_minutes() {
    let (_, scene, mission) = scenes().into_iter().find(|s| s.0 == "dream_office").unwrap();
    let map = inline_map(&mission).unwrap();
    let pos = |id: &str| scene.interactables.iter().find(|i| i.id == id).unwrap().pos;
    let walk = |id: &str| 2.0 * steps(&map, GridPos::new(57, 28), pos(id)) / scene.walk_speed;
    let ways: f32 = ["energy_drink", "work_out", "toilet"].into_iter().map(walk).sum();
    let mut shift = Shift::new();
    let played: f32 = ["work", "work", "energy_drink", "work", "work_out", "work", "toilet", "work"]
        .into_iter()
        .map(|what| shift.go(what))
        .sum();
    assert!(shift.rt.ended());
    eprintln!("straight on after the opening: {played:.0} s of scripts, {ways:.0} s on the way");
    assert!((60.0..=150.0).contains(&(played + ways)), "{played:.0} s and {ways:.0} s");
}

/// The shortest 8-way walk in tiles (a diagonal step is 1.41).
fn steps(map: &cc_core::map::GameMap, from: GridPos, to: GridPos) -> f32 {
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
}

/// Back from the lake the office has one scene at the big boards, at half past
/// four, and nobody of the first pass stands about.
#[test]
fn after_the_lake_only_the_big_boards_play() {
    let mut store = MemoryStore::default();
    store.set_persistent_flag("code_sword_acquired", true);
    let scene = office();
    let people = scene.npcs.iter().map(|n| (n.id.clone(), n.home)).collect();
    let mut shift = Shift { rt: ExploreRuntime::new(scene), store, people, said: Vec::new(), won: false };
    shift.tick(0.05);
    assert_eq!(shift.on_the_floor(), Vec::<String>::new());
    assert_eq!((shift.rt.day, shift.rt.hour), (5, 4.5));
    shift.until_free();
    assert!(shift.rt.ended() && shift.won);
    assert_eq!(shift.sessions(), 20);
}
