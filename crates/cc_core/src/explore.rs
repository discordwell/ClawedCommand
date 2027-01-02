//! Data-driven explore scenes: walk a hero around a map, press F at props and
//! people, run scripted effects.
//!
//! A scene lives in `assets/campaign/scenes/<mission id>.ron` next to the
//! mission it belongs to. Conditions and effects are the mission trigger
//! vocabulary ([`TriggerCondition`], [`TriggerAction`]), so interactables,
//! NPC talk, scene rules, cutscenes and RTS triggers all speak one language.
//!
//! This module is pure: [`ExploreRuntime`] runs scripts against a
//! [`ScriptStore`] (flags and counters) and emits [`ExploreOutput`]s that the
//! client turns into pictures. The writer reference is
//! `docs/design/explore_scenes.md`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::coords::GridPos;
use crate::hero::{HeroId, hero_name};
use crate::map::GameMap;
use crate::mission::{
    ChoiceOption, DialogueLine, FocusTarget, MissionDefinition, MissionMap, MissionOutcome, Side, Stretch,
    TriggerAction, TriggerCondition,
};
use crate::stroll::Stroll;

// ---------------------------------------------------------------------------
// Scene data
// ---------------------------------------------------------------------------

/// Asset-relative path of the explore scene for a mission id.
pub fn scene_asset_path(mission_id: &str) -> String {
    format!("campaign/scenes/{mission_id}.ron")
}

fn default_walk_speed() -> f32 {
    3.5
}
fn default_true() -> bool {
    true
}
fn default_radius() -> i32 {
    1
}
fn default_sprite_scale() -> f32 {
    0.5
}
fn default_start_day() -> u32 {
    1
}

/// A whole explore scene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExploreScene {
    /// The hero the player walks. Must be in the mission's `player_setup.heroes`.
    pub hero: HeroId,
    /// Walk speed in tiles per second.
    #[serde(default = "default_walk_speed")]
    pub walk_speed: f32,
    /// Keep the camera centred on the hero.
    #[serde(default = "default_true")]
    pub camera_follow: bool,
    /// Camera zoom (orthographic scale); smaller is closer.
    #[serde(default)]
    pub camera_zoom: Option<f32>,
    /// Keep the RTS fog of war. Off by default: the player sees the whole place.
    #[serde(default)]
    pub fog_of_war: bool,
    /// Portrait key for the briefing card.
    #[serde(default)]
    pub portrait: Option<String>,
    /// Optional time of day.
    #[serde(default)]
    pub clock: Option<ExploreClock>,
    /// Top-right HUD template. Placeholders: `{counter:NAME}`,
    /// `{pcounter:NAME}`, `{day}`, `{time}`.
    #[serde(default)]
    pub hud: Option<String>,
    /// Extra HUD lines shown while their condition holds.
    #[serde(default)]
    pub hud_lines: Vec<HudLine>,
    /// Speaker name -> portrait key, used for dialogue lines with no portrait.
    #[serde(default)]
    pub speakers: HashMap<String, String>,
    /// Portrait keys allowed to have no image file yet.
    #[serde(default)]
    pub placeholder_portraits: Vec<String>,
    /// Default interact radius in tiles (Chebyshev).
    #[serde(default = "default_radius")]
    pub interact_radius: i32,
    #[serde(default)]
    pub interactables: Vec<Interactable>,
    #[serde(default)]
    pub npcs: Vec<Npc>,
    /// Non-interactive props.
    #[serde(default)]
    pub decor: Vec<Decor>,
    #[serde(default)]
    pub cutscenes: Vec<Cutscene>,
    /// Checked every frame: when `when` becomes true, `effects` run.
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Doors that can be shut.
    #[serde(default)]
    pub doors: Vec<Door>,
    /// While it holds, nothing else can be used.
    #[serde(default)]
    pub only: Option<Only>,
    /// Seed for `Chance` rolls.
    #[serde(default)]
    pub seed: u64,
    /// Named spots the player can walk to by voice ("go to the gym"):
    /// rooms and landmarks. Props and people count as places already.
    #[serde(default)]
    pub places: Vec<Place>,
}

/// A door in a gap of the map. Nobody sets out through it while it is shut;
/// who is already on the way gets through, and it falls shut behind them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Door {
    /// The gap. The picture stands on the first of them.
    pub tiles: Vec<GridPos>,
    /// The leaf in the frame, drawn while it is shut.
    pub sprite: String,
    /// Shut while this holds.
    pub shut: TriggerCondition,
}

/// The few things that can be used while a condition holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Only {
    pub when: TriggerCondition,
    pub ids: Vec<String>,
    /// What the hero says to a click on anything else.
    pub otherwise: String,
}

/// A named spot for "go to <place>".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Place {
    /// What the player calls it: "break room".
    pub name: String,
    /// A walkable tile in it.
    pub pos: GridPos,
    /// Other names: "kitchen", "galley".
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Time of day for a scene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExploreClock {
    /// Hour the scene starts at (0-24).
    pub start_hour: f32,
    #[serde(default = "default_start_day")]
    pub start_day: u32,
    /// Tint the screen by time of day.
    #[serde(default = "default_true")]
    pub tint: bool,
}

/// One conditional HUD line.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudLine {
    pub when: TriggerCondition,
    pub text: String,
    /// Where to go for it. A line with a place is what to do next: it stands
    /// on the goal line, with the arrow, and not in the HUD.
    #[serde(default)]
    pub at: Option<GridPos>,
    /// Nothing is asked: a click on the arrow goes there and uses nothing, so that
    /// nobody who looks around sits down to work by a click at the edge.
    #[serde(default)]
    pub no_hurry: bool,
}

/// How a prompt reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PromptStyle {
    /// White: something will happen.
    #[default]
    Normal,
    /// Dim amber: the hero will look, or refuse.
    Muted,
    /// Yellow: the hero needs to do this now.
    Urgent,
    /// Grey: shown, but pressing F does nothing useful.
    Disabled,
}

/// Fallback look for a prop with no sprite, or a sign.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Marker {
    pub color: (f32, f32, f32),
    pub label: String,
    /// Draw the label large on a plate of `color` (a room sign) instead of
    /// small over a square.
    #[serde(default)]
    pub sign: bool,
}

/// Something the hero can press F at.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interactable {
    pub id: String,
    pub pos: GridPos,
    /// Interact radius; defaults to the scene's `interact_radius`.
    #[serde(default)]
    pub radius: Option<i32>,
    /// Verb shown as "[F] <prompt>".
    pub prompt: String,
    #[serde(default)]
    pub style: PromptStyle,
    /// Sprite path under `assets/`.
    #[serde(default)]
    pub sprite: Option<String>,
    /// Other pictures of it: the first whose `when` holds takes the place of `sprite`.
    #[serde(default)]
    pub looks: Vec<PropLook>,
    #[serde(default = "default_sprite_scale")]
    pub sprite_scale: f32,
    #[serde(default)]
    pub marker: Option<Marker>,
    /// Breaks ties between overlapping interactables; higher wins.
    #[serde(default)]
    pub priority: i32,
    /// Shown only while this holds.
    #[serde(default)]
    pub present: Option<TriggerCondition>,
    /// Starts hidden until a `Show`.
    #[serde(default)]
    pub hidden: bool,
    /// The first response whose `when` holds runs.
    pub responses: Vec<Response>,
}

/// How a prop looks while something holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropLook {
    pub when: TriggerCondition,
    /// Sprite path under `assets/`.
    pub sprite: String,
}

/// A conditional reaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    /// `None` always matches.
    #[serde(default)]
    pub when: Option<TriggerCondition>,
    /// Replaces the prompt verb while this response is the one that would run.
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub style: Option<PromptStyle>,
    /// Empty means: show the prompt, do nothing.
    #[serde(default)]
    pub effects: Vec<TriggerAction>,
}

/// How an NPC moves when no script moves it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum NpcMovement {
    #[default]
    Idle,
    /// Stroll to random reachable tiles within `radius` of home.
    Wander {
        radius: i32,
        #[serde(default)]
        pause: Option<f32>,
    },
    /// Walk the points in order.
    Route {
        points: Vec<GridPos>,
        #[serde(default = "default_true")]
        looping: bool,
        #[serde(default)]
        pause: Option<f32>,
    },
}

/// A person in the scene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Npc {
    pub id: String,
    /// Shown on the name label and used as the dialogue speaker.
    pub name: String,
    #[serde(default)]
    pub portrait: String,
    #[serde(default)]
    pub sprite: Option<String>,
    #[serde(default = "default_sprite_scale")]
    pub sprite_scale: f32,
    /// Uniform colour of the placeholder figure.
    #[serde(default)]
    pub color: Option<(f32, f32, f32)>,
    pub home: GridPos,
    #[serde(default)]
    pub movement: NpcMovement,
    /// Tiles per second.
    #[serde(default)]
    pub speed: Option<f32>,
    #[serde(default)]
    pub radius: Option<i32>,
    /// Defaults to "Talk to <name>".
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub present: Option<TriggerCondition>,
    #[serde(default)]
    pub hidden: bool,
    /// Same shape as interactable responses. Empty: no prompt.
    #[serde(default)]
    pub talk: Vec<Response>,
}

