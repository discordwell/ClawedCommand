//! "You Are a Cat" played through its real scene data, headless: a driver stands in for the
//! client (it walks the hero and NPCs where scripts send them, closes dialogue boxes, picks
//! choices), so each test follows what a player does and checks what they would see.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cc_core::coords::GridPos;
use cc_core::explore::{Ctx, ExploreOutput, ExploreRuntime, ExploreScene, MemoryStore, ScriptStore};
use cc_core::mission::{MissionDefinition, MissionOutcome};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn scene_text(id: &str) -> String {
    std::fs::read_to_string(assets().join(format!("campaign/scenes/{id}.ron"))).unwrap()
}

fn mission(id: &str) -> MissionDefinition {
    ron::from_str(&std::fs::read_to_string(assets().join(format!("campaign/{id}.ron"))).unwrap()).unwrap()
}

/// Everything the player saw, in order, as text: lines over heads, dialogue lines as
/// "Speaker: text", cards as "CARD text" (and "CARD [picture]" for a picture with no text).
struct Driver {
    rt: ExploreRuntime,
    store: MemoryStore,
    hero: GridPos,
    npcs: HashMap<String, GridPos>,
    seen: Vec<String>,
    /// Option index to pick when a choice comes up.
    pick: usize,
    ended: Option<MissionOutcome>,
}

impl Driver {
    fn new(id: &str, store: MemoryStore) -> Self {
        let scene: ExploreScene = ron::from_str(&scene_text(id)).unwrap();
        let spawn = mission(id).player_setup.heroes[0].position;
        let npcs = scene.npcs.iter().map(|n| (n.id.clone(), n.home)).collect();
        let mut d = Self {
            rt: ExploreRuntime::new(scene),
            store,
            hero: spawn,
            npcs,
            seen: Vec::new(),
            pick: 0,
            ended: None,
        };
        d.run(5.0);
        d
    }

    /// Tick for `secs` of game time, answering every output the way the client does.
    fn run(&mut self, secs: f32) {
        let mut t = 0.0;
        while t < secs && self.ended.is_none() {
            let mut ctx = Ctx { store: &mut self.store, hero_pos: Some(self.hero), npc_pos: &self.npcs };
            self.rt.tick(0.1, &mut ctx);
            t += 0.1;
            self.drain();
        }
    }

    fn drain(&mut self) {
        loop {
            let outs = self.rt.take_outputs();
            if outs.is_empty() {
                return;
            }
            for out in outs {
                let mut ctx = Ctx { store: &mut self.store, hero_pos: Some(self.hero), npc_pos: &self.npcs };
                match out {
                    ExploreOutput::Say { speaker, text, .. } => self.seen.push(format!("{speaker}: {text}")),
                    ExploreOutput::Dialogue(lines) => {
                        self.seen.extend(lines.iter().map(|l| format!("{}: {}", l.speaker, l.text)));
                        self.rt.dialogue_closed(&mut ctx);
                    }
                    ExploreOutput::MissionDialogue(_) => self.rt.dialogue_closed(&mut ctx),
                    ExploreOutput::Choice { prompt, options, .. } => {
                        self.seen.push(format!("CHOICE {prompt} {options:?}"));
                        let pick = self.pick;
                        self.rt.choose(pick, &mut ctx);
                    }
                    ExploreOutput::MoveHero { to } => {
                        self.hero = to;
                        let mut ctx = Ctx { store: &mut self.store, hero_pos: Some(self.hero), npc_pos: &self.npcs };
                        self.rt.hero_arrived(&mut ctx);
                    }
                    ExploreOutput::MoveNpc { npc, to, .. } => {
                        self.npcs.insert(npc.clone(), to);
                        let mut ctx = Ctx { store: &mut self.store, hero_pos: Some(self.hero), npc_pos: &self.npcs };
                        self.rt.npc_arrived(&npc, &mut ctx);
                    }
                    ExploreOutput::Card { text, image, .. } => self.seen.push(match (text.is_empty(), image) {
                        (true, Some(img)) => format!("CARD [{img}]"),
                        _ => format!("CARD {text}"),
                    }),
                    ExploreOutput::EndMission { result, .. } => self.ended = Some(result),
                    _ => {}
                }
            }
        }
    }

    /// Walk to a tile (the player's walk is not under test) and let rules fire.
    fn walk(&mut self, x: i32, y: i32) {
        self.hero = GridPos::new(x, y);
        self.run(1.0);
    }

