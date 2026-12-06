//! Voice in explore scenes. The grammar comes from the scene's own data:
//! its people, props and places, and the open choice's options. "Talk to
//! Rex" walks the hero to Rex and starts the conversation, as F there would.

use std::sync::Arc;

use bevy::prelude::*;

use cc_core::components::{MoveTarget, Path, Position};
use cc_core::coords::GridPos;
use cc_core::explore::{ExploreScene, ScriptStore};
use cc_core::map::GameMap;
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::{GameState, MapResource};
use cc_voice::events::VoiceOutcome;
use cc_voice::grammar::{SceneGrammar, VoiceGrammars, VoiceIntent, VoiceScene};
use cc_voice::normalize::{is_filler, tokenize};

use crate::explore::{ExploreNpc, ExploreScenes, ExploreState};
use crate::ui::dialogue::DialogueState;
use crate::ui::pause_menu::PauseMenuOpen;

/// What an explore scene listens for right now.
#[derive(Debug, Clone, PartialEq)]
pub enum Listening {
    /// Free to walk: people, props, places.
    Walk,
    /// The dialogue box is open: "next".
    Dialogue,
    /// A choice is open: its options, by label.
    Choice(Vec<String>),
}

/// Ordinal words for choice options.
const ORDINALS: &[&str] = &["first", "second", "third", "fourth", "fifth", "sixth"];

/// Each entry's ways of being named: its full names, plus every word of them
/// that no other entry shares. "Rex" names Lt. Rex Harmon, but "Lt" names
/// nobody when Lt. Park is there too. Entries are `(id, names)`.
fn spoken_forms(entries: &[(String, Vec<String>)]) -> Vec<(String, Vec<String>)> {
    let words_of = |names: &[String]| -> Vec<String> {
        let mut words: Vec<String> = names
            .iter()
            .flat_map(|n| tokenize(n))
            .filter(|w| w.chars().count() >= 2 && !is_filler(w) && w.parse::<u32>().is_err())
            .collect();
        words.sort();
        words.dedup();
        words
    };
    let all: Vec<Vec<String>> = entries.iter().map(|(_, names)| words_of(names)).collect();
    entries
        .iter()
        .zip(&all)
        .map(|((id, names), words)| {
            let mut forms: Vec<String> = Vec::new();
            for name in names {
                let full = name.trim();
                let meaningful = tokenize(full).iter().any(|w| !is_filler(w));
                if meaningful && !forms.iter().any(|f| f.eq_ignore_ascii_case(full)) {
                    forms.push(full.to_string());
                }
            }
            for word in words {
                let shared = all.iter().filter(|other| other.contains(word)).count() > 1;
                if !shared && !forms.iter().any(|f| f.eq_ignore_ascii_case(word)) {
                    forms.push(word.clone());
                }
            }
            (id.clone(), forms)
        })
        .collect()
}

/// Register one slot from `(canonical, ways of saying it)` pairs.
fn add_slot(grammar: &mut SceneGrammar, name: &str, values: &[(String, Vec<String>)]) {
    let refs: Vec<(&str, Vec<&str>)> = values
        .iter()
        .filter(|(_, forms)| !forms.is_empty())
        .map(|(id, forms)| (id.as_str(), forms.iter().map(String::as_str).collect()))
        .collect();
    let slices: Vec<(&str, &[&str])> = refs.iter().map(|(id, f)| (*id, f.as_slice())).collect();
    grammar.slot(name, &slices);
}

