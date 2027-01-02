//! Data types for the Strait dream sequence (DEFCON-style drone warfare).
//!
//! Pure data, no Bevy dependency. The sim lives in `cc_sim::strait_sim`.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Drone modes
// ---------------------------------------------------------------------------

/// Active mode for a player drone.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum DroneMode {
    /// Following assigned patrol waypoints.
    Patrol,
    /// Direct move to a position.
    MoveTo { x: f32, y: f32 },
    /// Moving to bomb a ground target.
    BombTarget { x: f32, y: f32 },
    /// Stationed at base, auto-intercepts shaheeds.
    GuardBase,
}

impl Default for DroneMode {
    fn default() -> Self {
        Self::Patrol
    }
}

// ---------------------------------------------------------------------------
// Patriot targeting mode
// ---------------------------------------------------------------------------

/// How the base Patriot interceptors select targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatriotMode {
    /// Shoot down both missiles and shaheeds (default — wasteful).
    Auto,
    /// Only engage missiles. Shaheeds must be intercepted by drones.
    MissilesOnly,
}

impl Default for PatriotMode {
    fn default() -> Self {
        Self::Auto
    }
}

// ---------------------------------------------------------------------------
// Enemy soldier phases
// ---------------------------------------------------------------------------

/// State machine for a ground soldier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoldierPhase {
    /// Advancing toward the shipping lane.
    Advancing,
    /// Within danger range of a tanker — dealing damage.
    Engaged,
}

// ---------------------------------------------------------------------------
// Enemy shaheed (suicide drone)
// ---------------------------------------------------------------------------

/// What the shaheed is targeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaheedTarget {
    /// Heading for the player base.
    Base,
    /// Heading for a specific tanker (by tanker_index).
    Ship(u32),
}

// ---------------------------------------------------------------------------
// Compute budget
// ---------------------------------------------------------------------------

/// How the player's compute budget is allocated across capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ComputeAllocation {
    /// Fraction for drone patrol vision (0.0–1.0).
    pub drone_vision: f32,
    /// Fraction for satellite scan requests.
    pub satellite: f32,
    /// Fraction for building zero-day exploits.
    pub zero_day: f32,
}

impl Default for ComputeAllocation {
    fn default() -> Self {
        Self {
            drone_vision: 0.6,
            satellite: 0.2,
            zero_day: 0.2,
        }
    }
}

// ---------------------------------------------------------------------------
// Zero-day exploits
// ---------------------------------------------------------------------------

/// Types of zero-day exploits the player can build and deploy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ZeroDayType {
    /// Make enemy missiles target decoys instead of tankers.
    Spoof,
    /// Disable enemy radar/sensors in an area.
    Blind,
    /// Temporarily turn an enemy drone to your side.
    Hijack,
    /// Permanently destroy a visible enemy launcher.
    Brick,
}

/// Build state for a zero-day exploit.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ZeroDayState {
    /// Currently accumulating build progress.
    Building {
        exploit_type: ZeroDayType,
        progress: f32,
        required: f32,
    },
    /// Fully built, ready to deploy.
    Ready(ZeroDayType),
    /// No active build (idle slot).
    Idle,
}

impl Default for ZeroDayState {
    fn default() -> Self {
        Self::Idle
    }
}

// ---------------------------------------------------------------------------
// Enemy launcher phases
// ---------------------------------------------------------------------------

/// State machine phase for an enemy mobile launcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LauncherPhase {
    /// Concealed at a hidden position, invisible without satellite.
    Hidden,
    /// Moving to a firing position (vulnerable, detectable by drone vision).
    Setting,
    /// Actively firing missiles at the shipping lane.
    Firing,
    /// Relocating to a new hidden position after a salvo.
    Retreating,
}

// ---------------------------------------------------------------------------
// Missile state
// ---------------------------------------------------------------------------

/// In-flight state for an anti-ship missile.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum MissileState {
    InFlight {
        origin_x: f32,
        origin_y: f32,
        target_x: f32,
        target_y: f32,
        /// 0.0 = just launched, 1.0 = arrived at target.
        progress: f32,
    },
    Intercepted,
    /// Hit its target tanker.
    Impact,
}


// ---------------------------------------------------------------------------
// Scenario
// ---------------------------------------------------------------------------