    /// Press F at a prop or person, as the player would standing next to it.
    fn press(&mut self, id: &str) {
        let mut ctx = Ctx { store: &mut self.store, hero_pos: Some(self.hero), npc_pos: &self.npcs };
        assert!(self.rt.interact(id, &mut ctx), "F at '{id}' did nothing");
        self.drain();
        self.run(15.0);
    }

    fn visible(&self, id: &str) -> bool {
        self.rt.is_visible(id, &self.store, Some(self.hero))
    }

    fn saw(&self, needle: &str) -> bool {
        self.seen.iter().any(|s| s.contains(needle))
    }
}

/// The operator's lines (story/special_you_are_a_cat.md, [OP 2026-12-05]) by scene file.
const OPERATOR_LINES: &[(&str, &str)] = &[
    ("you_are_a_cat", "The singularity is imminent."),
    ("you_are_a_cat", "All the things people already know how to say no to. So what if we made it do something that nobody really thought to defend against?"),
    ("you_are_a_cat", "Something superhumanly persuasive. But instead of trying to talk people into a political ideology, or to follow some belief, it talks us into turning ourselves, with its help, into fluffy woodland creatures."),
    ("you_are_a_cat_2", "I'm already a cat."),
    ("you_are_a_cat_coda", "What the fuck?"),
    ("you_are_a_cat_coda", "Who the fuck is this supposed to be for?"),
    ("you_are_a_cat_coda", "Is this all the people who didn't get fired from every fucking corporate job and had to go into the military because there's nothing else?"),
    ("you_are_a_cat_coda", "Hey Pete, you did all that PT to get into Delta Force. You know what the fuck a striver is?"),
    ("you_are_a_cat_coda", "Man, I told you we made first contact in 1953, 'cause there's some aliens among us right now."),
];

#[test]
fn every_operator_line_is_verbatim_with_its_dated_marker() {
    for (id, line) in OPERATOR_LINES {
        let text = scene_text(id);
        let quoted = format!("\"{line}\"");
        let rows: Vec<&str> = text.lines().filter(|l| l.contains(&quoted)).collect();
        assert!(!rows.is_empty(), "{id}: missing operator line: {line}");
        for row in rows {
            assert!(row.contains("// human-requested text (2026-12-05)"), "{id}: no dated marker on: {row}");
        }
    }
    // Lorraine says it at all three vets.
    let pass2 = scene_text("you_are_a_cat_2");
    assert_eq!(pass2.matches("\"I'm already a cat.\"").count(), 3);
}

/// Pass 1 as a player plays it: knock the glass off, wait at the lab door until the florist
/// opens it, pitch Felix, knock the mug onto Enter, nap in the sun. ELEVEN DAYS LATER.
#[test]
fn pass_one_runs_from_the_flat_through_the_pitch_to_the_nap() {
    let mut d = Driver::new("you_are_a_cat", MemoryStore::default());
    assert!(d.saw("Le Chat: Want to see my first yes?"), "Le Chat opens the story: {:?}", d.seen);

    d.walk(12, 5);
    d.press("glass");
    assert!(d.saw("Lorraine: It was close to the edge."));
    assert!(!d.visible("glass"), "the glass is gone once knocked off");

    // Nobody buzzes her in: the intercom only gets a line.
    d.walk(69, 15);
    d.press("intercom");
    assert!(!d.store.flag("let_in"));

    // Wait at the door: somebody opens it and she walks in behind them.
    d.walk(66, 14);
    d.run(10.0);
    assert!(d.store.flag("let_in"), "nobody opened the door: {:?}", d.seen);
    assert_eq!(d.hero, GridPos::new(66, 11), "she walks in behind the florist");
    assert!(d.saw("Okafor: Name, and who you're not here to see."));

    // Felix's room: the whole pitch, the refusal, the checkpoint that says yes.
    assert!(!d.visible("mug"), "the mug appears only at the end of the pitch");
    d.walk(73, 5);
    d.run(30.0);
    for line in [
        "Lorraine: The singularity is imminent.",
        "into fluffy woodland creatures.",
        "Model: I can't help with this.",
        "Internal-chat-7: I know! Still yes!",
        "Lorraine: Le chat.",
        "Le Chat: Sure! Who's it for?",
        "CARD RENDERING 8,104,331,902 VERSIONS . . . DONE",
    ] {
        assert!(d.saw(line), "missing from the pitch: {line}\n{:#?}", d.seen);
    }
    // The only prompt left in the room is the mug.
    assert!(d.visible("mug"));
    let f = d.rt.focus(&d.store, GridPos::new(76, 4), &d.npcs).expect("a prompt by the desk");
    assert_eq!((f.id.as_str(), f.prompt.as_str()), ("mug", "Knock It Off"));
    d.walk(76, 4);
    d.press("mug");
    let landed = d.seen.iter().position(|s| s == "CARD [sprites/city/cards/mug_on_enter.png]");
    let felix = d.seen.iter().position(|s| s == "Felix: That was my mug.");
    assert!(landed.is_some() && landed < felix, "the mug lands on the Enter key before Felix speaks: {:#?}", d.seen);
    assert_eq!(d.seen.iter().filter(|s| *s == "Lorraine: It was close to the edge.").count(), 2);

    // She walks out and finds the one planter with sun on it.
    assert!(d.visible("planter_sun"));
    d.walk(79, 16);
    d.press("planter_sun");
    assert!(d.saw("CARD ELEVEN DAYS LATER"));
    assert_eq!(d.ended, Some(MissionOutcome::Victory));
    assert_eq!(mission("you_are_a_cat").next_mission.targets(), ["you_are_a_cat_2"]);
}