/// The grammar for `scene` in its current state.
pub fn explore_grammar(scene: &ExploreScene, listening: &Listening) -> SceneGrammar {
    let mut g = SceneGrammar::default();
    match listening {
        Listening::Choice(options) => {
            let labels: Vec<(String, Vec<String>)> = options
                .iter()
                .enumerate()
                .map(|(i, label)| ((i + 1).to_string(), vec![label.clone()]))
                .collect();
            let mut values = spoken_forms(&labels);
            let says_yes_or_no = options.iter().any(|l| {
                tokenize(l)
                    .first()
                    .is_some_and(|w| matches!(w.as_str(), "yes" | "no" | "yeah" | "nope"))
            });
            for (i, (n, forms)) in values.iter_mut().enumerate() {
                forms.extend([n.clone(), format!("option {n}"), format!("number {n}")]);
                if let Some(ordinal) = ORDINALS.get(i) {
                    forms.push(ordinal.to_string());
                }
                // A yes-or-no question: the first option is yes, the second no.
                if options.len() == 2 && !says_yes_or_no {
                    let words: &[&str] = if i == 0 {
                        &["yes", "yeah", "yep", "sure"]
                    } else {
                        &["no", "nope", "nah"]
                    };
                    forms.extend(words.iter().map(|w| w.to_string()));
                }
            }
            add_slot(&mut g, "option", &values);
            g.intent(
                "choose",
                &["{option}", "pick {option}", "choose {option}", "i choose {option}"],
            );
        }
        Listening::Dialogue => {
            g.intent("next", &["next", "continue", "skip", "next line", "go on"]);
        }
        Listening::Walk => {
            let things: Vec<(String, Vec<String>)> = scene
                .interactables
                .iter()
                .map(|it| {
                    let mut names = vec![it.prompt.clone(), it.id.replace('_', " ")];
                    names.extend(it.responses.iter().filter_map(|r| r.prompt.clone()));
                    (it.id.clone(), names)
                })
                .collect();
            let people: Vec<(String, Vec<String>)> = scene
                .npcs
                .iter()
                .filter(|n| !n.name.is_empty())
                .map(|n| (n.id.clone(), vec![n.name.clone(), n.id.replace('_', " ")]))
                .collect();
            let places: Vec<(String, Vec<String>)> = scene
                .places
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut names = vec![p.name.clone()];
                    names.extend(p.aliases.iter().cloned());
                    (i.to_string(), names)
                })
                .collect();
            // Later slots keep their words if a long prompt is cut short.
            add_slot(&mut g, "thing", &spoken_forms(&things));
            add_slot(&mut g, "place", &spoken_forms(&places));
            add_slot(&mut g, "person", &spoken_forms(&people));
            // A bare name is the most likely wish: talk to a person, use a
            // thing, walk to a place. Earlier intents win ties.
            g.intent(
                "talk",
                &[
                    "talk to {person}",
                    "talk with {person}",
                    "speak to {person}",
                    "speak with {person}",
                    "chat with {person}",
                    "ask {person}",
                    "{person}",
                ],
            )
            .intent(
                "use",
                &[
                    "use {thing}",
                    "interact with {thing}",
                    "look at {thing}",
                    "check {thing}",
                    "{thing}",
                ],
            )
            .intent(
                "go",
                &[
                    "go to {place}",
                    "walk to {place}",
                    "head to {place}",
                    "run to {place}",
                    "{place}",
                    "go to {thing}",
                    "walk to {thing}",
                    "head to {thing}",
                    "go to {person}",
                    "walk to {person}",
                    "head to {person}",
                    "find {person}",
                ],
            )
            .intent("interact", &["interact", "use", "use it", "use this", "talk", "look"])
            .intent("stop", &["stop", "halt", "wait", "stay"]);
        }
    }
    g.intent("pause", &["pause", "pause the game"]);
    g
}

/// What the scene listens for, from the open UI.
fn listening(state: &ExploreState, dialogue: &DialogueState) -> Listening {
    match (&state.choice, dialogue.active) {
        (Some(choice), _) => Listening::Choice(choice.options.clone()),
        (None, true) => Listening::Dialogue,
        (None, false) => Listening::Walk,
    }
}

/// Keep the explore grammar on the running scene and its open UI.
pub fn sync_explore_grammar(
    scene: Res<VoiceScene>,
    state: Res<ExploreState>,
    dialogue: Res<DialogueState>,
    mut grammars: ResMut<VoiceGrammars>,
    mut last: Local<Option<(usize, Listening)>>,
) {
    let running = state
        .runtime
        .as_ref()
        .filter(|_| *scene == VoiceScene::Explore && state.is_scene)
        .map(|r| r.scene());
    let Some(data) = running else {
        if last.take().is_some() {
            grammars.remove(VoiceScene::Explore);
        }
        return;
    };
    let key = (data as *const ExploreScene as usize, listening(&state, &dialogue));
    if last.as_ref() == Some(&key) {
        return;
    }
    grammars.set(VoiceScene::Explore, explore_grammar(data, &key.1));
    *last = Some(key);
}

