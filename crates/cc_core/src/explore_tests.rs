use super::*;
use crate::mission::{CmpOp, DialogueLine, VoiceStyle};

fn scene(ron_body: &str) -> ExploreScene {
    ron::from_str(ron_body).unwrap_or_else(|e| panic!("scene parse: {e}"))
}

fn ctx<'a>(store: &'a mut MemoryStore, hero: GridPos, npcs: &'a HashMap<String, GridPos>) -> Ctx<'a> {
    Ctx {
        store,
        hero_pos: Some(hero),
        npc_pos: npcs,
    }
}

fn says(outputs: &[ExploreOutput]) -> Vec<String> {
    outputs
        .iter()
        .filter_map(|o| match o {
            ExploreOutput::Say { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

const PHOTO: &str = r#"(
    hero: KellFisher,
    clock: Some((start_hour: 8.0)),
    interactables: [
        (
            id: "photos",
            pos: (x: 5, y: 5),
            prompt: "Look at the Photos",
            responses: [
                (when: Some(TimesSeen(id: "photos", op: Ge, value: 1)),
                 effects: [Say("I feel like I should feel something here, but I don't.")]),
                (effects: [Say("My unit.")]),
            ],
        ),
        (
            id: "co",
            pos: (x: 9, y: 5),
            prompt: "Visit the CO",
            responses: [
                (when: Some(HourBetween(from: 22.0, to: 6.0)), effects: [Say("asleep")]),
                (effects: [Say("busy"), AdvanceClock(16.0)]),
            ],
        ),
    ],
)"#;

#[test]
fn first_matching_response_runs_and_repeat_visits_change_it() {
    let mut rt = ExploreRuntime::new(scene(PHOTO));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(5, 5), &npcs);
    assert!(rt.interact("photos", &mut c));
    assert!(rt.interact("photos", &mut c));
    assert!(rt.interact("photos", &mut c));
    assert_eq!(
        says(&rt.take_outputs()),
        vec![
            "My unit.",
            "I feel like I should feel something here, but I don't.",
            "I feel like I should feel something here, but I don't.",
        ]
    );
    assert_eq!(rt.seen["photos"], 3);
}

#[test]
fn hour_conditions_follow_the_clock_and_wrap_midnight() {
    let mut rt = ExploreRuntime::new(scene(PHOTO));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(9, 5), &npcs);
    rt.interact("co", &mut c); // 08:00 -> busy, clock to 24:00 = day 2 00:00
    assert_eq!(rt.day, 2);
    assert!(rt.hour.abs() < 1e-4);
    rt.interact("co", &mut c); // 00:00 is inside 22..6
    assert_eq!(says(&rt.take_outputs()), vec!["busy", "asleep"]);
    assert!(hour_in_range(23.0, 22.0, 6.0));
    assert!(hour_in_range(5.5, 22.0, 6.0));
    assert!(!hour_in_range(6.0, 22.0, 6.0));
    assert!(hour_in_range(8.0, 8.0, 12.0));
}

#[test]
fn conditions_cover_counters_flags_and_logic() {
    let rt = ExploreRuntime::new(scene(PHOTO));
    let mut store = MemoryStore::default();
    store.set_counter("work", 6);
    store.set_persistent_counter("dream_strait.failures", 2);
    store.set_flag("need_drink", true);
    let at_least = |n, v| TriggerCondition::Counter {
        name: n,
        op: CmpOp::Ge,
        value: v,
    };
    assert!(rt.preview(&at_least("work".into(), 6), &store, None));
    assert!(!rt.preview(&at_least("work".into(), 7), &store, None));
    assert!(rt.preview(&at_least("unset".into(), 0), &store, None));
    assert!(rt.preview(
        &TriggerCondition::PersistentCounter {
            name: "dream_strait.failures".into(),
            op: CmpOp::Eq,
            value: 2
        },
        &store,
        None
    ));
    let not_flag = TriggerCondition::Not(Box::new(TriggerCondition::FlagSet("need_drink".into())));
    assert!(!rt.preview(&not_flag, &store, None));
    assert!(rt.preview(
        &TriggerCondition::Any(vec![not_flag.clone(), TriggerCondition::Always]),
        &store,
        None
    ));
    assert!(!rt.preview(
        &TriggerCondition::All(vec![not_flag, TriggerCondition::Always]),
        &store,
        None
    ));
    // RTS-world conditions are false in explore scenes.
    assert!(!rt.preview(&TriggerCondition::AtTick(0), &store, None));
}

#[test]
fn chance_is_deterministic_and_roughly_fair() {
    let hits = (0..1000).filter(|n| chance_roll(7, *n, 50)).count();
    assert!((400..600).contains(&hits), "{hits}");
    assert_eq!(chance_roll(7, 3, 50), chance_roll(7, 3, 50));
    assert!(!chance_roll(7, 3, 0));
    assert!(chance_roll(7, 3, 100));
}

const GRIND: &str = r#"(
    hero: KellFisher,
    clock: Some((start_hour: 8.0)),
    hud: Some("SESSION {counter:work}/3  |  Day {day}  |  {time}"),
    hud_lines: [
        (when: FlagSet("need_drink"), text: "Kell needs an energy drink."),
        (when: FlagSet("need_drink"), text: "Get a drink.", at: Some((x: 6, y: 1))),
    ],
    interactables: [
        (
            id: "desk",
            pos: (x: 1, y: 1),
            prompt: "Work",
            responses: [
                (when: Some(FlagSet("need_drink")), style: Some(Disabled), effects: []),
                (effects: [
                    Busy(seconds: 2.5, label: "Working"),
                    AddCounter("work", 1),
                    AdvanceClock(4.0),
                    If(when: Counter(name: "work", op: Ge, value: 3),
                       then: [PlayCutscene("passout")],
                       otherwise: [SetFlag("need_drink")]),
                ]),
            ],
        ),
        (
            id: "vending",
            pos: (x: 6, y: 1),
            prompt: "Get Energy Drink",
            responses: [
                (when: Some(FlagSet("need_drink")), style: Some(Urgent),
                 effects: [Busy(seconds: 1.0, label: "Drinking"), ClearFlag("need_drink")]),
                (effects: [Say("Not yet.")]),
            ],
        ),
    ],
    cutscenes: [
        (id: "passout", steps: [Fade(to: 1.0, seconds: 3.0), Wait(3.0), EndMission(result: Victory)]),
    ],
)"#;

