//! The campaign mission format (`assets/campaign/<id>.ron`).
//!
//! What makes a mission playable by somebody new:
//!
//! - `map: Drawn(rows: [..])` is a map one can read in the file: a letter a tile.
//! - `guide` is the line at the top of the screen: one [`GuideStep`] at a time
//!   says what to do and which click does it. It is ticked off when its `done`
//!   holds, and an arrow stands at the place `done` speaks of. End no step on
//!   something the player can miss: give `done` a second way (`Any`).
//! - Time is counted from what happened, not from the start: `AfterTrigger`
//!   instead of `AtTick`. Ten ticks are a second.
//! - `ShowDialogue` talks over the fight. `Scene` holds the fight, and
//!   `PanCamera` beside it looks at a place until the scene is over. `Choice`
//!   holds it too, and sets the flag `<id>.<option>`.
//! - Waves that `Hunt` come to the player; `Raid` goes to a place first. `Idle`
//!   waves fight whoever comes within six tiles. With `eyes` they are lookouts,
//!   who give an alarm instead (counter `alarms`). `SendWave` moves a wave later.
//!   A wave of player 0 is help. A mission with timed waves to come is not won.
//! - The player's units fight back, keep apart, walk at one pace and recover
//!   out of the fight (`cc_sim::campaign::instincts`). A hero who falls gets up
//!   when a friend stands by; the mission is lost only when nobody can.
//! - It ends when the last lines are spoken. A retry skips the lines heard;
//!   `PersistentCounter("<id>.failures")` can send help after a defeat.
//!
//! `cargo run --example mission_walk -- <id> --log` plays it like a newcomer.

use serde::{Deserialize, Serialize};

use crate::components::{BuildingKind, Look, UnitKind};
use crate::coords::GridPos;
use crate::hero::HeroId;
use crate::mutator::MissionMutator;
use crate::terrain::TerrainType;


/// A complete mission definition, loadable from RON files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionDefinition {
    /// Unique mission identifier (e.g. "prologue").
    pub id: String,
    /// Display name (e.g. "The Server in the River").
    pub name: String,
    /// Act number (0 = prologue).
    pub act: u32,
    /// Mission index within the act.
    pub mission_index: u32,
    /// Map configuration.
    pub map: MissionMap,
    /// What this mission calls spots on its map, for orders in words ("hold
    /// the lily pond"). Ponds, ruins, woods and bridges are found without.
    #[serde(default)]
    pub places: Vec<NamedPlace>,
    /// Player starting setup.
    pub player_setup: PlayerSetup,
    /// Enemy wave definitions.
    pub enemy_waves: Vec<EnemyWave>,
    /// Mission objectives (primary = required, secondary = optional).
    pub objectives: Vec<MissionObjective>,
    /// Scripted triggers that fire based on game conditions.
    pub triggers: Vec<ScriptedTrigger>,
    /// All dialogue lines referenced by triggers.
    pub dialogue: Vec<DialogueLine>,
    /// Text shown on the briefing screen.
    pub briefing_text: String,
    /// Briefings that replace `briefing_text` while their condition holds;
    /// the first that holds wins. An empty `text` skips the briefing screen.
    /// Conditions read campaign flags and counters, e.g. the Strait's
    /// `PersistentCounter(name: "dream_strait.failures", ...)`.
    #[serde(default)]
    pub briefing_variants: Vec<BriefingVariant>,
    /// Text shown after mission completion.
    pub debrief_text: String,
    /// AI tool tier allowed in this mission (None = default/all).
    #[serde(default)]
    pub ai_tool_tier: Option<u8>,
    /// What mission comes next.
    #[serde(default)]
    pub next_mission: NextMission,
    /// Gameplay mutators active during this mission.
    #[serde(default)]
    pub mutators: Vec<MissionMutator>,
    /// Where to go when this mission fails. `None` = retry this mission.
    #[serde(default)]
    pub next_on_failure: Option<NextMission>,
    /// Debrief text shown when the mission fails (empty = a generic line).
    #[serde(default)]
    pub failure_text: String,
    /// How the world map groups this mission.
    #[serde(default)]
    pub category: MissionCategory,
    /// Player driven by the built-in skirmish AI. `None` = no background AI
    /// (every story mission); enemy waves follow their own `ai_behavior`.
    #[serde(default)]
    pub skirmish_ai_player: Option<u8>,
    /// Pictures that stand on the map and do nothing.
    #[serde(default)]
    pub scenery: Vec<Scenery>,
    /// What to tell the player to do, one step at a time. Empty: the open
    /// objectives stand in for it.
    #[serde(default)]
    pub guide: Vec<GuideStep>,
}

/// A picture on the map.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scenery {
    /// `assets/sprites/scenery/<picture>.png`.
    pub picture: String,
    pub at: GridPos,
    /// How wide it is drawn; a tile is 64 wide.
    pub width: f32,
    /// The trigger that takes it away.
    #[serde(default)]
    pub until: Option<String>,
}

/// One order to the player: shown on the goal line until `done` holds, then
/// the next step takes its place. Steps come in the order of the list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuideStep {
    /// What to do, in a few words ("Take the ruins").
    pub text: String,
    /// Which click or key does it ("Right-click the ruins").
    #[serde(default)]
    pub hint: String,
    /// Holds the step back until this is true.
    #[serde(default = "always")]
    pub when: TriggerCondition,
    pub done: TriggerCondition,
    /// Where on the map. `None`: read from `done` (the place to reach, the
    /// wave to beat).
    #[serde(default)]
    pub mark: Option<GuideMark>,
}

/// Where the mark of a guide step stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GuideMark {
    Pos(GridPos),
    /// The nearest living unit of this wave.
    Wave(String),
    /// No mark at all.
    Nowhere,
}

fn always() -> TriggerCondition {
    TriggerCondition::Always
}

impl GuideStep {
    /// The mark to show: the step's own, else what its `done` speaks of.
    pub fn mark(&self) -> Option<GuideMark> {
        fn read(c: &TriggerCondition) -> Option<GuideMark> {
            match c {
                TriggerCondition::HeroAtPos { position, .. }
                | TriggerCondition::UnitsAt { position, .. } => Some(GuideMark::Pos(*position)),
                TriggerCondition::WaveEliminated(wave) => Some(GuideMark::Wave(wave.clone())),
                TriggerCondition::Not(c) => match c.as_ref() {
                    TriggerCondition::BuildingAt(pos) => Some(GuideMark::Pos(*pos)),
                    _ => None,
                },
                TriggerCondition::All(cs) | TriggerCondition::Any(cs) => cs.iter().find_map(read),
                _ => None,
            }
        }
        match &self.mark {
            Some(GuideMark::Nowhere) => None,
            Some(mark) => Some(mark.clone()),
            None => read(&self.done),
        }
    }
}

impl Default for MissionDefinition {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            act: 0,
            mission_index: 0,
            map: MissionMap::Inline {
                width: 1,
                height: 1,
                tiles: vec![TerrainType::Grass],
                elevation: vec![0],
            },
            places: Vec::new(),
            player_setup: PlayerSetup::default(),
            enemy_waves: Vec::new(),
            objectives: Vec::new(),
            triggers: Vec::new(),
            dialogue: Vec::new(),
            briefing_text: String::new(),
            briefing_variants: Vec::new(),
            debrief_text: String::new(),
            ai_tool_tier: None,
            next_mission: NextMission::None,
            mutators: Vec::new(),
            next_on_failure: None,
            failure_text: String::new(),
            category: MissionCategory::Story,
            skirmish_ai_player: None,
            scenery: Vec::new(),
            guide: Vec::new(),
        }
    }
}

/// A briefing shown in place of `briefing_text` while `when` holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BriefingVariant {
    pub when: TriggerCondition,
    /// Empty: no briefing screen, straight into the mission.
    #[serde(default)]
    pub text: String,
}

/// World-map grouping of a mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MissionCategory {
    /// A numbered story mission, shown in its act's column.
    #[default]
    Story,
    /// A chained interlude (the Kell Fisher dream). Only the chain head is
    /// shown on the world map, as one "Interlude" entry.
    Interlude,
    /// A side mission, shown in the "Special Missions" group.
    Special,
}

impl MissionDefinition {
    /// The briefing to show given the campaign's flags and counters: the first
    /// variant whose condition holds, else `briefing_text`. Empty: skip it.
    pub fn briefing_for(&self, store: &dyn crate::explore::ScriptStore) -> &str {
        self.briefing_variants
            .iter()
            .find(|v| crate::explore::condition_holds(&v.when, store))
            .map_or(self.briefing_text.as_str(), |v| v.text.as_str())
    }

    /// Mission ids this mission can lead to on victory (both arms of a branch).
    pub fn successors(&self) -> Vec<&str> {
        self.next_mission.targets()
    }

    /// Map width and height in tiles.
    pub fn map_size(&self) -> (u32, u32) {
        match &self.map {
            MissionMap::Generated { width, height, .. } => (*width, *height),
            MissionMap::Inline { width, height, .. } => (*width, *height),
        }
    }
}

/// Map source for a mission.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "MissionMapFile")]
pub enum MissionMap {
    /// Procedurally generated from a seed.
    Generated { seed: u64, width: u32, height: u32 },
    /// Inline tile data (row-major, TerrainType per tile).
    Inline {
        width: u32,
        height: u32,
        tiles: Vec<TerrainType>,
        /// Per-tile elevation (0-3). Same length as tiles.
        elevation: Vec<u8>,
    },
}

/// A name for a spot on the map.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedPlace {
    /// As the story says it: "Lily pond".
    pub name: String,
    /// Other ways to say it: "lily".
    #[serde(default)]
    pub also: Vec<String>,
    pub at: GridPos,
}

/// A map as a mission file may write it. `Drawn` is for people: one letter a
/// tile, one line a row. It becomes an `Inline` map when the file is read.
#[derive(Deserialize)]
enum MissionMapFile {
    Generated { seed: u64, width: u32, height: u32 },
    Inline { width: u32, height: u32, tiles: Vec<TerrainType>, elevation: Vec<u8> },
    Drawn {
        rows: Vec<String>,
        /// A digit a tile. Left out: rock stands one up, all else is flat.
        #[serde(default)]
        heights: Vec<String>,
    },
}