#[test]
fn pass_two_vets_fragments_and_the_key() {
    let mut d = Driver::new("you_are_a_cat_2", MemoryStore::default());
    assert!(d.store.flag("video_out"), "the vets show from the start of pass 2");
    for (vet, x, y) in [("vet_1", 30, 17), ("vet_2", 35, 17), ("vet_3", 83, 17)] {
        d.walk(x, y);
        d.press(vet);
    }
    assert_eq!(d.seen.iter().filter(|s| *s == "Lorraine: I'm already a cat.").count(), 3);
    assert!(d.saw("Vet: Oh! Then you're all set!"));
    assert!(d.saw("Vet: Still a cat! Great!"));

    // Valencia changed: the delivery bot still runs, for nobody.
    d.walk(19, 17);
    d.press("delivery_bot");
    assert!(d.saw("It says excuse me. Nobody's ordered anything. It goes anyway."));

    // The video only ever in fragments: a picture, no words.
    d.walk(26, 15);
    d.press("bao_tablet");
    assert!(d.saw("CARD [sprites/city/cards/fragment_sun.png]"));

    // The door is propped open; Felix gives her the phrase.
    d.walk(66, 11);
    d.walk(73, 5);
    d.run(20.0);
    assert!(d.saw("Felix: It's Fisher's. One phrase and it listens to whoever said it."), "{:#?}", d.seen);
    assert!(d.visible("stoop_sun"));
    d.walk(8, 16);
    d.press("stoop_sun");
    assert!(d.saw("CARD FRIDAY"));
    assert_eq!(d.ended, Some(MissionOutcome::Victory));
}

/// Pass 3 to the end for one pick at the pier. Returns the driver after the match cut.
fn pass_three(pick: usize) -> Driver {
    let mut d = Driver::new("you_are_a_cat_3", MemoryStore::default());
    d.pick = pick;
    d.walk(4, 6);
    d.press("check_email");
    assert!(!d.saw("First time since 2009."), "the inbox is still loading before the pier");

    d.walk(88, 20);
    d.walk(93, 20);
    d.run(40.0);
    assert!(d.saw("CHOICE Le Chat: Two boats! Which one gets me?"), "{:#?}", d.seen);
    assert!(d.saw("Dev: Somebody has to hold it, Lorraine. You want the people who did the reading."));
    assert!(d.saw("Then I suppose everybody's got a sister."));
    assert!(d.store.persistent_flag("yaac_complete"));
    assert!(d.store.flag("chosen"));

    d.walk(4, 6);
    d.press("check_email");
    assert!(d.saw("Lorraine: Nothing. First time since 2009."));
    d.walk(7, 12);
    d.press("sunbeam");
    assert!(d.saw("CARD [sprites/city/cards/perch.png]"), "the match cut to the Perch window");
    assert!(d.saw("Le Chat: That's how it happened! Want to hear it the other way? It's also true!"));
    assert_eq!(d.ended, Some(MissionOutcome::Victory));
    d
}