#[test]
fn busy_blocks_then_applies_effects_and_forces_the_next_action() {
    let mut rt = ExploreRuntime::new(scene(GRIND));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    {
        let mut c = ctx(&mut store, GridPos::new(1, 1), &npcs);
        assert!(rt.interact("desk", &mut c));
        assert!(rt.is_busy());
        assert_eq!(rt.busy_left(), Some(2.5));
        // F while busy does nothing.
        assert!(!rt.interact("desk", &mut c));
        rt.tick(1.0, &mut c);
        assert!(rt.is_busy());
        rt.tick(1.6, &mut c);
        assert!(!rt.is_busy());
    }
    assert_eq!(store.counter("work"), 1);
    assert!(store.flag("need_drink"));
    assert_eq!(
        rt.hud_text(&store).unwrap(),
        "SESSION 1/3  |  Day 1  |  12:00\nKell needs an energy drink."
    );
    // A line with a place is the next thing to do, not one of the HUD's.
    assert_eq!(rt.goal(&store), Some(("Get a drink.".to_string(), GridPos::new(6, 1))));
    // The desk now shows a disabled prompt and does nothing.
    let f = rt.focus(&store, GridPos::new(1, 1), &npcs).unwrap();
    assert_eq!((f.id.as_str(), f.style), ("desk", PromptStyle::Disabled));
    let mut c = ctx(&mut store, GridPos::new(1, 1), &npcs);
    assert!(!rt.interact("desk", &mut c));
    let f = rt.focus(&*c.store, GridPos::new(6, 1), &npcs).unwrap();
    assert_eq!((f.id.as_str(), f.style), ("vending", PromptStyle::Urgent));
}