/// A non-interactive prop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decor {
    pub pos: GridPos,
    #[serde(default)]
    pub sprite: Option<String>,
    #[serde(default = "default_sprite_scale")]
    pub scale: f32,
    #[serde(default)]
    pub marker: Option<Marker>,
    /// Tint multiplied into the sprite.
    #[serde(default)]
    pub tint: Option<(f32, f32, f32, f32)>,
    /// It lies on the floor, under everybody: light, a rug.
    #[serde(default)]
    pub flat: bool,
    #[serde(default)]
    pub present: Option<TriggerCondition>,
}

/// A named effect list that blocks free movement while it runs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cutscene {
    pub id: String,
    pub steps: Vec<TriggerAction>,
}

/// Scene-level condition -> effects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub when: TriggerCondition,
    pub effects: Vec<TriggerAction>,
    /// Fire once per mission. When false, fire each time `when` turns true.
    #[serde(default = "default_true")]
    pub once: bool,
}

impl Interactable {
    pub fn radius(&self, scene: &ExploreScene) -> i32 {
        self.radius.unwrap_or(scene.interact_radius)
    }
}

impl Npc {
    pub fn radius(&self, scene: &ExploreScene) -> i32 {
        self.radius.unwrap_or(scene.interact_radius)
    }
    /// Their picture for a look (`Place`): "sit" beside "sprites/people/pete.png"
    /// is "sprites/looks/pete_sit.png" (`tools/draw_people.py`).
    pub fn looks(&self, look: &str) -> Option<String> {
        let name = self.sprite.as_ref()?.rsplit('/').next()?.strip_suffix(".png")?;
        Some(format!("sprites/looks/{name}_{look}.png"))
    }
    pub fn prompt_text(&self) -> String {
        self.prompt
            .clone()
            .unwrap_or_else(|| format!("Talk to {}", self.name))
    }
}

// ---------------------------------------------------------------------------
// Flags and counters
// ---------------------------------------------------------------------------

/// Where scripts read and write flags and counters. The campaign state
/// implements it; [`MemoryStore`] serves tests.
pub trait ScriptStore {
    fn flag(&self, name: &str) -> bool;
    fn set_flag(&mut self, name: &str, on: bool);
    fn persistent_flag(&self, name: &str) -> bool;
    fn set_persistent_flag(&mut self, name: &str, on: bool);
    fn counter(&self, name: &str) -> i64;
    fn set_counter(&mut self, name: &str, value: i64);
    fn persistent_counter(&self, name: &str) -> i64;
    fn set_persistent_counter(&mut self, name: &str, value: i64);
    /// Whether a mission trigger with this id has fired.
    fn trigger_fired(&self, _id: &str) -> bool {
        false
    }
}

/// In-memory [`ScriptStore`].
#[derive(Debug, Clone, Default)]
pub struct MemoryStore {
    pub flags: HashSet<String>,
    pub persistent_flags: HashSet<String>,
    pub counters: HashMap<String, i64>,
    pub persistent_counters: HashMap<String, i64>,
}

fn set_membership(set: &mut HashSet<String>, name: &str, on: bool) {
    if on {
        set.insert(name.to_string());
    } else {
        set.remove(name);
    }
}

impl ScriptStore for MemoryStore {
    fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }
    fn set_flag(&mut self, name: &str, on: bool) {
        set_membership(&mut self.flags, name, on);
    }
    fn persistent_flag(&self, name: &str) -> bool {
        self.persistent_flags.contains(name)
    }
    fn set_persistent_flag(&mut self, name: &str, on: bool) {
        set_membership(&mut self.persistent_flags, name, on);
    }
    fn counter(&self, name: &str) -> i64 {
        self.counters.get(name).copied().unwrap_or(0)
    }
    fn set_counter(&mut self, name: &str, value: i64) {
        self.counters.insert(name.to_string(), value);
    }
    fn persistent_counter(&self, name: &str) -> i64 {
        self.persistent_counters.get(name).copied().unwrap_or(0)
    }
    fn set_persistent_counter(&mut self, name: &str, value: i64) {
        self.persistent_counters.insert(name.to_string(), value);
    }
}

/// Apply an effect that only touches flags and counters. Returns false for
/// every other effect.
pub fn apply_store_effect(action: &TriggerAction, store: &mut dyn ScriptStore) -> bool {
    match action {
        TriggerAction::SetFlag(f) => store.set_flag(f, true),
        TriggerAction::ClearFlag(f) => store.set_flag(f, false),
        TriggerAction::SetPersistentFlag(f) => store.set_persistent_flag(f, true),
        TriggerAction::ClearPersistentFlag(f) => store.set_persistent_flag(f, false),
        TriggerAction::AddCounter(n, d) => {
            let v = store.counter(n);
            store.set_counter(n, v + d);
        }
        TriggerAction::SetCounter(n, v) => store.set_counter(n, *v),
        TriggerAction::AddPersistentCounter(n, d) => {
            let v = store.persistent_counter(n);
            store.set_persistent_counter(n, v + d);
        }
        TriggerAction::SetPersistentCounter(n, v) => store.set_persistent_counter(n, *v),
        _ => return false,
    }
    true
}

/// Mark a choice as made: sets the mission and persistent flag
/// `<choice>.<option>`.
pub fn record_choice(store: &mut dyn ScriptStore, choice_id: &str, option_id: &str) {
    let flag = format!("{choice_id}.{option_id}");
    store.set_flag(&flag, true);
    store.set_persistent_flag(&flag, true);
}

// ---------------------------------------------------------------------------
// Conditions
// ---------------------------------------------------------------------------

/// Deterministic d100 roll for `Chance`.
pub fn chance_roll(seed: u64, n: u64, percent: u32) -> bool {
    // splitmix64
    let mut z = seed
        .wrapping_add(n.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % 100) < percent as u64
}

/// Whether `hour` is in `[from, to)`, wrapping past midnight when `from > to`.
pub fn hour_in_range(hour: f32, from: f32, to: f32) -> bool {
    let h = hour.rem_euclid(24.0);
    if from <= to {
        h >= from && h < to
    } else {
        h >= from || h < to
    }
}

/// Evaluate a condition against flags and counters alone: no hero, no clock,
/// no scene. `Chance` rolls with seed 0.
pub fn condition_holds(c: &TriggerCondition, store: &dyn ScriptStore) -> bool {
    let seen = HashMap::new();
    let fired = HashSet::new();
    Eval {
        store,
        hero: None,
        seen: &seen,
        hour: None,
        fired_rules: &fired,
        seed: 0,
        rolls: 0,
    }
    .eval(c)
}

/// Conditions that need the RTS world and are false in explore rules and
/// responses.
pub fn is_rts_only_condition(c: &TriggerCondition) -> bool {
    matches!(
        c,
        TriggerCondition::AtTick(_)
            | TriggerCondition::EnemyKillCount(_)
            | TriggerCondition::AllEnemiesDead
            | TriggerCondition::WaveEliminated(_)
            | TriggerCondition::HeroHpBelow { .. }
            | TriggerCondition::HazardLevel { .. }
            | TriggerCondition::Periodic { .. }
            | TriggerCondition::AfterTrigger { .. }
            | TriggerCondition::UnitsAt { .. }
            | TriggerCondition::UnitsAlive { .. }
            | TriggerCondition::Selected(_)
            | TriggerCondition::OrderedInWords
            | TriggerCondition::BuildingAt(_)
            | TriggerCondition::BuildingHpBelow { .. }
            | TriggerCondition::WaveAt { .. }
            | TriggerCondition::WaveHpBelow { .. }
            | TriggerCondition::Built { .. }
            | TriggerCondition::Has { .. }
            | TriggerCondition::Working(_)
            | TriggerCondition::Tired(_)
    )
}

struct Eval<'a> {
    store: &'a dyn ScriptStore,
    hero: Option<(HeroId, GridPos)>,
    seen: &'a HashMap<String, u32>,
    hour: Option<f32>,
    fired_rules: &'a HashSet<String>,
    seed: u64,
    rolls: u64,
}