impl TryFrom<MissionMapFile> for MissionMap {
    type Error = String;

    fn try_from(file: MissionMapFile) -> Result<Self, String> {
        let (rows, heights) = match file {
            MissionMapFile::Generated { seed, width, height } => {
                return Ok(Self::Generated { seed, width, height });
            }
            MissionMapFile::Inline { width, height, tiles, elevation } => {
                return Ok(Self::Inline { width, height, tiles, elevation });
            }
            MissionMapFile::Drawn { rows, heights } => (rows, heights),
        };
        let width = rows.first().map_or(0, |r| r.chars().count());
        let mut tiles = Vec::with_capacity(width * rows.len());
        for (y, row) in rows.iter().enumerate() {
            if row.chars().count() != width {
                return Err(format!("map row {y} is not {width} tiles long"));
            }
            for letter in row.chars() {
                tiles.push(match letter {
                    '.' => TerrainType::Grass,
                    ',' => TerrainType::Dirt,
                    ':' => TerrainType::Sand,
                    'T' => TerrainType::Forest,
                    '~' => TerrainType::Water,
                    '-' => TerrainType::Shallows,
                    '#' => TerrainType::Rock,
                    '/' => TerrainType::Ramp,
                    '=' => TerrainType::Road,
                    'R' => TerrainType::TechRuins,
                    other => return Err(format!("map row {y}: no tile is written '{other}'")),
                });
            }
        }
        let elevation: Vec<u8> = if heights.is_empty() {
            tiles.iter().map(|t| u8::from(*t == TerrainType::Rock)).collect()
        } else {
            heights
                .iter()
                .flat_map(|r| r.chars())
                .map(|c| c.to_digit(10).map(|d| d as u8).ok_or(format!("height '{c}' is no digit")))
                .collect::<Result<_, _>>()?
        };
        Ok(Self::Inline { width: width as u32, height: rows.len() as u32, tiles, elevation })
    }
}

/// Initial player setup when the mission loads.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerSetup {
    /// Hero units to spawn for the player.
    pub heroes: Vec<HeroSpawn>,
    /// Regular units to spawn for the player.
    pub units: Vec<UnitSpawn>,
    /// Pre-built buildings for the player.
    pub buildings: Vec<BuildingSpawn>,
    /// Starting resources.
    pub starting_food: u32,
    pub starting_gpu: u32,
    pub starting_nfts: u32,
}

/// Where/how to spawn a hero.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroSpawn {
    pub hero_id: HeroId,
    pub position: GridPos,
    /// If true, mission fails when this hero dies.
    pub mission_critical: bool,
    /// Which player owns this hero (default 0 for backward compat).
    #[serde(default)]
    pub player_id: u8,
}

/// Where/how to spawn a regular unit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitSpawn {
    pub kind: UnitKind,
    pub position: GridPos,
    pub player_id: u8,
    /// Dress it as somebody else (`look: Some(FeralMonkey)`).
    #[serde(default)]
    pub look: Option<Look>,
}

/// Where/how to spawn a building.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildingSpawn {
    pub kind: BuildingKind,
    pub position: GridPos,
    pub player_id: u8,
    /// If true, building spawns already constructed.
    pub pre_built: bool,
    /// How much it stands, where that is not what its kind stands.
    #[serde(default)]
    pub health: Option<u32>,
}

// ---------------------------------------------------------------------------
// Enemy Waves
// ---------------------------------------------------------------------------

/// A group of enemies that spawn when triggered.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyWave {
    /// Unique wave id for trigger references.
    pub wave_id: String,
    /// What triggers this wave to spawn.
    pub trigger: WaveTrigger,
    /// Units in this wave.
    pub units: Vec<UnitSpawn>,
    /// Default AI behavior for spawned units.
    pub ai_behavior: WaveAiBehavior,
    /// How many tiles these units see. Set, they are lookouts: they start no
    /// fight, but who stays in their sight for long gives the alarm
    /// (counter `alarms`), and then the wave hunts.
    #[serde(default)]
    pub eyes: Option<u32>,
    /// The look of every unit here that names none of its own.
    #[serde(default)]
    pub look: Option<Look>,
}

/// What causes a wave to spawn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WaveTrigger {
    /// Spawn at a specific tick.
    AtTick(u64),
    /// Spawn when a trigger fires.
    OnTrigger(String),
    /// Spawn at mission start.
    Immediate,
}

/// Default behavior for wave-spawned enemies.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WaveAiBehavior {
    /// Move to target, attacking along the way.
    AttackMove(GridPos),
    /// Patrol between waypoints.
    Patrol(Vec<GridPos>),
    /// Hold position, attack in range only.
    Defend,
    /// Stand still until engaged.
    Idle,
    /// Go for the nearest enemy, wherever it is, until none is left.
    Hunt,
    /// Fight the way to a place, then hunt from there.
    Raid(GridPos),
}

// ---------------------------------------------------------------------------
// Objectives
// ---------------------------------------------------------------------------

/// A mission objective the player must complete (or avoid failing).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionObjective {
    /// Unique objective id.
    pub id: String,
    /// Display text (e.g. "Defeat the Pack Leader").
    pub description: String,
    /// Is this required for mission success?
    pub primary: bool,
    /// What condition completes this objective.
    pub condition: ObjectiveCondition,
}

/// Conditions that complete (or fail) an objective.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ObjectiveCondition {
    /// All enemies from a specific wave are dead.
    EliminateWave(String),
    /// All enemies on the map are dead.
    EliminateAll,
    /// Player has killed N enemies total.
    KillCount(u32),
    /// A specific hero reaches a grid position (within radius).
    HeroReachesPos {
        hero: HeroId,
        position: GridPos,
        radius: i32,
    },
    /// Survive for N ticks.
    Survive(u64),
    /// Fail condition: a specific hero has died.
    HeroDied(HeroId),
    /// Completed by a trigger action (CompleteObjective).
    Manual,
}

// ---------------------------------------------------------------------------
// Scripted Triggers
// ---------------------------------------------------------------------------

/// A condition → action pair evaluated each tick during a mission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptedTrigger {
    /// Unique trigger id.
    pub id: String,
    /// Condition that activates this trigger.
    pub condition: TriggerCondition,
    /// Actions to perform when condition is met.
    pub actions: Vec<TriggerAction>,
    /// If true, trigger fires only once then deactivates.
    pub once: bool,
}

/// Conditions that activate a trigger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TriggerCondition {
    /// Fires at a specific tick.
    AtTick(u64),
    /// Fires when a hero is within radius of a position.
    HeroAtPos {
        hero: HeroId,
        position: GridPos,
        radius: i32,
    },
    /// Fires when enemy kill count reaches N.
    EnemyKillCount(u32),
    /// Fires when all enemies are dead.
    AllEnemiesDead,
    /// Fires when a specific wave is fully eliminated.
    WaveEliminated(String),
    /// Fires when a flag has been set.
    FlagSet(String),
    /// Fires when another trigger has fired.
    TriggerFired(String),
    /// All sub-conditions must be true.
    All(Vec<TriggerCondition>),
    /// Any sub-condition must be true.
    Any(Vec<TriggerCondition>),
    /// A specific hero's HP is below a fraction (percentage).
    HeroHpBelow {
        hero: HeroId,
        /// HP percentage threshold (e.g. 50 = 50%).
        percentage: u32,
    },
    /// Fires when a persistent campaign flag is set.
    PersistentFlag(String),
    /// Fires when a hazard reaches a certain level.
    HazardLevel { hazard_type: String, level: u32 },
    /// Fires periodically at fixed intervals.
    Periodic {
        interval_ticks: u64,
        offset_ticks: u64,
    },
    /// Always true. The default `when` of a response or rule.
    Always,
    /// True when the inner condition is false.
    Not(Box<TriggerCondition>),
    /// Compares a mission counter (reset when a mission loads; unset = 0).
    Counter { name: String, op: CmpOp, value: i64 },
    /// Compares a persistent campaign counter (survives mission loads; unset = 0).
    PersistentCounter { name: String, op: CmpOp, value: i64 },
    /// Explore scenes only: compares how many times the player has used an
    /// interactable or talked to an NPC, counted before the current use.
    TimesSeen { id: String, op: CmpOp, value: i64 },
    /// Explore scenes with a clock only: the hour is in `[from, to)`. When
    /// `from > to` the range wraps past midnight (e.g. 22 to 6).
    HourBetween { from: f32, to: f32 },
    /// True `percent`% of the time, from a deterministic per-mission roll.
    Chance(u32),
    /// This many ticks have gone by since a trigger fired.
    AfterTrigger { id: String, ticks: u64 },
    /// At least this many living units of a player stand near a place.
    UnitsAt { player: u8, position: GridPos, radius: i32, at_least: u32 },
    /// Compares how many living units a player has.
    UnitsAlive { player: u8, op: CmpOp, value: i64 },
    /// The local player has at least this many units selected.
    Selected(u32),
    /// An order was given in words (spoken or typed) this mission.
    OrderedInWords,
    /// A building stands on this tile.
    BuildingAt(GridPos),
}

/// Comparison operator for counter conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CmpOp {
    pub fn compare(self, lhs: i64, rhs: i64) -> bool {
        match self {
            CmpOp::Eq => lhs == rhs,
            CmpOp::Ne => lhs != rhs,
            CmpOp::Lt => lhs < rhs,
            CmpOp::Le => lhs <= rhs,
            CmpOp::Gt => lhs > rhs,
            CmpOp::Ge => lhs >= rhs,
        }
    }
}

/// How a mission ends when a script says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissionOutcome {
    Victory,
    Failure,
}

/// What the camera looks at after `CameraFocus`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FocusTarget {
    /// Back to following the scene's hero.
    Hero,
    /// An explore NPC by id.
    Npc(String),
    /// An explore interactable by id.
    Interactable(String),
    /// A fixed tile.
    Pos(GridPos),
}

