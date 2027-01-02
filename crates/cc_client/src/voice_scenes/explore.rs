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
/// Ways of saying yes and no to a choice.
const YES: &[&str] = &["yes", "yeah", "yep", "sure"];
const NO: &[&str] = &["no", "nope", "nah"];

/// Each entry's ways of being named: its full names, plus every word of them
/// that no other entry shares and that is not one of the grammar's command
/// words. "Rex" names Lt. Rex Harmon, but "Lt" names nobody when Lt. Park is
/// there too, and "use" never names the microwave, nor "talk" the couch whose
/// id it is. Entries are `(id, names)`.
fn spoken_forms(
    entries: &[(String, Vec<String>)],
    commands: &[String],
) -> Vec<(String, Vec<String>)> {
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
                let words = tokenize(full);
                let command = matches!(words.as_slice(), [word] if commands.contains(word));
                let meaningful = !command && words.iter().any(|w| !is_filler(w));
                if meaningful && !forms.iter().any(|f| f.eq_ignore_ascii_case(full)) {
                    forms.push(full.to_string());
                }
            }
            for word in words {
                let shared = all.iter().filter(|other| other.contains(word)).count() > 1;
                let taken = commands.contains(word);
                if !shared && !taken && !forms.iter().any(|f| f.eq_ignore_ascii_case(word)) {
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

/// Each option of a choice by number (`"1"`), with its label, its ordinal,
/// "last" for the last, and yes or no where they fit. Numbers said bare or
/// after "option" are phrases (see [`explore_grammar`]): a bare "one" in
/// "the one with a sister" is no option.
fn option_names(options: &[String]) -> Vec<(String, Vec<String>)> {
    let first_word_in = |label: &str, words: &[&str]| {
        tokenize(label)
            .first()
            .is_some_and(|w| words.contains(&w.as_str()))
    };
    let says_yes_or_no = options
        .iter()
        .any(|l| first_word_in(l, YES) || first_word_in(l, NO));
    options
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let mut names = vec![label.clone()];
            names.extend(ORDINALS.get(i).map(|o| o.to_string()));
            if i + 1 == options.len() && i > 0 {
                names.push("last".into());
            }
            // Options that say yes or no take its synonyms; on any other
            // two-option choice the first is yes and the second no.
            let yes_or_no: &[&str] = match (says_yes_or_no, options.len(), i) {
                (true, ..) if first_word_in(label, YES) => YES,
                (true, ..) if first_word_in(label, NO) => NO,
                (false, 2, 0) => YES,
                (false, 2, 1) => NO,
                _ => &[],
            };
            names.extend(yes_or_no.iter().map(|w| w.to_string()));
            ((i + 1).to_string(), names)
        })
        .collect()
}