/// A walk started by voice that ends in using its target.
#[derive(Debug, Clone)]
struct WalkGoal {
    target: Target,
    /// The words that started it, for the HUD if it fails.
    text: String,
    /// Re-paths so far (a wandering person moved).
    tries: u8,
    /// Frames the hero has stood still out of reach.
    still: u8,
}

/// The voice walk in progress, if any.
#[derive(Resource, Default)]
pub struct VoiceWalk(Option<WalkGoal>);

#[derive(Debug, Clone, PartialEq)]
enum Target {
    Person(String),
    Thing(String),
}

impl Target {
    fn id(&self) -> &str {
        match self {
            Target::Person(id) | Target::Thing(id) => id,
        }
    }
}

fn chebyshev(a: GridPos, b: GridPos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// A walkable tile within `reach` of `target` that the hero can get to,
/// nearest the hero first; the hero's own tile when already in reach.
/// Prefers not to stand on the target itself.
fn approach(map: &GameMap, hero: GridPos, target: GridPos, reach: i32) -> Option<GridPos> {
    if chebyshev(hero, target) <= reach && (reach == 0 || hero != target) {
        return Some(hero);
    }
    let mut tiles: Vec<GridPos> = (-reach..=reach)
        .flat_map(|dx| (-reach..=reach).map(move |dy| GridPos::new(target.x + dx, target.y + dy)))
        .filter(|t| map.is_passable(*t) && (reach == 0 || *t != target))
        .collect();
    let d2 = |t: &GridPos| (t.x - hero.x).pow(2) + (t.y - hero.y).pow(2);
    tiles.sort_by_key(d2);
    tiles
        .into_iter()
        .find(|t| cc_sim::pathfinding::find_path_basic(map, hero, *t).is_some())
}

/// Where a target stands now, its use radius, and its name for the HUD.
fn locate(
    scene: &ExploreScene,
    target: &Target,
    npcs: &Query<&ExploreNpc>,
) -> Option<(GridPos, i32, String)> {
    match target {
        Target::Person(id) => {
            let def = scene.npcs.iter().find(|n| &n.id == id)?;
            let at = npcs.iter().find(|n| &n.id == id).map_or(def.home, |n| n.tile());
            Some((at, def.radius(scene), def.name.clone()))
        }
        Target::Thing(id) => {
            let def = scene.interactables.iter().find(|i| &i.id == id)?;
            Some((def.pos, def.radius(scene), def.prompt.clone()))
        }
    }
}

/// Act on what the player said in an explore scene.
pub fn explore_voice(
    mut intents: MessageReader<VoiceIntent>,
    mut outcomes: MessageWriter<VoiceOutcome>,
    mut state: ResMut<ExploreState>,
    mut dialogue: ResMut<DialogueState>,
    mut walk: ResMut<VoiceWalk>,
    campaign: Res<CampaignState>,
    scenes: Res<ExploreScenes>,
    map: Res<MapResource>,
    npcs: Query<&ExploreNpc>,
    heroes: Query<&Position>,
    mut commands: Commands,
    mut pause_open: ResMut<PauseMenuOpen>,
    mut game_state: ResMut<GameState>,
) {
    for intent in intents.read() {
        if intent.scene != VoiceScene::Explore {
            continue;
        }
        let Some(scene) = running_scene(&campaign, &scenes) else {
            continue;
        };
        let hero = state.hero.and_then(|h| heroes.get(h).ok()).map(|p| p.world.to_grid());
        let store: &dyn ScriptStore = &*campaign;
        let did: Result<String, String> = match intent.intent.as_str() {
            "pause" => super::pause(&mut pause_open, &mut game_state),
            "next" if dialogue.active => {
                dialogue.next_line();
                Ok(if dialogue.active { "Next line" } else { "Close" }.into())
            }
            "next" => Err("no one is talking".into()),
            "choose" => {
                let picked = intent
                    .slot("option")
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1));
                match (state.choice.as_ref(), picked) {
                    (Some(choice), Some(i)) if i < choice.options.len() => {
                        let label = choice.options[i].clone();
                        state.choice_pick = Some(i);
                        Ok(format!("Picked: {label}"))
                    }
                    _ => Err("no such option".into()),
                }
            }
            _ if !state.player_can_move() => Err("not now".into()),
            "stop" => {
                walk.0 = None;
                state.walk_to = None;
                if let Some(h) = state.hero {
                    commands.entity(h).remove::<(MoveTarget, Path)>();
                }
                Ok("Stop".into())
            }
            "interact" => match state.focus.clone() {
                Some(focus) => {
                    walk.0 = None;
                    state.interact_request = Some(focus.id.clone());
                    Ok(focus.prompt)
                }
                None => Err("nothing to use here".into()),
            },
            "talk" | "use" | "go" => {
                let target = match (intent.slot("person"), intent.slot("thing")) {
                    (Some(id), _) => Some(Target::Person(id.to_string())),
                    (None, Some(id)) => Some(Target::Thing(id.to_string())),
                    (None, None) => None,
                };
                let place = intent
                    .slot("place")
                    .and_then(|i| i.parse::<usize>().ok())
                    .and_then(|i| scene.places.get(i));
                match (target, place, hero) {
                    (_, _, None) => Err("no one to walk".into()),
                    (None, Some(place), Some(hero)) => {
                        walk.0 = None;
                        match approach(&map.map, hero, place.pos, 1) {
                            Some(tile) => {
                                state.walk_to = Some(tile);
                                Ok(format!("Go to {}", place.name))
                            }
                            None => Err(format!("can't get to {}", place.name)),
                        }
                    }
                    (None, None, _) => Err(not_caught()),
                    (Some(target), _, Some(hero)) => {
                        let go_only = intent.intent == "go";
                        start_walk(
                            &scene, target, go_only, hero, &intent.text, &map.map, &npcs, store,
                            &mut state, &mut walk,
                        )
                    }
                }
            }
            _ => Err(not_caught()),
        };
        super::report(&mut outcomes, intent, did);
    }
}

