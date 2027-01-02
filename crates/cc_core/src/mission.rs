//! The campaign mission format (`assets/campaign/<id>.ron`).
//!
//! How to build a mission that somebody new understands and can win. Two files
//! to copy from: `act1_m1_pond_defense.ron` (raids, a split army, help the
//! player picks) and `act1_m2_dead_drop.ron` (lookouts, a scene, a run home).
//!
//! - **Map**: `map: Drawn(rows: [..])`, a letter a tile; the letters stand above
//!   it in both files. `scenery` stands pictures from `assets/sprites/scenery`
//!   on it, made by `tools/draw_scenery.py`.
//! - **Guide**: one [`GuideStep`] at a time on the goal line. `text` is what to
//!   do, `hint` begins with the click that does it ("Right-click ..."), `done`
//!   ends it. The arrow and the count are read from `done`; `mark` overrides the
//!   arrow. Whatever the player may do in another order needs a second way out:
//!   `done: Any([..])`.
//! - **Time**: ten ticks are a second. Count from what happened
//!   (`AfterTrigger`), not from the start (`AtTick`).
//! - **Talk** never gets in the way of play. What to do stands in the guide, so
//!   that a mission can be won by somebody who reads nothing else; a talk is
//!   the story and the jokes. There are three places for it:
//!   - *In play*, one short line at the edge of the screen. `Shout(3)` is about
//!     this fight and comes in it, if nobody spoke just now. `Talk([4, 5])` waits
//!     for a lull, and is left out when none comes soon. Two lines at most, and
//!     none longer than [`LONGEST_LINE`]: `talk_in_the_way` says so, in a test.
//!   - *On the stage*, `Scene` and `Burst`: before the first order (a trigger
//!     `AtTick` of up to [`FIRST_TICKS`], the clock waits for it) and after the
//!     last one (the mission is won, or a trigger said `LastOrder`). `PanCamera`
//!     moves the view only there; in play it rings on the small map. One press
//!     skips all of it.
//!   - *On the cards*: `briefing_talk` under the briefing, `EndCard([6, 7])` on
//!     the card at the end. That is the place for what needs reading.
//! - **Questions**: `Choice` stands at the edge while the fight goes on, and sets
//!   the flag `<id>.<option>` for a trigger to act on. With `waits: 200` the first
//!   answer is taken after twenty seconds: say it there, and put the answer first
//!   that somebody would want who does not look. `only_while` takes it away when
//!   it is about nothing any more.
//! - **Waves**: `Hunt` comes to the player. `Raid(place)` goes there first, then
//!   hunts. `Idle` stands until somebody comes within six tiles; `Defend` never
//!   leaves its tile; a `Backdrop` is only looked at. A wave of player 0 is help. `SendWave` sends one off later:
//!   to `Fight`, to `Run`, or to `Leave` the map.
//! - **Lookouts**: `eyes: Some(4)` on a wave that is `Idle` or on `Patrol`. The
//!   ring they see is drawn. Who stays in it gives them the alarm (counter
//!   `alarms`) and the wave hunts. Among trees and standing still one is hidden.
//! - **Contacts**: `contact: Some((made_up: true, heard: 10))` on a wave. Red
//!   marks show it through the fog, true or not. Who comes near finds out, and
//!   Kelpie hears it from `heard` tiles away; then `known.<wave>` is a flag.
//! - **Ground**: a building with `bars: true` (a hedge, a gate) shuts the tile
//!   it stands on until it falls, and with it all pieces of one `door`.
//!   `armed: true` makes a tower shoot. `CaveIn`
//!   shuts a tunnel for good. Badgers who stand for five seconds are dug in and
//!   take a third less.
//! - **Birds**: with `birds_fly: true` the Murder's birds go straight over rock
//!   and water, and who walks goes round. A wave that is to `Flit` sits on one
//!   of its perches and flies to another when somebody comes near; once the
//!   player's units stand at all the others, `caught.<wave>` is a flag.
//! - **Glitter** (`glitter`, or `Glitter` in a trigger) dazes whoever steps into
//!   it. Magpies and Jinx pick it up. Counters `glitter.sprung` and
//!   `glitter.taken`. Jinx drops some of her own when enemies are after her.
//! - **Junk**: `GrowWave` makes what lives of a wave stronger and larger.
//!   `Load` puts a picture on its back. With `raises_fallen: Some("<wave>")`
//!   who falls near that wave gets up again on its side.
//! - **A base**: a worker of any side builds (`builds` says what, and with it
//!   which buttons the build menu shows) and fetches from the `deposits`; one
//!   who has worked once goes back to it by itself. `salvage: 25`: who falls of
//!   the enemies is scrap worth a quarter of its price. `sturdy: 250` makes
//!   houses stand longer, and Grease Monkeys mend those near them. `heroes_stand: 300`
//!   does it for the player's heroes, where a mission has to be kind. Ask with `Built`, `Has`
//!   and `Working`. `RememberBase("yards")` at the end of one mission and
//!   `base: Some("yards")` in the next: the same houses stand there again.
//!   `raises_for_me: Some(KingRingtail)`: enemies who fall near him get up as
//!   the player's.
//!   `yards` are places held by what stands there: one whose last house falls is
//!   lost (`lost.<id>`), seen on the map, and won back by building there again.
//! - **Steps that go wrong**: `over` ends a step without "Done" (a raid comes
//!   between; list what is left again after it), `lost` ends it in red. A tower
//!   is `done` when it stands; while it rises `hints` can say so.
//! - **Somebody to look after** (`charges`) has a ring, a name and a bar.
//! - **Sides**: a `Backdrop` hurts nobody and nobody hurts it, so it also
//!   stands in for the people of a scene. `ChangeSide` turns a hero or a wave
//!   over to another player. `captives: true` on the mission: nobody dies, who
//!   is beaten lies bound.
//! - **Water**: with `swim: true` Kelpie, the Eternal and all of Croak swim:
//!   deep water is open to them, in any water they are quick and heal, and who
//!   keeps still in deep water is under and not seen. Everybody else wades.
//!   `Flood` lets the water rise or fall from a spring over all ground that is
//!   no higher. Deep water that comes over somebody who cannot swim takes them.
//! - **Levers**: a building with `lever: Some((name: "west", rest: 400, work: 12))`
//!   does something when the player sends somebody to it: after so many ticks of
//!   work the flag `lever.west` is set, a trigger acts on it and clears it. Then
//!   it rests. Enemies close to it stop the work (`hindered.west`), but they
//!   cannot break it. With `when`, who was sent waits there for the moment.
//! - **Stations** are places where somebody can do something, with a ring and a
//!   word over them: `stations: [(name: "wall", word: "THE WALL", at: ..)]`. Any
//!   order there sets the flag `lever.wall`, also for who stands there already,
//!   and so does standing there for eight seconds.
//! - **Begin in the middle**: `starts: [(when: .., at: ..)]` puts the player's
//!   units elsewhere, say where the last try was lost. The triggers and steps
//!   for what is over have to ask the same question.
//! - **Units help themselves** (`cc_sim::campaign::instincts`): they fight back,
//!   keep apart, walk at one pace and recover out of the fight. A hero who falls
//!   gets up when a friend stands by; the mission is lost only when nobody can.
//! - **The end**: a won mission closes after two seconds, or after the scene that
//!   its end set off. One with a timed wave to come is not won yet. A retry skips
//!   the lines already heard, and
//!   `PersistentCounter("<id>.failures")` can send more help. `failure_variants`
//!   say what this defeat teaches: ask how far it went (`TriggerFired`), what
//!   still stands, and whether a trick was used (counter `tricks.Hairball`).
//! - **Rest**: who is not bitten heals. A hint for `Tired(50)` says so before
//!   the next fight.
//!
//! Then `cargo run --example mission_walk -- <id> --log` plays it like a
//! newcomer and prints when each trigger fired, the losses and the end.

