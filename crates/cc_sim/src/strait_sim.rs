//! The Strait simulation: the one sim for both strait dream scenes.
//!
//! Pure game logic on `StraitPos` grid coordinates and tick timers. The client
//! (`cc_client::dream_strait`) runs it through [`StraitSimPlugin`] on
//! `FixedUpdate` (10 Hz) and draws the entities; the headless harness runs the
//! same systems through [`build_headless_world`]. Outcomes depend only on the
//! config (including its seed) and the orders applied each tick, never on the
//! frame rate.
//!
//! Lifecycle: [`start_strait`] inserts fresh resources and spawns the opening
//! entities; [`stop_strait`] removes all of it. Every attempt starts from
//! `start_strait`, so nothing carries over between missions or retries.
//!
//! Orders: push a [`StraitCommand`] into [`StraitCommands`] from any input
//! source (mouse, Lua, voice). The sim applies the queue at the start of its
//! next tick through [`apply_strait_command`].

use bevy::ecs::message::Messages;
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;

use cc_core::coords::GridPos;
use cc_core::strait::*;

use crate::campaign::state::{CampaignPhase, CampaignState, MissionFailedEvent, MissionResult};

// ---------------------------------------------------------------------------
// Resources and components
// ---------------------------------------------------------------------------

/// Resource wrapper for `StraitConfig` (cc_core is Bevy-agnostic).
#[derive(Resource, Deref)]
pub struct StraitConfigRes(pub StraitConfig);

/// Orders waiting for the next sim tick. Any input source may push here.
#[derive(Resource, Default)]
pub struct StraitCommands(pub Vec<StraitCommand>);

/// Grid-space position. Every strait entity has one; teardown keys on it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct StraitPos {
    pub x: f32,
    pub y: f32,
}

impl StraitPos {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn dist_sq(&self, other: &StraitPos) -> f32 {
        (self.x - other.x).powi(2) + (self.y - other.y).powi(2)
    }
}

/// Friendly drone. Allied (AI-flown) drones also carry [`AlliedDrone`].
#[derive(Component)]
pub struct StraitDrone {
    pub patrol_waypoints: Vec<GridPos>,
    pub current_wp_index: usize,
    pub alive: bool,
    pub drone_id: u32,
    pub mode: DroneMode,
    pub flare_cooldown: u32,
    pub bomb_ready: bool,
    pub bomb_reload_timer: u32,
}

/// A prelude drone flown by another operator. Orders from the player skip it.
#[derive(Component)]
pub struct AlliedDrone {
    /// 0 = Bravo, 1 = Charlie, 2 = Delta.
    pub lance: u8,
}

#[derive(Component)]
pub struct StraitTanker {
    pub hp: u32,
    pub lane_y: i32,
    pub target_x: f32,
    pub arrived: bool,
    pub destroyed: bool,
    pub tanker_index: u32,
}

#[derive(Component)]
pub struct StraitLauncher {
    pub phase: LauncherPhase,
    pub phase_timer: u32,
    pub hidden_pos: GridPos,
    pub firing_pos: GridPos,
    pub salvo_count: u32,
    pub has_fired_this_phase: bool,
}

#[derive(Component)]
pub struct StraitAaDrone {
    pub target_drone: Option<Entity>,
    pub alive: bool,
    /// Ticks spent suppressing the current target.
    pub suppress_timer: u32,
}

#[derive(Component)]
pub struct StraitMissile {
    pub state: MissileState,
    pub target_tanker: Option<Entity>,
    pub age_ticks: u32,
}

#[derive(Component)]
pub struct StraitSoldier {
    pub phase: SoldierPhase,
    pub hp: u32,
    pub entity_id: u32,
    /// Ticks until next attack. 0 = ready.
    pub attack_cooldown: u32,
}

#[derive(Component)]
pub struct StraitShaheed {
    pub target: ShaheedTarget,
    pub entity_id: u32,
    pub alive: bool,
    /// Ticks until this shaheed leaves its pad. 0 = flying.
    pub launch_delay: u32,
}

#[derive(Component)]
pub struct StraitBase;

/// What sank the tankers, for the failure reason and the hint loop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LossCauses {
    pub missiles: u32,
    /// Shore fire from soldiers dug in at the lane.
    pub soldiers: u32,
    pub shaheeds: u32,
}

/// Why a convoy attempt failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StraitLoss {
    TankersLost { lost: u32, causes: LossCauses },
    BaseDestroyed,
}

/// How a strait scene ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StraitOutcome {
    Win { tankers_arrived: u32, total: u32 },
    Lose(StraitLoss),
    /// The prelude ran its course. It always ends this way.
    PreludeOver,
}

impl StraitOutcome {
    /// One-line reason shown on the end banner and the debrief.
    pub fn describe(&self, config: &StraitConfig) -> String {
        match self {
            StraitOutcome::Win { tankers_arrived, total } => {
                format!("{tankers_arrived} of {total} tankers made the gulf.")
            }
            StraitOutcome::Lose(StraitLoss::TankersLost { lost, causes }) => {
                let mut by = Vec::new();
                for (n, what) in [(causes.missiles, "missiles"), (causes.soldiers, "shore fire"), (causes.shaheeds, "shaheeds")] {
                    if n > 0 {
                        by.push(format!("{n} to {what}"));
                    }
                }
                format!(
                    "{lost} tankers lost ({}). Fewer than {} can reach the gulf.",
                    by.join(", "),
                    config.min_tankers_win
                )
            }
            StraitOutcome::Lose(StraitLoss::BaseDestroyed) => {
                "Dubai station destroyed. The drone net is down.".to_string()
            }
            StraitOutcome::PreludeOver => "The convoy CO scrubbed the transit.".to_string(),
        }
    }
}

/// Something the client may want to flash on screen. The sim appends; the
/// client drains. Capped so a headless run never grows it without bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StraitFx {
    Bomb { x: f32, y: f32 },
    Airstrike { x: f32, y: f32 },
    TankerHit { x: f32, y: f32 },
    TankerLost { x: f32, y: f32 },
    DroneLost { x: f32, y: f32 },
    BaseHit,
    Intercept { x: f32, y: f32 },
}

const FX_CAP: usize = 256;

/// Master state for one strait attempt.
#[derive(Resource)]
pub struct StraitState {
    /// Always true while the resource exists. Read by the minimap.
    pub initialized: bool,
    pub scenario: StraitScenario,

    // Compute flow (Lua only; the player UI does not expose it)
    pub allocation: ComputeAllocation,
    pub satellite_focal: Option<(i32, i32)>,

    // Logistics charges
    pub airstrike_charges: u32,
    pub airstrike_charge_timer: u32,
    pub drone_rebuild_charges: u32,
    pub drone_rebuild_charge_timer: u32,

    // Patriots (finite, no regen)
    pub patriot_count: u32,
    pub patriot_mode: PatriotMode,

    pub base_hp: u32,

    // Tanker tracking
    pub tankers_spawned: u32,
    pub tankers_arrived: u32,
    pub tankers_destroyed: u32,
    pub lost_to: LossCauses,
    pub tanker_spawn_timer: u32,

    // Drone tracking (player and allied)
    pub next_drone_id: u32,
    pub drones_alive: u32,
    pub allies_lost: u32,

    // Zero-day pipeline (Lua only)
    pub zero_day_slot: ZeroDayState,
    pub zero_days_deployed: [bool; 4],

    // Enemy tracking
    pub initialized_enemies: bool,
    pub reinforcements_spawned: u32,
    pub next_entity_id: u32,

    // Mission phase
    pub mission_tick: u64,
    pub mission_complete: bool,
    pub outcome: Option<StraitOutcome>,
    /// Ticks since the outcome was decided (the end banner's clock).
    pub ticks_since_complete: u32,
    /// The campaign has been told about the outcome.
    pub reported: bool,
    pub convoy_hold: bool,
    pub convoy_ticks: u64,
    /// Prelude allies have started their push north.
    pub allies_pushing: bool,
    /// Where the player's lance is to go, until it is there.
    pub mark: Option<(f32, f32)>,
    /// The tick in which the allies push.
    pub push_at: u64,
    /// So many of all the allies, and of each lance, stay up for now: nobody falls
    /// before the voices have told of those before.
    pub allies_up: (usize, [usize; 3]),
    /// The enemy's clocks stand still: nothing takes off and nobody fires while the
    /// player is still being told what is what.
    pub enemy_waits: bool,

    // Drone rebuilding
    pub drone_rebuilding: bool,
    pub drone_rebuild_timer: u32,

    /// Pending airstrikes: (x, y, ticks until impact).
    pub pending_airstrikes: Vec<(i32, i32, u32)>,