#[test]
fn grind_reaches_the_passout_cutscene_and_ends_the_mission() {
    let mut rt = ExploreRuntime::new(scene(GRIND));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(1, 1), &npcs);
    let mut actions = 0;
    while !rt.ended() && actions < 20 {
        let target = if c.store.flag("need_drink") { "vending" } else { "desk" };
        if rt.interact(target, &mut c) {
            actions += 1;
        }
        rt.tick(0.5, &mut c);
    }
    assert!(rt.ended());
    assert_eq!(c.store.counter("work"), 3);
    assert_eq!(actions, 5, "work, drink, work, drink, work");
    let outs = rt.take_outputs();
    assert!(outs.iter().any(|o| matches!(o, ExploreOutput::Fade { to, .. } if *to == 1.0)));
    assert!(matches!(
        outs.last(),
        Some(ExploreOutput::EndMission { result: MissionOutcome::Victory, .. })
    ));
}

const CUTSCENE: &str = r#"(
    hero: KellFisher,
    npcs: [
        (id: "rex", name: "Lt. Rex Harmon", portrait: "portrait_rex_human", home: (x: 3, y: 3),
         talk: [(effects: [Dialogue([(speaker: "Lt. Rex Harmon", text: "Hey.")])])]),
    ],
    speakers: {"Cmdr. Kell Fisher": "portrait_kell_fisher"},
    cutscenes: [
        (id: "intro", steps: [
            Say("one"),
            Wait(1.0),
            Dialogue([(speaker: "Cmdr. Kell Fisher", text: "two"), (speaker: "Lt. Rex Harmon", text: "three")]),
            MoveNpc(npc: "rex", to: (x: 8, y: 8), wait: true),
            Say("four"),
        ]),
    ],
    rules: [(id: "start", when: Always, effects: [PlayCutscene("intro")])],
)"#;

#[test]
fn cutscene_steps_run_in_order_and_wait_for_time_dialogue_and_arrival() {
    let mut rt = ExploreRuntime::new(scene(CUTSCENE));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(0, 0), &npcs);
    rt.tick(0.016, &mut c);
    assert_eq!(says(&rt.take_outputs()), vec!["one"]);
    assert!(rt.is_busy());
    rt.tick(0.5, &mut c);
    assert!(rt.take_outputs().is_empty());
    rt.tick(0.6, &mut c);
    let outs = rt.take_outputs();
    let ExploreOutput::Dialogue(lines) = &outs[0] else {
        panic!("{outs:?}")
    };
    // Portraits come from the speakers table and the NPC.
    assert_eq!(lines[0].portrait, "portrait_kell_fisher");
    assert_eq!(lines[1].portrait, "portrait_rex_human");
    assert_eq!(lines[0].voice_style, VoiceStyle::Normal);
    rt.tick(5.0, &mut c);
    assert!(rt.take_outputs().is_empty(), "waits for the dialogue to close");
    rt.dialogue_closed(&mut c);
    assert_eq!(
        rt.take_outputs(),
        vec![ExploreOutput::MoveNpc {
            npc: "rex".into(),
            via: Vec::new(),
            to: GridPos::new(8, 8)
        }]
    );
    rt.tick(5.0, &mut c);
    assert!(rt.take_outputs().is_empty(), "waits for rex to arrive");
    rt.npc_arrived("rex", &mut c);
    assert_eq!(says(&rt.take_outputs()), vec!["four"]);
    assert!(!rt.is_busy());
    // The rule was once: nothing replays.
    rt.tick(1.0, &mut c);
    assert!(rt.take_outputs().is_empty());
}

const CHOICE: &str = r#"(
    hero: KellFisher,
    rules: [(id: "ask", when: Always, effects: [
        Choice(id: "boat", prompt: "Which one gets me?", options: [
            (id: "earned", label: "The ones who earned it.", effects: [Say("rope")]),
            (id: "daly", label: "The ones with a sister in Daly City.", effects: [Say("table"), SetCounter("x", 5)]),
        ]),
        Say("after"),
    ])],
)"#;