use serde::{Deserialize, Serialize};

use crate::components::{BuildingKind, Look, ResourceType, UnitKind};
use crate::coords::GridPos;
use crate::hero::HeroId;
use crate::mutator::{MissionMutator, is_dream_mission};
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
    /// Lines that stand under the briefing, each with the face of its speaker.
    #[serde(default)]
    pub briefing_talk: Vec<usize>,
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
    /// They are to be caught, not killed: who is beaten lies there bound. The
    /// player's get up when a friend stands by, the others once, by themselves,
    /// after a while. Lost when nobody of the player's stands.
    #[serde(default)]
    pub captives: bool,
    /// Not a fight: who stands about leaves enemies alone until one of them
    /// attacks somebody.
    #[serde(default)]
    pub sneaks: bool,
    /// For trying tricks out: the player's units have all of theirs, as in a
    /// skirmish, and no blow hurts.
    #[serde(default)]
    pub sandbox: bool,
    /// The birds of the Murder fly here: straight over rock, water and trees.
    #[serde(default)]
    pub birds_fly: bool,
    /// Glitter bombs that lie on the map from the start, for the player to
    /// step into.
    #[serde(default)]
    pub glitter: Vec<GridPos>,
    /// Who of the player's falls near this wave gets up again on its side.
    #[serde(default)]
    pub raises_fallen: Option<String>,
    /// A colour that lies over the map: red, green, blue and how thick, each
    /// 0 to 1. Dusk is `Some((0.16, 0.1, 0.4, 0.3))`.
    #[serde(default)]
    pub light: Option<(f32, f32, f32, f32)>,
    /// Otters and frogs swim here, and water is their friend.
    #[serde(default)]
    pub swim: bool,
    /// Won, it goes straight on to the next mission, without the screen between.
    #[serde(default)]
    pub straight_on: bool,
    /// What workers can fetch here.
    #[serde(default)]
    pub deposits: Vec<DepositSpawn>,
    /// What workers can build here. Empty: all their side knows.
    #[serde(default)]
    pub builds: Vec<BuildingKind>,
    /// So many percent of the price of every enemy who falls are the player's.
    #[serde(default)]
    pub salvage: u32,
    /// What the player's houses stand here, in percent of what they stand in a
    /// skirmish. 0: as there.
    #[serde(default)]
    pub sturdy: u32,
    /// How much health the player's heroes have here, in percent of what they
    /// have elsewhere. 0: as there. The first mission is kind.
    #[serde(default)]
    pub heroes_stand: u32,
    /// The base that `RememberBase` kept under this name stands here too.
    /// `player_setup.buildings` are there in any case; of two on the same spot
    /// only one stands.
    #[serde(default)]
    pub base: Option<String>,
    /// Who falls of the enemies near this hero of the player's gets up again
    /// on the player's side.
    #[serde(default)]
    pub raises_for_me: Option<HeroId>,
    /// How many of the fallen stand at a time (0: three). Who falls beyond that
    /// is bolted onto that hero of the player's, and mends him.
    #[serde(default)]
    pub raises_at_most: u32,
    /// Places where somebody can do something.
    #[serde(default)]
    pub stations: Vec<Station>,
    /// Where the player's units stand instead, the first that holds.
    #[serde(default)]
    pub starts: Vec<StartAt>,
    /// Advice after a defeat in place of `failure_text`, the first that holds.
    /// It may ask all a trigger may, of the field as the defeat left it, and
    /// `PersistentCounter("<id>.failures")`, which counts this one already.
    #[serde(default)]
    pub failure_variants: Vec<BriefingVariant>,
    /// What the card says after a victory in place of `debrief_text`, the first
    /// that holds.
    #[serde(default)]
    pub debrief_variants: Vec<BriefingVariant>,
    /// Places that are the player's while a house of theirs stands there.
    #[serde(default)]
    pub yards: Vec<Yard>,
    /// Waves the player has to look after: each has a ring, a name and its
    /// health over it all the time.
    #[serde(default)]
    pub charges: Vec<Charge>,
}