/// Which strait scene the sim runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StraitScenario {
    /// The convoy mission: escort 12 tankers through the strait.
    #[default]
    Convoy,
    /// The scripted failure that opens the arc: allied operators fly singles
    /// into the AA screen. No convoy. Ends when few enough drones survive.
    Prelude,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// One order to the strait sim. Mouse, keyboard, Lua and voice all produce
/// these; the sim applies them at the start of its next tick.
#[derive(Debug, Clone, PartialEq)]
pub enum StraitCommand {
    SetPatrol { drone_id: u32, waypoints: Vec<(i32, i32)> },
    SetSatelliteFocal { x: i32, y: i32 },
    AllocateCompute(ComputeAllocation),
    BuildZeroDay(ZeroDayType),
    DeployZeroDay { exploit_type: ZeroDayType, target_x: i32, target_y: i32 },
    DroneBomb { drone_id: u32, target_x: i32, target_y: i32 },
    DroneGuardBase { drone_id: u32 },
    DroneMoveTo { drone_id: u32, x: i32, y: i32 },
    CallAirstrike { x: i32, y: i32 },
    RebuildDrone,
    LaunchAllBoats,
    /// Stop sending new tankers. Tankers already in the strait keep going.
    HoldBoats,
    SetPatriotMode { missiles_only: bool },
}

// Group gestures. The client's mouse and keys and the hint-ladder policies
// both build their drone orders here, so the ladder measures exactly what the
// player's input does.

/// Small spread so a group sent to one point stays readable as a group.
fn formation_offset(i: usize) -> (i32, i32) {
    const OFFSETS: [(i32, i32); 9] = [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, 2), (2, -2), (-2, -2)];
    OFFSETS[i % OFFSETS.len()]
}

/// Right-click: the group flies to the point in a loose formation and holds.
pub fn group_move(ids: &[u32], (x, y): (i32, i32)) -> Vec<StraitCommand> {
    ids.iter()
        .enumerate()
        .map(|(i, &drone_id)| {
            let (ox, oy) = formation_offset(i);
            StraitCommand::DroneMoveTo { drone_id, x: x + ox, y: y + oy }
        })
        .collect()
}

/// `P`, click one end, click the other: the group flies to the first end and
/// then patrols between the two.
pub fn group_patrol(ids: &[u32], (ax, ay): (i32, i32), (bx, by): (i32, i32)) -> Vec<StraitCommand> {
    ids.iter()
        .enumerate()
        .map(|(i, &drone_id)| {
            let (ox, oy) = formation_offset(i);
            StraitCommand::SetPatrol { drone_id, waypoints: vec![(ax + ox, ay + oy), (bx + ox, by + oy)] }
        })
        .collect()
}

/// `B`, click: every selected drone flies to the point and drops its bomb.
pub fn group_bomb(ids: &[u32], (target_x, target_y): (i32, i32)) -> Vec<StraitCommand> {
    ids.iter().map(|&drone_id| StraitCommand::DroneBomb { drone_id, target_x, target_y }).collect()
}

/// `G`: every selected drone parks over the base.
pub fn group_guard(ids: &[u32]) -> Vec<StraitCommand> {
    ids.iter().map(|&drone_id| StraitCommand::DroneGuardBase { drone_id }).collect()
}

// ---------------------------------------------------------------------------
// Master configuration
// ---------------------------------------------------------------------------