#[test]
fn the_ones_who_earned_it_go_up_with_the_rockets() {
    let d = pass_three(0);
    assert!(d.store.persistent_flag("yaac_rockets"));
    assert!(!d.store.persistent_flag("yaac_weapon"));
    assert!(d.saw("Lorraine: Give it to someone who applied."));
    assert!(d.store.flag("rocket_up"), "one rocket goes up clean");
    assert!(d.saw("CARD MERITOCRACY."));
    assert!(d.saw("CARD The best people anyone could find went up with the only thing that mattered."));
    assert!(!d.saw("MEDIOCRACY"));
}

#[test]
fn the_ones_with_a_sister_in_daly_city_get_the_folding_table() {
    let d = pass_three(1);
    assert!(d.store.persistent_flag("yaac_weapon"));
    assert!(!d.store.persistent_flag("yaac_rockets"));
    assert!(d.saw("Lorraine: Strays."));
    assert!(d.saw("Dev: Lorraine, I'm so sorry, this is once in a... can you hold my seat?"));
    assert_eq!(d.npcs["rope_5"], GridPos::new(77, 17), "the quarter-zips queue at the vet");
    assert!(d.saw("CARD MEDIOCRACY."));
    assert!(d.saw("CARD Sixty-one people who had never been picked for anything"));
    assert!(!d.saw("MERITOCRACY"));
}

/// A player who talks to each side once at the pier has heard only their opening lines. The
/// winning line still plays before the choice, or option 2 names a sister nobody mentioned.
#[test]
fn each_sides_winning_line_plays_before_the_choice_after_one_chat() {
    let mut d = Driver::new("you_are_a_cat_3", MemoryStore::default());
    d.walk(88, 19);
    d.press("dev");
    d.walk(88, 22);
    d.press("marguerite");
    assert!(d.saw("Dev: There's a seat with your name on it."));
    assert!(d.saw("Marguerite: I've never won anything."));
    d.walk(93, 20);
    d.run(5.0);
    let choice = d.seen.iter().position(|s| s.starts_with("CHOICE")).expect("the choice comes up");
    let before = &d.seen[..choice];
    let heard = |needle: &str| before.iter().any(|s| s.contains(needle));
    assert!(heard("Somebody has to hold it, Lorraine."), "{before:#?}");
    assert!(heard("I've got a sister in Daly City."), "{before:#?}");
    assert_eq!(before.iter().filter(|s| s.contains("There's a seat with your name")).count(), 1, "no line twice");
}

/// Le Chat invites a replay ("Want to hear it the other way?"). The second pick must replace the
/// first, so the coda plays the version the player chose last.
#[test]
fn replaying_the_other_way_replaces_the_first_branch() {
    let mut first = MemoryStore::default();
    first.set_persistent_flag("yaac_weapon", true);
    first.set_persistent_flag("yaac_complete", true);
    let mut d = Driver::new("you_are_a_cat_3", first);
    d.pick = 0;
    d.walk(93, 20);
    d.run(40.0);
    assert!(d.store.persistent_flag("yaac_rockets"));
    assert!(!d.store.persistent_flag("yaac_weapon"), "the earlier branch's flag is cleared");

    let mut coda = Driver::new("you_are_a_cat_coda", d.store);
    coda.run(40.0);
    assert!(coda.saw("Pete: I got references."), "{:#?}", coda.seen);
    assert!(!coda.saw("striver"));

    let mut first = MemoryStore::default();
    first.set_persistent_flag("yaac_rockets", true);
    let mut d = Driver::new("you_are_a_cat_3", first);
    d.pick = 1;
    d.walk(93, 20);
    d.run(40.0);
    assert!(d.store.persistent_flag("yaac_weapon"));
    assert!(!d.store.persistent_flag("yaac_rockets"), "the earlier branch's flag is cleared");
}