/// The grammar for `scene` in its current state.
pub fn explore_grammar(scene: &ExploreScene, listening: &Listening) -> SceneGrammar {
    let mut g = SceneGrammar::default();
    // Phrases first: the names built from data leave the command words alone.
    let slots: Vec<(&str, Vec<(String, Vec<String>)>)> = match listening {
        Listening::Choice(options) => {
            g.intent(
                "choose",
                &[
                    "{option}",
                    "pick {option}",
                    "choose {option}",
                    "i choose {option}",
                    "option {number}",
                    "number {number}",
                    "pick {number}",
                    "choose {number}",
                    "i choose {number}",
                ],
            )
            // A bare number only when said alone: "one" in "the one with
            // a sister" is no option.
            .intent_alone("choose", &["{number}"]);
            vec![("option", option_names(options))]
        }
        Listening::Dialogue => {
            g.intent("next", &["next", "continue", "skip", "next line", "go on"]);
            Vec::new()
        }
        Listening::Walk => {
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
                    "watch {thing}",
                    // "talk to Ada" calls her on the phone.
                    "talk to {thing}",
                    "speak to {thing}",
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
            // Said alone, or "talk to <a name we didn't catch>" would use
            // whatever is in focus.
            .intent_alone(
                "interact",
                &["interact", "use", "use it", "use this", "talk", "talk to him", "talk to her", "look"],
            )
            .intent("stop", &["stop", "halt", "wait", "stay"]);
            let things = scene
                .interactables
                .iter()
                .map(|it| {
                    let mut names = vec![it.prompt.clone(), it.id.replace('_', " ")];
                    names.extend(it.responses.iter().filter_map(|r| r.prompt.clone()));
                    (it.id.clone(), names)
                })
                .collect();
            let places = scene
                .places
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut names = vec![p.name.clone()];
                    names.extend(p.aliases.iter().cloned());
                    (i.to_string(), names)
                })
                .collect();
            let people = scene
                .npcs
                .iter()
                .filter(|n| !n.name.is_empty())
                .map(|n| (n.id.clone(), vec![n.name.clone(), n.id.replace('_', " ")]))
                .collect();
            // Later slots keep their words if a long prompt is cut short.
            vec![("thing", things), ("place", places), ("person", people)]
        }
    };
    g.intent("pause", &["pause", "pause the game"]);
    let commands = g.command_words();
    for (name, entries) in slots {
        add_slot(&mut g, name, &spoken_forms(&entries, &commands));
    }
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
                let picked = option_index(intent.slot("option"), intent.slot("number"));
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