impl Eval<'_> {
    fn eval(&mut self, c: &TriggerCondition) -> bool {
        match c {
            TriggerCondition::Always => true,
            TriggerCondition::Not(inner) => !self.eval(inner),
            TriggerCondition::All(cs) => cs.iter().all(|c| self.eval(c)),
            TriggerCondition::Any(cs) => cs.iter().any(|c| self.eval(c)),
            TriggerCondition::FlagSet(f) => self.store.flag(f),
            TriggerCondition::PersistentFlag(f) => self.store.persistent_flag(f),
            TriggerCondition::Counter { name, op, value } => {
                op.compare(self.store.counter(name), *value)
            }
            TriggerCondition::PersistentCounter { name, op, value } => {
                op.compare(self.store.persistent_counter(name), *value)
            }
            TriggerCondition::TimesSeen { id, op, value } => {
                op.compare(self.seen.get(id).copied().unwrap_or(0) as i64, *value)
            }
            TriggerCondition::HourBetween { from, to } => self
                .hour
                .is_some_and(|h| hour_in_range(h, *from, *to)),
            TriggerCondition::Chance(p) => {
                let n = self.rolls;
                self.rolls += 1;
                chance_roll(self.seed, n, *p)
            }
            TriggerCondition::TriggerFired(id) => {
                self.fired_rules.contains(id) || self.store.trigger_fired(id)
            }
            TriggerCondition::HeroAtPos {
                hero,
                position,
                radius,
            } => self.hero.is_some_and(|(h, p)| {
                h == *hero
                    && (p.x - position.x).abs() <= *radius
                    && (p.y - position.y).abs() <= *radius
            }),
            TriggerCondition::AtTick(_)
            | TriggerCondition::EnemyKillCount(_)
            | TriggerCondition::AllEnemiesDead
            | TriggerCondition::WaveEliminated(_)
            | TriggerCondition::HeroHpBelow { .. }
            | TriggerCondition::HazardLevel { .. }
            | TriggerCondition::Periodic { .. }
            | TriggerCondition::AfterTrigger { .. }
            | TriggerCondition::UnitsAt { .. }
            | TriggerCondition::UnitsAlive { .. }
            | TriggerCondition::Selected(_)
            | TriggerCondition::OrderedInWords
            | TriggerCondition::BuildingAt(_)
            | TriggerCondition::BuildingHpBelow { .. }
            | TriggerCondition::WaveAt { .. }
            | TriggerCondition::WaveHpBelow { .. }
            | TriggerCondition::Built { .. }
            | TriggerCondition::Has { .. }
            | TriggerCondition::Working(_)
            | TriggerCondition::Tired(_) => false,
        }
    }
}

// ---------------------------------------------------------------------------
// Runtime
// ---------------------------------------------------------------------------

/// What the client must show or do. Drain with [`ExploreRuntime::take_outputs`].
#[derive(Debug, Clone, PartialEq)]
pub enum ExploreOutput {
    /// A line over someone's head. `who` is an NPC id, or `None` for the hero.
    Say {
        who: Option<String>,
        speaker: String,
        text: String,
    },
    /// Start the dialogue box; report [`ExploreRuntime::dialogue_closed`].
    Dialogue(Vec<DialogueLine>),
    /// Start the dialogue box with mission dialogue lines by index.
    MissionDialogue(Vec<usize>),
    /// Show a choice; report [`ExploreRuntime::choose`].
    Choice {
        id: String,
        prompt: String,
        options: Vec<String>,
    },
    /// Show a progress bar for `seconds`.
    Busy { seconds: f32, label: String },
    /// Walk an NPC; report [`ExploreRuntime::npc_arrived`].
    MoveNpc { npc: String, via: Vec<GridPos>, to: GridPos },
    /// Walk the hero and an NPC together while the lines of the stretches go by;
    /// report [`ExploreRuntime::walk_says`] and [`ExploreRuntime::walk_over`].
    WalkTogether {
        with: String,
        side: Side,
        from: GridPos,
        zoom: Option<f32>,
        way: Vec<Stretch>,
    },
    /// An NPC stands, sits or lies somewhere else at once.
    Place { npc: String, at: GridPos, look: Option<String>, right: bool },
    /// Walk the hero; report [`ExploreRuntime::hero_arrived`].
    MoveHero { to: GridPos },
    CameraFocus(FocusTarget),
    Sound(String),
    Zoom(f32),
    Fade { to: f32, seconds: f32 },
    Card {
        text: String,
        seconds: f32,
        /// Picture behind the text, a path under `assets/`.
        image: Option<String>,
        low: bool,
    },
    EndMission {
        result: MissionOutcome,
        reason: String,
    },
    /// An RTS effect the client hands to the sim: SpawnWave,
    /// CompleteObjective, ToggleMutator, SetTerrain, AreaDamage.
    Sim(TriggerAction),
}

/// What a running script waits for.
#[derive(Debug, Clone, PartialEq)]
pub enum Wait {
    Time { left: f32, busy: bool },
    /// A picture to look at, which a press ends after [`SHORTEST_LOOK`].
    Look { left: f32, seen: f32 },
    Dialogue,
    Choice { id: String, options: Vec<ChoiceOption> },
    Npc(String),
    Hero,
    /// Two people walk together. The first `said` of its stretches have begun.
    Walk { way: Vec<Stretch>, said: usize },
}

#[derive(Debug, Clone)]
struct Frame {
    actions: Arc<[TriggerAction]>,
    pc: usize,
}

#[derive(Debug, Clone, Default)]
struct Running {
    frames: Vec<Frame>,
    wait: Option<Wait>,
}

/// Something the hero can interact with right now.
#[derive(Debug, Clone, PartialEq)]
pub struct Focus {
    pub kind: FocusKind,
    pub id: String,
    pub prompt: String,
    pub style: PromptStyle,
    pub pos: GridPos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusKind {
    Interactable,
    Npc,
}

/// Per-frame facts the runtime needs from the world.
pub struct Ctx<'a> {
    pub store: &'a mut dyn ScriptStore,
    /// Hero grid position, if the hero exists.
    pub hero_pos: Option<GridPos>,
    /// Current NPC tiles by id.
    pub npc_pos: &'a HashMap<String, GridPos>,
}

/// What `Hide` and `Show` call the hero.
const HERO: &str = "hero";
/// However somebody presses, a picture stays this long: with the black between
/// two of them a screen must not flash more than three times a second.
const SHORTEST_LOOK: f32 = 0.33;

/// Most scripts nest only a few levels; this stops a cutscene that plays itself.
const MAX_FRAMES: usize = 32;
/// Effects run per tick before the runtime yields, so a script that never
/// waits cannot hang the game.
const MAX_STEPS_PER_TICK: usize = 1000;

/// The explore scene interpreter.
#[derive(Debug, Clone)]
pub struct ExploreRuntime {
    scene: Arc<ExploreScene>,
    /// Times each interactable / NPC has been used.
    pub seen: HashMap<String, u32>,
    /// Hide/Show overrides by id.
    visibility: HashMap<String, bool>,
    pub hour: f32,
    pub day: u32,
    fired_rules: HashSet<String>,
    rule_was_true: HashMap<String, bool>,
    queue: VecDeque<Vec<TriggerAction>>,
    running: Option<Running>,
    rolls: u64,
    outputs: Vec<ExploreOutput>,
    ended: bool,
    errors: Vec<String>,
}

impl ExploreRuntime {
    pub fn new(scene: ExploreScene) -> Self {
        Self::from_arc(Arc::new(scene))
    }

    pub fn from_arc(scene: Arc<ExploreScene>) -> Self {
        let (hour, day) = scene
            .clock
            .as_ref()
            .map(|c| (c.start_hour, c.start_day))
            .unwrap_or((12.0, 1));
        Self {
            scene,
            seen: HashMap::new(),
            visibility: HashMap::new(),
            hour,
            day,
            fired_rules: HashSet::new(),
            rule_was_true: HashMap::new(),
            queue: VecDeque::new(),
            running: None,
            rolls: 0,
            outputs: Vec::new(),
            ended: false,
            errors: Vec::new(),
        }
    }

    /// A runtime with no scene, for running RTS trigger effects.
    pub fn bare() -> Self {
        Self::new(ExploreScene {
            hero: HeroId::Kelpie,
            walk_speed: default_walk_speed(),
            camera_follow: false,
            camera_zoom: None,
            fog_of_war: false,
            portrait: None,
            clock: None,
            hud: None,
            hud_lines: Vec::new(),
            speakers: HashMap::new(),
            placeholder_portraits: Vec::new(),
            interact_radius: default_radius(),
            interactables: Vec::new(),
            npcs: Vec::new(),
            decor: Vec::new(),
            cutscenes: Vec::new(),
            rules: Vec::new(),
            doors: Vec::new(),
            only: None,
            seed: 0,
            places: Vec::new(),
        })
    }

    pub fn scene(&self) -> &ExploreScene {
        &self.scene
    }

    /// True while a script runs: the player cannot walk or interact.
    pub fn is_busy(&self) -> bool {
        self.running.is_some() || !self.queue.is_empty()
    }

    /// The current wait, if a script is paused.
    pub fn wait(&self) -> Option<&Wait> {
        self.running.as_ref().and_then(|r| r.wait.as_ref())
    }

    /// The `(seconds left, label)` of a running `Busy`.
    pub fn busy_left(&self) -> Option<f32> {
        match self.wait() {
            Some(Wait::Time { left, busy: true }) => Some(*left),
            _ => None,
        }
    }

    /// Whether `EndMission` ran.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Script problems found while running (unknown cutscene ids and such).
    pub fn take_errors(&mut self) -> Vec<String> {
        std::mem::take(&mut self.errors)
    }

    pub fn take_outputs(&mut self) -> Vec<ExploreOutput> {
        std::mem::take(&mut self.outputs)
    }