/// A place that is held by what stands there. When the last house of the
/// player's falls, the flag `lost.<id>` is set; a new one clears it. The
/// counter `yards.held` says how many are held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Yard {
    pub id: String,
    /// "The North Heap".
    pub name: String,
    pub at: GridPos,
    pub radius: i32,
}

/// Somebody to look after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    pub wave: String,
    pub name: String,
}

/// Something to fetch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepositSpawn {
    pub at: GridPos,
    pub amount: u32,
    #[serde(default = "food")]
    pub kind: ResourceType,
    /// `assets/sprites/scenery/<picture>.png`. Empty: a fish pond or GPUs.
    #[serde(default)]
    pub picture: String,
}

fn food() -> ResourceType {
    ResourceType::Food
}

/// The name a building of a remembered base has among the campaign's flags.
pub fn base_flag(base: &str, kind: BuildingKind, at: GridPos) -> String {
    format!("base:{base}:{kind:?}:{}:{}", at.x, at.y)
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
    /// It lies on the ground, and everybody walks over it.
    #[serde(default)]
    pub flat: bool,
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
    /// What takes its place while something holds, the first that does.
    #[serde(default)]
    pub hints: Vec<HintWhile>,
    /// What to yell here. It stands large over the map with the button beside it.
    #[serde(default)]
    pub yell: String,
    /// Holds the step back until this is true.
    #[serde(default = "always")]
    pub when: TriggerCondition,
    pub done: TriggerCondition,
    /// Ends the step as well, without its being done: a raid comes between, and
    /// nothing is ticked off. What is still to do then stands again further on.
    #[serde(default)]
    pub over: Option<TriggerCondition>,
    /// Ends it too, and says so in red.
    #[serde(default)]
    pub lost: Option<StepLost>,
    /// Where on the map. `None`: read from `done` (the place to reach, the
    /// wave to beat).
    #[serde(default)]
    pub mark: Option<GuideMark>,
}

/// What a step was about is gone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepLost {
    pub when: TriggerCondition,
    /// "The North Heap is lost".
    pub text: String,
}

/// Where the mark of a guide step stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GuideMark {
    Pos(GridPos),
    /// The nearest living unit of this wave.
    Wave(String),
    /// No mark at all.
    Nowhere,
    /// The player's own building of this kind, wherever it was put.
    House(BuildingKind),
}

fn always() -> TriggerCondition {
    TriggerCondition::Always
}

impl GuideStep {
    /// The step as the goal line shows it while that one of its `hints` holds.
    pub fn as_shown(&self, other: Option<usize>) -> GuideStep {
        let mut step = self.clone();
        if let Some(other) = other.and_then(|i| self.hints.get(i)) {
            step.hint = other.hint.clone();
            if !other.text.is_empty() {
                step.text = other.text.clone();
            }
            step.mark = other.mark.clone().or(step.mark);
        }
        step
    }

    /// The mark to show: the step's own, else what its `done` speaks of.
    pub fn mark(&self) -> Option<GuideMark> {
        self.marks().into_iter().next()
    }