fn not_caught() -> String {
    cc_voice::events::NOT_CAUGHT.to_string()
}

/// The explore scene of the running mission.
fn running_scene(campaign: &CampaignState, scenes: &ExploreScenes) -> Option<Arc<ExploreScene>> {
    let id = &campaign.current_mission.as_ref()?.id;
    scenes.get(id).cloned()
}

/// Walk to a person or thing; unless `go_only`, use it on arrival.
#[allow(clippy::too_many_arguments)]
fn start_walk(
    scene: &ExploreScene,
    target: Target,
    go_only: bool,
    hero: GridPos,
    text: &str,
    map: &GameMap,
    npcs: &Query<&ExploreNpc>,
    store: &dyn ScriptStore,
    state: &mut ExploreState,
    walk: &mut VoiceWalk,
) -> Result<String, String> {
    let (at, reach, name) = locate(scene, &target, npcs).ok_or_else(not_caught)?;
    let visible = state
        .runtime
        .as_ref()
        .is_some_and(|r| r.is_visible(target.id(), store, Some(hero)));
    if !visible {
        return Err(format!("{name} isn't here"));
    }
    walk.0 = None;
    let reach = if go_only { reach.max(1) } else { reach };
    let tile = approach(map, hero, at, reach).ok_or_else(|| format!("can't get to {name}"))?;
    if go_only {
        state.walk_to = Some(tile);
        let place = match &target {
            Target::Person(_) => name,
            Target::Thing(id) => format!("the {}", id.replace('_', " ")),
        };
        return Ok(format!("Go to {place}"));
    }
    if let Target::Person(id) = &target
        && scene.npcs.iter().any(|n| &n.id == id && n.talk.is_empty())
    {
        return Err(format!("{name} has nothing to say"));
    }
    if tile == hero {
        state.interact_request = Some(target.id().to_string());
    } else {
        state.walk_to = Some(tile);
        walk.0 = Some(WalkGoal {
            target: target.clone(),
            text: text.to_string(),
            tries: 0,
            still: 0,
        });
    }
    Ok(match target {
        Target::Person(_) => format!("Talk to {name}"),
        Target::Thing(_) => name,
    })
}

