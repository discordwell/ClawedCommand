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
use crate::normalize::{
    MatchQuality, is_filler, is_negation, match_name, match_word, phrase_likeness, tokenize,
    word_likeness,
};

/// Filler words after which "one" is a pronoun, not a number: "that one",
/// "the right one". After a word that is no filler and that the phrase did
/// not take ("the other one", "the left one") it is a pronoun too.
const ONE_IS_A_PRONOUN_AFTER: &[&str] = &[
    "a", "an", "the", "this", "that", "these", "those", "every", "my", "your", "our", "right",
];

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
    /// Matches only an utterance that says nothing else (see
    /// [`SceneGrammar::intent_alone`]).
    alone: bool,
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

/// One way of lining a phrase up with the words heard.
#[derive(Debug, Clone)]
struct Alignment {
    score: u32,
    slots: Vec<(String, String)>,
    /// Which heard tokens the phrase took.
    used: Vec<bool>,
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
        self.add_phrases(intent, phrases, false)
    }

    /// Register phrases for `intent` that match only when nothing but filler
    /// words, or the phrase's own words again, is said with them. A bare verb
    /// that acts on whatever is at hand ("use", "talk") must not swallow
    /// "talk to <a name we didn't catch>", and "launch" must not swallow
    /// "launch the drones".
    pub fn intent_alone(&mut self, intent: &str, phrases: &[&str]) -> &mut Self {
        self.add_phrases(intent, phrases, true)
    }

    fn add_phrases(&mut self, intent: &str, phrases: &[&str], alone: bool) -> &mut Self {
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
                alone,
            });
        }
        self
    }

    /// Define slot `name` as a set of values, each with the phrases that say
    /// it: `("north", &["north", "top"])`. Re-defining a slot replaces it.
    /// A slot word matches at most one edit off (see [`match_name`]).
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
        self.command_words().iter().for_each(&mut add);
        words
    }

    /// The words the phrases themselves say, fillers aside: the scene's
    /// command words ("talk", "use", "pause"). A slot built from data should
    /// not take one of them as a name on its own, or "use" would name the one
    /// prop whose prompt says "Use the Microwave".
    pub fn command_words(&self) -> Vec<String> {
        let mut words: Vec<String> = Vec::new();
        for phrase in &self.phrases {
            for token in &phrase.tokens {
                if let PhraseToken::Word(w) = token
                    && !is_filler(w)
                    && !words.contains(w)
                {
                    words.push(w.clone());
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
            for example in self.filled(phrase) {
                if !out.contains(&example) {
                    out.push(example);
                }
            }
        }
        out
    }

    /// `phrase` with its slots filled in every way, skipping fillings that
    /// say a word twice ("look at Look at the Photos").
    fn filled(&self, phrase: &Phrase) -> Vec<String> {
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
        filled.retain(|example| {
            let words: Vec<String> = tokenize(example)
                .into_iter()
                .filter(|w| !is_filler(w))
                .collect();
            !words
                .iter()
                .enumerate()
                .any(|(i, w)| words[..i].contains(w))
        });
        filled
    }

    /// The example closest to words that matched nothing (see
    /// [`phrase_likeness`]), for a hint, said as words ("talk to rex"). A
    /// hint is what the player said, word for word, with a word or two
    /// misheard:
    /// - it has as many words as were heard, fillers aside, and each heard
    ///   word is at least 0.65 like the hint's word in its place (see
    ///   [`word_likeness`]: "ex" and "rex" are, "talk" and "table" are not);
    /// - it scores one half if the player said one of its command words
    ///   ("talk to ex"), or three quarters if not, so "yes" does not suggest
    ///   "talk to Reyes";
    /// - a negated order ("don't launch") gets no hint.
    ///
    /// Of two equal hints, the one with fewer words wins, then the earlier.
    pub fn suggest(&self, text: &str) -> Option<String> {
        let content = |t: &str| -> Vec<String> {
            tokenize(t).into_iter().filter(|w| !is_filler(w)).collect()
        };
        let heard = content(text);
        if heard.iter().any(|w| is_negation(w)) {
            return None;
        }
        let number = |w: &str| w.parse::<u32>().is_ok();
        let commands = self.command_words();
        let mut best: Option<(f32, usize, String)> = None;
        for phrase in &self.phrases {
            for example in self.filled(phrase) {
                let words = content(&example);
                if words.len() != heard.len() {
                    continue;
                }
                let each_close = heard
                    .iter()
                    .zip(&words)
                    .all(|(h, w)| (number(h) && number(w)) || word_likeness(h, w) >= 0.65);
                let said_its_command = heard
                    .iter()
                    .zip(&words)
                    .any(|(h, w)| commands.contains(w) && match_word(h, w).is_some());
                let floor = if said_its_command { 0.5 } else { 0.75 };
                let score = phrase_likeness(text, &example);
                let said = tokenize(&example);
                let better = best
                    .as_ref()
                    .is_none_or(|(b, len, _)| score > *b || (score == *b && said.len() < *len));
                if each_close && score >= floor && better {
                    best = Some((score, said.len(), said.join(" ")));
                }
            }
        }
        best.map(|(.., example)| example)
    }

    /// The best phrase for `text`, if one matches. A phrase matches when its
    /// words appear in order (other words may sit between them); filler
    /// words in a phrase are optional. Exact words beat stems, stems beat
    /// fuzzy matches, longer phrases beat shorter ones, and the earlier of
    /// two equal phrases wins. Nothing matches an order the player negated
    /// ("don't launch") unless the phrase says the negation itself.
    pub fn match_text(&self, text: &str) -> Option<IntentMatch> {
        let tokens = tokenize(text);
        let mut best: Option<(u32, IntentMatch)> = None;
        for phrase in &self.phrases {
            if let Some(found) = self.match_phrase(phrase, &tokens)
                && best.as_ref().is_none_or(|(s, _)| found.score > *s)
            {
                best = Some((
                    found.score,
                    IntentMatch {
                        intent: phrase.intent.clone(),
                        slots: found.slots,
                    },
                ));
            }
        }
        best.map(|(_, m)| m)
    }

    /// The best way `phrase` lines up with `tokens`: each phrase word or
    /// slot at or after the one before it, wherever it scores most, so a
    /// later "Daly City" beats an earlier stray "one". The earliest of equal
    /// alignments wins.
    fn match_phrase(&self, phrase: &Phrase, tokens: &[String]) -> Option<Alignment> {
        let mut path = Alignment {
            score: 0,
            slots: Vec::new(),
            used: vec![false; tokens.len()],
        };
        let mut best = None;
        self.align(phrase, tokens, 0, 0, &mut path, &mut best);
        best
    }

    /// Place phrase token `i` at or after heard token `pos`, every way it
    /// fits, and keep the best complete alignment in `best`.
    fn align(
        &self,
        phrase: &Phrase,
        tokens: &[String],
        i: usize,
        pos: usize,
        path: &mut Alignment,
        best: &mut Option<Alignment>,
    ) {
        let Some(token) = phrase.tokens.get(i) else {
            if accepts(phrase, tokens, &path.used)
                && best.as_ref().is_none_or(|b| path.score > b.score)
            {
                *best = Some(path.clone());
            }
            return;
        };
        for start in pos..tokens.len() {
            let Some((quality, width, value)) = self.match_at(token, tokens, start, &path.used)
            else {
                continue;
            };
            let gain = match quality {
                MatchQuality::Exact => 3,
                MatchQuality::Stem => 2,
                MatchQuality::Fuzzy => 1,
            } * width as u32;
            let slots_before = path.slots.len();
            if let (PhraseToken::Slot(name), Some(value)) = (token, value) {
                path.slots.push((name.clone(), value));
            }
            path.score += gain;
            path.used[start..start + width].fill(true);
            self.align(phrase, tokens, i + 1, start + width, path, best);
            path.used[start..start + width].fill(false);
            path.score -= gain;
            path.slots.truncate(slots_before);
        }
        // A filler word is optional in a phrase that has other words.
        let filler = |t: &PhraseToken| matches!(t, PhraseToken::Word(w) if is_filler(w));
        if filler(token) && !phrase.tokens.iter().all(filler) {
            self.align(phrase, tokens, i + 1, pos, path, best);
        }
    }

    /// Match one phrase token at `tokens[start]`, given which tokens before
    /// it the phrase took: quality, tokens used, and the slot value if it is
    /// a slot.
    fn match_at(
        &self,
        token: &PhraseToken,
        tokens: &[String],
        start: usize,
        used: &[bool],
    ) -> Option<(MatchQuality, usize, Option<String>)> {
        let rest = &tokens[start..];
        let first = rest.first()?;
        match token {
            PhraseToken::Word(word) => match_word(first, word).map(|q| (q, 1, None)),
            PhraseToken::Slot(name) if name == "number" && self.slot_values(name).is_none() => {
                let n = first.parse::<u32>().ok()?;
                let pronoun = n == 1
                    && start > 0
                    && !used[start - 1]
                    && (ONE_IS_A_PRONOUN_AFTER.contains(&tokens[start - 1].as_str())
                        || !is_filler(&tokens[start - 1]));
                (!pronoun).then(|| (MatchQuality::Exact, 1, Some(n.to_string())))
            }
            PhraseToken::Slot(name) => {
                let values = self.slot_values(name)?;
                values
                    .iter()
                    .flat_map(|v| v.spoken.iter().map(move |s| (v, s)))
                    .filter(|(_, spoken)| !spoken.is_empty() && spoken.len() <= rest.len())
                    .filter_map(|(value, spoken)| {
                        let quality = spoken
                            .iter()
                            .zip(rest)
                            .map(|(want, got)| match_name(got, want))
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

/// Whether an alignment leaves out nothing that changes the order: no
/// negation it did not take ("don't launch"), and, for a phrase said alone,
/// nothing but fillers and its own words said again ("Launch! Launch the
/// convoy!").
fn accepts(phrase: &Phrase, tokens: &[String], used: &[bool]) -> bool {
    let took: Vec<&String> = tokens
        .iter()
        .zip(used)
        .filter_map(|(t, u)| u.then_some(t))
        .collect();
    tokens
        .iter()
        .zip(used)
        .filter_map(|(t, u)| (!u).then_some(t))
        .all(|t| !is_negation(t) && (!phrase.alone || is_filler(t) || took.contains(&t)))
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
    fn an_alone_phrase_matches_only_with_nothing_else_said() {
        let mut g = SceneGrammar::default();
        g.slot("person", &[("rex", &["Rex"])])
            .intent("talk", &["talk to {person}"])
            .intent_alone("interact", &["talk", "use it"]);
        assert_eq!(g.match_text("Talk.").unwrap().intent, "interact");
        assert_eq!(g.match_text("okay, use it now").unwrap().intent, "interact");
        assert_eq!(g.match_text("talk to Rex").unwrap().intent, "talk");
        // A name we didn't catch is not a bare "talk".
        assert!(g.match_text("Talk to ex.").is_none());
        assert_eq!(g.suggest("Talk to ex.").as_deref(), Some("talk to rex"));
        assert_eq!(g.command_words(), vec!["talk", "use"]);
    }

    #[test]
    fn the_best_slot_match_in_the_sentence_wins_not_the_first() {
        let mut g = SceneGrammar::default();
        g.slot(
            "option",
            &[("1", &["apples", "first"]), ("2", &["daly city", "second"])],
        )
        .intent("choose", &["{option}", "pick {option}"]);
        // "aples" is one letter off option 1; "daly city" is option 2, said right.
        assert_eq!(
            g.match_text("aples or the daly city ones")
                .unwrap()
                .slot("option"),
            Some("2")
        );
        // Equal matches: the earlier one.
        assert_eq!(
            g.match_text("first, no, second").unwrap().slot("option"),
            Some("1")
        );
    }

    #[test]
    fn one_after_the_or_that_is_no_number() {
        let mut g = SceneGrammar::default();
        g.intent_alone("choose", &["{number}"]);
        assert_eq!(g.match_text("One.").unwrap().slot("number"), Some("1"));
        assert_eq!(
            g.match_text("two please").unwrap().slot("number"),
            Some("2")
        );
        for text in [
            "that one",
            "the one",
            "this one",
            "the other one",
            "the right one",
        ] {
            assert_eq!(g.match_text(text), None, "{text:?}");
        }
        g.intent("choose", &["pick {number}"]);
        assert_eq!(g.match_text("pick one").unwrap().slot("number"), Some("1"));
        for text in [
            "pick the left one",
            "pick the right one",
            "pick the first one",
        ] {
            assert_eq!(g.match_text(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_negated_order_matches_nothing() {
        let mut g = SceneGrammar::default();
        g.intent("launch", &["launch", "launch the convoy"])
            .intent("deselect", &["never mind"]);
        for text in ["Don't launch!", "do not launch the convoy", "never launch"] {
            assert_eq!(g.match_text(text), None, "{text:?}");
            assert_eq!(g.suggest(text), None, "{text:?}");
        }
        // A phrase that says the word itself is no negation.
        assert_eq!(g.match_text("never mind").unwrap().intent, "deselect");
    }

    #[test]
    fn an_alone_phrase_takes_its_own_words_said_twice() {
        let mut g = SceneGrammar::default();
        g.intent_alone("launch", &["launch", "launch the convoy"]);
        assert_eq!(
            g.match_text("Launch! Launch the convoy!").unwrap().intent,
            "launch"
        );
        assert_eq!(g.match_text("launch the drones"), None);
    }

    #[test]
    fn a_name_two_letters_off_is_a_hint_not_a_match() {
        let mut g = SceneGrammar::default();
        g.slot("person", &[("chaplain", &["chaplain"])])
            .intent("talk", &["talk to {person}"])
            .intent("next", &["continue"]);
        assert_eq!(g.match_text("talk to the captain"), None);
        assert_eq!(
            g.suggest("talk to the captain").as_deref(),
            Some("talk to chaplain")
        );
        // One letter off still matches.
        assert_eq!(
            g.match_text("talk to the chaplin").unwrap().slot("person"),
            Some("chaplain")
        );
        // Phrase words keep their tolerance.
        assert_eq!(g.match_text("cantinoe").unwrap().intent, "next");
    }

    #[test]
    fn a_bare_name_is_a_hint_only_when_close() {
        let mut g = SceneGrammar::default();
        g.slot("person", &[("reyes", &["Reyes"])])
            .intent("talk", &["talk to {person}", "{person}"]);
        assert_eq!(g.suggest("yes"), None);
        assert_eq!(g.suggest("Rayes.").as_deref(), Some("reyes"));
        assert_eq!(g.suggest("talk to Rayes").as_deref(), Some("talk to reyes"));
        // Two letters off a five-letter word is too far ("talk" and "table").
        assert_eq!(g.suggest("chalk to Reyes"), None);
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
