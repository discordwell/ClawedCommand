//! Human-like strait policies for the hint ladder.
//!
//! A policy sees only what the player sees (`StraitSnapshot`, vision-gated),
//! decides every [`DECISION_TICKS`] ticks, and takes at most
//! [`ACTIONS_PER_DECISION`] actions per decision. One action is what a person
//! does in one gesture: a box-select plus a click, or one key. A group order
//! counts once even though it becomes one command per drone.
//!
//! Every level plays the naive game (launch early, escort the lane with the
//! whole fleet) and adds the tricks of the ladder up to that level.

use cc_agent::strait_bindings::{DroneInfo, EnemyInfo, StraitSnapshot};
use cc_core::strait::{StraitCommand, StraitConfig};

use crate::strait_headless::StraitHeadlessSim;
use cc_sim::strait_sim::{LossCauses, StraitOutcome};

/// A person needs about a second and a half to read the board and act.
pub const DECISION_TICKS: u64 = 15;
pub const ACTIONS_PER_DECISION: usize = 2;

/// The tricks, in ladder order (most decisive first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trick {
    /// Follow missile trails back to the launchers: satellite the spot,
    /// airstrike the pad, bomb launchers caught in the open.
    KillLaunchers,
    /// Sweep the north shore in drone groups and bomb soldiers before they
    /// reach the lane.
    HuntSoldiers,
    /// "Slow but sure": hold the convoy at Dubai until the shore goes quiet,
    /// Patriots on missiles only, three drones guarding the base so shaheeds
    /// do not eat the Patriots while you wait.
    HoldAndGuard,
    /// Take the AA down with three drones at once; rebuild lost drones.
    SwarmAa,
}

pub const LADDER: [Trick; 4] = [Trick::KillLaunchers, Trick::HuntSoldiers, Trick::HoldAndGuard, Trick::SwarmAa];

pub struct HumanPolicy {
    tricks: Vec<Trick>,
    escorted: bool,
    launched: bool,
    patriots_set: bool,
    guards_sent: bool,
    hunters_sent: usize,
    sat_sweep: usize,
    last_soldier_seen: u64,
    last_missile_seen: u64,
    struck: Vec<(i32, i32, u64)>,
}

/// Patrol legs for the soldier-hunting groups along the north shore.
const HUNT_GROUPS: [((i32, i32), (i32, i32)); 4] =
    [((15, 20), (85, 20)), ((85, 16), (155, 16)), ((155, 20), (225, 20)), ((225, 16), (290, 16))];
const HUNTERS_PER_GROUP: usize = 4;

impl HumanPolicy {
    /// The naive player plus the first `level` tricks of the ladder.
    pub fn at_level(level: usize) -> Self {
        Self {
            tricks: LADDER[..level].to_vec(),
            escorted: false,
            launched: false,
            patriots_set: false,
            guards_sent: false,
            hunters_sent: 0,
            sat_sweep: 0,
            last_soldier_seen: 0,
            last_missile_seen: 0,
            struck: Vec::new(),
        }
    }

    fn has(&self, t: Trick) -> bool {
        self.tricks.contains(&t)
    }