/// Use the target of a voice walk once the hero is in reach. A person who
/// wandered off is followed twice more, then the walk gives up. A click or a
/// walk key hands the hero back to the player.
pub fn voice_walk_arrive(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut walk: ResMut<VoiceWalk>,
    mut state: ResMut<ExploreState>,
    mut outcomes: MessageWriter<VoiceOutcome>,
    campaign: Res<CampaignState>,
    scenes: Res<ExploreScenes>,
    map: Res<MapResource>,
    npcs: Query<&ExploreNpc>,
    heroes: Query<(&Position, Has<MoveTarget>)>,
) {
    let Some(goal) = walk.0.as_mut() else {
        return;
    };
    let walk_keys = [
        KeyCode::KeyW,
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
    ];
    if mouse.just_pressed(MouseButton::Left) || keys.any_pressed(walk_keys) {
        walk.0 = None;
        return;
    }
    let Some(scene) = running_scene(&campaign, &scenes) else {
        walk.0 = None;
        return;
    };
    // A script took over (a rule fired on the way): its scene, not ours.
    if !state.player_can_move() {
        walk.0 = None;
        return;
    }
    let Some((pos, moving)) = state.hero.and_then(|h| heroes.get(h).ok()) else {
        return;
    };
    let hero = pos.world.to_grid();
    let Some((at, reach, name)) = locate(&scene, &goal.target, &npcs) else {
        walk.0 = None;
        return;
    };
    let store: &dyn ScriptStore = &*campaign;
    let visible = state
        .runtime
        .as_ref()
        .is_some_and(|r| r.is_visible(goal.target.id(), store, Some(hero)));
    if chebyshev(hero, at) <= reach && visible {
        state.interact_request = Some(goal.target.id().to_string());
        walk.0 = None;
        return;
    }
    if moving || state.walk_to.is_some() {
        goal.still = 0;
        return;
    }
    goal.still += 1;
    if goal.still < 10 {
        return;
    }
    goal.still = 0;
    goal.tries += 1;
    let retry = (goal.tries <= 2 && visible)
        .then(|| approach(&map.map, hero, at, reach))
        .flatten();
    match retry {
        Some(tile) => state.walk_to = Some(tile),
        None => {
            outcomes.write(VoiceOutcome::refused(&goal.text, format!("couldn't reach {name}")));
            walk.0 = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn office() -> ExploreScene {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/campaign/scenes/dream_office.ron");
        ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn hit(g: &SceneGrammar, text: &str) -> (String, Vec<(String, String)>) {
        let m = g.match_text(text).unwrap_or_else(|| panic!("{text:?} matched nothing"));
        (m.intent, m.slots)
    }

    fn slot(name: &str, value: &str) -> Vec<(String, String)> {
        vec![(name.to_string(), value.to_string())]
    }

    #[test]
    fn people_props_and_places_come_from_the_scene() {
        let g = explore_grammar(&office(), &Listening::Walk);
        assert_eq!(hit(&g, "Talk to Rex."), ("talk".into(), slot("person", "rex")));
        assert_eq!(hit(&g, "talk to Lieutenant Rex Harmon"), ("talk".into(), slot("person", "rex")));
        assert_eq!(hit(&g, "Speak to Doc."), ("talk".into(), slot("person", "medic")));
        assert_eq!(hit(&g, "go to Rex"), ("go".into(), slot("person", "rex")));
        assert_eq!(hit(&g, "Use the vending machine."), ("use".into(), slot("thing", "vending")));
        assert_eq!(hit(&g, "Get an energy drink."), ("use".into(), slot("thing", "vending")));
        assert_eq!(hit(&g, "look at the photos"), ("use".into(), slot("thing", "photos")));
        assert_eq!(hit(&g, "Go to the armory."), ("go".into(), slot("thing", "armory")));
        assert_eq!(hit(&g, "work out"), ("use".into(), slot("thing", "gym")));
        assert_eq!(hit(&g, "work"), ("use".into(), slot("thing", "desk")));
        assert_eq!(hit(&g, "use it").0, "interact");
        assert_eq!(hit(&g, "pause").0, "pause");
        // Ranks shared by two people name neither.
        assert!(g.match_text("talk to the corporal").is_none_or(|m| m.slot("person").is_none()));
    }

    #[test]
    fn places_from_the_scene_list_walk_there() {
        let mut scene = office();
        scene.places.push(cc_core::explore::Place {
            name: "Break Room".into(),
            pos: GridPos::new(20, 12),
            aliases: vec!["kitchen".into()],
        });
        let g = explore_grammar(&scene, &Listening::Walk);
        assert_eq!(hit(&g, "Go to the break room."), ("go".into(), slot("place", "0")));
        assert_eq!(hit(&g, "kitchen"), ("go".into(), slot("place", "0")));
        assert!(g.vocabulary().contains(&"kitchen".to_string()));
        assert!(g.vocabulary().contains(&"rex".to_string()), "names feed the Whisper prompt");
    }

    #[test]
    fn an_open_choice_takes_numbers_words_and_yes_or_no() {
        let options = vec![
            "The ones who earned it.".to_string(),
            "The ones with a sister in Daly City.".to_string(),
        ];
        let g = explore_grammar(&office(), &Listening::Choice(options));
        for (text, want) in [
            ("one", "1"),
            ("Option two.", "2"),
            ("the second one", "2"),
            ("Yes.", "1"),
            ("No.", "2"),
            ("Daly City", "2"),
            ("the ones who earned it", "1"),
            ("earned", "1"),
        ] {
            assert_eq!(hit(&g, text), ("choose".into(), slot("option", want)), "{text:?}");
        }
        assert!(g.match_text("talk to Rex").is_none(), "no walking while a choice is open");
    }

    #[test]
    fn dialogue_listens_for_next() {
        let g = explore_grammar(&office(), &Listening::Dialogue);
        for text in ["next", "Continue.", "skip"] {
            assert_eq!(hit(&g, text).0, "next", "{text:?}");
        }
        assert_eq!(g.suggest("nest").as_deref(), Some("next"));
    }

    /// The dream office as the client runs it, minus the sim: the scene's
    /// runtime, its map, Kell at `hero`, and the voice systems.
    fn office_world(hero: GridPos) -> (World, Schedule, Entity) {
        use cc_core::coords::WorldPos;
        let mission = crate::mission_loader::load_mission_definition("dream_office").unwrap();
        let map = cc_core::explore::inline_map(&mission).unwrap();
        let scene = Arc::new(office());
        let mut world = World::new();
        let mut campaign = CampaignState::default();
        campaign.load_mission(mission);
        campaign.phase = cc_sim::campaign::state::CampaignPhase::InMission;
        world.insert_resource(campaign);
        let mut scenes = ExploreScenes::default();
        scenes.0.insert("dream_office".into(), Arc::clone(&scene));
        world.insert_resource(scenes);
        world.insert_resource(MapResource { map });
        let kell = world.spawn(Position { world: WorldPos::from_grid(hero) }).id();
        let mut state = ExploreState::default();
        state.runtime = Some(cc_core::explore::ExploreRuntime::from_arc(scene));
        state.is_scene = true;
        state.hero = Some(kell);
        world.insert_resource(state);
        world.init_resource::<DialogueState>();
        world.init_resource::<VoiceWalk>();
        world.init_resource::<ButtonInput<KeyCode>>();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<PauseMenuOpen>();
        world.init_resource::<GameState>();
        world.init_resource::<Messages<VoiceIntent>>();
        world.init_resource::<Messages<VoiceOutcome>>();
        let mut schedule = Schedule::default();
        schedule.add_systems((explore_voice, voice_walk_arrive).chain());
        (world, schedule, kell)
    }

    /// Say `text` through the grammar the scene listens with right now.
    fn say(world: &mut World, schedule: &mut Schedule, text: &str) -> Result<String, String> {
        let now = listening(world.resource::<ExploreState>(), world.resource::<DialogueState>());
        let m = explore_grammar(&office(), &now).match_text(text).expect(text);
        world.write_message(VoiceIntent {
            scene: VoiceScene::Explore,
            intent: m.intent,
            slots: m.slots,
            text: text.into(),
        });
        schedule.run(world);
        world
            .resource_mut::<Messages<VoiceOutcome>>()
            .drain()
            .last()
            .expect("one outcome per intent")
            .result
    }

    #[test]
    fn talk_to_rex_walks_over_and_starts_the_conversation() {
        use cc_core::coords::WorldPos;
        // From the medic's corner, Rex (49, 31) is far off.
        let (mut world, mut schedule, kell) = office_world(GridPos::new(36, 16));
        assert_eq!(say(&mut world, &mut schedule, "Talk to Rex."), Ok("Talk to Lt. Rex Harmon".into()));
        let tile = world.resource::<ExploreState>().walk_to.expect("Kell walks");
        assert!(chebyshev(tile, GridPos::new(49, 31)) <= 2, "{tile:?} is in Rex's reach");
        assert_eq!(world.resource::<ExploreState>().interact_request, None, "not before arriving");

        // Kell arrives (the walk itself is the explore engine's, tested there).
        world.resource_mut::<ExploreState>().walk_to = None;
        world.get_mut::<Position>(kell).unwrap().world = WorldPos::from_grid(tile);
        schedule.run(&mut world);
        assert_eq!(world.resource::<ExploreState>().interact_request.as_deref(), Some("rex"));

        // A click on the way hands Kell back to the player: no talk on arrival.
        let (mut world, mut schedule, kell) = office_world(GridPos::new(36, 16));
        say(&mut world, &mut schedule, "Talk to Rex.").unwrap();
        let tile = world.resource_mut::<ExploreState>().walk_to.take().unwrap();
        world.resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        schedule.run(&mut world);
        world.resource_mut::<ButtonInput<MouseButton>>().clear();
        world.get_mut::<Position>(kell).unwrap().world = WorldPos::from_grid(tile);
        schedule.run(&mut world);
        assert_eq!(world.resource::<ExploreState>().interact_request, None);

        // Beside him already: the conversation starts at once.
        let (mut world, mut schedule, _) = office_world(GridPos::new(47, 30));
        say(&mut world, &mut schedule, "speak with Rex Harmon").unwrap();
        assert_eq!(world.resource::<ExploreState>().interact_request.as_deref(), Some("rex"));
        assert_eq!(world.resource::<ExploreState>().walk_to, None);
    }

    #[test]
    fn absent_people_places_choices_and_dialogue() {
        let (mut world, mut schedule, _) = office_world(GridPos::new(47, 30));
        // Dobbs has the night watch; it is 08:00.
        assert_eq!(say(&mut world, &mut schedule, "talk to Dobbs"), Err("Pvt. Dobbs isn't here".into()));
        assert_eq!(world.resource::<ExploreState>().walk_to, None);

        assert_eq!(say(&mut world, &mut schedule, "go to the armory"), Ok("Go to the armory".into()));
        assert!(world.resource::<ExploreState>().walk_to.is_some());

        world.resource_mut::<ExploreState>().choice = Some(crate::explore::ChoicePrompt {
            prompt: "Which boat?".into(),
            options: vec!["The rope side.".into(), "The folding table.".into()],
            selected: 0,
        });
        assert_eq!(say(&mut world, &mut schedule, "Two."), Ok("Picked: The folding table.".into()));
        assert_eq!(world.resource::<ExploreState>().choice_pick, Some(1));
        world.resource_mut::<ExploreState>().choice = None;

        let line = |text: &str| cc_core::mission::DialogueLine {
            speaker: "Rex".into(),
            text: text.into(),
            voice_style: Default::default(),
            portrait: String::new(),
        };
        world.resource_mut::<DialogueState>().push_lines(&[line("One."), line("Two.")]);
        assert_eq!(say(&mut world, &mut schedule, "next"), Ok("Next line".into()));
        assert_eq!(say(&mut world, &mut schedule, "Continue."), Ok("Close".into()));
        assert!(!world.resource::<DialogueState>().active);

        assert_eq!(say(&mut world, &mut schedule, "pause"), Ok("Paused".into()));
        assert!(world.resource::<PauseMenuOpen>().0);
    }

    #[test]
    fn approach_stands_beside_the_target_on_a_reachable_tile() {
        let mut map = GameMap::new(16, 16);
        // The target sits on a wall tile with one open side.
        for (x, y) in [(5, 5), (4, 4), (4, 5), (4, 6), (5, 4), (6, 4), (5, 6), (6, 6)] {
            map.get_mut(GridPos::new(x, y)).unwrap().terrain = cc_core::terrain::TerrainType::Rock;
        }
        let tile = approach(&map, GridPos::new(12, 12), GridPos::new(5, 5), 1).unwrap();
        assert_eq!(tile, GridPos::new(6, 5));
        // Already in reach: stay put.
        assert_eq!(approach(&map, GridPos::new(6, 5), GridPos::new(5, 5), 1), Some(GridPos::new(6, 5)));
    }
}