    /// All marks its `done` speaks of, the first one first. A step that waits
    /// for two waves points at the second once the first is beaten.
    pub fn marks(&self) -> Vec<GuideMark> {
        fn read(c: &TriggerCondition, found: &mut Vec<GuideMark>) {
            match c {
                TriggerCondition::HeroAtPos { position, .. }
                | TriggerCondition::UnitsAt { position, .. } => found.push(GuideMark::Pos(*position)),
                TriggerCondition::WaveEliminated(wave) => found.push(GuideMark::Wave(wave.clone())),
                TriggerCondition::Built { near, .. } => found.extend(near.map(GuideMark::Pos)),
                TriggerCondition::Not(c) => {
                    if let TriggerCondition::BuildingAt(pos) = c.as_ref() {
                        found.push(GuideMark::Pos(*pos));
                    }
                }
                TriggerCondition::All(cs) => cs.iter().for_each(|c| read(c, found)),
                // The first way is the one the step speaks of.
                TriggerCondition::Any(cs) => {
                    let before = found.len();
                    for c in cs {
                        read(c, found);
                        if found.len() > before {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        match &self.mark {
            Some(GuideMark::Nowhere) => Vec::new(),
            Some(mark) => vec![mark.clone()],
            None => {
                let mut found = Vec::new();
                read(&self.done, &mut found);
                found
            }
        }
    }
}

impl Default for MissionDefinition {
    fn default() -> Self {
        Self {
            briefing_talk: Vec::new(),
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
            captives: false,
            birds_fly: false,
            sneaks: false,
            sandbox: false,
            glitter: Vec::new(),
            raises_fallen: None,
            light: None,
            swim: false,
            straight_on: false,
            deposits: Vec::new(),
            builds: Vec::new(),
            salvage: 0,
            sturdy: 0,
            heroes_stand: 0,
            base: None,
            raises_for_me: None,
            raises_at_most: 0,
            stations: Vec::new(),
            starts: Vec::new(),
            failure_variants: Vec::new(),
            debrief_variants: Vec::new(),
            yards: Vec::new(),
            charges: Vec::new(),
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

    /// Where the player's first hero stands when the mission begins.
    pub fn start_for(&self, store: &dyn crate::explore::ScriptStore) -> Option<GridPos> {
        let elsewhere = self.starts.iter().find(|s| crate::explore::condition_holds(&s.when, store));
        elsewhere.map(|s| s.at).or_else(|| {
            let heroes = self.player_setup.heroes.iter().filter(|h| h.player_id == 0);
            let units = self.player_setup.units.iter().filter(|u| u.player_id == 0);
            heroes.map(|h| h.position).chain(units.map(|u| u.position)).next()
        })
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
    /// What the hero fights as, where that is not as always: Ringtail on foot,
    /// or in his mech (`Some(JunkyardKing)`).
    #[serde(default)]
    pub rides: Option<UnitKind>,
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
    /// A tower that shoots. (Act 1 has towers that only stand there.)
    #[serde(default)]
    pub armed: bool,
    /// It stands in a way and shuts the tile until it falls: a hedge, a gate.
    #[serde(default)]
    pub bars: bool,
    /// Only stands for who brings no base along (`MissionDefinition::base`).
    #[serde(default)]
    pub spare: bool,
    /// The door it is a piece of. Once one piece falls, all of the door do.
    #[serde(default)]
    pub door: Option<String>,
    /// Somebody of the player's who is sent here works it.
    #[serde(default)]
    pub lever: Option<LeverSpawn>,
}

/// A wheel, a switch: what being sent to it sets off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeverSpawn {
    /// Sets the flag `lever.<name>`.
    pub name: String,
    /// Ticks until it can be worked again.
    pub rest: u32,
    /// Ticks of work it takes.
    #[serde(default)]
    pub work: u32,
    /// Who was sent holds on to it until this is true.
    #[serde(default = "always")]
    pub when: TriggerCondition,
}

/// A place where somebody of the player's can do something.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Station {
    /// Sets the flag `lever.<name>`.
    pub name: String,
    /// What stands over it.
    pub word: String,
    pub at: GridPos,
    /// The triggers it comes and goes with.
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub until: Option<String>,
}

/// Another place to begin a mission at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StartAt {
    /// Asks what campaigns store: flags and counters.
    pub when: TriggerCondition,
    /// Where the first hero stands. The others stand around as they would.
    pub at: GridPos,
}

/// A hint that takes the place of a step's own while something holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HintWhile {
    pub when: TriggerCondition,
    pub hint: String,
    /// What the line says meanwhile, where that changes too ("Ringtail to the
    /// bridge"), and where the arrow stands.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub mark: Option<GuideMark>,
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
    /// Shown through the fog, as red marks, before anybody has seen them.
    #[serde(default)]
    pub contact: Option<Contact>,
}

/// What the detectors know of a wave nobody has seen yet: that something is
/// there. Whether that is true is found out by going there. Then the flag
/// `known.<wave>` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    /// Nobody is there. It moves like a wave, hurts nobody, and comes apart in
    /// front of whoever comes to look; then the wave counts as beaten.
    #[serde(default)]
    pub made_up: bool,
    /// Kelpie hears from this many tiles away whether it is true. 0: nobody
    /// can tell without seeing it.
    #[serde(default)]
    pub heard: i32,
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
    /// Only there to be seen, out of everybody's reach: takes no part in the
    /// fight and does not count among the enemies.
    Backdrop,
    /// Sits on one of these perches, fights nobody and cannot be hurt. Flies to
    /// another when somebody comes near, and leaves glitter behind.
    Flit(Vec<GridPos>),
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
    /// The building on this tile has less than this share of its health, in
    /// percent, or has fallen.
    BuildingHpBelow { at: GridPos, percentage: u32 },
    /// Somebody of this wave is near a place.
    WaveAt { wave: String, position: GridPos, radius: i32 },
    /// Somebody of this wave has less than this share of their health, in
    /// percent, or nobody of it is left.
    WaveHpBelow { wave: String, percentage: u32 },
    /// So many buildings of a kind are the player's, near a place (within
    /// `radius`) or anywhere. `begun`: those that rise and those a worker is on
    /// the way to build count too, so that nobody is told to build twice.
    Built {
        kind: BuildingKind,
        #[serde(default)]
        near: Option<GridPos>,
        #[serde(default)]
        radius: i32,
        at_least: u32,
        #[serde(default)]
        begun: bool,
    },
    /// So many units of these kinds are the player's. Who is being trained
    /// counts too.
    Has { kinds: Vec<UnitKind>, at_least: u32 },
    /// So many of the player's fetch something.
    Working(u32),
    /// The player's units have less than this share of their health left
    /// between them, in percent, and no enemy is near: time to rest.
    Tired(u32),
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

/// Who asks in a `Choice`, and the face they make.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asker {
    pub speaker: String,
    #[serde(default)]
    pub mood: Mood,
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

/// Who changes sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Hero(HeroId),
    /// What lives of a wave.
    Wave(String),
}

/// How high the water stands after a `Flood`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tide {
    /// Nobody but swimmers gets through.
    Deep,
    /// One can wade through it.
    Shallow,
    /// As the map was drawn.
    Out,
}

/// How a wave goes where `SendWave` sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// Fight whatever it meets on the way, and hunt from there.
    Fight,
    /// Only run, and stay there.
    Run,
    /// Run and be gone. Who is gone counts as beaten, but not as a kill.
    Leave,
}

/// Actions performed when a trigger fires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TriggerAction {
    /// Lines of the mission (by their place in `dialogue`) for the next lull.
    /// When none comes soon they are left out. In a scene one walks through they
    /// wait for the reader.
    Talk(Vec<usize>),
    /// One line about this fight, now.
    Shout(usize),
    /// Lines on the stage: before the first order, with the clock standing, or
    /// after the last one.
    Scene(Vec<usize>),
    /// Lines on the stage all at once, over each other, for a few seconds:
    /// voices that do not let each other finish.
    Burst(Vec<usize>),
    /// Lines for the card at the end.
    EndCard(Vec<usize>),
    /// Nothing is left to order: the stage is free.
    LastOrder,
    /// Send what lives of a wave to a place.
    SendWave { wave: String, to: GridPos, how: Errand },
    /// Somebody takes the side of a player. 0 is the one who plays.
    ChangeSide { who: Who, player: u8 },
    /// The roof comes down between two corners: nobody gets through there any
    /// more, and enemies who stood there are buried.
    CaveIn { from: GridPos, to: GridPos },
    /// New perches for a wave that is to `Flit`. It flies to the first at once.
    Perches { wave: String, at: Vec<GridPos> },
    /// Glitter bombs on these tiles, for the player to step into.
    Glitter(Vec<GridPos>),
    /// A wave stands dazed for so many ticks.
    DazeWave { wave: String, ticks: u32 },
    /// A wave gets stronger and larger: so many percent more health and damage
    /// than it came with, and `tougher` percent more health on top of that.
    GrowWave {
        wave: String,
        percent: u32,
        #[serde(default)]
        tougher: u32,
    },
    /// A wave carries something, seen over its heads: a picture of
    /// `assets/sprites/scenery`. `None`: it has put it down.
    Load { wave: String, picture: Option<String> },
    /// Spawn an enemy wave by wave_id.
    SpawnWave(String),
    /// Set a narrative flag.
    SetFlag(String),
    /// Mark an objective as complete by objective_id.
    CompleteObjective(String),
    /// On the stage the view goes to a place. In play a ring on the small map
    /// points at it, and the view stays the player's.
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
    /// Blow something up: damage to everybody in an area, and to houses.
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
    ///
    /// In a mission the fight goes on meanwhile. After `waits` ticks the first
    /// option is taken (0: it waits for good), and the question goes unanswered
    /// when `only_while` no longer holds.
    Choice {
        id: String,
        prompt: String,
        /// Whose words the prompt has: their face stands beside it.
        #[serde(default)]
        asks: Option<Asker>,
        options: Vec<ChoiceOption>,
        #[serde(default)]
        waits: u64,
        #[serde(default)]
        only_while: Option<TriggerCondition>,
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
    /// Pause the script over a picture to look at. A press goes on earlier.
    Look(f32),
    /// A sound, by the name of its files in `assets/audio`: "blink", "door".
    Sound(String),
    /// Run an explore cutscene by id. It blocks free movement until done.
    PlayCutscene(String),
    /// Hide an explore interactable or NPC by id, or the "hero".
    Hide(String),
    /// Show an explore interactable or NPC by id.
    Show(String),
    /// Two people walk a way together and talk meanwhile, in an explore scene:
    /// the scene's hero and an NPC beside them (`crate::stroll`). Both stand at
    /// `from` at once. The lines go on by themselves; the script waits for the
    /// end of the way.
    WalkTogether {
        with: String,
        /// At which hand of the hero the other walks.
        side: Side,
        from: GridPos,
        /// How close the view is meanwhile, as `camera_zoom` of the scene.
        #[serde(default)]
        zoom: Option<f32>,
        way: Vec<Stretch>,
    },
    /// Walk an explore NPC to a tile. With `wait`, the script waits for arrival.
    MoveNpc {
        npc: String,
        /// Where they pass first, when it is not to be the shortest way.
        #[serde(default)]
        via: Vec<GridPos>,
        to: GridPos,
        #[serde(default)]
        wait: bool,
    },
    /// An explore NPC is there from one picture to the next, wherever they were,
    /// also if they were hidden. With a look such as "sit" they are a picture of
    /// that (`Npc::looks`) until they walk or are placed again.
    Place {
        npc: String,
        at: GridPos,
        #[serde(default)]
        look: Option<String>,
        /// They face to the right, and not to the left as they are drawn.
        #[serde(default)]
        right: bool,
    },
    /// Walk the scene's hero to a tile. With `wait`, the script waits for arrival.
    MoveHero {
        to: GridPos,
        #[serde(default)]
        wait: bool,
    },
    /// Point the camera at something until the next `CameraFocus`.
    CameraFocus(FocusTarget),
    /// How near the camera of an explore scene is: below 1 nearer than the
    /// scene's `camera_zoom`, 1 as usual.
    Zoom(f32),
    /// Fade the screen toward black: `to` is the final opacity (0 clear, 1 black).
    Fade { to: f32, seconds: f32 },
    /// A full-screen title card with centred text, over a picture when `image`
    /// names one (a path under `assets/`).
    Card {
        text: String,
        seconds: f32,
        #[serde(default)]
        image: Option<String>,
        /// The text stands at the foot of the picture, not across it.
        #[serde(default)]
        low: bool,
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
    /// The water rises or falls: from `spring` on, over all ground between two
    /// corners that is no higher than the spring.
    Flood { spring: GridPos, from: GridPos, to: GridPos, tide: Tide },
    /// Keep what the player has built, under a name, for a later mission
    /// (`MissionDefinition::base`). What was kept under it before is forgotten.
    RememberBase(String),
    /// Kelpie lets one of the voices through, for so many ticks.
    Channel { voice: Voice, ticks: u32 },
    /// A hero gets stronger and larger, as `GrowWave` makes a wave.
    GrowHero { hero: HeroId, percent: u32 },
    /// Somebody of either side runs to a place and takes no more part: a
    /// `Backdrop` from now on.
    BowOut { who: Who, to: GridPos },
}

/// A hand of somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

/// A part of a way two people walk together, and the line that is said on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stretch {
    /// The line, by its place in the mission's `dialogue`.
    pub says: usize,
    /// The corners the hero passes meanwhile. None: they stand and look at each
    /// other.
    #[serde(default)]
    pub to: Vec<GridPos>,
    /// They set out so many seconds after the line has begun.
    #[serde(default)]
    pub after: f32,
    /// The line stays at least so many seconds: a silence after it.
    #[serde(default)]
    pub stays: f32,
    /// Where they stand, the other is so many tiles ahead of the hero (or
    /// behind, below 0).
    #[serde(default)]
    pub ahead: f32,
    /// Where they stand, the hero looks there and not at the other.
    #[serde(default)]
    pub look: Option<GridPos>,
    /// Happens when the line begins. Nothing here may wait.
    #[serde(default)]
    pub meanwhile: Vec<TriggerAction>,
}

/// Whom Kelpie can let through (`TriggerAction::Channel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Voice {
    /// The player's people are quicker and strike harder.
    LeChat,
    /// Blows do the player's people a third less harm.
    Deepseek,
    /// The enemies chase ghosts, at half their pace.
    Gemineye,
}

