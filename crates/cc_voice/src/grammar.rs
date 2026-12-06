//! Scene routing and the phrase grammars that non-RTS scenes listen with.
//!
//! [`VoiceScene`] says which consumer hears the next command. The RTS parser
//! ([`crate::intent`]) owns [`VoiceScene::Rts`]. Every other scene registers
//! phrases in [`VoiceGrammars`] and reads [`VoiceIntent`] messages:
//!
//! ```
//! use bevy::prelude::*;
//! use cc_voice::grammar::{VoiceGrammars, VoiceIntent, VoiceScene};
//!
//! fn register_strait_voice(mut grammars: ResMut<VoiceGrammars>) {
//!     grammars
//!         .scene(VoiceScene::Strait)
//!         .slot("sector", &[("north", &["north", "top"]), ("south", &["south", "bottom"])])
//!         .intent("scan", &["scan", "satellite scan", "scan {sector}"])
//!         .intent("deploy", &["deploy {number} drones", "launch {number}"]);
//! }
//!
//! fn strait_voice(
//!     mut intents: MessageReader<VoiceIntent>,
//!     mut outcomes: MessageWriter<VoiceOutcome>,
//! ) {
//!     for intent in intents.read() {
//!         // Say on the HUD what the words did: one outcome per intent.
//!         let did = match intent.intent.as_str() {
//!             // "scan the north" -> slot("sector") == Some("north")
//!             "scan" => format!("Scanning {}", intent.slot("sector").unwrap_or("here")),
//!             // "deploy three drones" -> slot("number") == Some("3")
//!             "deploy" => format!("Deploying {}", intent.slot("number").unwrap_or("1")),
//!             _ => continue,
//!         };
//!         outcomes.write(VoiceOutcome::understood(&intent.text, did));
//!     }
//! }
//! # use cc_voice::events::VoiceOutcome;
//! # let mut app = App::new();
//! # app.init_resource::<VoiceGrammars>().add_message::<VoiceIntent>().add_message::<VoiceOutcome>();
//! # app.add_systems(Startup, register_strait_voice).add_systems(Update, strait_voice);
//! # app.update();
//! # let grammars = app.world().resource::<VoiceGrammars>();
//! # let hit = grammars.get(VoiceScene::Strait).unwrap().match_text("scan the north").unwrap();
//! # assert_eq!(hit.intent, "scan");
//! # assert_eq!(hit.slot("sector"), Some("north"));
//! ```
//!
//! Matching uses the same tokenizer, stems and edit-distance tolerance as the
//! RTS parser (see [`crate::normalize`]), and every registered word feeds the
//! Whisper prompt while its scene is active. A scene whose words come from
//! data (an explore scene's people and places) builds a [`SceneGrammar`] and
//! swaps it in with [`VoiceGrammars::set`].
//!
//! The router writes the [`VoiceIntent`]; whoever acts on it writes the one
//! [`VoiceOutcome`] the HUD shows. Words that match nothing get a
//! "didn't catch that" outcome naming the closest phrase.

use std::collections::HashMap;

use bevy::prelude::*;

use cc_core::mutator::{DreamSceneType, MissionMutator};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use crate::events::{VoiceCommandEvent, VoiceOutcome};
use crate::normalize::{MatchQuality, closest_phrase, is_filler, match_word, tokenize};

/// Which consumer the next voice command goes to.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VoiceScene {
    /// Menus, briefings, debriefs: voice commands do nothing.
    #[default]
    Off,
    /// An RTS mission: the unit-command parser in [`crate::intent`].
    Rts,
    /// A walk-around scene (the dream office and lake).
    Explore,
    /// The Strait drone mission.
    Strait,
}

impl VoiceScene {
    /// The scene a campaign state implies. Menus that sit on top of a
    /// running game (title, pause) are the client's to switch off.
    pub fn from_campaign(campaign: &CampaignState) -> Self {
        Self::for_mission(
            campaign.phase,
            campaign
                .current_mission
                .as_ref()
                .map(|m| m.mutators.as_slice()),
        )
    }