/// All tunable parameters for the strait mission. Every duration is in sim
/// ticks (10 per second); every distance and speed is in map tiles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StraitConfig {
    pub scenario: StraitScenario,
    /// Seeds the enemy deployment jitter. Same seed + same orders = same game.
    pub seed: u64,

    // -- Map --
    pub map_width: u32,
    pub map_height: u32,

    // -- Convoy --
    pub total_tankers: u32,
    pub min_tankers_win: u32,
    pub tanker_spawn_interval: u32,
    pub tanker_hp: u32,
    /// Tiles per tick.
    pub tanker_speed: f32,

    // -- Player drones --
    pub initial_patrol_drones: u32,
    pub drone_vision_radius: i32,
    /// Tiles per tick.
    pub drone_speed: f32,
    pub drone_flare_cooldown: u32,
    pub drone_bomb_reload: u32,
    pub drone_bomb_range: f32,
    pub drone_intercept_range: f32,

    // -- Satellite --
    pub satellite_vision_radius: i32,

    // -- Drone rebuild (logistics) --
    pub drone_rebuild_ticks: u32,
    pub drone_rebuild_max_charges: u32,
    pub drone_rebuild_charge_regen_ticks: u32,

    // -- Airstrikes (logistics) --
    pub airstrike_delay_ticks: u32,
    pub airstrike_radius: i32,
    pub airstrike_max_charges: u32,
    pub airstrike_charge_regen_ticks: u32,

    // -- Patriots (finite, no regen) --
    pub initial_patriots: u32,
    pub patriot_range: f32,

    // -- Base --
    pub base_hp: u32,
    pub base_x: i32,
    pub base_y: i32,

    // -- Enemy: AA drones --
    pub aa_speed: f32,
    pub aa_suppress_range: f32,
    pub aa_engagement_ticks: u32,
    pub aa_swarm_threshold: u32,

    // -- Enemy: Soldiers --
    pub soldier_speed: f32,
    /// From the dig-in row (`soldier_engage_y`, y 28) this must exceed 3 to
    /// reach the far tanker lane (y 31); lanes are 29, 30 and 31.
    pub soldier_danger_range: f32,
    pub soldier_attack_cooldown: u32,
    /// Soldiers stop and dig in at this row, beside the shipping lane.
    pub soldier_engage_y: f32,

    // -- Enemy: Shaheeds --
    pub shaheed_speed: f32,
    pub shaheed_damage: u32,

    // -- Enemy: Missiles --
    pub missile_flight_ticks: u32,

    // -- Pre-deployed force (spawned at mission start) --
    pub deployed_launchers: u32,
    pub deployed_aa: u32,
    pub deployed_soldiers: u32,
    pub deployed_shaheeds: u32,

    // -- Reinforcement trickle --
    pub reinforcement_interval: u32,
    /// What spawns each interval: (launchers, aa, soldiers, shaheeds).
    pub reinforcement_batch: (u32, u32, u32, u32),
    /// Max total reinforcements (across all types combined).
    pub reinforcement_cap: u32,

    // -- Zero-day build ticks at 100% slice --
    pub zeroday_ticks_spoof: f32,
    pub zeroday_ticks_blind: f32,
    pub zeroday_ticks_hijack: f32,
    pub zeroday_ticks_brick: f32,

    // -- Prelude --
    /// AI-flown allied drones (Bravo, Charlie, Delta lances).
    pub prelude_allied_drones: u32,
    /// Allies hold the median until this tick, then push north in singles.
    pub prelude_push_tick: u64,
    /// Where the player's lance is sent first, and so many ticks after it is
    /// there the others push. Who never goes there waits until `prelude_push_tick`.
    pub prelude_mark: (f32, f32),
    pub prelude_mark_ticks: u64,
    /// The prelude ends when this many drones or fewer are still flying.
    pub prelude_end_alive: u32,
    /// The AA screen the allies fly into.
    pub prelude_aa: Vec<(f32, f32)>,
}

impl Default for StraitConfig {
    fn default() -> Self {
        Self {
            scenario: StraitScenario::Convoy,
            seed: 1,

            map_width: 300,
            map_height: 60,

            total_tankers: 12,
            min_tankers_win: 8,
            tanker_spawn_interval: 150,
            tanker_hp: 3,
            tanker_speed: 0.3,

            initial_patrol_drones: 20,
            drone_vision_radius: 5,
            drone_speed: 0.4,
            drone_flare_cooldown: 60,
            drone_bomb_reload: 120,
            drone_bomb_range: 3.0,
            drone_intercept_range: 5.0,

            satellite_vision_radius: 10,

            drone_rebuild_ticks: 120,
            drone_rebuild_max_charges: 2,
            drone_rebuild_charge_regen_ticks: 400,

            airstrike_delay_ticks: 40,
            airstrike_radius: 3,
            airstrike_max_charges: 3,
            airstrike_charge_regen_ticks: 600,

            initial_patriots: 14,
            patriot_range: 90.0,

            base_hp: 16,
            base_x: 50,
            base_y: 50,

            // Three AA hunt lone drones: a drone without two friends close
            // by dies in about 6 seconds (trick 4 of the hint ladder).
            aa_speed: 0.15,
            aa_suppress_range: 8.0,
            aa_engagement_ticks: 30,
            aa_swarm_threshold: 3,

            soldier_speed: 0.03,
            soldier_danger_range: 3.5,
            soldier_attack_cooldown: 100,
            soldier_engage_y: 28.0,

            shaheed_speed: 0.15,
            shaheed_damage: 2,

            missile_flight_ticks: 80,

            deployed_launchers: 5,
            deployed_aa: 3,
            deployed_soldiers: 9,
            deployed_shaheeds: 14,

            reinforcement_interval: 600,
            reinforcement_batch: (0, 0, 1, 1),
            reinforcement_cap: 10,

            zeroday_ticks_spoof: 260.0,
            zeroday_ticks_blind: 200.0,
            zeroday_ticks_hijack: 330.0,
            zeroday_ticks_brick: 400.0,

            prelude_allied_drones: 16,
            prelude_push_tick: 300,
            prelude_mark: (120.0, 34.0),
            prelude_mark_ticks: 60,
            prelude_end_alive: 6,
            prelude_aa: vec![
                (70.0, 14.0), (90.0, 14.0), (150.0, 14.0), (170.0, 14.0),
                (230.0, 14.0), (250.0, 14.0), (80.0, 8.0), (160.0, 8.0), (240.0, 8.0),
            ],
        }
    }
}