    /// Whether the hero is shown: `Hide("hero")` while a picture stands for him.
    pub fn hero_shown(&self) -> bool {
        self.visibility.get(HERO).copied().unwrap_or(true)
    }

    /// Whether an interactable or NPC is shown.
    pub fn is_visible(&self, id: &str, store: &dyn ScriptStore, hero: Option<GridPos>) -> bool {
        let scene = Arc::clone(&self.scene);
        let (hidden, present) = if let Some(i) = scene.interactables.iter().find(|i| i.id == id) {
            (i.hidden, i.present.as_ref())
        } else if let Some(n) = scene.npcs.iter().find(|n| n.id == id) {
            (n.hidden, n.present.as_ref())
        } else {
            return false;
        };
        if !self.visibility.get(id).copied().unwrap_or(!hidden) {
            return false;
        }
        present.is_none_or(|c| self.preview(c, store, hero))
    }

    /// The picture a prop shows now, if it has one.
    pub fn prop_sprite(&self, id: &str, store: &dyn ScriptStore) -> Option<&str> {
        let it = self.scene.interactables.iter().find(|i| i.id == id)?;
        let look = it.looks.iter().find(|l| self.preview(&l.when, store, None));
        look.map(|l| l.sprite.as_str()).or(it.sprite.as_deref())
    }

    /// Whether a decor prop is shown.
    pub fn decor_visible(&self, index: usize, store: &dyn ScriptStore) -> bool {
        self.scene
            .decor
            .get(index)
            .is_some_and(|d| d.present.as_ref().is_none_or(|c| self.preview(c, store, None)))
    }

    /// Whether a door is shut, by its place in the scene's list.
    pub fn door_shut(&self, index: usize, store: &dyn ScriptStore) -> bool {
        self.scene.doors.get(index).is_some_and(|d| self.preview(&d.shut, store, None))
    }

    /// Only a few things can be used now.
    pub fn only_few(&self, store: &dyn ScriptStore) -> bool {
        self.scene.only.as_ref().is_some_and(|o| self.preview(&o.when, store, None))
    }

    /// The hero says why this cannot be used now, if it cannot.
    pub fn refuses(&mut self, id: &str, store: &dyn ScriptStore) -> bool {
        let scene = Arc::clone(&self.scene);
        let refused = scene.only.as_ref().filter(|o| !o.ids.iter().any(|i| i == id));
        let Some(only) = refused.filter(|_| self.only_few(store)) else { return false };
        self.outputs.push(ExploreOutput::Say {
            who: None,
            speaker: hero_name(scene.hero).to_string(),
            text: only.otherwise.clone(),
        });
        true
    }

    /// Evaluate a condition without consuming `Chance` rolls.
    pub fn preview(&self, c: &TriggerCondition, store: &dyn ScriptStore, hero: Option<GridPos>) -> bool {
        let mut e = self.evaluator(store, hero);
        e.eval(c)
    }

    fn evaluator<'a>(&'a self, store: &'a dyn ScriptStore, hero: Option<GridPos>) -> Eval<'a> {
        Eval {
            store,
            hero: hero.map(|p| (self.scene.hero, p)),
            seen: &self.seen,
            hour: self.scene.clock.as_ref().map(|_| self.hour),
            fired_rules: &self.fired_rules,
            seed: self.scene.seed,
            rolls: self.rolls,
        }
    }

    /// Evaluate and keep the `Chance` rolls used.
    fn eval_commit(&mut self, c: &TriggerCondition, store: &dyn ScriptStore, hero: Option<GridPos>) -> bool {
        let (result, rolls) = {
            let mut e = self.evaluator(store, hero);
            let r = e.eval(c);
            (r, e.rolls)
        };
        self.rolls = rolls;
        result
    }