#[test]
fn choice_waits_sets_flags_and_runs_the_picked_option() {
    let mut rt = ExploreRuntime::new(scene(CHOICE));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(0, 0), &npcs);
    rt.tick(0.1, &mut c);
    assert_eq!(
        rt.take_outputs(),
        vec![ExploreOutput::Choice {
            id: "boat".into(),
            prompt: "Which one gets me?".into(),
            options: vec![
                "The ones who earned it.".into(),
                "The ones with a sister in Daly City.".into()
            ],
        }]
    );
    rt.tick(10.0, &mut c);
    assert!(rt.take_outputs().is_empty());
    assert!(!rt.choose(5, &mut c), "out of range");
    assert!(rt.choose(1, &mut c));
    assert_eq!(says(&rt.take_outputs()), vec!["table", "after"]);
    assert!(c.store.flag("boat.daly"));
    assert!(c.store.persistent_flag("boat.daly"));
    assert!(!c.store.flag("boat.earned"));
    assert_eq!(c.store.counter("x"), 5);
    assert!(!rt.choose(0, &mut c), "no choice open");
}

#[test]
fn repeatable_rules_fire_on_each_rising_edge() {
    let mut rt = ExploreRuntime::new(scene(
        r#"(hero: KellFisher, rules: [
            (id: "near", once: false, when: HeroAtPos(hero: KellFisher, position: (x: 5, y: 5), radius: 1),
             effects: [AddCounter("entered", 1)]),
        ])"#,
    ));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    for pos in [(0, 0), (5, 5), (5, 6), (0, 0), (4, 4), (4, 4)] {
        let mut c = ctx(&mut store, GridPos::new(pos.0, pos.1), &npcs);
        rt.tick(0.1, &mut c);
    }
    assert_eq!(store.counter("entered"), 2);
}

#[test]
fn focus_prefers_nearest_then_priority_and_skips_hidden() {
    let mut rt = ExploreRuntime::new(scene(
        r#"(hero: KellFisher, interact_radius: 2, interactables: [
            (id: "a", pos: (x: 0, y: 0), prompt: "A", responses: [(effects: [Hide("b")])]),
            (id: "b", pos: (x: 2, y: 0), prompt: "B", priority: 1, responses: [(effects: [Say("b")])]),
            (id: "c", pos: (x: 9, y: 9), prompt: "C", hidden: true, responses: [(effects: [Say("c")])]),
        ])"#,
    ));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let focus = |rt: &ExploreRuntime, s: &MemoryStore, x, y| rt.focus(s, GridPos::new(x, y), &npcs).map(|f| f.id);
    assert_eq!(focus(&rt, &store, 0, 0).as_deref(), Some("a"));
    assert_eq!(focus(&rt, &store, 1, 0).as_deref(), Some("b"), "tie goes to priority");
    assert_eq!(focus(&rt, &store, 9, 9), None, "hidden");
    let mut c = ctx(&mut store, GridPos::new(0, 0), &npcs);
    rt.interact("a", &mut c);
    assert_eq!(focus(&rt, &store, 1, 0).as_deref(), Some("a"), "b hidden now");
}

/// Found by the commander verifier: interact rex from the desk failed after
/// 15 s, because the desk held the focus at distance 0 while Rex walked past.
/// A requested interact asks for its own target, not whatever F would pick.
#[test]
fn focus_on_finds_the_asked_for_target_under_another_focus() {
    let rt = ExploreRuntime::new(scene(
        r#"(hero: KellFisher, interact_radius: 2, interactables: [
            (id: "desk", pos: (x: 0, y: 0), prompt: "Desk", priority: 1, responses: [(effects: [Say("d")])]),
        ], npcs: [
            (id: "rex", name: "Rex", portrait: "portrait_missing", home: (x: 9, y: 9),
             talk: [(effects: [Say("hey")])]),
        ])"#,
    ));
    let store = MemoryStore::default();
    let hero = GridPos::new(0, 0);
    let walking = HashMap::from([("rex".to_string(), GridPos::new(1, 1))]);
    assert_eq!(rt.focus(&store, hero, &walking).map(|f| f.id).as_deref(), Some("desk"));
    assert_eq!(rt.focus_on("rex", &store, hero, &walking).map(|f| f.id).as_deref(), Some("rex"));
    let away = HashMap::from([("rex".to_string(), GridPos::new(6, 6))]);
    assert_eq!(rt.focus_on("rex", &store, hero, &away), None, "out of reach");
    assert_eq!(rt.focus_on("nobody", &store, hero, &walking), None);
}