    pub fx: Vec<StraitFx>,
    rng: u64,
}

impl StraitState {
    pub fn new(config: &StraitConfig) -> Self {
        Self {
            initialized: true,
            scenario: config.scenario,
            allocation: ComputeAllocation::default(),
            satellite_focal: None,
            airstrike_charges: config.airstrike_max_charges,
            airstrike_charge_timer: 0,
            drone_rebuild_charges: config.drone_rebuild_max_charges,
            drone_rebuild_charge_timer: 0,
            patriot_count: config.initial_patriots,
            patriot_mode: PatriotMode::default(),
            base_hp: config.base_hp,
            tankers_spawned: 0,
            tankers_arrived: 0,
            tankers_destroyed: 0,
            lost_to: LossCauses::default(),
            tanker_spawn_timer: 0,
            next_drone_id: 0,
            drones_alive: 0,
            allies_lost: 0,
            zero_day_slot: ZeroDayState::default(),
            zero_days_deployed: [false; 4],
            initialized_enemies: false,
            reinforcements_spawned: 0,
            next_entity_id: 0,
            mission_tick: 0,
            mission_complete: false,
            outcome: None,
            ticks_since_complete: 0,
            reported: false,
            convoy_hold: true,
            convoy_ticks: 0,
            allies_pushing: false,
            mark: (config.scenario == StraitScenario::Prelude).then_some(config.prelude_mark),
            push_at: config.prelude_push_tick,
            allies_up: (0, [0; 3]),
            enemy_waits: false,
            drone_rebuilding: false,
            drone_rebuild_timer: 0,
            pending_airstrikes: Vec::new(),
            fx: Vec::new(),
            rng: config.seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    /// Mission outcome once complete.
    pub fn outcome(&self) -> Option<StraitOutcome> {
        self.outcome
    }

    fn push_fx(&mut self, fx: StraitFx) {
        if self.fx.len() >= FX_CAP {
            self.fx.remove(0);
        }
        self.fx.push(fx);
    }

    fn finish(&mut self, outcome: StraitOutcome) {
        self.mission_complete = true;
        self.outcome = Some(outcome);
    }

    /// splitmix64: deterministic, seeded, no external state.
    fn next_u64(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `-span..=span`.
    fn jitter(&mut self, span: i32) -> i32 {
        if span <= 0 {
            return 0;
        }
        (self.next_u64() % (2 * span as u64 + 1)) as i32 - span
    }
}

/// What the player can see this tick.
#[derive(Resource, Clone)]
pub struct StraitVision {
    pub width: usize,
    pub height: usize,
    pub visible: Vec<bool>,
    /// Satellite focal and radius. The satellite also sees hidden launchers.
    pub satellite: Option<(i32, i32, i32)>,
}

impl StraitVision {
    pub fn new(w: usize, h: usize) -> Self {
        Self { width: w, height: h, visible: vec![false; w * h], satellite: None }
    }
    pub fn clear(&mut self) {
        self.visible.fill(false);
        self.satellite = None;
    }
    pub fn reveal(&mut self, cx: i32, cy: i32, radius: i32) {
        let r2 = radius * radius;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy <= r2 {
                    let x = cx + dx;
                    let y = cy + dy;
                    if x >= 0 && x < self.width as i32 && y >= 0 && y < self.height as i32 {
                        self.visible[y as usize * self.width + x as usize] = true;
                    }
                }
            }
        }
    }
    pub fn is_visible(&self, x: i32, y: i32) -> bool {
        if x >= 0 && x < self.width as i32 && y >= 0 && y < self.height as i32 {
            self.visible[y as usize * self.width + x as usize]
        } else {
            false
        }
    }
    /// Whether a ground unit at `pos` shows up. Hidden launchers only show to
    /// the satellite.
    pub fn sees(&self, pos: &StraitPos, concealed: bool) -> bool {
        let (x, y) = (pos.x.round() as i32, pos.y.round() as i32);
        let by_satellite = self.satellite.is_some_and(|(fx, fy, r)| {
            let (dx, dy) = (x - fx, y - fy);
            dx * dx + dy * dy <= r * r
        });
        by_satellite || (!concealed && self.is_visible(x, y))
    }
}

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

/// Start a fresh strait attempt: clears any previous one, inserts new
/// resources, and spawns the base and the opening drones. Enemies deploy on
/// the first tick.
pub fn start_strait(world: &mut World, config: StraitConfig) {
    stop_strait(world);

    let mut state = StraitState::new(&config);
    let (bx, by) = (config.base_x as f32, config.base_y as f32);

    world.spawn((StraitBase, StraitPos::new(bx, by)));

    let allies = if config.scenario == StraitScenario::Prelude {
        config.prelude_allied_drones
    } else {
        0
    };
    for i in 0..config.initial_patrol_drones + allies {
        let mut spot = (bx + (i % 5) as f32 * 2.0 - 4.0, by + (i / 5) as f32 * 2.0 - 4.0);
        // The watch has begun long before anybody takes over: they are in the air.
        if config.scenario == StraitScenario::Prelude {
            spot = match i.checked_sub(config.initial_patrol_drones) {
                None => (110.0 + (i % 2) as f32 * 4.0, 46.0 + (i / 2) as f32 * 4.0),
                Some(n) => (prelude_lane((n * 3 / allies.max(1)) as u8, i + 1), 46.0),
            };
        }
        let (x, y) = spot;
        let drone = spawn_drone_world(world, &mut state, x, y);
        if i >= config.initial_patrol_drones {
            let lance = ((i - config.initial_patrol_drones) * 3 / allies.max(1)) as u8;
            world.entity_mut(drone).insert(AlliedDrone { lance });
        }
    }

    world.insert_resource(StraitVision::new(config.map_width as usize, config.map_height as usize));
    world.insert_resource(state);
    world.insert_resource(StraitConfigRes(config));
    world.get_resource_or_insert_with(StraitCommands::default).0.clear();
}

/// Remove every strait entity and resource. Safe to call when nothing runs.
pub fn stop_strait(world: &mut World) {
    let entities: Vec<Entity> = world
        .query_filtered::<Entity, With<StraitPos>>()
        .iter(world)
        .collect();
    for e in entities {
        world.despawn(e);
    }
    world.remove_resource::<StraitState>();
    world.remove_resource::<StraitVision>();
    world.remove_resource::<StraitConfigRes>();
    if let Some(mut q) = world.get_resource_mut::<StraitCommands>() {
        q.0.clear();
    }
}

fn new_drone(id: u32, x: f32, y: f32) -> (StraitDrone, StraitPos) {
    (
        StraitDrone {
            patrol_waypoints: vec![GridPos::new(x.round() as i32, y.round() as i32)],
            current_wp_index: 0,
            alive: true,
            drone_id: id,
            mode: DroneMode::Patrol,
            flare_cooldown: 0,
            bomb_ready: true,
            bomb_reload_timer: 0,
        },
        StraitPos::new(x, y),
    )
}

fn spawn_drone_world(world: &mut World, state: &mut StraitState, x: f32, y: f32) -> Entity {
    let id = state.next_drone_id;
    state.next_drone_id += 1;
    state.drones_alive += 1;
    world.spawn(new_drone(id, x, y)).id()
}

fn spawn_drone(commands: &mut Commands, state: &mut StraitState, x: f32, y: f32) -> Entity {
    let id = state.next_drone_id;
    state.next_drone_id += 1;
    state.drones_alive += 1;
    commands.spawn(new_drone(id, x, y)).id()
}

// ---------------------------------------------------------------------------
// Orders
// ---------------------------------------------------------------------------

/// Apply one order. Orders to dead, allied or unknown drones do nothing, and
/// nothing applies once the mission is decided.
pub fn apply_strait_command(world: &mut World, cmd: StraitCommand) {
    let Some(config) = world.get_resource::<StraitConfigRes>().map(|c| c.0.clone()) else {
        return;
    };
    if world.get_resource::<StraitState>().is_none_or(|s| s.mission_complete) {
        return;
    }

    let drone_order = |world: &mut World, drone_id: u32, f: &dyn Fn(&mut StraitDrone)| {
        let mut q = world.query_filtered::<&mut StraitDrone, Without<AlliedDrone>>();
        if let Some(mut d) = q.iter_mut(world).find(|d| d.drone_id == drone_id && d.alive) {
            f(&mut d);
        }
    };

    match cmd {
        StraitCommand::SetPatrol { drone_id, waypoints } => {
            if waypoints.is_empty() {
                return;
            }
            let wps: Vec<GridPos> = waypoints.iter().map(|&(x, y)| GridPos::new(x, y)).collect();
            drone_order(world, drone_id, &|d| {
                d.patrol_waypoints = wps.clone();
                d.current_wp_index = 0;
                d.mode = DroneMode::Patrol;
            });
        }
        StraitCommand::DroneBomb { drone_id, target_x, target_y } => {
            drone_order(world, drone_id, &|d| {
                d.mode = DroneMode::BombTarget { x: target_x as f32, y: target_y as f32 };
            });
        }
        StraitCommand::DroneGuardBase { drone_id } => {
            drone_order(world, drone_id, &|d| d.mode = DroneMode::GuardBase);
        }
        StraitCommand::DroneMoveTo { drone_id, x, y } => {
            drone_order(world, drone_id, &|d| {
                d.mode = DroneMode::MoveTo { x: x as f32, y: y as f32 };
            });
        }
        cmd => {
            let mut state = world.resource_mut::<StraitState>();
            match cmd {
                StraitCommand::SetSatelliteFocal { x, y } => state.satellite_focal = Some((x, y)),
                StraitCommand::AllocateCompute(alloc) => state.allocation = alloc,
                StraitCommand::BuildZeroDay(zd) => {
                    if matches!(state.zero_day_slot, ZeroDayState::Idle) {
                        state.zero_day_slot = ZeroDayState::Building {
                            exploit_type: zd,
                            progress: 0.0,
                            required: config.zero_day_build_ticks(zd),
                        };
                    }
                }
                StraitCommand::DeployZeroDay { exploit_type, .. } => {
                    if matches!(state.zero_day_slot, ZeroDayState::Ready(t) if t == exploit_type) {
                        state.zero_day_slot = ZeroDayState::Idle;
                        state.zero_days_deployed[exploit_type as usize] = true;
                    }
                }
                StraitCommand::CallAirstrike { x, y } => {
                    if state.airstrike_charges > 0 {
                        state.airstrike_charges -= 1;
                        state.pending_airstrikes.push((x, y, config.airstrike_delay_ticks));
                    }
                }
                StraitCommand::RebuildDrone => {
                    if !state.drone_rebuilding && state.drone_rebuild_charges > 0 {
                        state.drone_rebuild_charges -= 1;
                        state.drone_rebuilding = true;
                        state.drone_rebuild_timer = config.drone_rebuild_ticks;
                    }
                }
                StraitCommand::LaunchAllBoats => {
                    if state.scenario == StraitScenario::Convoy {
                        state.convoy_hold = false;
                    }
                }
                StraitCommand::HoldBoats => state.convoy_hold = true,
                StraitCommand::SetPatriotMode { missiles_only } => {
                    state.patriot_mode =
                        if missiles_only { PatriotMode::MissilesOnly } else { PatriotMode::Auto };
                }
                StraitCommand::SetPatrol { .. }
                | StraitCommand::DroneBomb { .. }
                | StraitCommand::DroneGuardBase { .. }
                | StraitCommand::DroneMoveTo { .. } => unreachable!("drone orders handled above"),
            }
        }
    }
}

/// Drain the order queue into the world. First system of every tick.
fn strait_apply_commands(world: &mut World) {
    let cmds = match world.get_resource_mut::<StraitCommands>() {
        Some(mut q) => std::mem::take(&mut q.0),
        None => return,
    };
    for cmd in cmds {
        apply_strait_command(world, cmd);
    }
}

// ---------------------------------------------------------------------------
// Simulation systems
// ---------------------------------------------------------------------------

fn strait_tick(mut state: ResMut<StraitState>) {
    if state.mission_complete {
        state.ticks_since_complete = state.ticks_since_complete.saturating_add(1);
        return;
    }
    state.mission_tick += 1;
}

/// Zero-day progress + logistics charge regen.
fn strait_flow_tick(mut state: ResMut<StraitState>, config: Res<StraitConfigRes>) {
    if state.mission_complete { return; }

    let zd_slice = state.allocation.zero_day;
    if let ZeroDayState::Building { exploit_type, progress, required } = &mut state.zero_day_slot {
        *progress += zd_slice;
        if *progress >= *required {
            let zt = *exploit_type;
            state.zero_day_slot = ZeroDayState::Ready(zt);
        }
    }

    if state.airstrike_charges < config.airstrike_max_charges {
        state.airstrike_charge_timer += 1;
        if state.airstrike_charge_timer >= config.airstrike_charge_regen_ticks {
            state.airstrike_charge_timer = 0;
            state.airstrike_charges += 1;
        }
    } else {
        state.airstrike_charge_timer = 0;
    }

    if state.drone_rebuild_charges < config.drone_rebuild_max_charges {
        state.drone_rebuild_charge_timer += 1;
        if state.drone_rebuild_charge_timer >= config.drone_rebuild_charge_regen_ticks {
            state.drone_rebuild_charge_timer = 0;
            state.drone_rebuild_charges += 1;
        }
    } else {
        state.drone_rebuild_charge_timer = 0;
    }
}

fn strait_drone_flare_tick(mut drones: Query<&mut StraitDrone>, state: Res<StraitState>) {
    if state.mission_complete { return; }
    for mut drone in drones.iter_mut() {
        if !drone.alive { continue; }
        if drone.flare_cooldown > 0 { drone.flare_cooldown -= 1; }
        if !drone.bomb_ready && drone.bomb_reload_timer > 0 {
            drone.bomb_reload_timer -= 1;
            if drone.bomb_reload_timer == 0 {
                drone.bomb_ready = true;
            }
        }
    }
}

fn strait_move_drones(
    mut drones: Query<(&mut StraitDrone, &mut StraitPos)>,
    config: Res<StraitConfigRes>,
    state: Res<StraitState>,
) {
    if state.mission_complete { return; }
    let speed = config.drone_speed;

    for (mut drone, mut pos) in drones.iter_mut() {
        if !drone.alive { continue; }

        let (tx, ty) = match drone.mode {
            DroneMode::Patrol => {
                if drone.patrol_waypoints.is_empty() { continue; }
                let wp = drone.patrol_waypoints[drone.current_wp_index % drone.patrol_waypoints.len()];
                (wp.x as f32, wp.y as f32)
            }
            DroneMode::MoveTo { x, y } | DroneMode::BombTarget { x, y } => (x, y),
            DroneMode::GuardBase => (config.base_x as f32, config.base_y as f32),
        };

        let (dx, dy) = (tx - pos.x, ty - pos.y);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= speed {
            pos.x = tx;
            pos.y = ty;
            match drone.mode {
                DroneMode::Patrol => {
                    drone.current_wp_index = (drone.current_wp_index + 1) % drone.patrol_waypoints.len();
                }
                DroneMode::MoveTo { x, y } => {
                    // Arrived: hold station here.
                    drone.patrol_waypoints = vec![GridPos::new(x.round() as i32, y.round() as i32)];
                    drone.current_wp_index = 0;
                    drone.mode = DroneMode::Patrol;
                }
                _ => {}
            }
        } else {
            pos.x += dx / dist * speed;
            pos.y += dy / dist * speed;
        }
    }
}

/// A BombTarget drone in range drops its bomb, then returns to its post.
fn strait_drone_bomb(
    mut commands: Commands,
    mut drones: Query<(&mut StraitDrone, &StraitPos)>,
    launchers: Query<(Entity, &StraitLauncher, &StraitPos), Without<StraitDrone>>,
    aa_drones: Query<(Entity, &StraitAaDrone, &StraitPos), (Without<StraitDrone>, Without<StraitLauncher>)>,
    soldiers: Query<(Entity, &StraitSoldier, &StraitPos), (Without<StraitDrone>, Without<StraitLauncher>, Without<StraitAaDrone>)>,
    config: Res<StraitConfigRes>,
    mut state: ResMut<StraitState>,
) {
    if state.mission_complete { return; }
    let bomb_range_sq = config.drone_bomb_range * config.drone_bomb_range;
    let mut killed: Vec<Entity> = Vec::new();

    for (mut drone, dpos) in drones.iter_mut() {
        if !drone.alive || !drone.bomb_ready { continue; }
        let DroneMode::BombTarget { x: tx, y: ty } = drone.mode else { continue; };

        let bomb_pos = StraitPos::new(tx, ty);
        if bomb_pos.dist_sq(dpos) > bomb_range_sq { continue; }

        drone.bomb_ready = false;
        drone.bomb_reload_timer = config.drone_bomb_reload;
        // Back to its post: the patrol or station it held before the run.
        drone.mode = DroneMode::Patrol;
        state.push_fx(StraitFx::Bomb { x: tx, y: ty });

        for (entity, aa, apos) in aa_drones.iter() {
            if aa.alive && bomb_pos.dist_sq(apos) <= bomb_range_sq && !killed.contains(&entity) {
                killed.push(entity);
            }
        }
        for (entity, _, spos) in soldiers.iter() {
            if bomb_pos.dist_sq(spos) <= bomb_range_sq && !killed.contains(&entity) {
                killed.push(entity);
            }
        }
        // Concealed launchers are out of reach of a drone's bomb.
        for (entity, launcher, lpos) in launchers.iter() {
            if launcher.phase != LauncherPhase::Hidden
                && bomb_pos.dist_sq(lpos) <= bomb_range_sq
                && !killed.contains(&entity)
            {
                killed.push(entity);
            }
        }
    }
    for e in killed {
        commands.entity(e).despawn();
    }
}

/// Every flying drone shoots down active shaheeds that come close.
fn strait_drone_intercept_shaheeds(
    mut commands: Commands,
    drones: Query<(&StraitDrone, &StraitPos)>,
    mut shaheeds: Query<(Entity, &mut StraitShaheed, &StraitPos), Without<StraitDrone>>,
    config: Res<StraitConfigRes>,
    mut state: ResMut<StraitState>,
) {
    if state.mission_complete { return; }
    let range_sq = config.drone_intercept_range * config.drone_intercept_range;
    let drone_positions: Vec<StraitPos> =
        drones.iter().filter(|(d, _)| d.alive).map(|(_, p)| *p).collect();

    for (entity, mut shaheed, spos) in shaheeds.iter_mut() {
        if !shaheed.alive || shaheed.launch_delay > 0 { continue; }
        if drone_positions.iter().any(|d| d.dist_sq(spos) <= range_sq) {
            shaheed.alive = false;
            commands.entity(entity).despawn();
            state.push_fx(StraitFx::Intercept { x: spos.x, y: spos.y });
        }
    }
}

/// Vision from every friendly drone (allied lances share their feeds), the
/// base, and the satellite.
fn strait_update_vision(
    mut vision: ResMut<StraitVision>,
    drones: Query<(&StraitDrone, &StraitPos)>,
    state: Res<StraitState>,
    config: Res<StraitConfigRes>,
) {
    vision.clear();
    for (drone, pos) in drones.iter() {
        if drone.alive {
            vision.reveal(pos.x.round() as i32, pos.y.round() as i32, config.drone_vision_radius);
        }
    }
    vision.reveal(config.base_x, config.base_y, config.drone_vision_radius);
    if let Some((fx, fy)) = state.satellite_focal {
        let r = config.satellite_vision_radius;
        vision.reveal(fx, fy, r);
        vision.satellite = Some((fx, fy, r));
    }
}

fn strait_spawn_tankers(
    mut commands: Commands,
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete || state.tankers_spawned >= config.total_tankers { return; }
    if state.convoy_hold { return; }

    // The first tanker sails the tick the convoy launches.
    if state.tankers_spawned > 0 {
        state.tanker_spawn_timer += 1;
        if state.tanker_spawn_timer < config.tanker_spawn_interval { return; }
    }
    state.tanker_spawn_timer = 0;

    let idx = state.tankers_spawned;
    state.tankers_spawned += 1;
    let lane_y = 29 + (idx % 3) as i32;
    commands.spawn((
        StraitTanker {
            hp: config.tanker_hp,
            lane_y,
            target_x: (config.map_width - 1) as f32,
            arrived: false,
            destroyed: false,
            tanker_index: idx,
        },
        StraitPos::new(0.0, lane_y as f32),
    ));
}

fn strait_move_tankers(
    mut state: ResMut<StraitState>,
    mut tankers: Query<(&mut StraitTanker, &mut StraitPos)>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete { return; }
    if !state.convoy_hold {
        state.convoy_ticks += 1;
    }
    for (mut tanker, mut pos) in tankers.iter_mut() {
        if tanker.arrived || tanker.destroyed { continue; }
        pos.x += config.tanker_speed;
        if pos.x >= tanker.target_x {
            tanker.arrived = true;
            state.tankers_arrived += 1;
        }
    }
}

/// Enemy director: the deployed force on tick 1, then a slow trickle.
fn strait_enemy_director(
    mut commands: Commands,
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
    tankers: Query<&StraitTanker>,
) {
    if state.mission_complete { return; }
    let map_w = config.map_width as f32;
    let max_x = config.map_width as i32 - 2;

    if !state.initialized_enemies {
        state.initialized_enemies = true;

        for &(x, y) in &config.prelude_aa {
            if config.scenario == StraitScenario::Prelude {
                spawn_aa(&mut commands, x, y);
            }
        }

        let spacing = map_w / (config.deployed_launchers + 1) as f32;
        for i in 0..config.deployed_launchers {
            let x = (((i + 1) as f32 * spacing) as i32 + state.jitter(20)).clamp(1, max_x);
            let stagger = (100 + i as i32 * 200 + state.jitter(60)).max(20) as u32;
            spawn_launcher(&mut commands, x, stagger);
        }
        for i in 0..config.deployed_aa {
            let x = map_w * (i as f32 + 1.0) / (config.deployed_aa as f32 + 1.0) + state.jitter(40) as f32;
            spawn_aa(&mut commands, x.clamp(1.0, max_x as f32), 12.0);
        }
        for i in 0..config.deployed_soldiers {
            let x = map_w * (i as f32 + 1.0) / (config.deployed_soldiers as f32 + 1.0) + state.jitter(15) as f32;
            let y = 8.0 + (i % 3) as f32 * 3.0;
            spawn_soldier(&mut commands, &mut state, x.clamp(1.0, max_x as f32), y, &config);
        }
        for i in 0..config.deployed_shaheeds {
            let x = map_w * (i as f32 + 1.0) / (config.deployed_shaheeds as f32 + 1.0) + state.jitter(15) as f32;
            let delay = (100 + i as i32 * 200 + state.jitter(80)).max(20) as u32;
            spawn_shaheed(&mut commands, &mut state, x.clamp(1.0, max_x as f32), 3.0, ShaheedTarget::Base, delay);
        }
        return;
    }

    if config.reinforcement_interval == 0 { return; }
    if state.reinforcements_spawned >= config.reinforcement_cap { return; }
    if state.mission_tick % config.reinforcement_interval as u64 != 0 { return; }

    let (r_launchers, r_aa, r_soldiers, r_shaheeds) = config.reinforcement_batch;
    for _ in 0..r_launchers {
        if state.reinforcements_spawned >= config.reinforcement_cap { break; }
        let x = (map_w * 0.5) as i32 + state.jitter((map_w * 0.35) as i32);
        spawn_launcher(&mut commands, x.clamp(1, max_x), 40);
        state.reinforcements_spawned += 1;
    }
    for _ in 0..r_aa {
        if state.reinforcements_spawned >= config.reinforcement_cap { break; }
        let x = map_w * 0.5 + state.jitter((map_w * 0.35) as i32) as f32;
        spawn_aa(&mut commands, x, 14.0);
        state.reinforcements_spawned += 1;
    }
    for _ in 0..r_soldiers {
        if state.reinforcements_spawned >= config.reinforcement_cap { break; }
        let x = map_w * 0.5 + state.jitter((map_w * 0.35) as i32) as f32;
        spawn_soldier(&mut commands, &mut state, x, 6.0, &config);
        state.reinforcements_spawned += 1;
    }
    for _ in 0..r_shaheeds {
        if state.reinforcements_spawned >= config.reinforcement_cap { break; }
        let x = map_w * 0.5 + state.jitter((map_w * 0.35) as i32) as f32;
        let sailing: Vec<u32> = tankers
            .iter()
            .filter(|t| !t.arrived && !t.destroyed)
            .map(|t| t.tanker_index)
            .collect();
        let target = if sailing.is_empty() {
            ShaheedTarget::Base
        } else {
            ShaheedTarget::Ship(sailing[(state.next_u64() % sailing.len() as u64) as usize])
        };
        spawn_shaheed(&mut commands, &mut state, x, 3.0, target, 0);
        state.reinforcements_spawned += 1;
    }
}

fn spawn_launcher(commands: &mut Commands, x: i32, stagger_ticks: u32) {
    commands.spawn((
        StraitLauncher {
            phase: LauncherPhase::Hidden,
            phase_timer: stagger_ticks,
            hidden_pos: GridPos::new(x, 4),
            firing_pos: GridPos::new(x, 9),
            salvo_count: 0,
            has_fired_this_phase: false,
        },
        StraitPos::new(x as f32, 4.0),
    ));
}

fn spawn_aa(commands: &mut Commands, x: f32, y: f32) {
    commands.spawn((
        StraitAaDrone { target_drone: None, alive: true, suppress_timer: 0 },
        StraitPos::new(x, y),
    ));
}

fn spawn_soldier(commands: &mut Commands, state: &mut StraitState, x: f32, y: f32, config: &StraitConfig) {
    let id = state.next_entity_id;
    state.next_entity_id += 1;
    commands.spawn((
        StraitSoldier { phase: SoldierPhase::Advancing, hp: 1, entity_id: id, attack_cooldown: 0 },
        StraitPos::new(x, y.min(config.soldier_engage_y)),
    ));
}

fn spawn_shaheed(commands: &mut Commands, state: &mut StraitState, x: f32, y: f32, target: ShaheedTarget, launch_delay: u32) {
    let id = state.next_entity_id;
    state.next_entity_id += 1;
    commands.spawn((
        StraitShaheed { target, entity_id: id, alive: true, launch_delay },
        StraitPos::new(x, y),
    ));
}

/// The column a prelude drone keeps: each lance is spread across its sector, so
/// that they arrive one at a time.
fn prelude_lane(lance: u8, drone: u32) -> f32 {
    (80 + lance as i32 * 80 + (drone as i32 % 6) * 6 - 15) as f32
}

/// Of Bravo two come back.
const BRAVO_COMES_BACK: usize = 2;
/// In the prelude the enemy does not follow south of here: who holds the median lives.
const MEDIAN: f32 = 33.0;

/// So near to its mark the player's lance is there, in tiles.
const ON_THE_MARK: f32 = 5.0;

/// Prelude only: the other three lances hold the median, then push north in
/// singles. No bombs, no swarming; only what is left of Bravo falls back. They wait for the
/// player's lance to be where it was sent, but not for ever.
fn strait_prelude_allies(
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
    mut allies: Query<(&mut StraitDrone, &AlliedDrone)>,
    mine: Query<(&StraitDrone, &StraitPos), Without<AlliedDrone>>,
) {
    if state.mission_complete || config.scenario != StraitScenario::Prelude { return; }
    if let Some((x, y)) = state.mark
        && mine.iter().any(|(d, at)| d.alive && (at.x - x).hypot(at.y - y) < ON_THE_MARK)
    {
        state.mark = None;
        state.push_at = state.push_at.min(state.mission_tick + config.prelude_mark_ticks);
    }
    let pushing = state.mission_tick >= state.push_at;
    if pushing {
        state.mark = None;
    }
    state.allies_pushing = pushing;
    let bravo = allies.iter().filter(|(d, a)| d.alive && a.lance == 0).count();

    for (mut drone, ally) in allies.iter_mut() {
        if !drone.alive { continue; }
        let lane_x = prelude_lane(ally.lance, drone.drone_id) as i32;
        let back = ally.lance == 0 && bravo <= BRAVO_COMES_BACK;
        let y = if back { 46 } else if pushing { 10 } else { 35 };
        drone.patrol_waypoints = vec![GridPos::new(lane_x, y)];
        drone.current_wp_index = 0;
        drone.mode = DroneMode::Patrol;
    }
}

fn strait_launcher_fsm(
    mut launchers: Query<(&mut StraitLauncher, &mut StraitPos)>,
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete || state.enemy_waits { return; }
    let max_x = config.map_width as i32 - 2;

    for (mut launcher, mut pos) in launchers.iter_mut() {
        if launcher.phase_timer > 0 {
            launcher.phase_timer -= 1;
            continue;
        }
        match launcher.phase {
            LauncherPhase::Hidden => {
                launcher.phase = LauncherPhase::Setting;
                launcher.phase_timer = 30;
                launcher.has_fired_this_phase = false;
                pos.x = launcher.firing_pos.x as f32;
                pos.y = launcher.firing_pos.y as f32;
            }
            LauncherPhase::Setting => {
                launcher.phase = LauncherPhase::Firing;
                launcher.phase_timer = 20;
            }
            LauncherPhase::Firing => {
                launcher.phase = LauncherPhase::Retreating;
                launcher.phase_timer = 20;
            }
            LauncherPhase::Retreating => {
                // Relocate along the coast before the next salvo.
                let shift = state.jitter(8);
                launcher.hidden_pos.x = (launcher.hidden_pos.x + shift).clamp(1, max_x);
                launcher.firing_pos.x = launcher.hidden_pos.x;
                launcher.phase = LauncherPhase::Hidden;
                launcher.phase_timer = 80 + launcher.salvo_count * 20;
                launcher.salvo_count += 1;
                pos.x = launcher.hidden_pos.x as f32;
                pos.y = launcher.hidden_pos.y as f32;
            }
        }
    }
}

/// Firing launchers shoot once per salvo: at the nearest tanker, or the base.
fn strait_spawn_missiles(
    mut commands: Commands,
    mut launchers: Query<&mut StraitLauncher>,
    tankers: Query<(Entity, &StraitTanker, &StraitPos)>,
    config: Res<StraitConfigRes>,
    state: Res<StraitState>,
) {
    if state.mission_complete { return; }

    for mut launcher in launchers.iter_mut() {
        if launcher.phase != LauncherPhase::Firing || launcher.has_fired_this_phase { continue; }
        launcher.has_fired_this_phase = true;

        let (fx, fy) = (launcher.firing_pos.x as f32, launcher.firing_pos.y as f32);
        let from = StraitPos::new(fx, fy);
        let target = tankers
            .iter()
            .filter(|(_, t, _)| !t.arrived && !t.destroyed)
            .min_by(|(_, _, a), (_, _, b)| from.dist_sq(a).total_cmp(&from.dist_sq(b)));

        let (target_entity, target_x, target_y) = match target {
            Some((entity, tanker, tpos)) => {
                // Lead the target: aim where the tanker will be on impact.
                let lead = tpos.x + config.tanker_speed * config.missile_flight_ticks as f32;
                (Some(entity), lead, tanker.lane_y as f32)
            }
            None => (None, config.base_x as f32, config.base_y as f32),
        };

        commands.spawn((
            StraitMissile {
                state: MissileState::InFlight { origin_x: fx, origin_y: fy, target_x, target_y, progress: 0.0 },
                target_tanker: target_entity,
                age_ticks: 0,
            },
            StraitPos::new(fx, fy),
        ));
    }
}

fn strait_missile_flight(
    mut missiles: Query<(&mut StraitMissile, &mut StraitPos)>,
    config: Res<StraitConfigRes>,
    state: Res<StraitState>,
) {
    if state.mission_complete { return; }
    let step = 1.0 / config.missile_flight_ticks as f32;
    for (mut missile, mut pos) in missiles.iter_mut() {
        if let MissileState::InFlight { origin_x, origin_y, target_x, target_y, progress } = &mut missile.state {
            *progress += step;
            pos.x = *origin_x + (*target_x - *origin_x) * *progress;
            pos.y = *origin_y + (*target_y - *origin_y) * *progress;
        }
        missile.age_ticks += 1;
    }
}

/// Patriots at the base: one interceptor per kill, never regenerates.
fn strait_patriot_system(
    mut commands: Commands,
    mut state: ResMut<StraitState>,
    mut missiles: Query<(Entity, &mut StraitMissile, &StraitPos)>,
    shaheeds: Query<(Entity, &StraitShaheed, &StraitPos), Without<StraitMissile>>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete || state.patriot_count == 0 { return; }

    let base_pos = StraitPos::new(config.base_x as f32, config.base_y as f32);
    let range_sq = config.patriot_range * config.patriot_range;

    for (entity, mut missile, mpos) in missiles.iter_mut() {
        if state.patriot_count == 0 { break; }
        let MissileState::InFlight { progress, .. } = missile.state else { continue; };
        if progress > 0.3 && base_pos.dist_sq(mpos) <= range_sq {
            state.patriot_count -= 1;
            missile.state = MissileState::Intercepted;
            commands.entity(entity).despawn();
            state.push_fx(StraitFx::Intercept { x: mpos.x, y: mpos.y });
        }
    }

    if state.patriot_mode == PatriotMode::Auto {
        for (entity, shaheed, spos) in shaheeds.iter() {
            if state.patriot_count == 0 { break; }
            if !shaheed.alive || shaheed.launch_delay > 0 || shaheed.target != ShaheedTarget::Base { continue; }
            if base_pos.dist_sq(spos) <= range_sq {
                state.patriot_count -= 1;
                commands.entity(entity).despawn();
                state.push_fx(StraitFx::Intercept { x: spos.x, y: spos.y });
            }
        }
    }
}

fn strait_missile_impact(
    mut commands: Commands,
    mut missiles: Query<(Entity, &mut StraitMissile, &StraitPos)>,
    mut tankers: Query<(&mut StraitTanker, &StraitPos), Without<StraitMissile>>,
    mut state: ResMut<StraitState>,
) {
    if state.mission_complete { return; }

    for (entity, mut missile, mpos) in missiles.iter_mut() {
        let MissileState::InFlight { progress, .. } = missile.state else { continue; };
        if progress < 1.0 { continue; }
        missile.state = MissileState::Impact;

        match missile.target_tanker {
            Some(target) => {
                if let Ok((mut tanker, tpos)) = tankers.get_mut(target)
                    && !tanker.destroyed
                    && !tanker.arrived
                {
                    tanker.hp = tanker.hp.saturating_sub(1);
                    if tanker.hp == 0 {
                        tanker.destroyed = true;
                        state.tankers_destroyed += 1;
                        state.lost_to.missiles += 1;
                        state.push_fx(StraitFx::TankerLost { x: tpos.x, y: tpos.y });
                    } else {
                        state.push_fx(StraitFx::TankerHit { x: tpos.x, y: tpos.y });
                    }
                } else {
                    state.push_fx(StraitFx::Bomb { x: mpos.x, y: mpos.y });
                }
            }
            None => {
                state.base_hp = state.base_hp.saturating_sub(1);
                state.push_fx(StraitFx::BaseHit);
            }
        }
        commands.entity(entity).despawn();
    }
}

/// AA drones chase the nearest drone and shoot it down after a lock-on. A
/// ready flare breaks one lock. Enough drones with ready flares inside its
/// range overwhelm it.
fn strait_enemy_aa(
    mut aa_drones: Query<(&mut StraitAaDrone, &mut StraitPos), Without<StraitDrone>>,
    mut drones: Query<(Entity, &mut StraitDrone, &StraitPos, Option<&AlliedDrone>), Without<StraitAaDrone>>,
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete { return; }
    let suppress_range_sq = config.aa_suppress_range * config.aa_suppress_range;
    let prelude = config.scenario == StraitScenario::Prelude;

    for (mut aa, mut aa_pos) in aa_drones.iter_mut() {
        if !aa.alive { continue; }

        let mut nearest: Option<(Entity, f32, StraitPos)> = None;
        for (entity, drone, dpos, _) in drones.iter() {
            if !drone.alive || prelude && dpos.y > MEDIAN { continue; }
            let d2 = aa_pos.dist_sq(dpos);
            if nearest.is_none_or(|(_, nd, _)| d2 < nd) {
                nearest = Some((entity, d2, *dpos));
            }
        }
        let Some((target_entity, dist_sq, target_pos)) = nearest else { continue; };
        if aa.target_drone != Some(target_entity) {
            aa.suppress_timer = 0;
        }
        aa.target_drone = Some(target_entity);

        let dist = dist_sq.sqrt();
        if dist > 0.5 {
            aa_pos.x += (target_pos.x - aa_pos.x) / dist * config.aa_speed;
            aa_pos.y += (target_pos.y - aa_pos.y) / dist * config.aa_speed;
        }

        if dist_sq > suppress_range_sq {
            aa.suppress_timer = 0;
            continue;
        }

        let flares_in_range = drones
            .iter()
            .filter(|(_, d, p, _)| d.alive && d.flare_cooldown == 0 && aa_pos.dist_sq(p) <= suppress_range_sq)
            .count() as u32;
        if flares_in_range >= config.aa_swarm_threshold {
            for (_, mut drone, dpos, _) in drones.iter_mut() {
                if drone.alive && drone.flare_cooldown == 0 && aa_pos.dist_sq(dpos) <= suppress_range_sq {
                    drone.flare_cooldown = config.drone_flare_cooldown;
                }
            }
            aa.suppress_timer = 0;
            continue;
        }

        aa.suppress_timer += 1;
        if aa.suppress_timer < config.aa_engagement_ticks { continue; }
        aa.suppress_timer = 0;
        let up = |lance: Option<u8>| {
            drones.iter().filter(|(_, d, _, a)| d.alive && a.is_some_and(|a| lance.is_none_or(|l| l == a.lance))).count()
        };
        let spared = drones.get(target_entity).ok().and_then(|(.., a)| a).is_some_and(|a| {
            let (all, lances) = state.allies_up;
            let floor = if a.lance == 0 { BRAVO_COMES_BACK } else { lances[a.lance as usize] };
            up(Some(a.lance)) <= floor || up(None) <= all
        });
        if let Ok((_, mut drone, dpos, allied)) = drones.get_mut(target_entity)
            && drone.alive
        {
            if drone.flare_cooldown == 0 || spared {
                drone.flare_cooldown = config.drone_flare_cooldown;
            } else {
                drone.alive = false;
                state.drones_alive = state.drones_alive.saturating_sub(1);
                if allied.is_some() {
                    state.allies_lost += 1;
                }
                state.push_fx(StraitFx::DroneLost { x: dpos.x, y: dpos.y });
            }
        }
    }
}

/// Soldiers walk to the lane, dig in, and shoot passing tankers.
fn strait_soldier_ai(
    mut soldiers: Query<(&mut StraitSoldier, &mut StraitPos)>,
    mut tankers: Query<(&mut StraitTanker, &StraitPos), Without<StraitSoldier>>,
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete { return; }
    let danger_sq = config.soldier_danger_range * config.soldier_danger_range;

    for (mut soldier, mut pos) in soldiers.iter_mut() {
        match soldier.phase {
            SoldierPhase::Advancing => {
                pos.y += config.soldier_speed;
                if pos.y >= config.soldier_engage_y {
                    pos.y = config.soldier_engage_y;
                    soldier.phase = SoldierPhase::Engaged;
                }
            }
            SoldierPhase::Engaged => {
                if soldier.attack_cooldown > 0 {
                    soldier.attack_cooldown -= 1;
                    continue;
                }
                for (mut tanker, tpos) in tankers.iter_mut() {
                    if tanker.arrived || tanker.destroyed { continue; }
                    if pos.dist_sq(tpos) <= danger_sq {
                        tanker.hp = tanker.hp.saturating_sub(1);
                        if tanker.hp == 0 {
                            tanker.destroyed = true;
                            state.tankers_destroyed += 1;
                            state.lost_to.soldiers += 1;
                            state.push_fx(StraitFx::TankerLost { x: tpos.x, y: tpos.y });
                        } else {
                            state.push_fx(StraitFx::TankerHit { x: tpos.x, y: tpos.y });
                        }
                        soldier.attack_cooldown = config.soldier_attack_cooldown;
                        break;
                    }
                }
            }
        }
    }
}

fn strait_shaheed_ai(
    mut commands: Commands,
    mut shaheeds: Query<(Entity, &mut StraitShaheed, &mut StraitPos)>,
    mut tankers: Query<(&mut StraitTanker, &StraitPos), Without<StraitShaheed>>,
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete || state.enemy_waits { return; }

    for (entity, mut shaheed, mut pos) in shaheeds.iter_mut() {
        if !shaheed.alive { continue; }
        if shaheed.launch_delay > 0 {
            shaheed.launch_delay -= 1;
            continue;
        }
        if let ShaheedTarget::Ship(idx) = shaheed.target
            && !tankers.iter().any(|(t, _)| t.tanker_index == idx && !t.arrived && !t.destroyed)
        {
            shaheed.target = ShaheedTarget::Base;
        }
        let (tx, ty) = match shaheed.target {
            ShaheedTarget::Base => (config.base_x as f32, config.base_y as f32),
            ShaheedTarget::Ship(idx) => tankers
                .iter()
                .find(|(t, _)| t.tanker_index == idx)
                .map(|(_, p)| (p.x, p.y))
                .unwrap_or((config.base_x as f32, config.base_y as f32)),
        };

        let (dx, dy) = (tx - pos.x, ty - pos.y);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > 1.0 {
            pos.x += dx / dist * config.shaheed_speed;
            pos.y += dy / dist * config.shaheed_speed;
            continue;
        }

        match shaheed.target {
            ShaheedTarget::Base => {
                state.base_hp = state.base_hp.saturating_sub(config.shaheed_damage);
                state.push_fx(StraitFx::BaseHit);
            }
            ShaheedTarget::Ship(idx) => {
                if let Some((mut tanker, tpos)) = tankers.iter_mut().find(|(t, _)| t.tanker_index == idx) {
                    tanker.hp = tanker.hp.saturating_sub(config.shaheed_damage);
                    if tanker.hp == 0 {
                        tanker.destroyed = true;
                        state.tankers_destroyed += 1;
                        state.lost_to.shaheeds += 1;
                        state.push_fx(StraitFx::TankerLost { x: tpos.x, y: tpos.y });
                    } else {
                        state.push_fx(StraitFx::TankerHit { x: tpos.x, y: tpos.y });
                    }
                }
            }
        }
        shaheed.alive = false;
        commands.entity(entity).despawn();
    }
}

fn strait_drone_rebuild(
    mut commands: Commands,
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
) {
    if !state.drone_rebuilding || state.mission_complete { return; }
    if state.drone_rebuild_timer > 0 {
        state.drone_rebuild_timer -= 1;
        return;
    }
    state.drone_rebuilding = false;
    spawn_drone(&mut commands, &mut state, config.base_x as f32, config.base_y as f32);
}

/// Airstrikes land after a delay and hit everything on the ground in radius,
/// concealed launchers included.
fn strait_airstrike(
    mut commands: Commands,
    mut state: ResMut<StraitState>,
    targets: Query<(Entity, &StraitPos), Or<(With<StraitLauncher>, With<StraitAaDrone>, With<StraitSoldier>)>>,
    config: Res<StraitConfigRes>,
) {
    if state.mission_complete { return; }
    let radius_sq = (config.airstrike_radius * config.airstrike_radius) as f32;

    let mut landed = Vec::new();
    state.pending_airstrikes.retain_mut(|strike| {
        if strike.2 > 0 {
            strike.2 -= 1;
            true
        } else {
            landed.push((strike.0, strike.1));
            false
        }
    });
    for (x, y) in landed {
        let center = StraitPos::new(x as f32, y as f32);
        for (entity, pos) in targets.iter() {
            if center.dist_sq(pos) <= radius_sq {
                commands.entity(entity).despawn();
            }
        }
        state.push_fx(StraitFx::Airstrike { x: x as f32, y: y as f32 });
    }
}

fn strait_check_win_lose(mut state: ResMut<StraitState>, config: Res<StraitConfigRes>) {
    if state.mission_complete { return; }

    if config.scenario == StraitScenario::Prelude {
        let time_up = state.mission_tick >= state.push_at + 1200;
        if state.drones_alive <= config.prelude_end_alive || time_up {
            state.finish(StraitOutcome::PreludeOver);
        }
        return;
    }

    if state.base_hp == 0 {
        state.finish(StraitOutcome::Lose(StraitLoss::BaseDestroyed));
        return;
    }
    if state.tankers_destroyed >= config.max_tankers_lost() {
        let (lost, causes) = (state.tankers_destroyed, state.lost_to);
        state.finish(StraitOutcome::Lose(StraitLoss::TankersLost { lost, causes }));
        return;
    }
    let all_resolved = state.tankers_spawned >= config.total_tankers
        && state.tankers_arrived + state.tankers_destroyed >= state.tankers_spawned;
    if all_resolved {
        let outcome = if state.tankers_arrived >= config.min_tankers_win {
            StraitOutcome::Win { tankers_arrived: state.tankers_arrived, total: config.total_tankers }
        } else {
            StraitOutcome::Lose(StraitLoss::TankersLost { lost: state.tankers_destroyed, causes: state.lost_to })
        };
        state.finish(outcome);
    }
}

// ---------------------------------------------------------------------------
// Campaign bridge
// ---------------------------------------------------------------------------

/// How long the end banner stays up before the campaign moves on.
pub const END_BANNER_TICKS: u32 = 40;

/// Once the outcome has been on screen for [`END_BANNER_TICKS`], end the
/// campaign mission: a win or the prelude completes the primary objectives
/// (the objective system then declares victory); a loss sets the failure
/// result, reason and the debrief phase.
pub fn strait_report_outcome(
    mut state: ResMut<StraitState>,
    config: Res<StraitConfigRes>,
    campaign: Option<ResMut<CampaignState>>,
    failed: Option<ResMut<Messages<MissionFailedEvent>>>,
) {
    let Some(outcome) = state.outcome else { return; };
    if state.reported || state.ticks_since_complete < END_BANNER_TICKS { return; }
    let Some(mut campaign) = campaign else { return; };
    if campaign.phase != CampaignPhase::InMission { return; }
    state.reported = true;

    match outcome {
        StraitOutcome::Win { .. } | StraitOutcome::PreludeOver => {
            let primary: Vec<String> = campaign
                .current_mission
                .as_ref()
                .map(|m| m.objectives.iter().filter(|o| o.primary).map(|o| o.id.clone()).collect())
                .unwrap_or_default();
            for id in primary {
                campaign.complete_objective(&id);
            }
            if matches!(outcome, StraitOutcome::Win { .. }) {
                campaign.persistent.set_flag("dream_strait.won".into());
            }
        }
        StraitOutcome::Lose(loss) => {
            let how = match loss {
                StraitLoss::TankersLost { .. } => LastLoss::Tankers,
                StraitLoss::BaseDestroyed if state.tankers_spawned == 0 => LastLoss::Waiting,
                StraitLoss::BaseDestroyed => LastLoss::Base,
            };
            campaign.persistent.set_counter(STRAIT_LAST_LOSS, how as i64);
            let reason = outcome.describe(&config);
            if let Some(mut failed) = failed {
                failed.write(MissionFailedEvent { reason: reason.clone() });
            }
            campaign.last_mission_result = Some(MissionResult::Failure);
            campaign.last_failure_reason = Some(reason);
            campaign.phase = CampaignPhase::Debriefing;
        }
    }
}

// ---------------------------------------------------------------------------
// Scheduling
// ---------------------------------------------------------------------------

/// All sim systems in their one fixed order. One call = one tick.
pub fn strait_systems() -> ScheduleConfigs<ScheduleSystem> {
    (
        (
            strait_apply_commands,
            strait_tick,
            strait_enemy_director,
            strait_prelude_allies,
            strait_flow_tick,
            strait_drone_flare_tick,
            strait_move_drones,
            strait_drone_bomb,
            strait_drone_intercept_shaheeds,
            strait_spawn_tankers,
            strait_move_tankers,
        )
            .chain(),
        (
            strait_launcher_fsm,
            strait_spawn_missiles,
            strait_missile_flight,
            strait_patriot_system,
            strait_missile_impact,
            strait_enemy_aa,
            strait_soldier_ai,
            strait_shaheed_ai,
            strait_drone_rebuild,
            strait_airstrike,
            strait_check_win_lose,
            strait_update_vision,
        )
            .chain(),
    )
        .chain()
        .into_configs()
}

/// The sim's systems run in this set on `FixedUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct StraitSimSet;

/// Runs the strait sim on `FixedUpdate` whenever a strait attempt exists
/// (between [`start_strait`] and [`stop_strait`]).
pub struct StraitSimPlugin;

impl Plugin for StraitSimPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StraitCommands>();
        app.add_systems(
            FixedUpdate,
            (
                strait_systems().in_set(StraitSimSet),
                strait_report_outcome.after(StraitSimSet),
            )
                .run_if(resource_exists::<StraitState>),
        );
    }
}