    fn first_response<'r>(
        &self,
        responses: &'r [Response],
        store: &dyn ScriptStore,
        hero: Option<GridPos>,
    ) -> Option<(usize, &'r Response)> {
        // Previews share one roll sequence so the shown prompt matches what F runs.
        let mut e = self.evaluator(store, hero);
        responses
            .iter()
            .enumerate()
            .find(|(_, r)| r.when.as_ref().is_none_or(|c| e.eval(c)))
    }

    /// The interactable or NPC that F would use: nearest within its radius,
    /// ties to higher `priority`, then to declaration order (interactables
    /// before NPCs).
    pub fn focus(&self, store: &dyn ScriptStore, hero: GridPos, npc_pos: &HashMap<String, GridPos>) -> Option<Focus> {
        self.best_focus(store, hero, npc_pos, None)
    }

    /// The focus F would have on `id` if it were the only thing near: `id`
    /// when the hero is within its radius and it responds now, even while
    /// something nearer or higher priority holds the focus.
    pub fn focus_on(
        &self,
        id: &str,
        store: &dyn ScriptStore,
        hero: GridPos,
        npc_pos: &HashMap<String, GridPos>,
    ) -> Option<Focus> {
        self.best_focus(store, hero, npc_pos, Some(id))
    }

    fn best_focus(
        &self,
        store: &dyn ScriptStore,
        hero: GridPos,
        npc_pos: &HashMap<String, GridPos>,
        only: Option<&str>,
    ) -> Option<Focus> {
        let scene = &self.scene;
        let few = scene.only.as_ref().filter(|o| self.preview(&o.when, store, Some(hero)));
        let wanted = |id: &str| {
            only.is_none_or(|o| o == id) && few.is_none_or(|few| few.ids.iter().any(|i| i == id))
        };
        let mut best: Option<(i32, i32, usize, Focus)> = None;
        let mut consider = |dist: i32, priority: i32, order: usize, focus: Focus| {
            let better = match &best {
                None => true,
                Some((bd, bp, bo, _)) => (dist, -priority, order) < (*bd, -*bp, *bo),
            };
            if better {
                best = Some((dist, priority, order, focus));
            }
        };
        for (i, it) in scene.interactables.iter().enumerate() {
            let dist = chebyshev(hero, it.pos);
            if !wanted(&it.id) || dist > it.radius(scene) || !self.is_visible(&it.id, store, Some(hero)) {
                continue;
            }
            let Some((_, r)) = self.first_response(&it.responses, store, Some(hero)) else {
                continue;
            };
            consider(
                dist,
                it.priority,
                i,
                Focus {
                    kind: FocusKind::Interactable,
                    id: it.id.clone(),
                    prompt: r.prompt.clone().unwrap_or_else(|| it.prompt.clone()),
                    style: r.style.unwrap_or(it.style),
                    pos: it.pos,
                },
            );
        }
        for (i, npc) in scene.npcs.iter().enumerate() {
            let pos = npc_pos.get(&npc.id).copied().unwrap_or(npc.home);
            let dist = chebyshev(hero, pos);
            if !wanted(&npc.id) || dist > npc.radius(scene) || !self.is_visible(&npc.id, store, Some(hero)) {
                continue;
            }
            let Some((_, r)) = self.first_response(&npc.talk, store, Some(hero)) else {
                continue;
            };
            consider(
                dist,
                npc.priority,
                scene.interactables.len() + i,
                Focus {
                    kind: FocusKind::Npc,
                    id: npc.id.clone(),
                    prompt: r.prompt.clone().unwrap_or_else(|| npc.prompt_text()),
                    style: r.style.unwrap_or(PromptStyle::Normal),
                    pos,
                },
            );
        }
        best.map(|(_, _, _, f)| f)
    }

    /// Press F at an interactable or NPC. Runs its first matching response.
    /// Ignored while a script runs. Returns whether a response ran.
    pub fn interact(&mut self, id: &str, ctx: &mut Ctx) -> bool {
        if self.is_busy() || self.ended {
            return false;
        }
        let scene = Arc::clone(&self.scene);
        let responses: &[Response] = if let Some(i) = scene.interactables.iter().find(|i| i.id == id) {
            &i.responses
        } else if let Some(n) = scene.npcs.iter().find(|n| n.id == id) {
            &n.talk
        } else {
            return false;
        };
        let mut chosen = None;
        for r in responses {
            let ok = match &r.when {
                None => true,
                Some(c) => self.eval_commit(c, &*ctx.store, ctx.hero_pos),
            };
            if ok {
                chosen = Some(r);
                break;
            }
        }
        let Some(response) = chosen else {
            return false;
        };
        if response.effects.is_empty() {
            return false;
        }
        *self.seen.entry(id.to_string()).or_insert(0) += 1;
        self.queue.push_back(response.effects.clone());
        self.run(ctx);
        true
    }

    /// Queue an effect list to run after whatever is running.
    pub fn run_script(&mut self, effects: Vec<TriggerAction>, ctx: &mut Ctx) {
        if effects.is_empty() {
            return;
        }
        self.queue.push_back(effects);
        self.run(ctx);
    }

    /// Start a cutscene by id.
    pub fn play_cutscene(&mut self, id: &str, ctx: &mut Ctx) {
        self.run_script(vec![TriggerAction::PlayCutscene(id.to_string())], ctx);
    }

    /// The dialogue box closed.
    pub fn dialogue_closed(&mut self, ctx: &mut Ctx) {
        self.release(|w| matches!(w, Wait::Dialogue), ctx);
    }

    pub fn npc_arrived(&mut self, npc: &str, ctx: &mut Ctx) {
        self.release(|w| matches!(w, Wait::Npc(n) if n == npc), ctx);
    }

    pub fn hero_arrived(&mut self, ctx: &mut Ctx) {
        self.release(|w| matches!(w, Wait::Hero), ctx);
    }

    /// The line of this stretch of a walk has begun: what is to happen
    /// meanwhile does, there and on the stretches before it.
    pub fn walk_says(&mut self, stretch: usize, ctx: &mut Ctx) {
        let begun = match self.running.as_mut().and_then(|r| r.wait.as_mut()) {
            Some(Wait::Walk { way, said }) if *said <= stretch => {
                let from = std::mem::replace(said, way.len().min(stretch + 1));
                way[from..*said].iter().flat_map(|s| s.meanwhile.clone()).collect()
            }
            _ => Vec::new(),
        };
        for action in &begun {
            self.step(action, ctx);
        }
    }

    /// Both are where the way ends, or the player did not want to see it.
    /// Nothing that was to happen on the way is left out.
    pub fn walk_over(&mut self, ctx: &mut Ctx) {
        self.walk_says(usize::MAX - 1, ctx);
        self.release(|w| matches!(w, Wait::Walk { .. }), ctx);
    }

    /// The player picked option `index` of the open choice.
    pub fn choose(&mut self, index: usize, ctx: &mut Ctx) -> bool {
        let Some(Wait::Choice { id, options }) = self.wait().cloned() else {
            return false;
        };
        let Some(option) = options.get(index) else {
            return false;
        };
        record_choice(ctx.store, &id, &option.id);
        if let Some(r) = self.running.as_mut() {
            r.wait = None;
            if !option.effects.is_empty() && r.frames.len() < MAX_FRAMES {
                r.frames.push(Frame {
                    actions: option.effects.clone().into(),
                    pc: 0,
                });
            }
        }
        self.run(ctx);
        true
    }

    fn release(&mut self, matches: impl Fn(&Wait) -> bool, ctx: &mut Ctx) {
        if let Some(r) = self.running.as_mut()
            && r.wait.as_ref().is_some_and(matches)
        {
            r.wait = None;
            self.run(ctx);
        }
    }

    /// Advance timers, check rules, run scripts.
    pub fn tick(&mut self, dt: f32, ctx: &mut Ctx) {
        if self.ended {
            return;
        }
        if let Some(r) = self.running.as_mut() {
            let over = match r.wait.as_mut() {
                Some(Wait::Time { left, .. }) => {
                    *left -= dt;
                    *left <= 0.0
                }
                Some(Wait::Look { left, seen }) => {
                    *left -= dt;
                    *seen += dt;
                    *left <= 0.0
                }
                _ => false,
            };
            if over {
                r.wait = None;
            }
        }
        self.check_rules(ctx);
        self.run(ctx);
    }

    fn check_rules(&mut self, ctx: &mut Ctx) {
        let scene = Arc::clone(&self.scene);
        for rule in &scene.rules {
            if rule.once && self.fired_rules.contains(&rule.id) {
                continue;
            }
            let now = self.eval_commit(&rule.when, &*ctx.store, ctx.hero_pos);
            let was = self.rule_was_true.insert(rule.id.clone(), now).unwrap_or(false);
            if now && (rule.once || !was) {
                self.fired_rules.insert(rule.id.clone());
                self.queue.push_back(rule.effects.clone());
            }
        }
    }

    fn run(&mut self, ctx: &mut Ctx) {
        let mut steps = 0;
        loop {
            if self.ended {
                self.running = None;
                self.queue.clear();
                return;
            }
            if self.running.is_none() {
                let Some(next) = self.queue.pop_front() else {
                    return;
                };
                self.running = Some(Running {
                    frames: vec![Frame {
                        actions: next.into(),
                        pc: 0,
                    }],
                    wait: None,
                });
            }
            let running = self.running.as_mut().expect("set above");
            if running.wait.is_some() {
                return;
            }
            let Some(frame) = running.frames.last_mut() else {
                self.running = None;
                continue;
            };
            if frame.pc >= frame.actions.len() {
                running.frames.pop();
                if running.frames.is_empty() {
                    self.running = None;
                }
                continue;
            }
            let action = frame.actions[frame.pc].clone();
            frame.pc += 1;
            steps += 1;
            if steps > MAX_STEPS_PER_TICK {
                self.errors
                    .push("script ran over 1000 effects without waiting; stopped".into());
                self.running = None;
                return;
            }
            self.step(&action, ctx);
        }
    }

    /// Somebody has seen enough of a card: the script waits no longer than this.
    pub fn hurry(&mut self, seconds: f32) {
        if let Some(Wait::Time { left, busy: false }) = self.running.as_mut().and_then(|r| r.wait.as_mut()) {
            *left = left.min(seconds);
        }
    }

    /// Somebody has seen enough of a picture (`Look`).
    pub fn seen_enough(&mut self) {
        if let Some(Wait::Look { left, seen }) = self.running.as_mut().and_then(|r| r.wait.as_mut()) {
            *left = left.min((SHORTEST_LOOK - *seen).max(0.0));
        }
    }

    fn set_wait(&mut self, wait: Wait) {
        if let Some(r) = self.running.as_mut() {
            r.wait = Some(wait);
        }
    }

    fn push_frame(&mut self, actions: Vec<TriggerAction>) {
        if actions.is_empty() {
            return;
        }
        if let Some(r) = self.running.as_mut() {
            if r.frames.len() >= MAX_FRAMES {
                self.errors.push("scripts nested deeper than 32; stopped".into());
                r.frames.clear();
                return;
            }
            r.frames.push(Frame {
                actions: actions.into(),
                pc: 0,
            });
        }
    }

    /// Fill empty portraits from the speakers table and NPC portraits.
    pub fn resolve_portraits(&self, lines: &[DialogueLine]) -> Vec<DialogueLine> {
        lines
            .iter()
            .map(|l| {
                let mut l = l.clone();
                if l.portrait.is_empty() {
                    if let Some(p) = self.portrait_for(&l.speaker) {
                        l.portrait = p;
                    }
                }
                l
            })
            .collect()
    }

    fn portrait_for(&self, speaker: &str) -> Option<String> {
        self.scene.speakers.get(speaker).cloned().or_else(|| {
            self.scene
                .npcs
                .iter()
                .find(|n| n.name == speaker && !n.portrait.is_empty())
                .map(|n| n.portrait.clone())
        })
    }

    fn step(&mut self, action: &TriggerAction, ctx: &mut Ctx) {
        if apply_store_effect(action, ctx.store) {
            return;
        }
        match action {
            TriggerAction::Say(text) => self.outputs.push(ExploreOutput::Say {
                who: None,
                speaker: hero_name(self.scene.hero).to_string(),
                text: text.clone(),
            }),
            TriggerAction::SayAs { who, text } => {
                let speaker = self
                    .scene
                    .npcs
                    .iter()
                    .find(|n| &n.id == who)
                    .map(|n| n.name.clone())
                    .unwrap_or_else(|| who.clone());
                self.outputs.push(ExploreOutput::Say {
                    who: Some(who.clone()),
                    speaker,
                    text: text.clone(),
                });
            }
            TriggerAction::Dialogue(lines) => {
                if !lines.is_empty() {
                    self.outputs
                        .push(ExploreOutput::Dialogue(self.resolve_portraits(lines)));
                    self.set_wait(Wait::Dialogue);
                }
            }
            TriggerAction::Talk(_)
            | TriggerAction::Shout(_)
            | TriggerAction::Scene(_)
            | TriggerAction::Burst(_) => {
                let indices = action.lines();
                if !indices.is_empty() {
                    self.outputs
                        .push(ExploreOutput::MissionDialogue(indices.to_vec()));
                    self.set_wait(Wait::Dialogue);
                }
            }
            TriggerAction::Choice {
                id,
                prompt,
                options,
                ..
            } => {
                if options.is_empty() {
                    return;
                }
                self.outputs.push(ExploreOutput::Choice {
                    id: id.clone(),
                    prompt: prompt.clone(),
                    options: options.iter().map(|o| o.label.clone()).collect(),
                });
                self.set_wait(Wait::Choice {
                    id: id.clone(),
                    options: options.clone(),
                });
            }
            TriggerAction::AdvanceClock(hours) => {
                let total = self.hour + hours;
                let days = (total / 24.0).floor();
                self.hour = total - days * 24.0;
                self.day = (self.day as i64 + days as i64).max(1) as u32;
            }
            TriggerAction::Busy { seconds, label } => {
                self.outputs.push(ExploreOutput::Busy {
                    seconds: *seconds,
                    label: label.clone(),
                });
                self.set_wait(Wait::Time {
                    left: *seconds,
                    busy: true,
                });
            }
            TriggerAction::Wait(seconds) => self.set_wait(Wait::Time {
                left: *seconds,
                busy: false,
            }),
            TriggerAction::Sound(name) => self.outputs.push(ExploreOutput::Sound(name.clone())),
            TriggerAction::Zoom(part) => self.outputs.push(ExploreOutput::Zoom(*part)),
            TriggerAction::Look(seconds) => self.set_wait(Wait::Look { left: *seconds, seen: 0.0 }),
            TriggerAction::PlayCutscene(id) => {
                match self.scene.cutscenes.iter().find(|c| &c.id == id) {
                    Some(c) => {
                        let steps = c.steps.clone();
                        self.push_frame(steps);
                    }
                    None => self.errors.push(format!("unknown cutscene '{id}'")),
                }
            }
            TriggerAction::CaveIn { .. }
            | TriggerAction::Flood { .. }
            | TriggerAction::ChangeSide { .. }
            | TriggerAction::Channel { .. }
            | TriggerAction::GrowHero { .. }
            | TriggerAction::BowOut { .. }
            | TriggerAction::EndCard(_)
            | TriggerAction::LastOrder
            | TriggerAction::RememberBase(_) => {
                self.errors.push(format!("{action:?} works in mission triggers only"));
            }
            TriggerAction::SendWave { .. } => {
                self.errors.push("SendWave works in mission triggers only".into());
            }
            TriggerAction::Perches { .. }
            | TriggerAction::Glitter(_)
            | TriggerAction::DazeWave { .. }
            | TriggerAction::GrowWave { .. }
            | TriggerAction::Load { .. } => {
                self.errors.push(format!("{action:?} works in mission triggers only"));
            }
            TriggerAction::Hide(id) => {
                self.visibility.insert(id.clone(), false);
            }
            TriggerAction::Show(id) => {
                self.visibility.insert(id.clone(), true);
            }
            TriggerAction::WalkTogether { with, side, from, zoom, way } => {
                if way.is_empty() {
                    return;
                }
                self.outputs.push(ExploreOutput::WalkTogether {
                    with: with.clone(),
                    side: *side,
                    from: *from,
                    zoom: *zoom,
                    way: way.clone(),
                });
                self.set_wait(Wait::Walk { way: way.clone(), said: 0 });
                self.walk_says(0, ctx);
            }
            TriggerAction::MoveNpc { npc, via, to, wait } => {
                self.outputs.push(ExploreOutput::MoveNpc {
                    npc: npc.clone(),
                    via: via.clone(),
                    to: *to,
                });
                if *wait && ctx.npc_pos.get(npc) != Some(to) {
                    self.set_wait(Wait::Npc(npc.clone()));
                }
            }
            TriggerAction::Place { npc, at, look, right } => {
                self.visibility.insert(npc.clone(), true);
                self.outputs.push(ExploreOutput::Place {
                    npc: npc.clone(),
                    at: *at,
                    look: look.clone(),
                    right: *right,
                });
            }
            TriggerAction::MoveHero { to, wait } => {
                self.outputs.push(ExploreOutput::MoveHero { to: *to });
                if *wait && ctx.hero_pos != Some(*to) {
                    self.set_wait(Wait::Hero);
                }
            }
            TriggerAction::CameraFocus(t) => self.outputs.push(ExploreOutput::CameraFocus(t.clone())),
            TriggerAction::PanCamera(p) => self
                .outputs
                .push(ExploreOutput::CameraFocus(FocusTarget::Pos(*p))),
            TriggerAction::Fade { to, seconds } => self.outputs.push(ExploreOutput::Fade {
                to: *to,
                seconds: *seconds,
            }),
            TriggerAction::Card { text, seconds, image, low } => {
                self.outputs.push(ExploreOutput::Card {
                    text: text.clone(),
                    seconds: *seconds,
                    image: image.clone(),
                    low: *low,
                });
                self.set_wait(Wait::Time {
                    left: *seconds,
                    busy: false,
                });
            }
            TriggerAction::EndMission { result, reason } => {
                self.outputs.push(ExploreOutput::EndMission {
                    result: *result,
                    reason: reason.clone(),
                });
                self.ended = true;
            }
            TriggerAction::If {
                when,
                then,
                otherwise,
            } => {
                let branch = if self.eval_commit(when, &*ctx.store, ctx.hero_pos) {
                    then.clone()
                } else {
                    otherwise.clone()
                };
                self.push_frame(branch);
            }
            TriggerAction::SpawnWave(_)
            | TriggerAction::CompleteObjective(_)
            | TriggerAction::ToggleMutator { .. }
            | TriggerAction::SetTerrain { .. }
            | TriggerAction::AreaDamage { .. } => self.outputs.push(ExploreOutput::Sim(action.clone())),
            // Store effects were handled above.
            TriggerAction::SetFlag(_)
            | TriggerAction::SetPersistentFlag(_)
            | TriggerAction::ClearFlag(_)
            | TriggerAction::ClearPersistentFlag(_)
            | TriggerAction::AddCounter(..)
            | TriggerAction::SetCounter(..)
            | TriggerAction::AddPersistentCounter(..)
            | TriggerAction::SetPersistentCounter(..) => {}
        }
    }

    /// Render the HUD template and any active HUD lines.
    pub fn hud_text(&self, store: &dyn ScriptStore) -> Option<String> {
        let template = self.scene.hud.as_ref()?;
        let mut out = render_template(template, store, self.hour, self.day);
        for line in self.scene.hud_lines.iter().filter(|l| l.at.is_none()) {
            if self.preview(&line.when, store, None) {
                out.push('\n');
                out.push_str(&render_template(&line.text, store, self.hour, self.day));
            }
        }
        Some(out)
    }

    /// What to do next and where: the first line with a place whose condition
    /// holds.
    pub fn goal(&self, store: &dyn ScriptStore) -> Option<(String, GridPos)> {
        let line = self.goal_line(store)?;
        Some((render_template(&line.text, store, self.hour, self.day), line.at?))
    }

    /// Whether the goal can wait ([`HudLine::no_hurry`]).
    pub fn no_hurry(&self, store: &dyn ScriptStore) -> bool {
        self.goal_line(store).is_some_and(|l| l.no_hurry)
    }

    fn goal_line(&self, store: &dyn ScriptStore) -> Option<&HudLine> {
        self.scene.hud_lines.iter().find(|l| l.at.is_some() && self.preview(&l.when, store, None))
    }
}