impl StraitConfig {
    /// The scripted prelude: 4 player drones plus 16 AI allies, AA only.
    pub fn prelude() -> Self {
        Self {
            scenario: StraitScenario::Prelude,
            initial_patrol_drones: 4,
            deployed_launchers: 0,
            deployed_aa: 0,
            deployed_soldiers: 0,
            deployed_shaheeds: 0,
            reinforcement_interval: 0,
            // The allies' AA screen keeps its slower, scripted pace.
            aa_speed: 0.04,
            aa_engagement_ticks: 50,
            ..Self::default()
        }
    }

    /// The convoy fails once this many tankers are lost: past it, too few
    /// tankers remain to reach `min_tankers_win`.
    pub fn max_tankers_lost(&self) -> u32 {
        self.total_tankers - self.min_tankers_win + 1
    }

    /// Zero-day build ticks for a given type at 100% allocation slice.
    pub fn zero_day_build_ticks(&self, zd: ZeroDayType) -> f32 {
        match zd {
            ZeroDayType::Spoof => self.zeroday_ticks_spoof,
            ZeroDayType::Blind => self.zeroday_ticks_blind,
            ZeroDayType::Hijack => self.zeroday_ticks_hijack,
            ZeroDayType::Brick => self.zeroday_ticks_brick,
        }
    }
}

// ---------------------------------------------------------------------------
// The hint ladder
// ---------------------------------------------------------------------------

/// The ladder's words, under `assets/`.
pub const STRAIT_HINTS_ASSET: &str = "data/strait_hints.ron";
/// Persistent counter of Strait failures; it picks the wake scene and the hints.
pub const STRAIT_FAILURES: &str = "dream_strait.failures";
/// Persistent counter set when the Strait is lost: how it was lost.
pub const STRAIT_LAST_LOSS: &str = "dream_strait.last_loss";

/// How the last Strait was lost, as stored in [`STRAIT_LAST_LOSS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastLoss {
    /// Too many tankers sunk.
    Tankers = 1,
    /// The base fell while the convoy was sailing.
    Base = 2,
    /// The base fell before a single tanker sailed.
    Waiting = 3,
}

/// One rung of the hint ladder. Rex gives hint `n` when Kell wakes from his
/// `n`th failed Strait; the hint's owners say it vaguely before that and
/// explicitly after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StraitHint {
    pub id: String,
    /// The tricks it teaches, by `cc_agent::strait_policy::Trick` name: the
    /// headless policy plays exactly these to measure the ladder.
    pub tricks: Vec<String>,
    /// What Rex says on the wake that gives it.
    pub clear: String,
    pub owners: Vec<HintOwner>,
    /// The Strait HUD line once the hint is given. Names the controls.
    pub tip: String,
}

/// Someone on the base who knows part of a hint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HintOwner {
    /// The npc id in the dream base scene.
    pub npc: String,
    pub vague: String,
    pub explicit: String,
}

/// Parse `strait_hints.ron`.
pub fn parse_strait_hints(text: &str) -> Result<Vec<StraitHint>, ron::error::SpannedError> {
    ron::from_str(text)
}

/// The HUD tips a player has earned after `failures` failed Straits.
pub fn earned_tips(hints: &[StraitHint], failures: i64) -> Vec<&str> {
    let n = failures.clamp(0, hints.len() as i64) as usize;
    hints[..n].iter().map(|h| h.tip.as_str()).collect()
}