/// One option of a `Choice` prompt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    /// Short id; choosing sets the flag `<choice id>.<option id>`.
    pub id: String,
    /// The text the player picks.
    pub label: String,
    /// Effects that run after the option is picked.
    #[serde(default)]
    pub effects: Vec<TriggerAction>,
}

/// How a wave goes where `SendWave` sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// Fight whatever it meets on the way.
    Fight,
    /// Only run, and stay there.
    Run,
    /// Run and be gone. Who is gone counts as beaten, but not as a kill.
    Leave,
}

/// Actions performed when a trigger fires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TriggerAction {
    /// Show dialogue lines (by indices into mission dialogue array). The
    /// fight goes on meanwhile.
    ShowDialogue(Vec<usize>),
    /// Show dialogue lines and hold the fight until they are over.
    Scene(Vec<usize>),
    /// Send what lives of a wave to a place.
    SendWave { wave: String, to: GridPos, how: Errand },
    /// Spawn an enemy wave by wave_id.
    SpawnWave(String),
    /// Set a narrative flag.
    SetFlag(String),
    /// Mark an objective as complete by objective_id.
    CompleteObjective(String),
    /// Pan the camera to a position.
    PanCamera(GridPos),
    /// Set a persistent campaign flag (survives across missions).
    SetPersistentFlag(String),
    /// Toggle a mutator on or off by its index in the mission's mutators vec.
    ToggleMutator { mutator_index: usize, active: bool },
    /// Set terrain type at specific positions.
    SetTerrain {
        positions: Vec<GridPos>,
        terrain: TerrainType,
    },
    /// Deal damage to all units in an area.
    AreaDamage {
        center: GridPos,
        radius: u32,
        damage: u32,
    },
    /// One line spoken by the scene's hero, shown over their head.
    Say(String),
    /// One line spoken by an explore NPC (by id), shown over their head.
    SayAs { who: String, text: String },
    /// Multi-line conversation in the dialogue box. Scripts wait until the
    /// player closes it.
    Dialogue(Vec<DialogueLine>),
    /// A prompt with options. Scripts wait for the pick. Picking sets the
    /// mission and persistent flag `<id>.<option id>`, then runs the option's effects.
    Choice {
        id: String,
        prompt: String,
        options: Vec<ChoiceOption>,
    },
    /// Clear a mission flag.
    ClearFlag(String),
    /// Clear a persistent campaign flag.
    ClearPersistentFlag(String),
    /// Add to a mission counter (negative to subtract).
    AddCounter(String, i64),
    /// Set a mission counter.
    SetCounter(String, i64),
    /// Add to a persistent campaign counter.
    AddPersistentCounter(String, i64),
    /// Set a persistent campaign counter.
    SetPersistentCounter(String, i64),
    /// Move an explore scene's clock forward by this many hours.
    AdvanceClock(f32),
    /// The hero is busy: a progress bar with a label, no movement, for this long.
    Busy { seconds: f32, label: String },
    /// Pause the script.
    Wait(f32),
    /// Run an explore cutscene by id. It blocks free movement until done.
    PlayCutscene(String),
    /// Hide an explore interactable or NPC by id.
    Hide(String),
    /// Show an explore interactable or NPC by id.
    Show(String),
    /// Walk an explore NPC to a tile. With `wait`, the script waits for arrival.
    MoveNpc {
        npc: String,
        to: GridPos,
        #[serde(default)]
        wait: bool,
    },
    /// Walk the scene's hero to a tile. With `wait`, the script waits for arrival.
    MoveHero {
        to: GridPos,
        #[serde(default)]
        wait: bool,
    },
    /// Point the camera at something until the next `CameraFocus`.
    CameraFocus(FocusTarget),
    /// Fade the screen toward black: `to` is the final opacity (0 clear, 1 black).
    Fade { to: f32, seconds: f32 },
    /// A full-screen title card with centred text, over a picture when `image`
    /// names one (a path under `assets/`).
    Card {
        text: String,
        seconds: f32,
        #[serde(default)]
        image: Option<String>,
    },
    /// End the mission now.
    EndMission {
        result: MissionOutcome,
        #[serde(default)]
        reason: String,
    },
    /// Run `then` when `when` holds, otherwise `otherwise`.
    If {
        when: TriggerCondition,
        then: Vec<TriggerAction>,
        #[serde(default)]
        otherwise: Vec<TriggerAction>,
    },
}

impl TriggerAction {
    /// Visit this action and every action nested inside it (If branches,
    /// Choice options), depth first.
    pub fn visit<'a>(&'a self, f: &mut dyn FnMut(&'a TriggerAction)) {
        f(self);
        match self {
            TriggerAction::If {
                then, otherwise, ..
            } => {
                for a in then.iter().chain(otherwise) {
                    a.visit(f);
                }
            }
            TriggerAction::Choice { options, .. } => {
                for a in options.iter().flat_map(|o| &o.effects) {
                    a.visit(f);
                }
            }
            _ => {}
        }
    }
}

impl TriggerCondition {
    /// Visit this condition and every nested condition, depth first.
    pub fn visit<'a>(&'a self, f: &mut dyn FnMut(&'a TriggerCondition)) {
        f(self);
        match self {
            TriggerCondition::All(cs) | TriggerCondition::Any(cs) => {
                for c in cs {
                    c.visit(f);
                }
            }
            TriggerCondition::Not(c) => c.visit(f),
            _ => {}
        }
    }
}

/// What mission comes after this one.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum NextMission {
    /// A specific mission ID.
    Fixed(String),
    /// Branch based on a persistent flag.
    Branching {
        flag: String,
        on_true: String,
        on_false: String,
    },
    /// No next mission (end of campaign or handled externally).
    #[default]
    None,
}

impl NextMission {
    /// Resolve to a mission id, reading branch flags through `has_flag`.
    pub fn resolve(&self, has_flag: impl Fn(&str) -> bool) -> Option<String> {
        match self {
            NextMission::Fixed(id) => Some(id.clone()),
            NextMission::Branching {
                flag,
                on_true,
                on_false,
            } => Some(if has_flag(flag) {
                on_true.clone()
            } else {
                on_false.clone()
            }),
            NextMission::None => None,
        }
    }

