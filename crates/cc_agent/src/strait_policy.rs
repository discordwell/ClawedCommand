//! Human-like strait policies for the hint ladder.
//!
//! A policy sees only what the player sees (`StraitSnapshot`, vision-gated),
//! decides every [`DECISION_TICKS`] ticks, and takes at most
//! [`ACTIONS_PER_DECISION`] actions per decision. One action is what a person
//! does in one gesture: a box-select plus a click, or one key. A group order
//! counts once even though it becomes one command per drone. Group orders come
//! from the same `cc_core::strait::group_*` functions the client's keys use.
//!
//! Every level plays the naive game (launch early, escort the lane with the
//! whole fleet) and adds the tricks of the ladder's hints up to that level.

use crate::strait_bindings::{DroneInfo, EnemyInfo, StraitSnapshot};
use cc_core::strait::{StraitCommand, group_bomb, group_guard, group_move, group_patrol};

/// A person needs about a second and a half to read the board and act.
pub const DECISION_TICKS: u64 = 15;
pub const ACTIONS_PER_DECISION: usize = 2;

/// One hint's worth of play. Each is one thing a person is told and then does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trick {
    /// Sweep the north shore in drone groups and bomb soldiers before they
    /// reach the lane.
    HuntSoldiers,
    /// Find launchers with the satellite (a fresh trail points back at one,
    /// else sweep the shore) and bomb launchers caught in the open.
    KillLaunchers,
    /// Spend airstrikes on every launcher pad that shows up.
    Airstrikes,
    /// Hold the convoy at Dubai until the shore goes quiet, then launch.
    LaunchWindow,
    /// Patriots on missiles only.
    PatriotsMissilesOnly,
    /// Three drones parked over the base to shoot down shaheeds.
    GuardBase,
    /// Take the AA down with three drones at once.
    SwarmAa,
    /// Rebuild lost drones.
    RebuildDrones,
}

impl Trick {
    /// Every trick, for parsing names.
    pub const ALL: [Trick; 8] = [
        Trick::HuntSoldiers,
        Trick::KillLaunchers,
        Trick::Airstrikes,
        Trick::LaunchWindow,
        Trick::PatriotsMissilesOnly,
        Trick::GuardBase,
        Trick::SwarmAa,
        Trick::RebuildDrones,
    ];

    pub fn parse(name: &str) -> Option<Trick> {
        Self::ALL.into_iter().find(|t| format!("{t:?}") == name)
    }
}

/// The ladder: hint `n`, given at Strait failure `n`, is `LADDER[n - 1]`.
/// One hint can teach several tricks: no single trick wins a game on its own,
/// so the first hint teaches the three that together win about one in four.
/// `assets/data/strait_hints.ron` holds the words for each hint, in this
/// order; `docs/design/strait_hints.md` has the measured table.
pub const LADDER: [&[Trick]; 5] = [
    &[Trick::HuntSoldiers, Trick::KillLaunchers, Trick::Airstrikes],
    &[Trick::LaunchWindow],
    &[Trick::PatriotsMissilesOnly],
    &[Trick::GuardBase],
    &[Trick::SwarmAa, Trick::RebuildDrones],
];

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
/// Drones parked over the base by `GuardBase`.
const GUARDS: usize = 3;
/// `LaunchWindow`: launch after this long with no trail and no soldier seen.
const QUIET_TICKS: u64 = 300;
/// `LaunchWindow`: never launch before this, never wait past `LAUNCH_BY`.
const LAUNCH_EARLIEST: u64 = 600;
const LAUNCH_BY: u64 = 3000;

impl HumanPolicy {
    /// The naive player plus the first `level` hints of the ladder.
    pub fn at_level(level: usize) -> Self {
        let tricks: Vec<Trick> = LADDER[..level].iter().flat_map(|h| h.iter().copied()).collect();
        Self::with_tricks(&tricks)
    }