impl TriggerAction {
    /// The lines it says, by their place in the mission's `dialogue`.
    pub fn lines(&self) -> &[usize] {
        match self {
            TriggerAction::Talk(lines)
            | TriggerAction::Scene(lines)
            | TriggerAction::Burst(lines)
            | TriggerAction::EndCard(lines) => lines,
            TriggerAction::Shout(line) => std::slice::from_ref(line),
            _ => &[],
        }
    }

    /// Visit this action and every action nested inside it (If branches,
    /// Choice options, what happens along a walk), depth first.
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
            TriggerAction::WalkTogether { way, .. } => {
                for a in way.iter().flat_map(|s| &s.meanwhile) {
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

/// A line in play is not longer than this, in letters: one reads it in passing.
pub const LONGEST_LINE: usize = 64;
/// A talk in play has so many lines at most.
pub const LONGEST_TALK: usize = 2;
/// A scene may come before the first order: in a trigger of these ticks.
pub const FIRST_TICKS: u64 = 5;

/// A single line of dialogue.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DialogueLine {
    /// Speaker name (e.g. "Kelpie", "Le Chat"). It gives the face too: `assets/portraits/portraits.ron`.
    pub speaker: String,
    /// The dialogue text.
    pub text: String,
    /// Voice style affects rendering.
    #[serde(default)]
    pub voice_style: VoiceStyle,
    /// The face they make at it.
    #[serde(default)]
    pub mood: Mood,
}

impl DialogueLine {
    /// The face to show: who shouts looks angry, unless the line says something else.
    pub fn look(&self) -> Mood {
        match (self.mood, self.voice_style) {
            (Mood::Calm, VoiceStyle::Shout) => Mood::Angry,
            (mood, _) => mood,
        }
    }
}

/// A face somebody makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Mood {
    /// As they usually look, which for some is a grin.
    #[default]
    Calm,
    Angry,
    /// Afraid, sad or worried.
    Uneasy,
    Glad,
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
    /// The triggers whose talk has the stage: they come before the first order,
    /// end the mission or say that no order counts any more, or only follow one
    /// that does.
    fn on_stage(&self, trigger: &ScriptedTrigger) -> bool {
        fn opens(c: &TriggerCondition) -> bool {
            match c {
                TriggerCondition::AtTick(t) => *t <= FIRST_TICKS,
                TriggerCondition::All(cs) => cs.iter().any(opens),
                _ => false,
            }
        }
        let wins: Vec<&str> = self
            .objectives
            .iter()
            .filter(|o| o.primary && matches!(o.condition, ObjectiveCondition::Manual))
            .map(|o| o.id.as_str())
            .collect();
        let ends = |t: &ScriptedTrigger| {
            t.actions.iter().any(|a| match a {
                TriggerAction::LastOrder => true,
                TriggerAction::CompleteObjective(id) => wins.last() == Some(&id.as_str()),
                _ => false,
            })
        };
        fn follows<'a>(c: &'a TriggerCondition, found: &mut Vec<&'a str>) -> bool {
            match c {
                TriggerCondition::AfterTrigger { id, .. } | TriggerCondition::TriggerFired(id) => {
                    found.push(id);
                    true
                }
                TriggerCondition::Any(cs) => cs.iter().all(|c| follows(c, found)),
                TriggerCondition::All(cs) => cs.iter().filter(|c| follows(c, found)).count() > 0,
                _ => false,
            }
        }
        let mut open = vec![trigger];
        let mut seen: Vec<&str> = Vec::new();
        while let Some(t) = open.pop() {
            if opens(&t.condition) || ends(t) || seen.contains(&t.id.as_str()) {
                continue;
            }
            seen.push(&t.id);
            let mut before = Vec::new();
            if !follows(&t.condition, &mut before) {
                return false;
            }
            open.extend(self.triggers.iter().filter(|t| before.contains(&t.id.as_str())));
        }
        true
    }