/// The option index a "choose" phrase names: by its option slot ("the
/// second one", a word of the label) or by number ("two", "option two").
fn option_index(option: Option<&str>, number: Option<&str>) -> Option<usize> {
    option.or(number)?.parse::<usize>().ok()?.checked_sub(1)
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
    use cc_voice::events::VoiceCommandEvent;
    use cc_voice::grammar::route_voice_intents;

    /// A small office of its own, so that the real base may change.
    fn office() -> ExploreScene {
        ron::from_str(include_str!("../../tests/fixtures/office_scene.ron")).unwrap()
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
        // A prop named after "talk to" is used, not just walked to.
        assert_eq!(hit(&g, "talk to Ada"), ("use".into(), slot("thing", "phone")));
        assert_eq!(hit(&g, "talk to the CO"), ("use".into(), slot("thing", "co_office")));
        // "tv" names PFC Byrne (tv_watcher) as well as the TV.
        assert_eq!(hit(&g, "watch TV"), ("use".into(), slot("thing", "tv")));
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

    /// The option a choice phrase picks, as `explore_voice` reads it.
    fn picked(g: &SceneGrammar, text: &str) -> Option<usize> {
        let m = g.match_text(text)?;
        assert_eq!(m.intent, "choose", "{text:?}");
        option_index(m.slot("option"), m.slot("number"))
    }

    #[test]
    fn an_open_choice_takes_numbers_words_and_yes_or_no() {
        let options = vec![
            "The ones who earned it.".to_string(),
            "The ones with a sister in Daly City.".to_string(),
        ];
        let g = explore_grammar(&office(), &Listening::Choice(options));
        for (text, want) in [
            ("one", 0),
            ("Option two.", 1),
            ("the second one", 1),
            ("pick two", 1),
            ("Yes.", 0),
            ("No.", 1),
            ("Daly City", 1),
            ("the ones who earned it", 0),
            ("earned", 0),
        ] {
            assert_eq!(picked(&g, text), Some(want), "{text:?}");
        }
        assert!(g.match_text("talk to Rex").is_none(), "no walking while a choice is open");
    }

    /// Regression (wave-2 voicewire verifier, round 2): reading the second
    /// boat aloud, "the one with a sister in Daly City", picked the first.
    /// "one" was option 1's number, and the first slot match in the sentence
    /// beat every later one. "That one" and "the other one" picked option 1 too.
    #[test]
    fn the_one_with_is_not_option_one() {
        let boats = vec![
            "The ones who earned it.".to_string(),
            "The ones with a sister in Daly City.".to_string(),
        ];
        let g = explore_grammar(&office(), &Listening::Choice(boats));
        for text in [
            "the one with a sister in Daly City",
            "The one with the sister.",
            "the one in Daly City",
            "the sister one",
        ] {
            assert_eq!(picked(&g, text), Some(1), "{text:?}");
        }
        assert_eq!(picked(&g, "the one who earned it"), Some(0));

        let three: Vec<String> = ["Help him.", "Walk away.", "Call the MPs."].map(String::from).into();
        let g = explore_grammar(&office(), &Listening::Choice(three));
        assert_eq!(picked(&g, "the last one"), Some(2));
        assert_eq!(picked(&g, "the third one"), Some(2));
        for text in [
            "the other one",
            "that one",
            "this one",
            "the right one",
            "pick the left one",
            "not that one",
            "not the first one",
            "no, not that one",
        ] {
            assert_eq!(g.match_text(text), None, "{text:?}");
        }

        let yes_no = vec!["Yes.".to_string(), "No.".to_string()];
        let g = explore_grammar(&office(), &Listening::Choice(yes_no));
        for text in ["the third one", "that one", "the other one"] {
            assert_eq!(g.match_text(text), None, "{text:?}");
        }
        assert_eq!(picked(&g, "the last one"), Some(1));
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
        let mission: cc_core::mission::MissionDefinition =
            ron::from_str(include_str!("../../tests/fixtures/office_mission.ron")).unwrap();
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
        world.insert_resource(VoiceScene::Explore);
        world.init_resource::<VoiceGrammars>();
        world.init_resource::<Messages<VoiceCommandEvent>>();
        world.init_resource::<Messages<VoiceIntent>>();
        world.init_resource::<Messages<VoiceOutcome>>();
        let mut schedule = Schedule::default();
        schedule.add_systems(
            (sync_explore_grammar, route_voice_intents, explore_voice, voice_walk_arrive).chain(),
        );
        (world, schedule, kell)
    }

    /// Say `text` as Whisper would hand it over: through the router and the
    /// grammar the scene listens with right now.
    fn say(world: &mut World, schedule: &mut Schedule, text: &str) -> Result<String, String> {
        world.write_message(VoiceCommandEvent::heard(text));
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
            asks: None,
            options: vec!["The rope side.".into(), "The folding table.".into()],
            selected: None,
        });
        assert_eq!(say(&mut world, &mut schedule, "Two."), Ok("Picked: The folding table.".into()));
        assert_eq!(world.resource::<ExploreState>().choice_pick, Some(1));
        world.resource_mut::<ExploreState>().choice = None;

        let line = |text: &str| cc_core::mission::DialogueLine {
            speaker: "Rex".into(),
            text: text.into(),
            voice_style: Default::default(),
            ..default()
        };
        world.resource_mut::<DialogueState>().push_lines(&[line("One."), line("Two.")]);
        assert_eq!(say(&mut world, &mut schedule, "next"), Ok("Next line".into()));
        assert_eq!(say(&mut world, &mut schedule, "Continue."), Ok("Close".into()));
        assert!(!world.resource::<DialogueState>().active);

        assert_eq!(say(&mut world, &mut schedule, "pause"), Ok("Paused".into()));
        assert!(world.resource::<PauseMenuOpen>().0);
    }

    /// Regression (wave-2 voicewire verifier): with the desk in focus, a
    /// bare "use" walked Kell to the microwave ("use" was a word only the
    /// microwave's prompt had), and "talk to" a name the scene lacks fell back
    /// to F's action: "Talk to ex." (a shouted "talk to Rex") started a work
    /// session.
    #[test]
    fn a_bare_verb_uses_the_focus_and_an_unknown_name_does_nothing() {
        let beside_desk = GridPos::new(46, 30);
        let (mut world, mut schedule, _) = office_world(beside_desk);
        let focus = {
            let campaign = world.resource::<CampaignState>();
            let state = world.resource::<ExploreState>();
            let runtime = state.runtime.as_ref().unwrap();
            runtime.focus(&*campaign, beside_desk, &Default::default())
        };
        assert_eq!(focus.as_ref().map(|f| f.prompt.as_str()), Some("Work"));
        world.resource_mut::<ExploreState>().focus = focus;

        for text in [
            "Talk to ex.",
            "talk to Lorraine",
            "talk to Bob",
            "talk to the corporal",
            "look at the moon",
            "use the toaster",
            // Two letters off "chaplain": a hint, not an order.
            "talk to the captain",
            "find the captain",
        ] {
            let did = say(&mut world, &mut schedule, text);
            assert!(
                did.as_ref().is_err_and(|e| e.starts_with(cc_voice::events::NOT_CAUGHT)),
                "{text:?}: {did:?}"
            );
            let state = world.resource::<ExploreState>();
            assert_eq!((state.interact_request.as_deref(), state.walk_to), (None, None), "{text:?}");
        }
        assert_eq!(
            say(&mut world, &mut schedule, "Talk to ex."),
            Err("didn't catch that. Try \"talk to rex\"".into())
        );

        for text in ["use", "Use.", "look", "talk", "interact", "use it", "talk to him"] {
            assert_eq!(say(&mut world, &mut schedule, text), Ok("Work".into()), "{text:?}");
            let mut state = world.resource_mut::<ExploreState>();
            assert_eq!(state.interact_request.take().as_deref(), Some("desk"), "{text:?}");
            assert_eq!(state.walk_to, None, "{text:?}");
        }
    }

    #[test]
    fn hints_name_a_command_the_player_nearly_said() {
        let g = explore_grammar(&office(), &Listening::Walk);
        assert_eq!(g.suggest("Talk to ex.").as_deref(), Some("talk to rex"));
        assert_eq!(g.suggest("Speak to dog.").as_deref(), Some("speak to doc"));
        // One word a little like one name is no hint ("reyes", "phone", "moore" before).
        for text in ["yes", "go home", "Go to the honoree."] {
            assert_eq!(g.suggest(text), None, "{text:?}");
        }
        // Nothing here is like the moon: no "look at Work", and the bare verb
        // that would use what F would is no hint for a sentence.
        for text in ["use the toaster", "look at the moon", "talk to Lorraine"] {
            assert_eq!(g.suggest(text), None, "{text:?}");
        }
        // A hint says what was heard word for word, each word nearly right
        // (round 2: "look at Work", "use Talk to the Guard", "head to reader",
        // "talk to park" for "talk talk").
        for text in ["look at the clock", "talk to the nurse", "read", "talk talk to"] {
            assert_eq!(g.suggest(text), None, "{text:?}");
        }
        assert_eq!(g.suggest("talk to the captain").as_deref(), Some("talk to chaplain"));
        assert_eq!(g.suggest("run").as_deref(), Some("go for a run"), "said as words");
        // No hint says a word twice ("use use", "look at Look at the Photos" before).
        for example in g.examples() {
            let words: Vec<String> = tokenize(&example).into_iter().filter(|w| !is_filler(w)).collect();
            let repeats = words.iter().enumerate().any(|(i, w)| words[..i].contains(w));
            assert!(!repeats, "{example:?}");
        }
    }

    #[test]
    fn yes_and_no_have_their_synonyms_when_the_options_say_them() {
        let options = vec!["Yes.".to_string(), "No.".to_string()];
        let g = explore_grammar(&office(), &Listening::Choice(options));
        for (text, want) in [("yes", "1"), ("yeah", "1"), ("yep", "1"), ("no", "2"), ("nope", "2"), ("nah", "2")] {
            assert_eq!(hit(&g, text), ("choose".into(), slot("option", want)), "{text:?}");
        }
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