#[test]
fn end_mission_stops_everything_queued() {
    let mut rt = ExploreRuntime::new(scene(
        r#"(hero: KellFisher, rules: [
            (id: "end", when: Always, effects: [EndMission(result: Failure, reason: "woke up"), Say("never")]),
            (id: "later", when: Always, effects: [Say("never either")]),
        ])"#,
    ));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(0, 0), &npcs);
    rt.tick(0.1, &mut c);
    rt.tick(0.1, &mut c);
    assert_eq!(
        rt.take_outputs(),
        vec![ExploreOutput::EndMission {
            result: MissionOutcome::Failure,
            reason: "woke up".into()
        }]
    );
    assert!(!rt.is_busy());
}

#[test]
fn a_cutscene_that_plays_itself_stops_instead_of_hanging() {
    let mut rt = ExploreRuntime::new(scene(
        r#"(hero: KellFisher, cutscenes: [(id: "loop", steps: [PlayCutscene("loop")])],
            rules: [(id: "go", when: Always, effects: [PlayCutscene("loop")])])"#,
    ));
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(0, 0), &npcs);
    rt.tick(0.1, &mut c);
    assert!(!rt.is_busy());
    assert!(!rt.take_errors().is_empty());
}

#[test]
fn templates_and_clock_format() {
    let mut store = MemoryStore::default();
    store.set_counter("work_sessions", 7);
    store.set_persistent_counter("f", 2);
    assert_eq!(
        render_template("S {counter:work_sessions}/20 | {pcounter:f} | Day {day} | {time} {odd}", &store, 13.5, 3),
        "S 7/20 | 2 | Day 3 | 13:30 {odd}"
    );
    assert_eq!(format_clock(26.0), "02:00");
    assert_eq!(day_night_tint(12.0).3, 0.0);
    assert!(day_night_tint(0.0).3 > 0.2);
}

#[test]
fn dialogue_lines_parse_with_defaults() {
    let l: DialogueLine = ron::from_str(r#"(speaker: "A", text: "b")"#).unwrap();
    assert_eq!(l.voice_style, VoiceStyle::Normal);
    assert!(l.portrait.is_empty());
}

fn tiny_mission(hero_at: (i32, i32)) -> MissionDefinition {
    // 6x3: a wall column at x=3 splits the map.
    let w = "DryWall";
    let g = "Grass";
    let row = [g, g, g, w, g, g].join(", ");
    let tiles = std::iter::repeat_n(row.as_str(), 3).collect::<Vec<_>>().join(", ");
    ron::from_str(&format!(
        r#"(id: "t", name: "t", act: 0, mission_index: 0,
            map: Inline(width: 6, height: 3, tiles: [{tiles}], elevation: [{}]),
            player_setup: (heroes: [(hero_id: KellFisher, position: (x: {}, y: {}), mission_critical: true)],
                           units: [], buildings: [], starting_food: 0, starting_gpu: 0, starting_nfts: 0),
            enemy_waves: [], objectives: [(id: "o", description: "o", primary: true, condition: Manual)],
            triggers: [], dialogue: [], briefing_text: "", debrief_text: "")"#,
        vec!["0"; 18].join(","),
        hero_at.0,
        hero_at.1
    ))
    .unwrap()
}