    /// Every mission id this can resolve to.
    pub fn targets(&self) -> Vec<&str> {
        match self {
            NextMission::Fixed(id) => vec![id.as_str()],
            NextMission::Branching {
                on_true, on_false, ..
            } => vec![on_true.as_str(), on_false.as_str()],
            NextMission::None => Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Dialogue
// ---------------------------------------------------------------------------

/// A single line of dialogue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DialogueLine {
    /// Speaker name (e.g. "Kelpie", "Le Chat").
    pub speaker: String,
    /// The dialogue text.
    pub text: String,
    /// Voice style affects rendering.
    #[serde(default)]
    pub voice_style: VoiceStyle,
    /// Portrait asset key (e.g. "portrait_kelpie"). Empty string = no portrait;
    /// explore scenes fill it from their `speakers` table.
    #[serde(default)]
    pub portrait: String,
}

/// How dialogue is rendered/styled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VoiceStyle {
    /// Normal character speech.
    #[default]
    Normal,
    /// AI voice — rendered with distortion/static effect.
    AiVoice,
    /// Whispered text — smaller, italic.
    Whisper,
    /// Shouted text — larger, bold.
    Shout,
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

impl MissionDefinition {
    /// Validate internal consistency of the mission definition.
    /// All trigger action checks (dialogue indices, wave refs, objective refs)
    /// are performed in a single pass over triggers.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();

        // Check map dimensions
        if let MissionMap::Inline {
            width,
            height,
            tiles,
            elevation,
        } = &self.map
        {
            let expected = (*width as usize) * (*height as usize);
            if tiles.len() != expected {
                errors.push(format!(
                    "Tile count {} != {}x{}={}",
                    tiles.len(),
                    width,
                    height,
                    expected
                ));
            }
            if elevation.len() != expected {
                errors.push(format!(
                    "Elevation count {} != {}x{}={}",
                    elevation.len(),
                    width,
                    height,
                    expected
                ));
            }
        }

        // Build lookup sets once
        let wave_ids: Vec<&str> = self
            .enemy_waves
            .iter()
            .map(|w| w.wave_id.as_str())
            .collect();
        let obj_ids: Vec<&str> = self.objectives.iter().map(|o| o.id.as_str()).collect();

        // Single pass over triggers: check dialogue indices, wave refs, objective refs,
        // and mutator index bounds.
        for trigger in &self.triggers {
            let mut nested = Vec::new();
            for action in &trigger.actions {
                action.visit(&mut |a| nested.push(a));
            }
            let mut conditions = Vec::new();
            trigger.condition.visit(&mut |c| conditions.push(c));
            for c in conditions {
                if matches!(
                    c,
                    TriggerCondition::TimesSeen { .. } | TriggerCondition::HourBetween { .. }
                ) {
                    errors.push(format!(
                        "Trigger '{}' uses {:?}, which only works in explore scenes",
                        trigger.id, c
                    ));
                }
                if let TriggerCondition::AfterTrigger { id, .. } = c
                    && !self.triggers.iter().any(|t| &t.id == id)
                {
                    errors.push(format!("Trigger '{}' waits for unknown trigger '{id}'", trigger.id));
                }
            }
            for action in nested {
                match action {
                    TriggerAction::ShowDialogue(indices) | TriggerAction::Scene(indices) => {
                        for &idx in indices {
                            if idx >= self.dialogue.len() {
                                errors.push(format!(
                                    "Trigger '{}' references dialogue index {} but only {} lines exist",
                                    trigger.id,
                                    idx,
                                    self.dialogue.len()
                                ));
                            }
                        }
                    }
                    TriggerAction::SpawnWave(wave_id)
                    | TriggerAction::SendWave { wave: wave_id, .. } => {
                        if !wave_ids.contains(&wave_id.as_str()) {
                            errors.push(format!(
                                "Trigger '{}' references unknown wave '{}'",
                                trigger.id, wave_id
                            ));
                        }
                    }
                    TriggerAction::CompleteObjective(obj_id) => {
                        if !obj_ids.contains(&obj_id.as_str()) {
                            errors.push(format!(
                                "Trigger '{}' references unknown objective '{}'",
                                trigger.id, obj_id
                            ));
                        }
                    }
                    TriggerAction::ToggleMutator { mutator_index, .. } => {
                        if *mutator_index >= self.mutators.len() {
                            errors.push(format!(
                                "Trigger '{}' references mutator index {} but only {} mutators exist",
                                trigger.id,
                                mutator_index,
                                self.mutators.len()
                            ));
                        }
                    }
                    TriggerAction::PlayCutscene(_)
                    | TriggerAction::Hide(_)
                    | TriggerAction::Show(_)
                    | TriggerAction::MoveNpc { .. }
                    | TriggerAction::MoveHero { .. }
                    | TriggerAction::SayAs { .. }
                    | TriggerAction::AdvanceClock(_) => {
                        errors.push(format!(
                            "Trigger '{}' uses {:?}, which only works in explore scenes",
                            trigger.id, action
                        ));
                    }
                    TriggerAction::SetFlag(_)
                    | TriggerAction::PanCamera(_)
                    | TriggerAction::SetPersistentFlag(_)
                    | TriggerAction::SetTerrain { .. }
                    | TriggerAction::AreaDamage { .. }
                    | TriggerAction::Say(_)
                    | TriggerAction::Dialogue(_)
                    | TriggerAction::Choice { .. }
                    | TriggerAction::ClearFlag(_)
                    | TriggerAction::ClearPersistentFlag(_)
                    | TriggerAction::AddCounter(..)
                    | TriggerAction::SetCounter(..)
                    | TriggerAction::AddPersistentCounter(..)
                    | TriggerAction::SetPersistentCounter(..)
                    | TriggerAction::Busy { .. }
                    | TriggerAction::Wait(_)
                    | TriggerAction::CameraFocus(_)
                    | TriggerAction::Fade { .. }
                    | TriggerAction::Card { .. }
                    | TriggerAction::EndMission { .. }
                    | TriggerAction::If { .. } => {}
                }
            }
        }

        // A guide step that waits for something that never comes would stand on
        // the goal line for ever.
        for step in &self.guide {
            let mut conditions = Vec::new();
            step.when.visit(&mut |c| conditions.push(c));
            step.done.visit(&mut |c| conditions.push(c));
            for c in conditions {
                let known = match c {
                    TriggerCondition::WaveEliminated(wave) => wave_ids.contains(&wave.as_str()),
                    TriggerCondition::TriggerFired(id) | TriggerCondition::AfterTrigger { id, .. } => {
                        self.triggers.iter().any(|t| &t.id == id)
                    }
                    _ => true,
                };
                if !known {
                    errors.push(format!("Guide step '{}' waits for unknown {c:?}", step.text));
                }
            }
        }

        // Must have at least one primary objective that can complete.
        // HeroDied is a failure condition and never completes.
        if !self
            .objectives
            .iter()
            .any(|o| o.primary && !matches!(o.condition, ObjectiveCondition::HeroDied(_)))
        {
            errors.push(
                "Mission has no primary objectives that can complete (HeroDied only fails)"
                    .to_string(),
            );
        }

        // A HeroDied failure condition must watch a hero the mission spawns,
        // or it can never fire.
        for obj in &self.objectives {
            if let ObjectiveCondition::HeroDied(hero) = &obj.condition
                && !self.player_setup.heroes.iter().any(|h| h.hero_id == *hero)
            {
                errors.push(format!(
                    "Objective '{}' watches HeroDied({:?}) but player_setup spawns no such hero",
                    obj.id, hero
                ));
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn briefing_variants_pick_the_first_that_holds_and_empty_skips() {
        use crate::explore::{MemoryStore, ScriptStore};
        let mission: MissionDefinition = ron::from_str(
            r#"(id: "m", name: "M", act: 3, mission_index: 1,
                map: Inline(width: 1, height: 1, tiles: [Grass], elevation: [0]),
                player_setup: (heroes: [], units: [], buildings: [], starting_food: 0, starting_gpu: 0, starting_nfts: 0),
                enemy_waves: [], objectives: [], triggers: [], dialogue: [],
                briefing_text: "first pass", debrief_text: "",
                briefing_variants: [
                    (when: PersistentCounter(name: "m.failures", op: Ge, value: 6), text: "every trick told"),
                    (when: PersistentCounter(name: "m.failures", op: Ge, value: 1)),
                ])"#,
        )
        .unwrap();
        let mut store = MemoryStore::default();
        assert_eq!(mission.briefing_for(&store), "first pass");
        store.set_persistent_counter("m.failures", 2);
        assert_eq!(mission.briefing_for(&store), "");
        store.set_persistent_counter("m.failures", 6);
        assert_eq!(mission.briefing_for(&store), "every trick told");
    }

    use super::*;

    fn minimal_mission() -> MissionDefinition {
        MissionDefinition {
            id: "test".into(),
            name: "Test Mission".into(),
            act: 0,
            mission_index: 0,
            map: MissionMap::Inline {
                width: 2,
                height: 2,
                tiles: vec![TerrainType::Grass; 4],
                elevation: vec![0; 4],
            },
            player_setup: PlayerSetup {
                heroes: vec![HeroSpawn {
                    hero_id: HeroId::Kelpie,
                    position: GridPos::new(0, 0),
                    mission_critical: true,
                    player_id: 0,
                }],
                units: vec![],
                buildings: vec![],
                starting_food: 0,
                starting_gpu: 0,
                starting_nfts: 0,
            },
            enemy_waves: vec![EnemyWave {
                wave_id: "wave1".into(),
                trigger: WaveTrigger::Immediate,
                units: vec![UnitSpawn {
                    kind: UnitKind::Nuisance,
                    position: GridPos::new(1, 1),
                    player_id: 1,
                    look: None,
                }],
                ai_behavior: WaveAiBehavior::Idle,
                eyes: None,
                look: None,
            }],
            objectives: vec![MissionObjective {
                id: "obj1".into(),
                description: "Test objective".into(),
                primary: true,
                condition: ObjectiveCondition::EliminateAll,
            }],
            triggers: vec![ScriptedTrigger {
                id: "t1".into(),
                condition: TriggerCondition::AtTick(10),
                actions: vec![TriggerAction::ShowDialogue(vec![0])],
                once: true,
            }],
            dialogue: vec![DialogueLine {
                speaker: "Test".into(),
                text: "Hello".into(),
                voice_style: VoiceStyle::Normal,
                portrait: String::new(),
            }],
            briefing_text: "Test briefing".into(),
            debrief_text: "Test debrief".into(),
            ai_tool_tier: None,
            next_mission: NextMission::None,
            mutators: vec![],
            ..Default::default()
        }
    }

    #[test]
    fn ron_round_trip() {
        let mission = minimal_mission();
        let ron_str =
            ron::ser::to_string_pretty(&mission, ron::ser::PrettyConfig::default()).unwrap();
        let parsed: MissionDefinition = ron::from_str(&ron_str).unwrap();
        assert_eq!(parsed.id, "test");
        assert_eq!(parsed.name, "Test Mission");
        assert_eq!(parsed.objectives.len(), 1);
        assert_eq!(parsed.dialogue.len(), 1);
        assert!(parsed.mutators.is_empty());
    }

    #[test]
    fn validation_passes_for_valid_mission() {
        let mission = minimal_mission();
        assert!(mission.validate().is_ok());
    }

    #[test]
    fn validation_catches_bad_dialogue_index() {
        let mut mission = minimal_mission();
        mission.triggers[0].actions = vec![TriggerAction::ShowDialogue(vec![99])];
        let errs = mission.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.contains("dialogue index 99")));
    }

    #[test]
    fn validation_catches_bad_wave_reference() {
        let mut mission = minimal_mission();
        mission.triggers[0].actions = vec![TriggerAction::SpawnWave("nonexistent".into())];
        let errs = mission.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.contains("unknown wave")));
    }

    #[test]
    fn validation_catches_bad_objective_reference() {
        let mut mission = minimal_mission();
        mission.triggers[0].actions = vec![TriggerAction::CompleteObjective("nonexistent".into())];
        let errs = mission.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.contains("unknown objective")));
    }

    #[test]
    fn validation_catches_no_primary_objectives() {
        let mut mission = minimal_mission();
        mission.objectives[0].primary = false;
        let errs = mission.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.contains("no primary objectives")));
    }

    #[test]
    fn validation_catches_wrong_tile_count() {
        let mut mission = minimal_mission();
        mission.map = MissionMap::Inline {
            width: 3,
            height: 3,
            tiles: vec![TerrainType::Grass; 4],
            elevation: vec![0; 9],
        };
        let errs = mission.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.contains("Tile count")));
    }

    #[test]
    fn voice_style_serializes() {
        let line = DialogueLine {
            speaker: "Le Chat".into(),
            text: "Hello!".into(),
            voice_style: VoiceStyle::AiVoice,
            portrait: "portrait_le_chat".into(),
        };
        let ron_str = ron::to_string(&line).unwrap();
        let parsed: DialogueLine = ron::from_str(&ron_str).unwrap();
        assert_eq!(parsed.voice_style, VoiceStyle::AiVoice);
    }

    #[test]
    fn validate_single_pass_catches_all_action_errors() {
        let mut mission = minimal_mission();
        mission.triggers = vec![ScriptedTrigger {
            id: "multi_error".into(),
            condition: TriggerCondition::AtTick(1),
            actions: vec![
                TriggerAction::ShowDialogue(vec![42]),
                TriggerAction::SpawnWave("phantom_wave".into()),
                TriggerAction::CompleteObjective("phantom_obj".into()),
            ],
            once: true,
        }];
        let errs = mission.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.contains("dialogue index 42")));
        assert!(
            errs.iter()
                .any(|e| e.contains("unknown wave 'phantom_wave'"))
        );
        assert!(
            errs.iter()
                .any(|e| e.contains("unknown objective 'phantom_obj'"))
        );
        assert_eq!(errs.len(), 3);
    }

    #[test]
    fn next_mission_ron_round_trip() {
        let mut mission = minimal_mission();
        mission.next_mission = NextMission::Fixed("act1_m2".into());
        let ron_str =
            ron::ser::to_string_pretty(&mission, ron::ser::PrettyConfig::default()).unwrap();
        let parsed: MissionDefinition = ron::from_str(&ron_str).unwrap();
        assert!(matches!(parsed.next_mission, NextMission::Fixed(id) if id == "act1_m2"));
    }

    #[test]
    fn next_mission_branching_round_trip() {
        let mut mission = minimal_mission();
        mission.next_mission = NextMission::Branching {
            flag: "helped_rex".into(),
            on_true: "act3_ally".into(),
            on_false: "act3_rival".into(),
        };
        let ron_str =
            ron::ser::to_string_pretty(&mission, ron::ser::PrettyConfig::default()).unwrap();
        let parsed: MissionDefinition = ron::from_str(&ron_str).unwrap();
        match &parsed.next_mission {
            NextMission::Branching {
                flag,
                on_true,
                on_false,
            } => {
                assert_eq!(flag, "helped_rex");
                assert_eq!(on_true, "act3_ally");
                assert_eq!(on_false, "act3_rival");
            }
            _ => panic!("Expected Branching"),
        }
    }

    #[test]
    fn persistent_flag_condition_serializes() {
        let cond = TriggerCondition::PersistentFlag("murder_alliance".into());
        let ron_str = ron::to_string(&cond).unwrap();
        let parsed: TriggerCondition = ron::from_str(&ron_str).unwrap();
        assert!(matches!(parsed, TriggerCondition::PersistentFlag(s) if s == "murder_alliance"));
    }

    #[test]
    fn set_persistent_flag_action_serializes() {
        let action = TriggerAction::SetPersistentFlag("helped_rex".into());
        let ron_str = ron::to_string(&action).unwrap();
        let parsed: TriggerAction = ron::from_str(&ron_str).unwrap();
        assert!(matches!(parsed, TriggerAction::SetPersistentFlag(s) if s == "helped_rex"));
    }

    #[test]
    fn ai_tool_tier_defaults_to_none() {
        let mission = minimal_mission();
        assert!(mission.ai_tool_tier.is_none());
        let ron_str =
            ron::ser::to_string_pretty(&mission, ron::ser::PrettyConfig::default()).unwrap();
        let parsed: MissionDefinition = ron::from_str(&ron_str).unwrap();
        assert!(parsed.ai_tool_tier.is_none());
    }

    #[test]
    fn mutators_default_empty() {
        let ron_str = r#"(
            id: "test",
            name: "Test",
            act: 0,
            mission_index: 0,
            map: Generated(seed: 1, width: 32, height: 32),
            player_setup: (heroes: [], units: [], buildings: [], starting_food: 0, starting_gpu: 0, starting_nfts: 0),
            enemy_waves: [],
            objectives: [(id: "obj", description: "Win", primary: true, condition: EliminateAll)],
            triggers: [],
            dialogue: [],
            briefing_text: "",
            debrief_text: "",
        )"#;
        let parsed: MissionDefinition = ron::from_str(ron_str).unwrap();
        assert!(parsed.mutators.is_empty());
    }

    #[test]
    fn mission_with_mutators_round_trip() {
        use crate::mutator::MissionMutator;
        let mut mission = minimal_mission();
        mission.mutators = vec![
            MissionMutator::TimeLimit {
                max_ticks: 3000,
                warning_at: 2500,
            },
            MissionMutator::NoBuildMode,
        ];
        let ron_str =
            ron::ser::to_string_pretty(&mission, ron::ser::PrettyConfig::default()).unwrap();
        let parsed: MissionDefinition = ron::from_str(&ron_str).unwrap();
        assert_eq!(parsed.mutators.len(), 2);
    }

    #[test]
    fn validation_catches_bad_mutator_index() {
        use crate::mutator::MissionMutator;
        let mut mission = minimal_mission();
        mission.mutators = vec![MissionMutator::NoBuildMode];
        mission.triggers[0].actions = vec![TriggerAction::ToggleMutator {
            mutator_index: 5,
            active: false,
        }];
        let errs = mission.validate().unwrap_err();
        assert!(errs.iter().any(|e| e.contains("mutator index 5")));
    }

    #[test]
    fn validation_accepts_valid_mutator_index() {
        use crate::mutator::MissionMutator;
        let mut mission = minimal_mission();
        mission.mutators = vec![MissionMutator::NoBuildMode, MissionMutator::NoAiControl];
        mission.triggers[0].actions = vec![TriggerAction::ToggleMutator {
            mutator_index: 1,
            active: true,
        }];
        assert!(mission.validate().is_ok());
    }

    #[test]
    fn new_trigger_conditions_serialize() {
        let cond = TriggerCondition::Periodic {
            interval_ticks: 100,
            offset_ticks: 10,
        };
        let ron_str = ron::to_string(&cond).unwrap();
        let parsed: TriggerCondition = ron::from_str(&ron_str).unwrap();
        assert!(matches!(
            parsed,
            TriggerCondition::Periodic {
                interval_ticks: 100,
                ..
            }
        ));

        let cond2 = TriggerCondition::HazardLevel {
            hazard_type: "lava".into(),
            level: 3,
        };
        let ron_str2 = ron::to_string(&cond2).unwrap();
        let parsed2: TriggerCondition = ron::from_str(&ron_str2).unwrap();
        assert!(matches!(
            parsed2,
            TriggerCondition::HazardLevel { level: 3, .. }
        ));
    }

    #[test]
    fn new_trigger_actions_serialize() {
        let action = TriggerAction::ToggleMutator {
            mutator_index: 0,
            active: true,
        };
        let ron_str = ron::to_string(&action).unwrap();
        let parsed: TriggerAction = ron::from_str(&ron_str).unwrap();
        assert!(matches!(
            parsed,
            TriggerAction::ToggleMutator {
                mutator_index: 0,
                active: true
            }
        ));

        let action2 = TriggerAction::SetTerrain {
            positions: vec![GridPos::new(1, 2)],
            terrain: TerrainType::Rock,
        };
        let ron_str2 = ron::to_string(&action2).unwrap();
        let parsed2: TriggerAction = ron::from_str(&ron_str2).unwrap();
        assert!(matches!(parsed2, TriggerAction::SetTerrain { .. }));

        let action3 = TriggerAction::AreaDamage {
            center: GridPos::new(5, 5),
            radius: 3,
            damage: 50,
        };
        let ron_str3 = ron::to_string(&action3).unwrap();
        let parsed3: TriggerAction = ron::from_str(&ron_str3).unwrap();
        assert!(matches!(
            parsed3,
            TriggerAction::AreaDamage { damage: 50, .. }
        ));
    }

    #[test]
    fn parse_act5_m1_grotto_assembly_ron() {
        let ron_str = include_str!("../../../assets/campaign/act5_m1_grotto_assembly.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse act5_m1_grotto_assembly.ron");
        assert_eq!(mission.id, "act5_m1_grotto_assembly");
        assert_eq!(mission.act, 5);
        assert_eq!(mission.mission_index, 1);
        // Two heroes: Kelpie and TheEternal
        assert_eq!(mission.player_setup.heroes.len(), 2);
        // Four enemy waves
        assert_eq!(mission.enemy_waves.len(), 4);
        // Three objectives
        assert_eq!(mission.objectives.len(), 3);
        // Two mutators: Flooding + TimeLimit
        assert_eq!(mission.mutators.len(), 2);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::Flooding { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::TimeLimit { .. }
        ));
        // Triggers include flood activation and wave spawning
        assert!(mission.triggers.len() >= 8);
        // Dialogue lines
        assert_eq!(mission.dialogue.len(), 21);
        // Validate internal consistency
        mission.validate().expect("Mission validation failed");
    }

    #[test]
    fn parse_demo_canyon_ron() {
        let ron_str = include_str!("../../../assets/campaign/demo_canyon.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse demo_canyon.ron");
        assert_eq!(mission.id, "demo_canyon");
        assert_eq!(mission.name, "Canyon Battle");
        // Inline map: 80x48 = 3840 tiles
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 80);
                assert_eq!(*height, 48);
                assert_eq!(tiles.len(), 80 * 48);
                assert_eq!(elevation.len(), 80 * 48);
            }
            _ => panic!("Expected Inline map"),
        }
        // No heroes, no player units
        assert!(mission.player_setup.heroes.is_empty());
        assert!(mission.player_setup.units.is_empty());
        // Two buildings (TheBox for P0, TheBurrow for P1)
        assert_eq!(mission.player_setup.buildings.len(), 2);
        assert_eq!(
            mission.player_setup.buildings[0].kind,
            crate::components::BuildingKind::TheBox
        );
        assert_eq!(mission.player_setup.buildings[0].player_id, 0);
        assert_eq!(
            mission.player_setup.buildings[1].kind,
            crate::components::BuildingKind::TheBurrow
        );
        assert_eq!(mission.player_setup.buildings[1].player_id, 1);
        // Two waves (P0 army, P1 army)
        assert_eq!(mission.enemy_waves.len(), 2);
        assert_eq!(mission.enemy_waves[0].wave_id, "p0_army");
        assert_eq!(mission.enemy_waves[1].wave_id, "p1_army");
        // P0 army: 12 cat units
        assert_eq!(mission.enemy_waves[0].units.len(), 12);
        // P1 army: 14 mouse units
        assert_eq!(mission.enemy_waves[1].units.len(), 14);
        // Single EliminateAll objective
        assert_eq!(mission.objectives.len(), 1);
        assert!(mission.objectives[0].primary);
        assert!(matches!(
            mission.objectives[0].condition,
            ObjectiveCondition::EliminateAll
        ));
        // Zero resources
        assert_eq!(mission.player_setup.starting_food, 0);
        assert_eq!(mission.player_setup.starting_gpu, 0);
        assert_eq!(mission.player_setup.starting_nfts, 0);
        // Validates successfully
        mission.validate().expect("Demo canyon validation failed");
    }

    #[test]
    fn demo_canyon_map_terrain_distribution() {
        let ron_str = include_str!("../../../assets/campaign/demo_canyon.ron");
        let mission: MissionDefinition = ron::from_str(ron_str).unwrap();
        let MissionMap::Inline {
            tiles, elevation, ..
        } = &mission.map
        else {
            panic!("Expected Inline map");
        };
        // Rock walls exist (top and bottom rows)
        let rock_count = tiles.iter().filter(|t| **t == TerrainType::Rock).count();
        assert!(
            rock_count > 400,
            "Should have substantial rock walls, got {rock_count}"
        );
        // Water river exists
        let water_count = tiles.iter().filter(|t| **t == TerrainType::Water).count();
        assert!(
            water_count > 100,
            "Should have a river, got {water_count} water tiles"
        );
        // Shallows crossings exist
        let shallows_count = tiles
            .iter()
            .filter(|t| **t == TerrainType::Shallows)
            .count();
        assert!(
            shallows_count > 10,
            "Should have ford crossings, got {shallows_count} shallows"
        );
        // Road bridges exist
        let road_count = tiles.iter().filter(|t| **t == TerrainType::Road).count();
        assert!(
            road_count > 10,
            "Should have road bridges, got {road_count} road tiles"
        );
        // Elevation levels present
        let max_elev = *elevation.iter().max().unwrap();
        assert_eq!(max_elev, 2, "Should have elevation 2 for rock walls");
        let elev_1_count = elevation.iter().filter(|e| **e == 1).count();
        assert!(
            elev_1_count > 1000,
            "Plateaus should be elevation 1, got {elev_1_count}"
        );
    }

    #[test]
    fn parse_act3_m9_jinx_ron() {
        let ron_str = include_str!("../../../assets/campaign/act3_m9_jinx.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse act3_m9_jinx.ron");
        assert_eq!(mission.id, "act3_m9_jinx");
        assert_eq!(mission.act, 3);
        assert_eq!(mission.mission_index, 9);
        assert_eq!(mission.player_setup.heroes.len(), 1);
        assert_eq!(mission.enemy_waves.len(), 3);
        assert_eq!(mission.objectives.len(), 2);
        assert_eq!(mission.mutators.len(), 3);
        assert_eq!(mission.dialogue.len(), 12);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::WindStorm { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::RestrictedUnits { .. }
        ));
        assert!(matches!(
            mission.mutators[2],
            crate::mutator::MissionMutator::NoBuildMode
        ));
        assert!(
            matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "act3_m10_llama_perimeter")
        );
        mission
            .validate()
            .expect("Mission validation failed for act3_m9_jinx");
    }

    #[test]
    fn parse_act3_m10_llama_perimeter_ron() {
        let ron_str = include_str!("../../../assets/campaign/act3_m10_llama_perimeter.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse act3_m10_llama_perimeter.ron");
        assert_eq!(mission.id, "act3_m10_llama_perimeter");
        assert_eq!(mission.act, 3);
        assert_eq!(mission.mission_index, 10);
        assert_eq!(mission.player_setup.heroes.len(), 2);
        assert_eq!(mission.enemy_waves.len(), 5);
        assert_eq!(mission.objectives.len(), 3);
        assert_eq!(mission.mutators.len(), 2);
        assert_eq!(mission.dialogue.len(), 15);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::ResourceScarcity { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::SpeedMultiplier { .. }
        ));
        assert!(
            matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "act3_m11_junkyard")
        );
        mission
            .validate()
            .expect("Mission validation failed for act3_m10_llama_perimeter");
    }

    #[test]
    fn parse_act3_m11_junkyard_ron() {
        let ron_str = include_str!("../../../assets/campaign/act3_m11_junkyard.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse act3_m11_junkyard.ron");
        assert_eq!(mission.id, "act3_m11_junkyard");
        assert_eq!(mission.act, 3);
        assert_eq!(mission.mission_index, 11);
        assert_eq!(mission.player_setup.heroes.len(), 2);
        assert_eq!(mission.enemy_waves.len(), 5);
        assert_eq!(mission.objectives.len(), 3);
        assert_eq!(mission.mutators.len(), 3);
        assert_eq!(mission.dialogue.len(), 15);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::DamageZone { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::Tremors { .. }
        ));
        assert!(matches!(
            mission.mutators[2],
            crate::mutator::MissionMutator::AiOnlyControl { tool_tier: 2 }
        ));
        assert!(
            matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "act3_m12_rexs_truth")
        );
        mission
            .validate()
            .expect("Mission validation failed for act3_m11_junkyard");
    }

    #[test]
    fn parse_act3_m12_rexs_truth_ron() {
        let ron_str = include_str!("../../../assets/campaign/act3_m12_rexs_truth.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse act3_m12_rexs_truth.ron");
        assert_eq!(mission.id, "act3_m12_rexs_truth");
        assert_eq!(mission.act, 3);
        assert_eq!(mission.mission_index, 12);
        assert_eq!(mission.player_setup.heroes.len(), 2);
        assert_eq!(mission.enemy_waves.len(), 2);
        assert_eq!(mission.objectives.len(), 2);
        assert_eq!(mission.mutators.len(), 1);
        assert_eq!(mission.dialogue.len(), 20);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::VoiceOnlyControl {
                ai_enabled: true,
                ..
            }
        ));
        assert!(matches!(
            mission.next_mission,
            NextMission::Branching { .. }
        ));
        mission
            .validate()
            .expect("Mission validation failed for act3_m12_rexs_truth");
    }

    #[test]
    fn parse_act3_m13_escape_parliament_ron() {
        let ron_str = include_str!("../../../assets/campaign/act3_m13_escape_parliament.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse act3_m13_escape_parliament.ron");
        assert_eq!(mission.id, "act3_m13_escape_parliament");
        assert_eq!(mission.act, 3);
        assert_eq!(mission.mission_index, 13);
        assert_eq!(mission.player_setup.heroes.len(), 1);
        assert_eq!(mission.enemy_waves.len(), 4);
        assert_eq!(mission.objectives.len(), 2);
        assert_eq!(mission.mutators.len(), 2);
        assert_eq!(mission.dialogue.len(), 12);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::LavaRise { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::SpeedMultiplier { .. }
        ));
        assert!(
            matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "dream_office")
        );
        mission
            .validate()
            .expect("Mission validation failed for act3_m13_escape_parliament");
    }

    #[test]
    fn hero_spawn_player_id_default_zero() {
        let ron_str = r#"(
            hero_id: Kelpie,
            position: (x: 5, y: 5),
            mission_critical: false,
        )"#;
        let parsed: HeroSpawn = ron::from_str(ron_str).unwrap();
        assert_eq!(parsed.player_id, 0);
    }

    #[test]
    fn hero_spawn_player_id_round_trip() {
        let spawn = HeroSpawn {
            hero_id: HeroId::KingRingtail,
            position: GridPos::new(10, 20),
            mission_critical: false,
            player_id: 1,
        };
        let ron_str = ron::to_string(&spawn).unwrap();
        let parsed: HeroSpawn = ron::from_str(&ron_str).unwrap();
        assert_eq!(parsed.player_id, 1);
        assert_eq!(parsed.hero_id, HeroId::KingRingtail);
    }

    // -----------------------------------------------------------------------
    // Campaign map tests: Prologue + Pond Defense
    // -----------------------------------------------------------------------

    /// Helper: check that a position's terrain is passable (not Rock or Water).
    fn assert_passable(tiles: &[TerrainType], width: u32, x: i32, y: i32, label: &str) {
        let idx = (y as u32 * width + x as u32) as usize;
        let t = tiles[idx];
        assert!(
            t != TerrainType::Rock && t != TerrainType::Water,
            "{label}: position ({x},{y}) is on impassable {t:?}"
        );
    }

    fn load_prologue() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/prologue.ron");
        ron::from_str(ron_str).expect("Failed to parse prologue.ron")
    }

    fn load_pond_defense() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act1_m1_pond_defense.ron");
        ron::from_str(ron_str).expect("Failed to parse act1_m1_pond_defense.ron")
    }

    /// Assert all heroes, player units, and wave positions are on passable terrain.
    fn assert_all_positions_passable(mission: &MissionDefinition) {
        let MissionMap::Inline { width, tiles, .. } = &mission.map else {
            panic!("Expected Inline map");
        };
        let w = *width;
        for hero in &mission.player_setup.heroes {
            assert_passable(
                tiles,
                w,
                hero.position.x,
                hero.position.y,
                &format!("hero {:?}", hero.hero_id),
            );
        }
        for unit in &mission.player_setup.units {
            assert_passable(
                tiles,
                w,
                unit.position.x,
                unit.position.y,
                &format!("player unit {:?}", unit.kind),
            );
        }
        for wave in &mission.enemy_waves {
            for unit in &wave.units {
                assert_passable(
                    tiles,
                    w,
                    unit.position.x,
                    unit.position.y,
                    &format!("wave '{}' unit", wave.wave_id),
                );
            }
            if let WaveAiBehavior::AttackMove(pos) = &wave.ai_behavior {
                assert_passable(
                    tiles,
                    w,
                    pos.x,
                    pos.y,
                    &format!("wave '{}' attack_move target", wave.wave_id),
                );
            }
        }
    }

    #[test]
    fn parse_prologue_ron() {
        let mission = load_prologue();
        assert_eq!(mission.id, "prologue");
        assert_eq!(mission.act, 0);
        assert_eq!(mission.mission_index, 0);
        assert_eq!(mission.player_setup.heroes.len(), 1);
        assert_eq!(mission.player_setup.heroes[0].hero_id, HeroId::Kelpie);
        assert!(mission.player_setup.heroes[0].mission_critical);
        assert_eq!(mission.enemy_waves.len(), 3);
        assert_eq!(mission.enemy_waves[0].wave_id, "initial_ferals");
        assert_eq!(mission.enemy_waves[1].wave_id, "flanking_wave");
        assert_eq!(mission.enemy_waves[2].wave_id, "pack_leader");
        assert_eq!(mission.objectives.len(), 3);
        assert_eq!(mission.dialogue.len(), 40);
        assert_eq!(mission.triggers.len(), 12);
        mission.validate().expect("Prologue validation failed");
    }

    #[test]
    fn prologue_has_inline_map() {
        let mission = load_prologue();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 48);
                assert_eq!(*height, 48);
                assert_eq!(tiles.len(), 48 * 48);
                assert_eq!(elevation.len(), 48 * 48);
            }
            _ => panic!("Expected Inline map for prologue"),
        }
    }

    #[test]
    fn prologue_terrain_distribution() {
        let mission = load_prologue();
        let MissionMap::Inline {
            tiles, elevation, ..
        } = &mission.map
        else {
            panic!("Expected Inline map");
        };
        let rock_count = tiles.iter().filter(|t| **t == TerrainType::Rock).count();
        assert!(
            rock_count > 300,
            "Should have rock border, got {rock_count}"
        );
        let water_count = tiles.iter().filter(|t| **t == TerrainType::Water).count();
        assert!(
            water_count > 50,
            "Should have river water, got {water_count}"
        );
        let shallows_count = tiles
            .iter()
            .filter(|t| **t == TerrainType::Shallows)
            .count();
        assert!(
            shallows_count > 40,
            "Should have ford crossings, got {shallows_count}"
        );
        let ruins_count = tiles
            .iter()
            .filter(|t| **t == TerrainType::TechRuins)
            .count();
        assert!(
            ruins_count >= 6,
            "Should have tech ruins, got {ruins_count}"
        );
        let max_elev = *elevation.iter().max().unwrap();
        assert_eq!(max_elev, 2, "Should have elevation 2 for rock walls");
        let elev_1_count = elevation.iter().filter(|e| **e == 1).count();
        assert!(
            elev_1_count > 400,
            "East bank should be elevation 1, got {elev_1_count}"
        );
    }

    #[test]
    fn prologue_positions_on_passable_terrain() {
        let mission = load_prologue();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn parse_pond_defense_ron() {
        let mission = load_pond_defense();
        assert_eq!(mission.id, "act1_m1_pond_defense");
        assert_eq!(mission.act, 1);
        assert_eq!(mission.mission_index, 1);
        assert_eq!(mission.player_setup.heroes.len(), 2);
        assert_eq!(mission.player_setup.units.len(), 6);
        assert_eq!(mission.enemy_waves.len(), 3);
        assert_eq!(mission.objectives.len(), 2);
        assert_eq!(mission.dialogue.len(), 18);
        assert_eq!(mission.player_setup.starting_food, 100);
        mission.validate().expect("Pond defense validation failed");
    }

    #[test]
    fn pond_defense_has_inline_map() {
        let mission = load_pond_defense();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 48);
                assert_eq!(*height, 48);
                assert_eq!(tiles.len(), 48 * 48);
                assert_eq!(elevation.len(), 48 * 48);
            }
            _ => panic!("Expected Inline map for pond defense"),
        }
    }

    #[test]
    fn pond_defense_terrain_distribution() {
        let mission = load_pond_defense();
        let MissionMap::Inline {
            tiles, elevation, ..
        } = &mission.map
        else {
            panic!("Expected Inline map");
        };
        let rock_count = tiles.iter().filter(|t| **t == TerrainType::Rock).count();
        assert!(
            rock_count > 300,
            "Should have rock border, got {rock_count}"
        );
        let water_count = tiles.iter().filter(|t| **t == TerrainType::Water).count();
        assert!(
            water_count >= 18,
            "Should have pond water, got {water_count}"
        );
        let shallows_count = tiles
            .iter()
            .filter(|t| **t == TerrainType::Shallows)
            .count();
        assert!(
            shallows_count > 20,
            "Should have shallows rings, got {shallows_count}"
        );
        let forest_count = tiles.iter().filter(|t| **t == TerrainType::Forest).count();
        assert!(
            forest_count > 200,
            "Should have forest corridors, got {forest_count}"
        );
        let ruins_count = tiles
            .iter()
            .filter(|t| **t == TerrainType::TechRuins)
            .count();
        assert!(
            ruins_count >= 9,
            "Should have tech ruins, got {ruins_count}"
        );
        let max_elev = *elevation.iter().max().unwrap();
        assert_eq!(max_elev, 2, "Should have elevation 2 for rock walls");
        let elev_1_count = elevation.iter().filter(|e| **e == 1).count();
        assert!(
            elev_1_count > 200,
            "Player base should be elevation 1, got {elev_1_count}"
        );
    }

    #[test]
    fn pond_defense_positions_on_passable_terrain() {
        let mission = load_pond_defense();
        assert_all_positions_passable(&mission);
    }

    // ── Act 1 M2-M4 inline map tests ─────────────────────────────────────

    fn load_act1_m2() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act1_m2_dead_drop.ron");
        ron::from_str(ron_str).expect("Failed to parse act1_m2_dead_drop.ron")
    }

    fn load_act1_m3() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act1_m3_counter_raid.ron");
        ron::from_str(ron_str).expect("Failed to parse act1_m3_counter_raid.ron")
    }

    fn load_act1_m4() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act1_m4_envoy.ron");
        ron::from_str(ron_str).expect("Failed to parse act1_m4_envoy.ron")
    }

    #[test]
    fn parse_act1_m2_dead_drop_ron() {
        let mission = load_act1_m2();
        assert_eq!(mission.id, "act1_m2_dead_drop");
        assert_eq!(mission.act, 1);
        assert_eq!(mission.mission_index, 2);
        mission.validate().expect("M2 validation failed");
    }

    #[test]
    fn act1_m2_has_inline_map() {
        let mission = load_act1_m2();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 48);
                assert_eq!(*height, 48);
                assert_eq!(tiles.len(), 48 * 48);
                assert_eq!(elevation.len(), 48 * 48);
            }
            _ => panic!("Expected Inline map for M2"),
        }
    }

    #[test]
    fn act1_m2_positions_on_passable_terrain() {
        let mission = load_act1_m2();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn parse_act1_m3_counter_raid_ron() {
        let mission = load_act1_m3();
        assert_eq!(mission.id, "act1_m3_counter_raid");
        assert_eq!(mission.act, 1);
        assert_eq!(mission.mission_index, 3);
        mission.validate().expect("M3 validation failed");
    }

    #[test]
    fn act1_m3_has_inline_map() {
        let mission = load_act1_m3();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 64);
                assert_eq!(*height, 64);
                assert_eq!(tiles.len(), 64 * 64);
                assert_eq!(elevation.len(), 64 * 64);
            }
            _ => panic!("Expected Inline map for M3"),
        }
    }

    #[test]
    fn act1_m3_positions_on_passable_terrain() {
        let mission = load_act1_m3();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn parse_act1_m4_envoy_ron() {
        let mission = load_act1_m4();
        assert_eq!(mission.id, "act1_m4_envoy");
        assert_eq!(mission.act, 1);
        assert_eq!(mission.mission_index, 4);
        mission.validate().expect("M4 validation failed");
    }

    #[test]
    fn act1_m4_has_inline_map() {
        let mission = load_act1_m4();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 64);
                assert_eq!(*height, 48);
                assert_eq!(tiles.len(), 64 * 48);
                assert_eq!(elevation.len(), 64 * 48);
            }
            _ => panic!("Expected Inline map for M4"),
        }
    }

    #[test]
    fn act1_m4_positions_on_passable_terrain() {
        let mission = load_act1_m4();
        assert_all_positions_passable(&mission);
    }

    // ── Act 2 M5-M8 inline map tests ─────────────────────────────────────

    fn load_act2_m5() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act2_m5_false_front.ron");
        ron::from_str(ron_str).expect("Failed to parse act2_m5_false_front.ron")
    }

    fn load_act2_m6() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act2_m6_triangulation.ron");
        ron::from_str(ron_str).expect("Failed to parse act2_m6_triangulation.ron")
    }

    fn load_act2_m7() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act2_m7_rexs_whisper.ron");
        ron::from_str(ron_str).expect("Failed to parse act2_m7_rexs_whisper.ron")
    }

    fn load_act2_m8() -> MissionDefinition {
        let ron_str = include_str!("../../../assets/campaign/act2_m8_oath_breaker.ron");
        ron::from_str(ron_str).expect("Failed to parse act2_m8_oath_breaker.ron")
    }

    #[test]
    fn parse_act2_m5_false_front_ron() {
        let mission = load_act2_m5();
        assert_eq!(mission.id, "act2_m5_false_front");
        assert_eq!(mission.act, 2);
        assert_eq!(mission.mission_index, 5);
        assert_eq!(mission.player_setup.heroes.len(), 2);
        assert_eq!(mission.player_setup.units.len(), 10);
        assert_eq!(mission.enemy_waves.len(), 4);
        assert_eq!(mission.objectives.len(), 3);
        assert_eq!(mission.mutators.len(), 2);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::DenseFog { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::TimeLimit { .. }
        ));
        assert!(
            matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "act2_m6_triangulation")
        );
        mission
            .validate()
            .expect("Mission validation failed for act2_m5_false_front");
    }

    #[test]
    fn act2_m5_has_inline_map() {
        let mission = load_act2_m5();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 48);
                assert_eq!(*height, 48);
                assert_eq!(tiles.len(), 48 * 48);
                assert_eq!(elevation.len(), 48 * 48);
            }
            _ => panic!("Expected Inline map for M5"),
        }
    }

    #[test]
    fn act2_m5_positions_on_passable_terrain() {
        let mission = load_act2_m5();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn parse_act2_m6_triangulation_ron() {
        let mission = load_act2_m6();
        assert_eq!(mission.id, "act2_m6_triangulation");
        assert_eq!(mission.act, 2);
        assert_eq!(mission.mission_index, 6);
        assert_eq!(mission.player_setup.heroes.len(), 2);
        assert_eq!(mission.player_setup.units.len(), 10);
        assert_eq!(mission.enemy_waves.len(), 5);
        assert_eq!(mission.objectives.len(), 3);
        assert_eq!(mission.mutators.len(), 2);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::Tremors { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::TimeLimit { .. }
        ));
        assert!(
            matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "act2_m7_rexs_whisper")
        );
        mission
            .validate()
            .expect("Mission validation failed for act2_m6_triangulation");
    }

    #[test]
    fn act2_m6_has_inline_map() {
        let mission = load_act2_m6();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 48);
                assert_eq!(*height, 48);
                assert_eq!(tiles.len(), 48 * 48);
                assert_eq!(elevation.len(), 48 * 48);
            }
            _ => panic!("Expected Inline map for M6"),
        }
    }

    #[test]
    fn act2_m6_positions_on_passable_terrain() {
        let mission = load_act2_m6();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn parse_act2_m7_rexs_whisper_ron() {
        let mission = load_act2_m7();
        assert_eq!(mission.id, "act2_m7_rexs_whisper");
        assert_eq!(mission.act, 2);
        assert_eq!(mission.mission_index, 7);
        assert_eq!(mission.player_setup.heroes.len(), 2);
        assert_eq!(mission.player_setup.units.len(), 18);
        assert_eq!(mission.enemy_waves.len(), 6);
        assert_eq!(mission.objectives.len(), 3);
        assert_eq!(mission.mutators.len(), 2);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::Tremors { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::DamageMultiplier { .. }
        ));
        assert!(
            matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "act2_m8_oath_breaker")
        );
        mission
            .validate()
            .expect("Mission validation failed for act2_m7_rexs_whisper");
    }

    #[test]
    fn act2_m7_has_inline_map() {
        let mission = load_act2_m7();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 64);
                assert_eq!(*height, 64);
                assert_eq!(tiles.len(), 64 * 64);
                assert_eq!(elevation.len(), 64 * 64);
            }
            _ => panic!("Expected Inline map for M7"),
        }
    }

    #[test]
    fn act2_m7_positions_on_passable_terrain() {
        let mission = load_act2_m7();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn parse_act2_m8_oath_breaker_ron() {
        let mission = load_act2_m8();
        assert_eq!(mission.id, "act2_m8_oath_breaker");
        assert_eq!(mission.act, 2);
        assert_eq!(mission.mission_index, 8);
        assert_eq!(mission.player_setup.heroes.len(), 1);
        assert_eq!(mission.player_setup.units.len(), 4);
        assert_eq!(mission.enemy_waves.len(), 4);
        assert_eq!(mission.objectives.len(), 2);
        assert_eq!(mission.mutators.len(), 4);
        assert!(matches!(
            mission.mutators[0],
            crate::mutator::MissionMutator::DenseFog { .. }
        ));
        assert!(matches!(
            mission.mutators[1],
            crate::mutator::MissionMutator::RestrictedUnits { .. }
        ));
        assert!(matches!(
            mission.mutators[2],
            crate::mutator::MissionMutator::NoBuildMode
        ));
        assert!(matches!(
            mission.mutators[3],
            crate::mutator::MissionMutator::NoAiControl
        ));
        assert!(matches!(mission.next_mission, NextMission::Fixed(ref id) if id == "act3_m9_jinx"));
        mission
            .validate()
            .expect("Mission validation failed for act2_m8_oath_breaker");
    }

    #[test]
    fn act2_m8_has_inline_map() {
        let mission = load_act2_m8();
        match &mission.map {
            MissionMap::Inline {
                width,
                height,
                tiles,
                elevation,
            } => {
                assert_eq!(*width, 48);
                assert_eq!(*height, 64);
                assert_eq!(tiles.len(), 48 * 64);
                assert_eq!(elevation.len(), 48 * 64);
            }
            _ => panic!("Expected Inline map for M8"),
        }
    }

    #[test]
    fn act2_m8_positions_on_passable_terrain() {
        let mission = load_act2_m8();
        assert_all_positions_passable(&mission);
    }

    // -----------------------------------------------------------------------
    // Dream sequence mission parse tests
    // -----------------------------------------------------------------------

    #[test]
    fn dream_office_ron_parses() {
        let ron_str = include_str!("../../../assets/campaign/dream_office.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse dream_office.ron");
        assert_eq!(mission.id, "dream_office");
        assert_eq!(mission.act, 3);
        // First pass: the lake. After a failed Strait (the wake sets the
        // flag): straight back to the Strait.
        assert!(matches!(
            mission.next_mission,
            NextMission::Branching { ref flag, ref on_true, ref on_false }
                if flag == "dream_strait.looping" && on_true == "dream_strait" && on_false == "dream_lake"
        ));
        // Must have DreamSequence mutator with Office scene type
        assert!(mission.mutators.iter().any(|m| matches!(
            m,
            crate::mutator::MissionMutator::DreamSequence {
                scene_type: crate::mutator::DreamSceneType::Office,
                ..
            }
        )));
        // Inline map dimensions
        if let MissionMap::Inline { width, height, ref tiles, ref elevation } = mission.map {
            assert_eq!(width, 112);
            assert_eq!(height, 84);
            assert_eq!(tiles.len(), (width * height) as usize);
            assert_eq!(elevation.len(), (width * height) as usize);
        } else {
            panic!("Expected Inline map for dream_office");
        }
        assert_eq!(mission.dialogue.len(), 12, "the rant");
        mission.validate().expect("dream_office validation failed");
    }

    #[test]
    fn dream_office_hero_on_passable_terrain() {
        let ron_str = include_str!("../../../assets/campaign/dream_office.ron");
        let mission: MissionDefinition = ron::from_str(ron_str).unwrap();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn dream_lake_ron_parses() {
        let ron_str = include_str!("../../../assets/campaign/dream_lake.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse dream_lake.ron");
        assert_eq!(mission.id, "dream_lake");
        assert_eq!(mission.act, 3);
        assert!(matches!(
            mission.next_mission,
            NextMission::Fixed(ref id) if id == "dream_strait_prelude"
        ));
        // Must have DreamSequence mutator with Lake scene type
        assert!(mission.mutators.iter().any(|m| matches!(
            m,
            crate::mutator::MissionMutator::DreamSequence {
                scene_type: crate::mutator::DreamSceneType::Lake,
                ..
            }
        )));
        // Regression: a HeroReachesPos objective ended the mission on the same
        // tick Kell reached Claude, before her dialogue could play. The
        // explore scene completes this objective after the dialogue.
        assert!(mission.objectives.iter().all(|o| matches!(
            o.condition,
            ObjectiveCondition::Manual
        )));
        // Claude dialogue: refuses, then helps.
        assert_eq!(mission.dialogue.len(), 8);
        mission.validate().expect("dream_lake validation failed");
    }

    #[test]
    fn dream_lake_hero_on_passable_terrain() {
        let ron_str = include_str!("../../../assets/campaign/dream_lake.ron");
        let mission: MissionDefinition = ron::from_str(ron_str).unwrap();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn dream_strait_ron_parses() {
        let ron_str = include_str!("../../../assets/campaign/dream_strait.ron");
        let mission: MissionDefinition =
            ron::from_str(ron_str).expect("Failed to parse dream_strait.ron");
        assert_eq!(mission.id, "dream_strait");
        assert_eq!(mission.act, 3);
        assert!(matches!(
            mission.next_mission,
            NextMission::Fixed(ref id) if id == "act4_m14_junkyard_fort"
        ));
        // Must have DreamSequence mutator with Strait scene type
        assert!(mission.mutators.iter().any(|m| matches!(
            m,
            crate::mutator::MissionMutator::DreamSequence {
                scene_type: crate::mutator::DreamSceneType::Strait,
                ..
            }
        )));
        // 300x60 map
        if let MissionMap::Inline { width, height, .. } = &mission.map {
            assert_eq!(*width, 300);
            assert_eq!(*height, 60);
        } else {
            panic!("Expected inline map");
        }
        assert_eq!(mission.dialogue.len(), 11);
        mission.validate().expect("dream_strait validation failed");

        // Pre-mission scene: the briefing renders Kell clearing the C2 floor and
        // delivering the Mass Effect 2 reference. This text plays right before
        // the mission proper begins.
        assert!(
            mission.briefing_text.contains("I am assuming direct control."),
            "briefing_text must include the iconic line, got: {:?}",
            mission.briefing_text
        );
        assert!(
            mission.briefing_text.to_lowercase().contains("off your console")
                || mission.briefing_text.to_lowercase().contains("clear the floor"),
            "briefing_text must include the operator dismissal, got: {:?}",
            mission.briefing_text
        );
    }

    #[test]
    fn dream_strait_prelude_ron_parses() {
        let ron_str = include_str!("../../../assets/campaign/dream_strait_prelude.ron");
        let mission: MissionDefinition = ron::from_str(ron_str)
            .expect("Failed to parse dream_strait_prelude.ron");
        assert_eq!(mission.id, "dream_strait_prelude");
        assert_eq!(mission.act, 3);
        assert!(matches!(
            mission.next_mission,
            NextMission::Fixed(ref id) if id == "dream_strait"
        ));
        // Same map dimensions as the full strait.
        if let MissionMap::Inline { width, height, .. } = &mission.map {
            assert_eq!(*width, 300);
            assert_eq!(*height, 60);
        } else {
            panic!("Expected inline map");
        }
        // Must have the StraitPrelude scene type — this is what the engine
        // branches on to spawn ally lances and disable code powers.
        assert!(mission.mutators.iter().any(|m| matches!(
            m,
            crate::mutator::MissionMutator::DreamSequence {
                scene_type: crate::mutator::DreamSceneType::StraitPrelude,
                ..
            }
        )));
        mission.validate().expect("dream_strait_prelude validation failed");
    }
}