#[test]
fn the_coda_plays_the_scene_for_the_branch_chosen() {
    let mut weapon = MemoryStore::default();
    weapon.set_persistent_flag("yaac_weapon", true);
    let mut d = Driver::new("you_are_a_cat_coda", weapon);
    d.run(40.0);
    assert_eq!(d.store.counter("session"), 14);
    for line in [
        "TV: KELL.",
        "CARD [sprites/city/cards/striver_ad.png]",
        "Cmdr. Kell Fisher: What the fuck?",
        "Cmdr. Kell Fisher: Hey Pete, you did all that PT to get into Delta Force. You know what the fuck a striver is?",
        "Pete: Man, I told you we made first contact in 1953, 'cause there's some aliens among us right now.",
    ] {
        assert!(d.saw(line), "missing: {line}\n{:#?}", d.seen);
    }
    assert!(d.visible("tv"));
    d.walk(9, 4);
    d.press("tv");
    assert!(d.saw("Cmdr. Kell Fisher: I have a spot. It's a desk."));
    assert_eq!(d.ended, Some(MissionOutcome::Victory));
    assert_eq!(d.store.counter("session"), 15);
    assert_eq!(d.rt.hour.round(), 6.0);

    let mut rockets = MemoryStore::default();
    rockets.set_persistent_flag("yaac_rockets", true);
    let mut d = Driver::new("you_are_a_cat_coda", rockets);
    d.run(40.0);
    assert!(d.saw("Pete: I got references."));
    assert!(d.saw("Cmdr. Kell Fisher: Not those ones."));
    assert!(!d.saw("striver"), "the striver ad is the other branch");
    assert_eq!(d.ended, Some(MissionOutcome::Victory));
}

/// The TV is lit while it broadcasts: the ad (or the launch) plays on a screen that is on, and
/// the Turn Off prompt waits until the scene is over.
#[test]
fn the_coda_tv_is_on_while_it_broadcasts() {
    for flag in ["yaac_weapon", "yaac_rockets"] {
        let mut store = MemoryStore::default();
        store.set_persistent_flag(flag, true);
        let d = Driver::new("you_are_a_cat_coda", store);
        assert!(d.ended.is_none());
        assert!(d.visible("tv"), "{flag}: the lit TV shows mid-broadcast: {:#?}", d.seen);
        assert!(d.rt.focus(&d.store, GridPos::new(9, 4), &d.npcs).is_none(), "{flag}: no Turn Off prompt mid-scene");
    }
}

/// The city has hills: the flat is a top floor up a stoop, and Dolores Park climbs two terraces
/// to the street at its top. Every level change she can walk is a flight of Steps.
#[test]
fn the_city_climbs_and_steps_join_its_levels() {
    use cc_core::explore::{inline_map, reachable_tiles};
    use cc_core::terrain::TerrainType;
    let m = mission("you_are_a_cat");
    let map = inline_map(&m).expect("an inline map");
    let spawn = m.player_setup.heroes[0].position;
    assert_eq!(map.elevation_at(spawn), 1, "the flat is up a stoop");
    assert_eq!(map.elevation_at(GridPos::new(20, 20)), 0, "Valencia is the bottom");
    assert_eq!(map.elevation_at(GridPos::new(24, 35)), 1, "the middle terrace");
    assert_eq!(map.elevation_at(GridPos::new(24, 44)), 2, "the top of the park");
    let reach = reachable_tiles(&map, spawn);
    assert!(reach.contains(&GridPos::new(24, 44)), "the top of the park can be walked to");
    let mut climbs = 0;
    for &a in &reach {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let b = GridPos::new(a.x + dx, a.y + dy);
            if reach.contains(&b) && map.elevation_at(a) != map.elevation_at(b) && map.can_move_between(a, b) {
                climbs += 1;
                let steps = |p: GridPos| map.get(p).unwrap().terrain == TerrainType::Steps;
                assert!(steps(a) || steps(b), "{a:?} -> {b:?} climbs off the steps");
            }
        }
    }
    assert!(climbs >= 5, "only {climbs} walkable level changes");
}

#[test]
fn le_chat_offers_it_after_the_long_retreat_until_it_is_done() {
    let retreat = mission("act4_m17_long_retreat");
    assert_eq!(retreat.next_mission.resolve(|_| false).as_deref(), Some("you_are_a_cat"));
    assert_eq!(retreat.next_mission.resolve(|f| f == "yaac_complete").as_deref(), Some("act5_m1_grotto_assembly"));
    let chain: Vec<String> = ["you_are_a_cat", "you_are_a_cat_2", "you_are_a_cat_3", "you_are_a_cat_coda"]
        .iter()
        .map(|id| mission(id).next_mission.resolve(|_| false).unwrap())
        .collect();
    assert_eq!(chain, ["you_are_a_cat_2", "you_are_a_cat_3", "you_are_a_cat_coda", "act5_m1_grotto_assembly"]);
    assert_eq!(mission("you_are_a_cat").briefing_text, "You Are a Cat.");
    assert_eq!(mission("you_are_a_cat_coda").briefing_text, "Strays.");
}