#[test]
fn validation_reports_unreachable_unknown_ids_overlaps_and_portraits() {
    let mission = tiny_mission((0, 1));
    let map = inline_map(&mission).unwrap();
    let s = scene(
        r#"(hero: KellFisher, interactables: [
            (id: "near", pos: (x: 1, y: 1), prompt: "x", responses: [(effects: [PlayCutscene("nope"), Hide("ghost")])]),
            (id: "close", pos: (x: 2, y: 2), prompt: "x", responses: [(effects: [CompleteObjective("o")])]),
            (id: "far", pos: (x: 5, y: 1), prompt: "x", responses: [(when: Some(AtTick(3)), effects: [])]),
        ], npcs: [
            (id: "n", name: "N", portrait: "portrait_missing", home: (x: 4, y: 0)),
        ])"#,
    );
    let errors = validate_scene(&s, &mission, &map, &|p| p == "portraits/portrait_kell_fisher.png");
    let has = |needle: &str| errors.iter().any(|e| e.contains(needle));
    assert!(has("unknown cutscene 'nope'"), "{errors:#?}");
    assert!(has("unknown id 'ghost'"), "{errors:#?}");
    assert!(has("'far' at (5, 1) cannot be reached"), "{errors:#?}");
    assert!(has("npc 'n' home (4, 0) cannot be reached"), "{errors:#?}");
    assert!(has("interactable 'near' and interactable 'close'"), "{errors:#?}");
    assert!(has("portrait 'portrait_missing'"), "{errors:#?}");
    assert!(has("does not work in explore scenes"), "{errors:#?}");
    assert!(!has("unknown objective"), "{errors:#?}");

    let ok = scene(
        r#"(hero: KellFisher, placeholder_portraits: ["portrait_missing"], interactables: [
            (id: "near", pos: (x: 1, y: 1), prompt: "x", responses: [(effects: [Say("hi")])]),
        ], npcs: [(id: "n", name: "N", portrait: "portrait_missing", home: (x: 2, y: 0))])"#,
    );
    assert_eq!(validate_scene(&ok, &mission, &map, &|_| false), Vec::<String>::new());
}

#[test]
fn validation_checks_people_against_props_and_each_other() {
    let mission = tiny_mission((0, 1));
    let map = inline_map(&mission).unwrap();
    let errors_for = |body: &str| {
        let s = scene(&format!("(hero: KellFisher, interact_radius: 1, {body})"));
        validate_scene(&s, &mission, &map, &|_| true)
    };
    let talk = r#"talk: [(effects: [Say("hi")])]"#;

    // A person you can talk to beside a prop at the same priority.
    let errors = errors_for(&format!(
        r#"interactables: [(id: "desk", pos: (x: 0, y: 0), prompt: "x", responses: [(effects: [Say("x")])])],
           npcs: [(id: "clerk", name: "Clerk", home: (x: 1, y: 1), {talk})]"#
    ));
    assert!(errors.iter().any(|e| e.contains("interactable 'desk' and npc 'clerk'")), "{errors:#?}");

    // A wanderer reaches a prop that its home alone would not.
    let errors = errors_for(&format!(
        r#"interactables: [(id: "desk", pos: (x: 0, y: 0), radius: Some(0), prompt: "x", responses: [(effects: [Say("x")])])],
           npcs: [(id: "walker", name: "W", home: (x: 2, y: 2), movement: Wander(radius: 1), {talk})]"#
    ));
    assert!(errors.iter().any(|e| e.contains("npc 'walker'")), "{errors:#?}");

    // Two people at the same priority side by side.
    let errors = errors_for(&format!(
        r#"npcs: [(id: "a", name: "A", home: (x: 0, y: 0), {talk}), (id: "b", name: "B", home: (x: 1, y: 0), {talk})]"#
    ));
    assert!(errors.iter().any(|e| e.contains("npc 'a' and npc 'b'")), "{errors:#?}");

    // Fine: a priority apart; a person with nothing to say; shifts that never meet.
    let ok = [
        format!(
            r#"interactables: [(id: "desk", pos: (x: 0, y: 0), prompt: "x", priority: 1, responses: [(effects: [Say("x")])])],
               npcs: [(id: "clerk", name: "Clerk", home: (x: 1, y: 1), {talk})]"#
        ),
        r#"interactables: [(id: "desk", pos: (x: 0, y: 0), prompt: "x", responses: [(effects: [Say("x")])])],
           npcs: [(id: "extra", name: "", home: (x: 1, y: 1))]"#
            .to_string(),
        format!(
            r#"npcs: [(id: "day", name: "D", home: (x: 0, y: 0), present: Some(HourBetween(from: 6.0, to: 22.0)), {talk}),
                     (id: "night", name: "N", home: (x: 1, y: 0), present: Some(HourBetween(from: 22.0, to: 6.0)), {talk})]"#
        ),
    ];
    for body in ok {
        assert_eq!(errors_for(&body), Vec::<String>::new(), "{body}");
    }
    // Shifts that overlap by a quarter hour still clash.
    let errors = errors_for(&format!(
        r#"npcs: [(id: "day", name: "D", home: (x: 0, y: 0), present: Some(HourBetween(from: 6.0, to: 22.25)), {talk}),
                 (id: "night", name: "N", home: (x: 1, y: 0), present: Some(HourBetween(from: 22.0, to: 6.0)), {talk})]"#
    ));
    assert!(errors.iter().any(|e| e.contains("npc 'day' and npc 'night'")), "{errors:#?}");
}