    /// The naive player plus exactly these tricks.
    pub fn with_tricks(tricks: &[Trick]) -> Self {
        Self {
            tricks: tricks.to_vec(),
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

    /// Orders for one decision. Call it every [`DECISION_TICKS`] ticks.
    pub fn act(&mut self, snap: &StraitSnapshot) -> Vec<StraitCommand> {
        let t = snap.mission_tick;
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
        let guards = if self.has(Trick::GuardBase) { GUARDS } else { 0 };
        let hunters = if self.has(Trick::HuntSoldiers) { HUNT_GROUPS.len() * HUNTERS_PER_GROUP } else { 0 };
        let role_of = |idx: usize| -> u8 {
            if idx < guards { 0 } else if idx < guards + hunters { 1 } else { 2 }
        };
        let mut ids: Vec<u32> = alive.iter().map(|d| d.id).collect();
        ids.sort();

        // 1. Setup gestures.
        if self.has(Trick::PatriotsMissilesOnly) && !self.patriots_set && actions < ACTIONS_PER_DECISION {
            out.push(StraitCommand::SetPatriotMode { missiles_only: true });
            self.patriots_set = true;
            actions += 1;
        }
        let with_role = |role: u8| -> Vec<u32> {
            ids.iter().enumerate().filter(|(i, _)| role_of(*i) == role).map(|(_, id)| *id).collect()
        };
        if guards > 0 && !self.guards_sent && actions < ACTIONS_PER_DECISION {
            out.extend(group_guard(&with_role(0)));
            self.guards_sent = true;
            actions += 1;
        }
        while self.hunters_sent < HUNT_GROUPS.len() && hunters > 0 && actions < ACTIONS_PER_DECISION {
            let g = self.hunters_sent;
            let (a, b) = HUNT_GROUPS[g];
            // Drag a box around four drones, P, click one end, click the other.
            let group: Vec<u32> = ids
                .iter()
                .enumerate()
                .filter(|(i, _)| role_of(*i) == 1 && (i - guards) / HUNTERS_PER_GROUP == g)
                .map(|(_, id)| *id)
                .collect();
            out.extend(group_patrol(&group, a, b));
            self.hunters_sent += 1;
            actions += 1;
        }
        if !self.escorted && actions < ACTIONS_PER_DECISION {
            out.extend(group_move(&with_role(2), (150, 30)));
            self.escorted = true;
            actions += 1;
        }

        // 2. Launch.
        let ready_to_launch = if self.has(Trick::LaunchWindow) {
            let quiet = t - self.last_soldier_seen >= QUIET_TICKS && t - self.last_missile_seen >= QUIET_TICKS;
            (t >= LAUNCH_EARLIEST && quiet) || t >= LAUNCH_BY
        } else {
            t >= 30
        };
        if !self.launched && ready_to_launch && actions < ACTIONS_PER_DECISION {
            out.push(StraitCommand::LaunchAllBoats);
            self.launched = true;
            actions += 1;
        }

        // 3. Launchers, one gesture at most: airstrike a pad in sight, else
        // bomb a launcher caught in the open, else point the satellite where
        // a trail starts, else sweep it along the shore.
        let launcher_tricks = self.has(Trick::Airstrikes) || self.has(Trick::KillLaunchers);
        if launcher_tricks && actions < ACTIONS_PER_DECISION {
            let pad = snap
                .visible_enemies
                .iter()
                .filter(|e| e.kind.starts_with("launcher"))
                .map(|e| (e.x.round() as i32, e.y.round() as i32))
                .find(|&(x, y)| {
                    !self.struck.iter().any(|&(sx, sy, st)| (sx - x).abs() <= 3 && (sy - y).abs() <= 6 && t - st < 120)
                })
                .filter(|_| self.has(Trick::Airstrikes) && snap.airstrike_charges > 0);
            let open = snap.visible_enemies.iter().find(|e| e.kind == "launcher");
            let bomber = open.filter(|_| self.has(Trick::KillLaunchers)).and_then(|l| {
                alive
                    .iter()
                    .filter(|d| d.bomb_ready && d.mode != "bomb_target" && d.mode != "guard_base")
                    .filter(|d| dist2(d.x, d.y, l.x, l.y) < 40.0 * 40.0)
                    .min_by(|a, b| dist2(a.x, a.y, l.x, l.y).total_cmp(&dist2(b.x, b.y, l.x, l.y)))
                    .map(|d| (d.id, l))
            });
            let trail = snap.incoming_missiles.iter().find(|m| m.progress < 0.2).filter(|_| self.has(Trick::KillLaunchers));
            if let Some((x, y)) = pad {
                out.push(StraitCommand::CallAirstrike { x, y });
                self.struck.push((x, y, t));
                actions += 1;
            } else if let Some((id, l)) = bomber {
                out.extend(group_bomb(&[id], (l.x.round() as i32, l.y.round() as i32)));
                actions += 1;
            } else if let Some(m) = trail {
                // A fresh trail points at its launcher.
                let origin_x = m.x - (m.target_x - m.x) * m.progress / (1.0 - m.progress).max(0.01);
                out.push(StraitCommand::SetSatelliteFocal { x: origin_x.round() as i32, y: 7 });
                actions += 1;
            } else if self.has(Trick::KillLaunchers) && (t / DECISION_TICKS) % 4 == 0 {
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
                    out.extend(group_bomb(&[d.id], (s.x.round() as i32, s.y.round() as i32)));
                    actions += 1;
                }
            }
        }

        // 5. AA: three drones at once, then bomb.
        if self.has(Trick::SwarmAa)
            && let Some(aa) = snap.visible_enemies.iter().find(|e| e.kind == "aa")
            && actions < ACTIONS_PER_DECISION
        {
            let mut near: Vec<&&DroneInfo> = alive
                .iter()
                .filter(|d| d.bomb_ready && d.mode != "guard_base")
                .collect();
            near.sort_by(|a, b| dist2(a.x, a.y, aa.x, aa.y).total_cmp(&dist2(b.x, b.y, aa.x, aa.y)));
            let three: Vec<u32> = near.iter().take(3).map(|d| d.id).collect();
            out.extend(group_bomb(&three, (aa.x.round() as i32, aa.y.round() as i32)));
            actions += 1;
        }

        // 6. Rebuild losses.
        if self.has(Trick::RebuildDrones)
            && snap.drone_rebuild_charges > 0
            && (alive.len() as u32) < 18
            && actions < ACTIONS_PER_DECISION
        {
            out.push(StraitCommand::RebuildDrone);
        }
        out
    }
}

fn dist2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    (ax - bx).powi(2) + (ay - by).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::strait::{STRAIT_HINTS_ASSET, parse_strait_hints};