    /// What is said where somebody plays, and is too long for it or wants more
    /// than to be heard.
    pub fn talk_in_the_way(&self) -> Vec<String> {
        let mut errors = Vec::new();
        // In the dreams the lines are the owner's story, and stand below the board.
        if is_dream_mission(&self.mutators) {
            return errors;
        }
        for trigger in &self.triggers {
            if self.on_stage(trigger) {
                continue;
            }
            let mut actions = Vec::new();
            trigger.actions.iter().for_each(|a| a.visit(&mut |a| actions.push(a)));
            for action in actions {
                let id = &trigger.id;
                match action {
                    TriggerAction::Talk(_) | TriggerAction::Shout(_) => {
                        if action.lines().len() > LONGEST_TALK {
                            errors.push(format!("Trigger '{id}': {} lines in one breath", action.lines().len()));
                        }
                        for line in action.lines().iter().filter_map(|i| self.dialogue.get(*i)) {
                            let letters = line.text.chars().count();
                            if letters > LONGEST_LINE {
                                errors.push(format!("Trigger '{id}': {letters} letters in play: {}", line.text));
                            }
                        }
                    }
                    TriggerAction::Scene(_)
                    | TriggerAction::Burst(_)
                    | TriggerAction::Dialogue(_)
                    | TriggerAction::Busy { .. }
                    | TriggerAction::CameraFocus(_)
                    | TriggerAction::Fade { .. }
                    | TriggerAction::Card { .. } => {
                        let what = format!("{action:?}");
                        let what = what.split(['(', ' ']).next().unwrap_or_default();
                        errors.push(format!("Trigger '{id}': a {what} while somebody plays"));
                    }
                    _ => {}
                }
            }
        }
        errors
    }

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
                    TriggerAction::Talk(_)
                    | TriggerAction::Shout(_)
                    | TriggerAction::Scene(_)
                    | TriggerAction::Burst(_)
                    | TriggerAction::EndCard(_) => {
                        for &idx in action.lines() {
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
                    | TriggerAction::Perches { wave: wave_id, .. }
                    | TriggerAction::DazeWave { wave: wave_id, .. }
                    | TriggerAction::GrowWave { wave: wave_id, .. }
                    | TriggerAction::Load { wave: wave_id, .. }
                    | TriggerAction::SendWave { wave: wave_id, .. }
                    | TriggerAction::BowOut { who: Who::Wave(wave_id), .. }
                    | TriggerAction::ChangeSide { who: Who::Wave(wave_id), .. } => {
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
                    | TriggerAction::WalkTogether { .. }
                    | TriggerAction::Place { .. }
                    | TriggerAction::Look(_)
                    | TriggerAction::Sound(_)
                    | TriggerAction::Zoom(_)
                    | TriggerAction::MoveHero { .. }
                    | TriggerAction::SayAs { .. }
                    | TriggerAction::AdvanceClock(_) => {
                        errors.push(format!(
                            "Trigger '{}' uses {:?}, which only works in explore scenes",
                            trigger.id, action
                        ));
                    }
                    TriggerAction::SetFlag(_)
                    | TriggerAction::LastOrder
                    | TriggerAction::Glitter(_)
                    | TriggerAction::RememberBase(_)
                    | TriggerAction::Channel { .. }
                    | TriggerAction::GrowHero { .. }
                    | TriggerAction::BowOut { who: Who::Hero(_), .. }
                    | TriggerAction::CaveIn { .. }
                    | TriggerAction::Flood { .. }
                    | TriggerAction::ChangeSide { who: Who::Hero(_), .. }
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

        for &line in &self.briefing_talk {
            if line >= self.dialogue.len() {
                errors.push(format!("briefing_talk has dialogue index {line} but only {} lines exist", self.dialogue.len()));
            }
        }

        // A guide step that waits for something that never comes would stand on
        // the goal line for ever.
        for step in &self.guide {
            let mut conditions = Vec::new();
            step.when.visit(&mut |c| conditions.push(c));
            step.done.visit(&mut |c| conditions.push(c));
            for c in step.over.iter().chain(step.lost.iter().map(|l| &l.when)) {
                c.visit(&mut |c| conditions.push(c));
            }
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
    /// Regression: "Hold the North Heap" waited for two waves and lost its arrow
    /// when the first was beaten, with the guns of the second still firing.
    #[test]
    fn a_step_that_waits_for_two_waves_points_at_both() {
        let step: GuideStep = ron::from_str(
            r#"(text: "Hold", done: All([WaveEliminated("line"), WaveEliminated("guns")]))"#,
        )
        .unwrap();
        let wave = |id: &str| GuideMark::Wave(id.into());
        assert_eq!(step.marks(), [wave("line"), wave("guns")]);
        assert_eq!(step.mark(), Some(wave("line")));
        let either: GuideStep = ron::from_str(
            r#"(text: "Hold", done: Any([WaveEliminated("line"), WaveEliminated("guns")]))"#,
        )
        .unwrap();
        assert_eq!(either.marks(), [wave("line")]);
    }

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
                    rides: None,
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
                contact: None,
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
                actions: vec![TriggerAction::Talk(vec![0])],
                once: true,
            }],
            dialogue: vec![DialogueLine {
                speaker: "Test".into(),
                text: "Hello".into(),
                voice_style: VoiceStyle::Normal,
                ..Default::default()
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
        mission.triggers[0].actions = vec![TriggerAction::Talk(vec![99])];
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
            ..Default::default()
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
                TriggerAction::Talk(vec![42]),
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
            rides: None,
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
            if let WaveAiBehavior::AttackMove(pos) | WaveAiBehavior::Raid(pos) = &wave.ai_behavior {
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
        mission.validate().expect("Prologue validation failed");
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
        mission.validate().expect("Pond defense validation failed");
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
    fn act1_m4_positions_on_passable_terrain() {
        let mission = load_act1_m4();
        assert_all_positions_passable(&mission);
    }

    #[test]
    fn missions_of_acts_2_and_3_parse_and_stand_on_open_ground() {
        for ron_str in [
            include_str!("../../../assets/campaign/act2_m5_false_front.ron"),
            include_str!("../../../assets/campaign/act2_m6_triangulation.ron"),
            include_str!("../../../assets/campaign/act2_m7_rexs_whisper.ron"),
            include_str!("../../../assets/campaign/act2_m8_oath_breaker.ron"),
            include_str!("../../../assets/campaign/act2_rat_kings_maze.ron"),
            include_str!("../../../assets/campaign/act3_m9_jinx.ron"),
            include_str!("../../../assets/campaign/act3_m10_llama_perimeter.ron"),
            include_str!("../../../assets/campaign/act3_m11_junkyard.ron"),
            include_str!("../../../assets/campaign/act3_m12_rexs_truth.ron"),
            include_str!("../../../assets/campaign/act3_m13_escape_parliament.ron"),
        ] {
            let mission: MissionDefinition = ron::from_str(ron_str).expect("mission RON");
            mission.validate().unwrap_or_else(|e| panic!("{}: {e:#?}", mission.id));
            assert_all_positions_passable(&mission);
        }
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
        // First pass: the lake. From the big boards, after the lake and after a
        // failed Strait: the Strait.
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
            NextMission::Fixed(ref id) if id == "dream_office"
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

        // No page stands before it: he clears the floor and takes control in the scene that leads here.
        assert!(mission.briefing_text.is_empty());
        let office = include_str!("../../../assets/campaign/scenes/dream_office.ron");
        let control = office.split_once("(id: \"control\", steps: [").expect("the scene at the big boards").1;
        let sends_them = control.find("clear the floor").expect("he sends the others away");
        let takes_it = control.find("I am assuming direct control.").expect("and takes control");
        assert!(sends_them < takes_it);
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
            NextMission::Fixed(ref id) if id == "dream_office"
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

    /// How many waves and lines a mission has is its own business; that it holds
    /// together is not.
    #[test]
    fn missions_of_acts_3_and_5_hold_together() {
        for (act, text) in [
            (3, include_str!("../../../assets/campaign/act3_m9_jinx.ron")),
            (3, include_str!("../../../assets/campaign/act3_m10_llama_perimeter.ron")),
            (3, include_str!("../../../assets/campaign/act3_m11_junkyard.ron")),
            (3, include_str!("../../../assets/campaign/act3_m12_rexs_truth.ron")),
            (3, include_str!("../../../assets/campaign/act3_m13_escape_parliament.ron")),
            (5, include_str!("../../../assets/campaign/act5_m1_grotto_assembly.ron")),
            (5, include_str!("../../../assets/campaign/act5_m2_convergence.ron")),
            (5, include_str!("../../../assets/campaign/act5_m3_hero_confrontations.ron")),
            (5, include_str!("../../../assets/campaign/act5_m4_threshold.ron")),
            (5, include_str!("../../../assets/campaign/act5_m5_epilogue.ron")),
        ] {
            let mission: MissionDefinition = ron::from_str(text).expect("a mission file");
            assert_eq!(mission.act, act, "{}", mission.id);
            assert_eq!(mission.validate(), Ok(()), "{}", mission.id);
        }
    }
}