#[test]
fn a_card_can_carry_a_picture_and_validation_checks_it_exists() {
    let s = scene(
        r#"(hero: Lorraine, interactables: [
            (id: "tablet", pos: (x: 1, y: 1), prompt: "Look at the Tablet", responses: [(effects: [
                Card(text: "", seconds: 3.0, image: Some("sprites/city/cards/fragment_sun.png")),
                Card(text: "FRIDAY", seconds: 2.0),
            ])]),
        ])"#,
    );
    let mut rt = ExploreRuntime::new(s.clone());
    let mut store = MemoryStore::default();
    let npcs = HashMap::new();
    let mut c = ctx(&mut store, GridPos::new(1, 1), &npcs);
    assert!(rt.interact("tablet", &mut c));
    assert_eq!(
        rt.take_outputs(),
        vec![ExploreOutput::Card {
            text: String::new(),
            seconds: 3.0,
            image: Some("sprites/city/cards/fragment_sun.png".into()),
            low: false,
        }]
    );
    rt.tick(3.1, &mut c);
    assert_eq!(
        rt.take_outputs(),
        vec![ExploreOutput::Card { text: "FRIDAY".into(), seconds: 2.0, image: None, low: false }]
    );

    let mut mission = tiny_mission((0, 1));
    mission.player_setup.heroes[0].hero_id = HeroId::Lorraine;
    let map = inline_map(&mission).unwrap();
    let errors = validate_scene(&s, &mission, &map, &|_| false);
    assert!(errors.iter().any(|e| e.contains("card image 'sprites/city/cards/fragment_sun.png' does not exist")), "{errors:#?}");
    assert_eq!(validate_scene(&s, &mission, &map, &|_| true), Vec::<String>::new());
}

#[test]
fn validation_checks_places() {
    let mission = tiny_mission((0, 1));
    let map = inline_map(&mission).unwrap();
    let s = scene(
        r#"(hero: KellFisher, places: [
            (name: "Gym", pos: (x: 1, y: 1)),
            (name: "gym", pos: (x: 2, y: 0)),
            (name: "Roof", pos: (x: 4, y: 0), aliases: ["top"]),
        ])"#,
    );
    let errors = validate_scene(&s, &mission, &map, &|_| true);
    let has = |needle: &str| errors.iter().any(|e| e.contains(needle));
    assert!(has("duplicate place 'gym'"), "{errors:#?}");
    assert!(has("place 'Roof' at (4, 0) cannot be reached"), "{errors:#?}");
    assert!(!has("'Gym'"), "{errors:#?}");
}