/// A world and schedule for headless runs. Each `schedule.run` is one tick.
pub fn build_headless_world(config: StraitConfig) -> (World, Schedule) {
    let mut world = World::new();
    start_strait(&mut world, config);
    let mut schedule = Schedule::default();
    schedule.add_systems(strait_systems());
    (world, schedule)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn run_until_done(world: &mut World, schedule: &mut Schedule, max: u32) {
        for _ in 0..max {
            schedule.run(world);
            if world.resource::<StraitState>().mission_complete {
                return;
            }
        }
    }

    #[test]
    fn vision_reveal_and_query() {
        let mut vis = StraitVision::new(10, 10);
        assert!(!vis.is_visible(5, 5));
        vis.reveal(5, 5, 2);
        assert!(vis.is_visible(5, 5));
        assert!(vis.is_visible(6, 5));
        assert!(!vis.is_visible(8, 8));
        vis.clear();
        assert!(!vis.is_visible(5, 5));
    }

    #[test]
    fn hidden_launchers_show_only_to_the_satellite() {
        let mut vis = StraitVision::new(20, 20);
        let pad = StraitPos::new(5.0, 5.0);
        vis.reveal(5, 5, 3);
        assert!(vis.sees(&pad, false));
        assert!(!vis.sees(&pad, true));
        vis.satellite = Some((6, 6, 3));
        assert!(vis.sees(&pad, true));
    }

    #[test]
    fn headless_world_initializes() {
        let config = StraitConfig::default();
        let (world, _schedule) = build_headless_world(config.clone());
        let state = world.resource::<StraitState>();
        assert_eq!(state.drones_alive, config.initial_patrol_drones);
        assert_eq!(state.patriot_count, config.initial_patriots);
        assert!(state.convoy_hold);
        assert!(!state.mission_complete);
    }

    #[test]
    fn held_convoy_spawns_no_tankers() {
        let (mut world, mut schedule) = build_headless_world(StraitConfig::default());
        for _ in 0..100 {
            schedule.run(&mut world);
        }
        let state = world.resource::<StraitState>();
        assert_eq!(state.mission_tick, 100);
        assert_eq!(state.tankers_spawned, 0);
    }

    /// Regression: the client used to fail the mission the frame after the
    /// convoy launched (`CONVOY_TIME_LIMIT = 0`).
    #[test]
    fn launching_the_convoy_does_not_end_the_mission() {
        let (mut world, mut schedule) = build_headless_world(StraitConfig::default());
        schedule.run(&mut world);
        world.resource_mut::<StraitCommands>().0.push(StraitCommand::LaunchAllBoats);
        for _ in 0..50 {
            schedule.run(&mut world);
        }
        let state = world.resource::<StraitState>();
        assert!(!state.mission_complete, "outcome: {:?}", state.outcome);
        assert!(state.tankers_spawned >= 1);
    }

    /// Regression: soldiers dug in at y 28 reached only lane 29, so the top
    /// lane was always shot up, the other two never, and every win ended at
    /// exactly 8 of 12. Shore fire must reach all three lanes.
    #[test]
    fn shore_fire_reaches_every_lane() {
        let config = StraitConfig {
            deployed_launchers: 0,
            deployed_aa: 0,
            deployed_soldiers: 0,
            deployed_shaheeds: 0,
            reinforcement_batch: (0, 0, 0, 0),
            total_tankers: 3,
            min_tankers_win: 3,
            tanker_hp: 100,
            soldier_attack_cooldown: 0,
            ..StraitConfig::default()
        };
        let (mut world, mut schedule) = build_headless_world(config.clone());
        world.spawn((
            StraitSoldier { phase: SoldierPhase::Engaged, hp: 1, entity_id: 999, attack_cooldown: 0 },
            StraitPos::new(60.0, config.soldier_engage_y),
        ));
        world.resource_mut::<StraitCommands>().0.push(StraitCommand::LaunchAllBoats);
        for _ in 0..2_000 {
            schedule.run(&mut world);
        }
        let mut q = world.query::<&StraitTanker>();
        let mut hit: Vec<(i32, bool)> = q.iter(&world).map(|t| (t.lane_y, t.hp < 100)).collect();
        hit.sort();
        assert_eq!(hit, vec![(29, true), (30, true), (31, true)], "(lane, hit by shore fire)");
    }

    #[test]
    fn predeployed_shaheeds_target_base_when_convoy_held() {
        let config = StraitConfig {
            deployed_launchers: 0,
            deployed_aa: 0,
            deployed_soldiers: 0,
            deployed_shaheeds: 3,
            initial_patriots: 0,
            reinforcement_interval: 0,
            ..StraitConfig::default()
        };
        let (mut world, mut schedule) = build_headless_world(config);
        for _ in 0..5 {
            schedule.run(&mut world);
        }
        let mut q = world.query::<&StraitShaheed>();
        assert_eq!(q.iter(&world).count(), 3);
        assert!(q.iter(&world).all(|s| s.target == ShaheedTarget::Base));
    }

    /// Regression: the first cheap drones took off ten seconds in, while Kell and
    /// Rex still spoke, and two or three of fourteen Patriots were gone before
    /// anybody could give an order.
    #[test]
    fn no_patriot_is_spent_while_the_enemy_waits() {
        let (mut world, mut schedule) = build_headless_world(StraitConfig::default());
        world.resource_mut::<StraitState>().enemy_waits = true;
        let all = world.resource::<StraitState>().patriot_count;
        for _ in 0..500 {
            schedule.run(&mut world);
        }
        assert_eq!(world.resource::<StraitState>().patriot_count, all);
        world.resource_mut::<StraitState>().enemy_waits = false;
        for _ in 0..500 {
            schedule.run(&mut world);
        }
        assert!(world.resource::<StraitState>().patriot_count < all, "then they come");
    }

    #[test]
    fn idle_player_loses_the_base() {
        let (mut world, mut schedule) = build_headless_world(StraitConfig::default());
        run_until_done(&mut world, &mut schedule, 20_000);
        let state = world.resource::<StraitState>();
        assert_eq!(state.outcome, Some(StraitOutcome::Lose(StraitLoss::BaseDestroyed)));
    }

    #[test]
    fn five_lost_tankers_fail_the_convoy() {
        let config = StraitConfig::default();
        let (mut world, mut schedule) = build_headless_world(config.clone());
        schedule.run(&mut world);
        world.resource_mut::<StraitState>().tankers_destroyed = config.max_tankers_lost();
        schedule.run(&mut world);
        let state = world.resource::<StraitState>();
        assert!(matches!(
            state.outcome,
            Some(StraitOutcome::Lose(StraitLoss::TankersLost { lost: 5, .. }))
        ));
        assert_eq!(config.max_tankers_lost(), 5, "8 of 12 must still be able to arrive");
    }

    #[test]
    fn unopposed_convoy_wins() {
        let config = StraitConfig {
            deployed_launchers: 0,
            deployed_aa: 0,
            deployed_soldiers: 0,
            deployed_shaheeds: 0,
            reinforcement_interval: 0,
            ..StraitConfig::default()
        };
        let (mut world, mut schedule) = build_headless_world(config);
        world.resource_mut::<StraitCommands>().0.push(StraitCommand::LaunchAllBoats);
        run_until_done(&mut world, &mut schedule, 20_000);
        assert_eq!(
            world.resource::<StraitState>().outcome,
            Some(StraitOutcome::Win { tankers_arrived: 12, total: 12 })
        );
    }

    #[test]
    fn move_order_holds_station_on_arrival() {
        let (mut world, mut schedule) = build_headless_world(StraitConfig::default());
        world
            .resource_mut::<StraitCommands>()
            .0
            .push(StraitCommand::DroneMoveTo { drone_id: 0, x: 60, y: 40 });
        for _ in 0..200 {
            schedule.run(&mut world);
        }
        let mut q = world.query::<(&StraitDrone, &StraitPos)>();
        let (_, pos) = q.iter(&world).find(|(d, _)| d.drone_id == 0).unwrap();
        assert_eq!((pos.x, pos.y), (60.0, 40.0));
    }

    #[test]
    fn seeds_change_the_deployment_and_repeat_exactly() {
        let soldiers = |seed: u64| {
            let (mut world, mut schedule) =
                build_headless_world(StraitConfig { seed, ..StraitConfig::default() });
            for _ in 0..3 {
                schedule.run(&mut world);
            }
            let mut q = world.query_filtered::<&StraitPos, With<StraitSoldier>>();
            let mut xs: Vec<f32> = q.iter(&world).map(|p| p.x).collect();
            xs.sort_by(f32::total_cmp);
            xs
        };
        assert_eq!(soldiers(7), soldiers(7));
        assert_ne!(soldiers(7), soldiers(8));
    }

    #[test]
    fn prelude_is_a_scripted_loss() {
        let config = StraitConfig::prelude();
        let (mut world, mut schedule) = build_headless_world(config.clone());
        assert_eq!(world.resource::<StraitState>().drones_alive, 20);
        let mut first_loss = None;
        for _ in 0..5_000 {
            schedule.run(&mut world);
            let s = world.resource::<StraitState>();
            if first_loss.is_none() && s.allies_lost > 0 {
                first_loss = Some(s.mission_tick);
            }
            if s.mission_complete {
                break;
            }
        }
        let state = world.resource::<StraitState>();
        assert_eq!(state.outcome, Some(StraitOutcome::PreludeOver));
        assert!(state.drones_alive <= config.prelude_end_alive, "alive {}", state.drones_alive);
        let first = first_loss.expect("an ally went down");
        assert!(first > config.prelude_push_tick, "allies die after they push, not before ({first})");
        assert_eq!(state.tankers_spawned, 0);
    }

    #[test]
    fn stop_strait_removes_everything() {
        let (mut world, mut schedule) = build_headless_world(StraitConfig::default());
        for _ in 0..10 {
            schedule.run(&mut world);
        }
        stop_strait(&mut world);
        assert!(world.get_resource::<StraitState>().is_none());
        let mut q = world.query::<&StraitPos>();
        assert_eq!(q.iter(&world).count(), 0);
    }
}