    fn hints() -> Vec<cc_core::strait::StraitHint> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").join(STRAIT_HINTS_ASSET);
        parse_strait_hints(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// The words the player reads and the play the ladder measured are the
    /// same hints in the same order.
    #[test]
    fn hint_file_teaches_the_measured_ladder() {
        let hints = hints();
        assert_eq!(hints.len(), LADDER.len());
        for (hint, tricks) in hints.iter().zip(LADDER) {
            let names: Vec<String> = tricks.iter().map(|t| format!("{t:?}")).collect();
            assert_eq!(hint.tricks, names, "hint {}", hint.id);
        }
    }

    /// Each tip names the keys its tricks press, so a player can do what the
    /// policy did from the HUD alone.
    #[test]
    fn every_tip_names_the_keys_its_tricks_use() {
        let keys = |t: Trick| -> &'static [&'static str] {
            match t {
                Trick::HuntSoldiers => &["P", "B"],
                Trick::KillLaunchers => &["O"],
                Trick::Airstrikes => &["X"],
                Trick::LaunchWindow => &["Enter", "30 seconds"],
                Trick::PatriotsMissilesOnly => &["M"],
                Trick::GuardBase => &["G"],
                Trick::SwarmAa => &["B", "3"],
                Trick::RebuildDrones => &["R"],
            }
        };
        for (hint, tricks) in hints().iter().zip(LADDER) {
            let words: Vec<&str> = hint.tip.split(|c: char| !c.is_alphanumeric()).collect();
            for t in tricks.iter() {
                for k in keys(*t) {
                    let named = if k.contains(' ') { hint.tip.contains(k) } else { words.contains(k) };
                    assert!(named, "tip for {} does not name {k}: {}", hint.id, hint.tip);
                }
            }
        }
    }
}