/// Whether `cond` could hold at `hour`, judging only its clock parts:
/// anything that is not about the hour might hold.
fn may_hold_at_hour(cond: &TriggerCondition, hour: f32) -> bool {
    match cond {
        TriggerCondition::HourBetween { from, to } => hour_in_range(hour, *from, *to),
        TriggerCondition::All(cs) => cs.iter().all(|c| may_hold_at_hour(c, hour)),
        TriggerCondition::Any(cs) => cs.iter().any(|c| may_hold_at_hour(c, hour)),
        TriggerCondition::Not(c) => match c.as_ref() {
            TriggerCondition::HourBetween { from, to } => !hour_in_range(hour, *from, *to),
            _ => true,
        },
        _ => true,
    }
}

/// Whether two `present` conditions might both hold at some minute of the day.
fn may_share_an_hour(a: Option<&TriggerCondition>, b: Option<&TriggerCondition>) -> bool {
    (0..24 * 60).any(|m| {
        let hour = m as f32 / 60.0;
        a.is_none_or(|c| may_hold_at_hour(c, hour)) && b.is_none_or(|c| may_hold_at_hour(c, hour))
    })
}

fn chebyshev(a: GridPos, b: GridPos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

/// `HH:MM` for an hour value.
pub fn format_clock(hour: f32) -> String {
    let h = hour.rem_euclid(24.0);
    let whole = h.floor() as u32;
    let minutes = ((h - h.floor()) * 60.0).round() as u32;
    let (whole, minutes) = if minutes == 60 { ((whole + 1) % 24, 0) } else { (whole, minutes) };
    format!("{whole:02}:{minutes:02}")
}

/// Fill `{counter:NAME}`, `{pcounter:NAME}`, `{day}` and `{time}`.
pub fn render_template(template: &str, store: &dyn ScriptStore, hour: f32, day: u32) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let key = &rest[start + 1..start + end];
        let value = if let Some(name) = key.strip_prefix("counter:") {
            store.counter(name).to_string()
        } else if let Some(name) = key.strip_prefix("pcounter:") {
            store.persistent_counter(name).to_string()
        } else if key == "day" {
            day.to_string()
        } else if key == "time" {
            format_clock(hour)
        } else {
            format!("{{{key}}}")
        };
        out.push_str(&value);
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

/// Screen tint `(r, g, b, a)` for an hour: pale gold in the morning, clear
/// around noon, orange towards evening, blue at night. Every hour that is four
/// after another looks different from it.
pub fn day_night_tint(hour: f32) -> (f32, f32, f32, f32) {
    const SKY: [(f32, [f32; 4]); 11] = [
        (0.0, [0.04, 0.05, 0.20, 0.38]),
        (4.0, [0.08, 0.07, 0.24, 0.30]),
        (6.0, [0.35, 0.22, 0.20, 0.16]),
        (8.0, [0.60, 0.42, 0.16, 0.08]),
        (10.0, [0.9, 0.8, 0.6, 0.0]),
        (14.0, [0.9, 0.6, 0.3, 0.0]),
        (16.0, [0.55, 0.24, 0.05, 0.12]),
        (18.0, [0.50, 0.20, 0.06, 0.20]),
        (20.0, [0.24, 0.10, 0.18, 0.28]),
        (22.0, [0.05, 0.05, 0.20, 0.34]),
        (24.0, [0.04, 0.05, 0.20, 0.38]),
    ];
    let hour = hour.rem_euclid(24.0);
    let next = SKY.iter().position(|(h, _)| *h > hour).unwrap_or(SKY.len() - 1);
    let ((h0, from), (h1, to)) = (SKY[next - 1], SKY[next]);
    let part = (hour - h0) / (h1 - h0);
    let mix = |i: usize| from[i] + (to[i] - from[i]) * part;
    (mix(0), mix(1), mix(2), mix(3))
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Build the map of an inline mission.
pub fn inline_map(mission: &MissionDefinition) -> Option<GameMap> {
    let MissionMap::Inline {
        width,
        height,
        tiles,
        elevation,
    } = &mission.map
    else {
        return None;
    };
    let mut map = GameMap::new(*width, *height);
    for (i, (terrain, elev)) in tiles.iter().zip(elevation.iter()).enumerate() {
        let pos = GridPos::new((i as u32 % width) as i32, (i as u32 / width) as i32);
        if let Some(tile) = map.get_mut(pos) {
            tile.terrain = *terrain;
            tile.elevation = *elev;
        }
    }
    Some(map)
}

/// Tiles reachable from `start` with the sim's 8-way moves.
pub fn reachable_tiles(map: &GameMap, start: GridPos) -> HashSet<GridPos> {
    let mut seen = HashSet::new();
    if !map.is_passable(start) {
        return seen;
    }
    let mut queue = VecDeque::from([start]);
    seen.insert(start);
    while let Some(p) = queue.pop_front() {
        for n in map.neighbors(p) {
            if map.can_move_between(p, n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    seen
}

/// Check a scene against its mission and map. `asset_exists` takes a path
/// under `assets/` ("portraits/x.png", "sprites/dream/tv_set.png").
pub fn validate_scene(
    scene: &ExploreScene,
    mission: &MissionDefinition,
    map: &GameMap,
    asset_exists: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut errors = Vec::new();

    // Unique ids.
    let mut ids = HashSet::new();
    for id in scene
        .interactables
        .iter()
        .map(|i| &i.id)
        .chain(scene.npcs.iter().map(|n| &n.id))
    {
        if !ids.insert(id.as_str()) {
            errors.push(format!("duplicate interactable/npc id '{id}'"));
        }
    }
    let npc_ids: HashSet<&str> = scene.npcs.iter().map(|n| n.id.as_str()).collect();
    let cutscene_ids: HashSet<&str> = scene.cutscenes.iter().map(|c| c.id.as_str()).collect();
    if cutscene_ids.len() != scene.cutscenes.len() {
        errors.push("duplicate cutscene id".into());
    }
    let rule_ids: HashSet<&str> = scene.rules.iter().map(|r| r.id.as_str()).collect();
    if rule_ids.len() != scene.rules.len() {
        errors.push("duplicate rule id".into());
    }
    let objective_ids: HashSet<&str> = mission.objectives.iter().map(|o| o.id.as_str()).collect();

    // Hero spawn and reachability.
    let spawn = mission
        .player_setup
        .heroes
        .iter()
        .find(|h| h.hero_id == scene.hero)
        .map(|h| h.position);
    let reachable = match spawn {
        Some(p) => reachable_tiles(map, p),
        None => {
            errors.push(format!("hero {:?} is not in the mission's player_setup", scene.hero));
            HashSet::new()
        }
    };
    let can_reach = |p: GridPos| reachable.contains(&p);
    let near_reachable = |p: GridPos, r: i32| {
        (-r..=r).any(|dx| (-r..=r).any(|dy| reachable.contains(&GridPos::new(p.x + dx, p.y + dy))))
    };

    for it in &scene.interactables {
        if !near_reachable(it.pos, it.radius(scene)) {
            errors.push(format!(
                "interactable '{}' at ({}, {}) cannot be reached from the hero spawn",
                it.id, it.pos.x, it.pos.y
            ));
        }
        for s in it.sprite.iter().chain(it.looks.iter().map(|l| &l.sprite)) {
            if !asset_exists(s) {
                errors.push(format!("interactable '{}' sprite '{s}' does not exist", it.id));
            }
        }
    }
    for npc in &scene.npcs {
        if !can_reach(npc.home) {
            errors.push(format!(
                "npc '{}' home ({}, {}) cannot be reached from the hero spawn",
                npc.id, npc.home.x, npc.home.y
            ));
        }
        if let NpcMovement::Route { points, .. } = &npc.movement {
            for p in points {
                if !can_reach(*p) {
                    errors.push(format!(
                        "npc '{}' route point ({}, {}) is not reachable",
                        npc.id, p.x, p.y
                    ));
                }
            }
        }
        if let Some(s) = &npc.sprite
            && !asset_exists(s)
        {
            errors.push(format!("npc '{}' sprite '{s}' does not exist", npc.id));
        }
    }
    for d in &scene.decor {
        if let Some(s) = &d.sprite
            && !asset_exists(s)
        {
            errors.push(format!("decor sprite '{s}' does not exist"));
        }
    }
    for d in &scene.doors {
        if d.tiles.is_empty() || !d.tiles.iter().all(|t| can_reach(*t)) {
            errors.push(format!("a door at {:?} is not in a gap of the map", d.tiles));
        }
        if !asset_exists(&d.sprite) {
            errors.push(format!("door sprite '{}' does not exist", d.sprite));
        }
    }
    for id in scene.only.iter().flat_map(|o| &o.ids) {
        if !ids.contains(id.as_str()) {
            errors.push(format!("only: unknown id '{id}'"));
        }
    }
    let mut place_names = HashSet::new();
    for place in &scene.places {
        if !place_names.insert(place.name.to_lowercase()) {
            errors.push(format!("duplicate place '{}'", place.name));
        }
        if !can_reach(place.pos) {
            errors.push(format!(
                "place '{}' at ({}, {}) cannot be reached from the hero spawn",
                place.name, place.pos.x, place.pos.y
            ));
        }
    }

    // Overlapping interact radii need distinct priorities: props and the
    // people you can talk to alike. A person who moves is checked at every
    // place they stop (home widened by the wander radius, and each route
    // point). Two targets that are never present at the same hour are fine.
    struct Target<'a> {
        what: String,
        stops: Vec<GridPos>,
        reach: i32,
        priority: i32,
        present: Option<&'a TriggerCondition>,
    }
    let mut targets: Vec<Target> = scene
        .interactables
        .iter()
        .map(|it| Target {
            what: format!("interactable '{}'", it.id),
            stops: vec![it.pos],
            reach: it.radius(scene),
            priority: it.priority,
            present: it.present.as_ref(),
        })
        .collect();
    for npc in scene.npcs.iter().filter(|n| !n.talk.is_empty()) {
        let (stops, roam) = match &npc.movement {
            NpcMovement::Idle => (vec![npc.home], 0),
            NpcMovement::Wander { radius, .. } => (vec![npc.home], *radius),
            NpcMovement::Route { points, .. } => {
                (std::iter::once(npc.home).chain(points.iter().copied()).collect(), 0)
            }
        };
        targets.push(Target {
            what: format!("npc '{}'", npc.id),
            stops,
            reach: npc.radius(scene) + roam,
            priority: npc.priority,
            present: npc.present.as_ref(),
        });
    }
    for (i, a) in targets.iter().enumerate() {
        for b in &targets[i + 1..] {
            if a.priority != b.priority || !may_share_an_hour(a.present, b.present) {
                continue;
            }
            let closest = a
                .stops
                .iter()
                .flat_map(|pa| b.stops.iter().map(move |pb| chebyshev(*pa, *pb)))
                .min()
                .unwrap_or(i32::MAX);
            if closest <= a.reach + b.reach {
                errors.push(format!(
                    "{} and {} are {closest} tiles apart and their radii overlap; \
                     move one or give them different priorities",
                    a.what, b.what
                ));
            }
        }
    }

    // Portraits.
    let portrait_ok = |key: &str| {
        key.is_empty()
            || scene.placeholder_portraits.iter().any(|p| p == key)
            || asset_exists(&format!("portraits/{key}.png"))
    };
    let mut portraits: Vec<String> = Vec::new();
    portraits.extend(scene.portrait.clone());
    portraits.extend(scene.speakers.values().cloned());
    portraits.extend(scene.npcs.iter().map(|n| n.portrait.clone()));

    // Walk every effect list.
    let mut lists: Vec<(String, &Vec<TriggerAction>)> = Vec::new();
    for it in &scene.interactables {
        for r in &it.responses {
            lists.push((format!("interactable '{}'", it.id), &r.effects));
        }
    }
    for n in &scene.npcs {
        for r in &n.talk {
            lists.push((format!("npc '{}'", n.id), &r.effects));
        }
    }
    for c in &scene.cutscenes {
        lists.push((format!("cutscene '{}'", c.id), &c.steps));
    }
    for r in &scene.rules {
        lists.push((format!("rule '{}'", r.id), &r.effects));
    }

    let mut conditions: Vec<(String, &TriggerCondition)> = Vec::new();
    for it in &scene.interactables {
        conditions.extend(it.present.iter().map(|c| (format!("interactable '{}'", it.id), c)));
        conditions.extend(it.looks.iter().map(|l| (format!("interactable '{}'", it.id), &l.when)));
        for r in &it.responses {
            conditions.extend(r.when.iter().map(|c| (format!("interactable '{}'", it.id), c)));
        }
    }
    for n in &scene.npcs {
        conditions.extend(n.present.iter().map(|c| (format!("npc '{}'", n.id), c)));
        for r in &n.talk {
            conditions.extend(r.when.iter().map(|c| (format!("npc '{}'", n.id), c)));
        }
    }
    for d in &scene.decor {
        conditions.extend(d.present.iter().map(|c| ("decor".to_string(), c)));
    }
    for r in &scene.rules {
        conditions.push((format!("rule '{}'", r.id), &r.when));
    }
    for l in &scene.hud_lines {
        conditions.push(("hud line".to_string(), &l.when));
        if let Some(at) = l.at
            && !near_reachable(at, 1)
        {
            errors.push(format!(
                "hud line '{}' leads to ({}, {}), which cannot be reached from the hero spawn",
                l.text, at.x, at.y
            ));
        }
    }

    conditions.extend(scene.doors.iter().map(|d| ("door".to_string(), &d.shut)));
    conditions.extend(scene.only.iter().map(|o| ("only".to_string(), &o.when)));

    for (owner, list) in &lists {
        for top in list.iter() {
            top.visit(&mut |a| {
                match a {
                    TriggerAction::PlayCutscene(id) if !cutscene_ids.contains(id.as_str()) => {
                        errors.push(format!("{owner}: unknown cutscene '{id}'"));
                    }
                    TriggerAction::Hide(id) | TriggerAction::Show(id) if id != HERO && !ids.contains(id.as_str()) => {
                        errors.push(format!("{owner}: Hide/Show of unknown id '{id}'"));
                    }
                    TriggerAction::WalkTogether { with, side, from, way, .. } => {
                        if !npc_ids.contains(with.as_str()) {
                            errors.push(format!("{owner}: WalkTogether with unknown npc '{with}'"));
                        }
                        for s in way {
                            if s.says >= mission.dialogue.len() {
                                errors.push(format!("{owner}: dialogue index {} out of range", s.says));
                            }
                            if let Some(a) = s.meanwhile.iter().find(|a| holds_up(a)) {
                                errors.push(format!("{owner}: {a:?} would hold up the walk it happens on"));
                            }
                        }
                        let seconds = vec![1.0; way.len()];
                        for p in Stroll::new(*from, *side, way.clone(), seconds).tiles() {
                            if !can_reach(p) {
                                errors.push(format!("{owner}: a walk leads through the wall at ({}, {})", p.x, p.y));
                            }
                        }
                    }
                    TriggerAction::MoveNpc { npc, via, to, .. } => {
                        if !npc_ids.contains(npc.as_str()) {
                            errors.push(format!("{owner}: MoveNpc of unknown npc '{npc}'"));
                        }
                        for to in via.iter().chain([to]).filter(|p| !can_reach(**p)) {
                            errors.push(format!(
                                "{owner}: MoveNpc target ({}, {}) is not reachable",
                                to.x, to.y
                            ));
                        }
                    }
                    TriggerAction::Place { npc, at, look, .. } => {
                        let Some(who) = scene.npcs.iter().find(|n| &n.id == npc) else {
                            errors.push(format!("{owner}: Place of unknown npc '{npc}'"));
                            return;
                        };
                        if !can_reach(*at) {
                            errors.push(format!("{owner}: {npc} is placed at ({}, {}), which cannot be reached", at.x, at.y));
                        }
                        if let Some(picture) = look.as_ref().map(|look| who.looks(look))
                            && !picture.as_ref().is_some_and(|p| asset_exists(p))
                        {
                            errors.push(format!("{owner}: {npc} has no picture {picture:?}"));
                        }
                    }
                    TriggerAction::MoveHero { to, .. } if !can_reach(*to) => {
                        errors.push(format!(
                            "{owner}: MoveHero target ({}, {}) is not reachable",
                            to.x, to.y
                        ));
                    }
                    TriggerAction::SayAs { who, .. } if !npc_ids.contains(who.as_str()) => {
                        errors.push(format!("{owner}: SayAs from unknown npc '{who}'"));
                    }
                    TriggerAction::CameraFocus(FocusTarget::Npc(id)) if !npc_ids.contains(id.as_str()) => {
                        errors.push(format!("{owner}: CameraFocus on unknown npc '{id}'"));
                    }
                    TriggerAction::CameraFocus(FocusTarget::Interactable(id))
                        if !scene.interactables.iter().any(|i| &i.id == id) =>
                    {
                        errors.push(format!("{owner}: CameraFocus on unknown interactable '{id}'"));
                    }
                    said @ (TriggerAction::Talk(_)
                    | TriggerAction::Shout(_)
                    | TriggerAction::Scene(_)
                    | TriggerAction::Burst(_)) => {
                        for i in said.lines() {
                            if *i >= mission.dialogue.len() {
                                errors.push(format!("{owner}: dialogue index {i} out of range"));
                            }
                        }
                    }
                    TriggerAction::CompleteObjective(id) if !objective_ids.contains(id.as_str()) => {
                        errors.push(format!("{owner}: unknown objective '{id}'"));
                    }
                    TriggerAction::Dialogue(lines) => {
                        for l in lines {
                            let key = if l.portrait.is_empty() {
                                scene
                                    .speakers
                                    .get(&l.speaker)
                                    .cloned()
                                    .or_else(|| {
                                        scene
                                            .npcs
                                            .iter()
                                            .find(|n| n.name == l.speaker)
                                            .map(|n| n.portrait.clone())
                                    })
                                    .unwrap_or_default()
                            } else {
                                l.portrait.clone()
                            };
                            portraits.push(key);
                        }
                    }
                    TriggerAction::Sound(name) if !asset_exists(&format!("audio/{name}_1.mp3")) => {
                        errors.push(format!("{owner}: no sound '{name}'"));
                    }
                    TriggerAction::Card { image: Some(path), .. } if !asset_exists(path) => {
                        errors.push(format!("{owner}: card image '{path}' does not exist"));
                    }
                    TriggerAction::Choice { options, .. } if options.is_empty() => {
                        errors.push(format!("{owner}: Choice with no options"));
                    }
                    TriggerAction::If { when, .. } => {
                        conditions_owned_check(owner, when, &mut errors);
                    }
                    _ => {}
                }
            });
        }
    }

    for (owner, c) in conditions {
        conditions_owned_check(&owner, c, &mut errors);
        c.visit(&mut |c| {
            if let TriggerCondition::TimesSeen { id, .. } = c
                && !ids.contains(id.as_str())
            {
                errors.push(format!("{owner}: TimesSeen of unknown id '{id}'"));
            }
        });
    }

    portraits.sort();
    portraits.dedup();
    for key in portraits {
        if !portrait_ok(&key) {
            errors.push(format!(
                "portrait '{key}' has no file in assets/portraits and is not in placeholder_portraits"
            ));
        }
    }

    errors
}

/// Whether a script stops at this effect until something is over.
fn holds_up(a: &TriggerAction) -> bool {
    match a {
        TriggerAction::MoveNpc { wait, .. } | TriggerAction::MoveHero { wait, .. } => *wait,
        TriggerAction::Dialogue(_)
        | TriggerAction::Talk(_)
        | TriggerAction::Shout(_)
        | TriggerAction::Scene(_)
        | TriggerAction::Burst(_)
        | TriggerAction::Choice { .. }
        | TriggerAction::Busy { .. }
        | TriggerAction::Wait(_)
        | TriggerAction::PlayCutscene(_)
        | TriggerAction::If { .. }
        | TriggerAction::Card { .. }
        | TriggerAction::EndMission { .. }
        | TriggerAction::WalkTogether { .. } => true,
        _ => false,
    }
}

fn conditions_owned_check(owner: &str, c: &TriggerCondition, errors: &mut Vec<String>) {
    c.visit(&mut |c| {
        if is_rts_only_condition(c) {
            errors.push(format!("{owner}: {c:?} does not work in explore scenes"));
        }
    });
}

#[cfg(test)]
#[path = "explore_tests.rs"]
mod tests;