    /// Orders for this tick (empty between decisions).
    pub fn act(&mut self, snap: &StraitSnapshot) -> Vec<StraitCommand> {
        let t = snap.mission_tick;
        if t % DECISION_TICKS != 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut actions = 0usize;
        let alive: Vec<&DroneInfo> = snap.drone_positions.iter().filter(|d| d.alive).collect();
        let soldiers: Vec<&EnemyInfo> = snap.visible_enemies.iter().filter(|e| e.kind == "soldier").collect();
        if !soldiers.is_empty() {
            self.last_soldier_seen = t;
        }
        if !snap.incoming_missiles.is_empty() {
            self.last_missile_seen = t;
        }

        // Fleet roles by drone id: the lowest ids guard, the next ones hunt,
        // the rest escort.
        let guards = if self.has(Trick::HoldAndGuard) { 3 } else { 0 };
        let hunters = if self.has(Trick::HuntSoldiers) { HUNT_GROUPS.len() * HUNTERS_PER_GROUP } else { 0 };
        let role_of = |idx: usize| -> u8 {
            if idx < guards { 0 } else if idx < guards + hunters { 1 } else { 2 }
        };
        let mut ids: Vec<u32> = alive.iter().map(|d| d.id).collect();
        ids.sort();

        // 1. Setup gestures.
        if self.has(Trick::HoldAndGuard) && !self.patriots_set && actions < ACTIONS_PER_DECISION {
            out.push(StraitCommand::SetPatriotMode { missiles_only: true });
            self.patriots_set = true;
            actions += 1;
        }
        if guards > 0 && !self.guards_sent && actions < ACTIONS_PER_DECISION {
            for (i, id) in ids.iter().enumerate() {
                if role_of(i) == 0 {
                    out.push(StraitCommand::DroneGuardBase { drone_id: *id });
                }
            }
            self.guards_sent = true;
            actions += 1;
        }
        while self.hunters_sent < HUNT_GROUPS.len() && hunters > 0 && actions < ACTIONS_PER_DECISION {
            let g = self.hunters_sent;
            let (a, b) = HUNT_GROUPS[g];
            for (i, id) in ids.iter().enumerate() {
                if role_of(i) == 1 && (i - guards) / HUNTERS_PER_GROUP == g {
                    out.push(StraitCommand::SetPatrol { drone_id: *id, waypoints: vec![a, b] });
                }
            }
            self.hunters_sent += 1;
            actions += 1;
        }
        if !self.escorted && actions < ACTIONS_PER_DECISION {
            for (i, id) in ids.iter().enumerate() {
                if role_of(i) == 2 {
                    out.push(StraitCommand::DroneMoveTo { drone_id: *id, x: 150, y: 30 });
                }
            }
            self.escorted = true;
            actions += 1;
        }

        // 2. Launch.
        let ready_to_launch = if self.has(Trick::HoldAndGuard) {
            let quiet = t - self.last_soldier_seen >= 300 && t - self.last_missile_seen >= 300;
            (t >= 600 && quiet) || t >= 3000
        } else {
            t >= 30
        };
        if !self.launched && ready_to_launch && actions < ACTIONS_PER_DECISION {
            out.push(StraitCommand::LaunchAllBoats);
            self.launched = true;
            actions += 1;
        }

        // 3. Launchers: airstrike what the satellite or a trail reveals.
        if self.has(Trick::KillLaunchers) && actions < ACTIONS_PER_DECISION {
            let seen = snap
                .visible_enemies
                .iter()
                .filter(|e| e.kind.starts_with("launcher"))
                .map(|e| (e.x.round() as i32, e.y.round() as i32))
                .find(|&(x, y)| !self.struck.iter().any(|&(sx, sy, st)| (sx - x).abs() <= 3 && (sy - y).abs() <= 6 && t - st < 120));
            let open = snap.visible_enemies.iter().find(|e| e.kind == "launcher");
            let bomber = open.and_then(|l| {
                alive
                    .iter()
                    .filter(|d| d.bomb_ready && d.mode != "bomb_target" && d.mode != "guard_base")
                    .filter(|d| dist2(d.x, d.y, l.x, l.y) < 40.0 * 40.0)
                    .min_by(|a, b| dist2(a.x, a.y, l.x, l.y).total_cmp(&dist2(b.x, b.y, l.x, l.y)))
                    .map(|d| (d.id, l))
            });
            if let (Some((x, y)), true) = (seen, snap.airstrike_charges > 0) {
                out.push(StraitCommand::CallAirstrike { x, y });
                self.struck.push((x, y, t));
                actions += 1;
            } else if let Some((id, l)) = bomber {
                out.push(StraitCommand::DroneBomb { drone_id: id, target_x: l.x.round() as i32, target_y: l.y.round() as i32 });
                actions += 1;
            } else if let Some(m) = snap.incoming_missiles.iter().find(|m| m.progress < 0.2) {
                // A fresh trail points at its launcher.
                let origin_x = m.x - (m.target_x - m.x) * m.progress / (1.0 - m.progress).max(0.01);
                out.push(StraitCommand::SetSatelliteFocal { x: origin_x.round() as i32, y: 7 });
                actions += 1;
            } else if t % (DECISION_TICKS * 4) == 0 {
                // Otherwise sweep the satellite along the shore.
                self.sat_sweep = (self.sat_sweep + 1) % 8;
                out.push(StraitCommand::SetSatelliteFocal { x: 20 + self.sat_sweep as i32 * 37, y: 6 });
                actions += 1;
            }
        }

        // 4. Soldiers: bomb what the hunters see.
        if self.has(Trick::HuntSoldiers) {
            for s in &soldiers {
                if actions >= ACTIONS_PER_DECISION {
                    break;
                }
                let bomber = alive
                    .iter()
                    .filter(|d| d.bomb_ready && d.mode != "bomb_target" && d.mode != "guard_base")
                    .min_by(|a, b| dist2(a.x, a.y, s.x, s.y).total_cmp(&dist2(b.x, b.y, s.x, s.y)));
                if let Some(d) = bomber
                    && dist2(d.x, d.y, s.x, s.y) < 30.0 * 30.0
                {
                    out.push(StraitCommand::DroneBomb { drone_id: d.id, target_x: s.x.round() as i32, target_y: s.y.round() as i32 });
                    actions += 1;
                }
            }
        }

        // 5. AA: three drones at once, then bomb; rebuild losses.
        if self.has(Trick::SwarmAa) {
            if let Some(aa) = snap.visible_enemies.iter().find(|e| e.kind == "aa")
                && actions < ACTIONS_PER_DECISION
            {
                let mut near: Vec<&&DroneInfo> = alive
                    .iter()
                    .filter(|d| d.bomb_ready && d.mode != "guard_base")
                    .collect();
                near.sort_by(|a, b| dist2(a.x, a.y, aa.x, aa.y).total_cmp(&dist2(b.x, b.y, aa.x, aa.y)));
                for d in near.iter().take(3) {
                    out.push(StraitCommand::DroneBomb { drone_id: d.id, target_x: aa.x.round() as i32, target_y: aa.y.round() as i32 });
                }
                actions += 1;
            }
            if snap.drone_rebuild_charges > 0 && (alive.len() as u32) < 18 && actions < ACTIONS_PER_DECISION {
                out.push(StraitCommand::RebuildDrone);
            }
        }
        out
    }
}

fn dist2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    (ax - bx).powi(2) + (ay - by).powi(2)
}

/// Play one game to the end.
pub fn play(config: StraitConfig, mut policy: HumanPolicy, max_ticks: u64) -> (Option<StraitOutcome>, LossCauses) {
    let mut sim = StraitHeadlessSim::new(config);
    for _ in 0..max_ticks {
        if sim.state().mission_tick % DECISION_TICKS == 0 {
            let snap = sim.snapshot();
            for cmd in policy.act(&snap) {
                sim.order(cmd);
            }
        }
        sim.advance(1);
        if sim.is_complete() {
            break;
        }
    }
    (sim.outcome(), sim.state().lost_to)
}