    /// The scene for a campaign phase and the running mission's mutators.
    pub fn for_mission(phase: CampaignPhase, mutators: Option<&[MissionMutator]>) -> Self {
        match phase {
            CampaignPhase::InMission => {}
            CampaignPhase::Inactive => return VoiceScene::Rts,
            _ => return VoiceScene::Off,
        }
        let dream = mutators.unwrap_or_default().iter().find_map(|mt| match mt {
            MissionMutator::DreamSequence { scene_type, .. } => Some(*scene_type),
            _ => None,
        });
        match dream {
            None => VoiceScene::Rts,
            Some(DreamSceneType::Office | DreamSceneType::Lake) => VoiceScene::Explore,
            Some(DreamSceneType::Strait | DreamSceneType::StraitPrelude) => VoiceScene::Strait,
        }
    }
}

/// A recognized phrase from a scene grammar.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct VoiceIntent {
    pub scene: VoiceScene,
    /// The id given to [`SceneGrammar::intent`].
    pub intent: String,
    /// Slot values by slot name. Values are the canonical slot word, or the
    /// digits for `{number}`.
    pub slots: Vec<(String, String)>,
    /// What Whisper heard.
    pub text: String,
}

impl VoiceIntent {
    /// The value captured for `name`, if the phrase had that slot.
    pub fn slot(&self, name: &str) -> Option<&str> {
        self.slots
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Phrase grammars per scene. Insert phrases at startup or on scene entry.
#[derive(Resource, Default)]
pub struct VoiceGrammars {
    scenes: HashMap<VoiceScene, SceneGrammar>,
}

impl VoiceGrammars {
    /// The grammar for `scene`, created empty on first use.
    pub fn scene(&mut self, scene: VoiceScene) -> &mut SceneGrammar {
        self.scenes.entry(scene).or_default()
    }

    /// The grammar for `scene`, if any phrases were registered.
    pub fn get(&self, scene: VoiceScene) -> Option<&SceneGrammar> {
        self.scenes.get(&scene)
    }

    /// Replace the grammar for `scene` (a scene built from data).
    pub fn set(&mut self, scene: VoiceScene, grammar: SceneGrammar) {
        self.scenes.insert(scene, grammar);
    }

    /// Forget the grammar for `scene`.
    pub fn remove(&mut self, scene: VoiceScene) {
        self.scenes.remove(&scene);
    }
}

#[derive(Debug, Clone, PartialEq)]
enum PhraseToken {
    Word(String),
    Slot(String),
}

#[derive(Debug, Clone)]
struct Phrase {
    intent: String,
    /// As registered, for "Try ..." hints.
    text: String,
    tokens: Vec<PhraseToken>,
}

/// One slot value: the canonical word and every token sequence that says it.
#[derive(Debug, Clone)]
struct SlotValue {
    canonical: String,
    /// Each way of saying it as registered ("Rex", "Rex Harmon"), for hints.
    said: Vec<String>,
    spoken: Vec<Vec<String>>,
}

/// The phrases one scene listens for.
#[derive(Debug, Clone, Default)]
pub struct SceneGrammar {
    phrases: Vec<Phrase>,
    /// In the order defined, so the Whisper prompt is the same every run.
    slots: Vec<(String, Vec<SlotValue>)>,
}

/// A phrase that matched, before it becomes a [`VoiceIntent`].
#[derive(Debug, Clone, PartialEq)]
pub struct IntentMatch {
    pub intent: String,
    pub slots: Vec<(String, String)>,
}

impl IntentMatch {
    /// The value captured for `name`.
    pub fn slot(&self, name: &str) -> Option<&str> {
        self.slots
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

impl SceneGrammar {
    /// Register phrases for `intent`. `{name}` in a phrase is a slot: a name
    /// given to [`SceneGrammar::slot`], or the built-in `{number}`, which
    /// takes digits and number words ("3", "three").
    pub fn intent(&mut self, intent: &str, phrases: &[&str]) -> &mut Self {
        for phrase in phrases {
            let tokens = phrase
                .split_whitespace()
                .flat_map(
                    |word| match word.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
                        Some(slot) => vec![PhraseToken::Slot(slot.to_string())],
                        None => tokenize(word).into_iter().map(PhraseToken::Word).collect(),
                    },
                )
                .collect();
            self.phrases.push(Phrase {
                intent: intent.to_string(),
                text: phrase.to_string(),
                tokens,
            });
        }
        self
    }

    /// Define slot `name` as a set of values, each with the phrases that say
    /// it: `("north", &["north", "top"])`. Re-defining a slot replaces it.
    pub fn slot(&mut self, name: &str, values: &[(&str, &[&str])]) -> &mut Self {
        let values = values
            .iter()
            .map(|(canonical, spoken)| SlotValue {
                canonical: canonical.to_string(),
                said: spoken.iter().map(|s| s.to_string()).collect(),
                spoken: spoken.iter().map(|s| tokenize(s)).collect(),
            })
            .collect();
        match self.slots.iter_mut().find(|(n, _)| n == name) {
            Some((_, old)) => *old = values,
            None => self.slots.push((name.to_string(), values)),
        }
        self
    }

    fn slot_values(&self, name: &str) -> Option<&Vec<SlotValue>> {
        self.slots.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Every word this grammar can match, for the Whisper prompt: slot
    /// words in the order the slots were defined, then the phrase words.
    /// Whisper keeps the end of a long prompt, so the verbs and the last
    /// slot defined survive a cut.
    pub fn vocabulary(&self) -> Vec<String> {
        let mut words: Vec<String> = Vec::new();
        let mut add = |w: &String| {
            if !is_filler(w) && w.parse::<u32>().is_err() && !words.contains(w) {
                words.push(w.clone());
            }
        };
        for (_, values) in &self.slots {
            for value in values {
                value.spoken.iter().flatten().for_each(&mut add);
            }
        }
        for phrase in &self.phrases {
            for token in &phrase.tokens {
                if let PhraseToken::Word(w) = token {
                    add(w);
                }
            }
        }
        words
    }

    /// Every phrase with its slots filled in, once per way of saying each
    /// slot value ("talk to Rex", "talk to Rex Harmon"), for hints.
    /// `{number}` shows as 2.
    pub fn examples(&self) -> Vec<String> {
        let mut out = Vec::new();
        for phrase in &self.phrases {
            let mut filled = vec![String::new()];
            for word in phrase.text.split_whitespace() {
                let slot = word.strip_prefix('{').and_then(|w| w.strip_suffix('}'));
                let choices: Vec<String> = match slot {
                    Some(name) => match self.slot_values(name) {
                        Some(values) => values.iter().flat_map(|v| v.said.clone()).collect(),
                        None => vec!["2".to_string()],
                    },
                    None => vec![word.to_string()],
                };
                filled = filled
                    .iter()
                    .flat_map(|head| {
                        choices.iter().map(move |c| {
                            if head.is_empty() {
                                c.clone()
                            } else {
                                format!("{head} {c}")
                            }
                        })
                    })
                    .take(400)
                    .collect();
            }
            for example in filled {
                if !out.contains(&example) {
                    out.push(example);
                }
            }
        }
        out
    }

    /// The example closest to words that matched nothing, for a hint.
    pub fn suggest(&self, text: &str) -> Option<String> {
        let examples = self.examples();
        closest_phrase(text, examples.iter().map(String::as_str)).map(str::to_string)
    }

    /// The best phrase for `text`, if one matches. A phrase matches when its
    /// words appear in order (other words may sit between them); filler
    /// words in a phrase are optional. Exact words beat stems, stems beat
    /// fuzzy matches, and longer phrases beat shorter ones.
    pub fn match_text(&self, text: &str) -> Option<IntentMatch> {
        let tokens = tokenize(text);
        let mut best: Option<(u32, IntentMatch)> = None;
        for phrase in &self.phrases {
            if let Some((score, slots)) = self.match_phrase(phrase, &tokens)
                && best.as_ref().is_none_or(|(s, _)| score > *s)
            {
                best = Some((
                    score,
                    IntentMatch {
                        intent: phrase.intent.clone(),
                        slots,
                    },
                ));
            }
        }
        best.map(|(_, m)| m)
    }

    fn match_phrase(
        &self,
        phrase: &Phrase,
        tokens: &[String],
    ) -> Option<(u32, Vec<(String, String)>)> {
        let required = phrase
            .tokens
            .iter()
            .filter(|t| !matches!(t, PhraseToken::Word(w) if is_filler(w)))
            .count();
        let mut score = 0u32;
        let mut slots = Vec::new();
        let mut pos = 0usize;
        for token in &phrase.tokens {
            let optional = required > 0 && matches!(token, PhraseToken::Word(w) if is_filler(w));
            let found = (pos..tokens.len()).find_map(|start| {
                self.match_at(token, &tokens[start..])
                    .map(|(quality, width, value)| (start, quality, width, value))
            });
            match found {
                Some((start, quality, width, value)) => {
                    score += match quality {
                        MatchQuality::Exact => 3,
                        MatchQuality::Stem => 2,
                        MatchQuality::Fuzzy => 1,
                    } * width as u32;
                    if let (PhraseToken::Slot(name), Some(value)) = (token, value) {
                        slots.push((name.clone(), value));
                    }
                    pos = start + width;
                }
                None if optional => {}
                None => return None,
            }
        }
        Some((score, slots))
    }

    /// Match one phrase token at the start of `tokens`: quality, tokens used,
    /// and the slot value if it is a slot.
    fn match_at(
        &self,
        token: &PhraseToken,
        tokens: &[String],
    ) -> Option<(MatchQuality, usize, Option<String>)> {
        let first = tokens.first()?;
        match token {
            PhraseToken::Word(word) => match_word(first, word).map(|q| (q, 1, None)),
            PhraseToken::Slot(name) if name == "number" && self.slot_values(name).is_none() => {
                first
                    .parse::<u32>()
                    .ok()
                    .map(|n| (MatchQuality::Exact, 1, Some(n.to_string())))
            }
            PhraseToken::Slot(name) => {
                let values = self.slot_values(name)?;
                values
                    .iter()
                    .flat_map(|v| v.spoken.iter().map(move |s| (v, s)))
                    .filter(|(_, spoken)| !spoken.is_empty() && spoken.len() <= tokens.len())
                    .filter_map(|(value, spoken)| {
                        let quality = spoken
                            .iter()
                            .zip(tokens)
                            .map(|(want, got)| match_word(got, want))
                            .collect::<Option<Vec<_>>>()?
                            .into_iter()
                            .min()?;
                        Some((quality, spoken.len(), Some(value.canonical.clone())))
                    })
                    .max_by_key(|(quality, width, _)| (*quality, *width))
            }
        }
    }
}

/// Send each voice command in a grammar scene to [`VoiceIntent`]. The
/// scene's consumer says on the HUD what it did; words that match nothing
/// get "didn't catch that" with the closest phrase. The RTS scene has its own
/// parser.
pub fn route_voice_intents(
    scene: Res<VoiceScene>,
    grammars: Res<VoiceGrammars>,
    mut commands: MessageReader<VoiceCommandEvent>,
    mut intents: MessageWriter<VoiceIntent>,
    mut outcomes: MessageWriter<VoiceOutcome>,
) {
    for event in commands.read() {
        match *scene {
            VoiceScene::Rts => continue,
            VoiceScene::Off => {
                outcomes.write(VoiceOutcome::refused(&event.text, "voice is off here"));
                continue;
            }
            VoiceScene::Explore | VoiceScene::Strait => {}
        }
        let grammar = grammars.get(*scene);
        match grammar.and_then(|g| g.match_text(&event.text)) {
            Some(hit) => {
                intents.write(VoiceIntent {
                    scene: *scene,
                    intent: hit.intent,
                    slots: hit.slots,
                    text: event.text.clone(),
                });
            }
            None => {
                let hint = grammar.and_then(|g| g.suggest(&event.text));
                outcomes.write(VoiceOutcome::not_caught_try(&event.text, hint.as_deref()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strait() -> SceneGrammar {
        let mut g = SceneGrammar::default();
        g.slot(
            "sector",
            &[
                ("north", &["north", "top"]),
                ("south", &["south", "bottom"]),
                ("northwest", &["north west", "northwest"]),
            ],
        )
        .intent("scan", &["scan", "satellite scan", "scan {sector}"])
        .intent("deploy", &["deploy {number} drones", "launch {number}"])
        .intent("exploit", &["use the exploit", "pulse exploit"]);
        g
    }

    #[test]
    fn plain_phrase_matches_with_extra_words() {
        let hit = strait().match_text("Okay, scan now!").unwrap();
        assert_eq!(hit.intent, "scan");
        assert!(hit.slots.is_empty());
    }

    #[test]
    fn slot_phrase_beats_bare_phrase_and_captures_value() {
        let hit = strait().match_text("scan the top").unwrap();
        assert_eq!(hit.intent, "scan");
        assert_eq!(hit.slot("sector"), Some("north"));
    }

    #[test]
    fn multi_word_slot_value_wins_over_its_prefix() {
        let hit = strait().match_text("scan north west").unwrap();
        assert_eq!(hit.slot("sector"), Some("northwest"));
    }

    #[test]
    fn number_slot_takes_digits_and_words() {
        let g = strait();
        assert_eq!(
            g.match_text("deploy three drones").unwrap().slot("number"),
            Some("3")
        );
        assert_eq!(
            g.match_text("Deploy 4 drones.").unwrap().slot("number"),
            Some("4")
        );
        assert_eq!(g.match_text("launch two").unwrap().intent, "deploy");
    }

    #[test]
    fn stems_and_fuzz_match_like_the_rts_parser() {
        let g = strait();
        // "drone" vs "drones" is a stem; "exploid" is one edit from "exploit".
        assert_eq!(g.match_text("deploy 2 drone").unwrap().intent, "deploy");
        assert_eq!(g.match_text("pulse exploid").unwrap().intent, "exploit");
    }

    #[test]
    fn filler_words_in_a_phrase_are_optional() {
        assert_eq!(
            strait().match_text("use exploit").unwrap().intent,
            "exploit"
        );
    }

    #[test]
    fn unrelated_text_matches_nothing() {
        assert!(strait().match_text("make me a sandwich").is_none());
        assert!(strait().match_text("").is_none());
    }

    #[test]
    fn vocabulary_lists_words_without_fillers_or_slots() {
        let vocab = strait().vocabulary();
        for w in [
            "scan",
            "satellite",
            "deploy",
            "drones",
            "exploit",
            "north",
            "top",
        ] {
            assert!(vocab.contains(&w.to_string()), "missing {w}: {vocab:?}");
        }
        assert!(!vocab.contains(&"the".to_string()));
        assert!(!vocab.iter().any(|w| w.contains('{')));
    }

    #[test]
    fn scene_follows_campaign_phase_and_dream_type() {
        let dream = |scene_type| {
            vec![MissionMutator::DreamSequence {
                skip_briefing: true,
                skip_debrief: true,
                scene_type,
            }]
        };
        let scene =
            |phase, mutators: &[MissionMutator]| VoiceScene::for_mission(phase, Some(mutators));
        assert_eq!(scene(CampaignPhase::InMission, &[]), VoiceScene::Rts);
        assert_eq!(
            VoiceScene::for_mission(CampaignPhase::Inactive, None),
            VoiceScene::Rts
        );
        assert_eq!(scene(CampaignPhase::Briefing, &[]), VoiceScene::Off);
        assert_eq!(scene(CampaignPhase::Debriefing, &[]), VoiceScene::Off);
        assert_eq!(
            scene(CampaignPhase::InMission, &dream(DreamSceneType::Office)),
            VoiceScene::Explore
        );
        assert_eq!(
            scene(CampaignPhase::InMission, &dream(DreamSceneType::Lake)),
            VoiceScene::Explore
        );
        assert_eq!(
            scene(
                CampaignPhase::InMission,
                &dream(DreamSceneType::StraitPrelude)
            ),
            VoiceScene::Strait
        );
    }

    #[test]
    fn router_sends_grammar_scene_commands_to_voice_intents() {
        let mut world = World::new();
        let mut grammars = VoiceGrammars::default();
        grammars
            .scene(VoiceScene::Strait)
            .intent("deploy", &["deploy {number} drones"]);
        world.insert_resource(grammars);
        world.insert_resource(VoiceScene::Strait);
        world.init_resource::<Messages<VoiceCommandEvent>>();
        world.init_resource::<Messages<VoiceIntent>>();
        world.init_resource::<Messages<VoiceOutcome>>();
        for text in ["Deploy three drones!", "make coffee"] {
            world.write_message(VoiceCommandEvent { text: text.into() });
        }
        let mut schedule = Schedule::default();
        schedule.add_systems(route_voice_intents);
        schedule.run(&mut world);

        let intents: Vec<VoiceIntent> = world
            .resource_mut::<Messages<VoiceIntent>>()
            .drain()
            .collect();
        assert_eq!(
            intents,
            vec![VoiceIntent {
                scene: VoiceScene::Strait,
                intent: "deploy".into(),
                slots: vec![("number".into(), "3".into())],
                text: "Deploy three drones!".into(),
            }]
        );
        // The match goes to the scene, which reports what it did; the miss
        // is reported here, with the closest phrase when one is close.
        let outcomes: Vec<VoiceOutcome> = world
            .resource_mut::<Messages<VoiceOutcome>>()
            .drain()
            .collect();
        assert_eq!(
            outcomes,
            vec![VoiceOutcome::refused(
                "make coffee",
                crate::events::NOT_CAUGHT
            )]
        );

        world.write_message(VoiceCommandEvent {
            text: "employ three drones".into(),
        });
        schedule.run(&mut world);
        let outcomes: Vec<VoiceOutcome> = world
            .resource_mut::<Messages<VoiceOutcome>>()
            .drain()
            .collect();
        assert_eq!(
            outcomes[0].result,
            Err("didn't catch that. Try \"deploy 2 drones\"".to_string())
        );
    }

    #[test]
    fn examples_fill_slots_with_each_value() {
        let g = strait();
        let examples = g.examples();
        for want in [
            "scan",
            "scan north",
            "scan south",
            "deploy 2 drones",
            "pulse exploit",
        ] {
            assert!(
                examples.iter().any(|e| e == want),
                "{want} missing from {examples:?}"
            );
        }
        assert_eq!(g.suggest("scam the bottom").as_deref(), Some("scan bottom"));
    }

    #[test]
    fn set_replaces_a_scene_grammar() {
        let mut grammars = VoiceGrammars::default();
        grammars
            .scene(VoiceScene::Explore)
            .intent("old", &["old words"]);
        let mut fresh = SceneGrammar::default();
        fresh.intent("new", &["new words"]);
        grammars.set(VoiceScene::Explore, fresh);
        let g = grammars.get(VoiceScene::Explore).unwrap();
        assert!(g.match_text("old words").is_none());
        assert_eq!(g.match_text("new words").unwrap().intent, "new");
        grammars.remove(VoiceScene::Explore);
        assert!(grammars.get(VoiceScene::Explore).is_none());
    }
}
