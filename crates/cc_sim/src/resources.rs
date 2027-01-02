use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use cc_core::commands::{CommandSource, EntityId, GameCommand};
use cc_core::components::UpgradeType;
use cc_core::coords::GridPos;
use cc_core::map::GameMap;

/// A queued command with its metadata.
#[derive(Debug, Clone)]
pub struct QueuedCommand {
    pub player_id: Option<u8>,
    pub source: CommandSource,
    pub command: GameCommand,
    /// The lieutenant that gave it, by name. Habits of the simulation are
    /// [`CommandSource::Script`] too and have none.
    pub by: Option<Arc<str>>,
}

/// Queue of commands to process each simulation tick.
///
/// Commands are tagged with an optional player_id so the command processor
/// can interleave per-player commands for fairness (avoid first/last-mover bias).
#[derive(Resource, Default)]
pub struct CommandQueue {
    pub commands: Vec<QueuedCommand>,
    /// How many commands were ever pushed. A system that looks on without
    /// draining tells from it which commands are new.
    pub pushed: u64,
}

impl CommandQueue {
    pub fn push(&mut self, cmd: GameCommand) {
        self.push_sourced(None, CommandSource::default(), cmd);
    }

    /// Push a command tagged with the issuing player's ID.
    pub fn push_for_player(&mut self, player_id: u8, cmd: GameCommand) {
        self.push_sourced(Some(player_id), CommandSource::default(), cmd);
    }

    /// Push a command with explicit source and player ID.
    pub fn push_sourced(&mut self, player_id: Option<u8>, source: CommandSource, cmd: GameCommand) {
        self.put(QueuedCommand { player_id, source, command: cmd, by: None });
    }

    /// Push what a player's lieutenant orders.
    pub fn push_by(&mut self, player_id: u8, lieutenant: &Arc<str>, cmd: GameCommand) {
        let by = Some(lieutenant.clone());
        self.put(QueuedCommand { player_id: Some(player_id), source: CommandSource::Script, command: cmd, by });
    }

    fn put(&mut self, order: QueuedCommand) {
        self.commands.push(order);
        self.pushed += 1;
    }

    /// Drain all commands, interleaving per-player commands for fairness.
    /// On even ticks player 0's commands go first in each pair; on odd ticks player 1 goes first.
    /// Returns queued commands with issuer metadata for source filtering and authorization.
    pub fn drain_interleaved(&mut self, tick: u64) -> Vec<QueuedCommand> {
        let all = std::mem::take(&mut self.commands);
        let mut p0: Vec<QueuedCommand> = Vec::new();
        let mut p1: Vec<QueuedCommand> = Vec::new();
        let mut other: Vec<QueuedCommand> = Vec::new();

        for qc in all {
            match qc.player_id {
                Some(0) => p0.push(qc),
                Some(1) => p1.push(qc),
                _ => other.push(qc),
            }
        }

        let mut result = Vec::with_capacity(p0.len() + p1.len() + other.len());

        let (first, second) = if tick.is_multiple_of(2) {
            (p0, p1)
        } else {
            (p1, p0)
        };

        // Interleave: one from first, one from second, repeat
        let mut i = 0;
        let mut j = 0;
        while i < first.len() || j < second.len() {
            if i < first.len() {
                result.push(first[i].clone());
                i += 1;
            }
            if j < second.len() {
                result.push(second[j].clone());
                j += 1;
            }
        }

        result.extend(other);
        result
    }

    pub fn drain(&mut self) -> Vec<GameCommand> {
        std::mem::take(&mut self.commands)
            .into_iter()
            .map(|qc| qc.command)
            .collect()
    }
}

/// The current simulation tick count.
#[derive(Resource, Default)]
pub struct SimClock {
    pub tick: u64,
}

/// The game map, accessible as a Bevy resource.
#[derive(Resource)]
pub struct MapResource {
    pub map: GameMap,
}

/// Control groups: 10 groups (0-9), each holding a list of unit EntityIds.
#[derive(Resource, Default)]
pub struct ControlGroups {
    pub groups: [Vec<EntityId>; 10],
}

/// Current game state — Playing, Paused, or Victory with a winner.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameState {
    #[default]
    Playing,
    Paused,
    Victory {
        winner: u8,
    },
}

/// Spawn positions for each player (player_id → grid position).
#[derive(Resource, Default, Debug, Clone)]
pub struct SpawnPositions {
    pub positions: Vec<(u8, GridPos)>,
}

/// Per-player resource state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerResourceState {
    pub food: u32,
    pub gpu_cores: u32,
    pub nfts: u32,
    pub supply: u32,
    pub supply_cap: u32,
    /// Upgrades that have been fully researched.
    pub completed_upgrades: HashSet<UpgradeType>,
}

impl Default for PlayerResourceState {
    fn default() -> Self {
        Self {
            food: 300,
            gpu_cores: 50,
            nfts: 0,
            supply: 0,
            supply_cap: 0,
            completed_upgrades: HashSet::new(),
        }
    }
}

/// Deterministic RNG for simulation randomness (Hairball, Contagious Yawning, etc.).
/// Seeded at match start for deterministic replay.
#[derive(Resource)]
pub struct SimRng {
    state: u64,
}

impl SimRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Simple LCG for deterministic pseudo-random numbers.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state >> 33
    }

    /// Returns a value in [0, max) deterministically.
    pub fn next_bounded(&mut self, max: u32) -> u32 {
        (self.next_u64() % max as u64) as u32
    }
}

impl Default for SimRng {
    fn default() -> Self {
        Self::new(42)
    }
}

/// Global resource tracker for all players.
#[derive(Resource)]
pub struct PlayerResources {
    pub players: Vec<PlayerResourceState>,
}

impl Default for PlayerResources {
    fn default() -> Self {
        Self {
            players: vec![
                PlayerResourceState::default(),
                PlayerResourceState::default(),
            ],
        }
    }
}

/// Who gives a unit orders, the weakest first. A lieutenant is a script; the
/// commander is the Claude above it; the person has the mouse and the voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hand {
    Lieutenant,
    Commander,
    Person,
}

impl Hand {
    /// `None`: the computer player, and whoever else plays fair with itself.
    pub fn of(order: &QueuedCommand) -> Option<Self> {
        match order.source {
            CommandSource::VoiceCommand => Some(Self::Person),
            CommandSource::PlayerInput => order.player_id.is_none().then_some(Self::Person),
            CommandSource::AiAgent => Some(Self::Commander),
            CommandSource::Script => Some(Self::Lieutenant),
        }
    }

    /// So many ticks an order stands against weaker hands: a person's until the
    /// fight it was about is over, a commander's until its next one.
    fn keeps(self) -> u32 {
        match self {
            Self::Person => 150,
            Self::Commander => 50,
            Self::Lieutenant => 0,
        }
    }
}

/// Nobody fights over a unit: who gave it its last order has it for a while,
/// and orders of weaker hands pass it by.
#[derive(Resource, Default, Debug, Clone)]
pub struct Holds(HashMap<EntityId, (Hand, u32)>);

/// The name from when only the voice had this.
pub type VoiceOverride = Holds;

impl Holds {
    /// A person has these now.
    pub fn set(&mut self, units: &[EntityId]) {
        self.take(Hand::Person, units);
    }

    fn take(&mut self, hand: Hand, units: &[EntityId]) {
        if hand.keeps() > 0 {
            self.0.extend(units.iter().map(|unit| (*unit, (hand, hand.keeps()))));
        }
    }

    pub fn tick(&mut self) {
        self.0.retain(|_, (_, left)| {
            *left -= 1;
            *left > 0
        });
    }

    pub fn holder(&self, unit: &EntityId) -> Option<Hand> {
        self.0.get(unit).map(|(hand, _)| *hand)
    }

    /// What is left of an order when those are gone that a stronger hand has.
    pub fn what_passes(&self, hand: Hand, mut order: GameCommand) -> Option<GameCommand> {
        if matches!(order, GameCommand::Select { .. } | GameCommand::SetControlGroup { .. }) {
            return Some(order);
        }
        let free = |unit: &EntityId| self.holder(unit).is_none_or(|holder| holder <= hand);
        let goes = match &mut order {
            GameCommand::Build { builder: unit, .. } | GameCommand::ActivateAbility { unit_id: unit, .. } => free(unit),
            order => order.unit_ids_mut().is_none_or(|units| {
                units.retain(free);
                !units.is_empty()
            }),
        };
        goes.then_some(order)
    }

    /// The same, and those who go are this hand's from now on.
    pub fn let_through(&mut self, hand: Hand, order: GameCommand) -> Option<GameCommand> {
        let order = self.what_passes(hand, order)?;
        self.take(hand, sent_by(&order));
        Some(order)
    }
}

/// Whom an order sends somewhere. Picking somebody sends nobody.
pub fn sent_by(order: &GameCommand) -> &[EntityId] {
    match order {
        GameCommand::Select { .. } | GameCommand::SetControlGroup { .. } => &[],
        GameCommand::Build { builder: unit, .. } | GameCommand::ActivateAbility { unit_id: unit, .. } => {
            std::slice::from_ref(unit)
        }
        order => order.unit_ids().map_or(&[], Vec::as_slice),
    }
}

/// Cumulative combat event counters for observability.
#[derive(Resource, Default, Debug, Clone)]
pub struct CombatStats {
    /// Total melee attacks that dealt damage.
    pub melee_attack_count: u64,
    /// Total ranged attacks (projectiles spawned).
    pub ranged_attack_count: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::coords::GridPos;

    fn go(units: &[u64]) -> GameCommand {
        GameCommand::Move { unit_ids: units.iter().map(|u| EntityId(*u)).collect(), target: GridPos::new(5, 5) }
    }

    fn who_goes(order: Option<GameCommand>) -> Vec<u64> {
        order.and_then(|o| o.unit_ids().map(|ids| ids.iter().map(|id| id.0).collect())).unwrap_or_default()
    }

    #[test]
    fn who_touched_a_unit_last_has_it_for_a_while() {
        let mut holds = Holds::default();
        assert_eq!(who_goes(holds.let_through(Hand::Person, go(&[1]))), [1]);
        assert_eq!(who_goes(holds.let_through(Hand::Commander, go(&[1, 2]))), [2], "the person has 1");
        assert_eq!(who_goes(holds.let_through(Hand::Lieutenant, go(&[1, 2, 3]))), [3], "the commander has 2");
        assert_eq!(who_goes(holds.let_through(Hand::Person, go(&[2]))), [2], "a person always may");
        assert!(holds.let_through(Hand::Lieutenant, go(&[1, 2])).is_none(), "nobody is left to go");
        let train = GameCommand::TrainUnit { building: EntityId(1), unit_kind: cc_core::components::UnitKind::Chonk };
        assert!(holds.let_through(Hand::Lieutenant, train).is_some(), "a house belongs to nobody");
    }

    #[test]
    fn a_hold_ends() {
        let mut holds = Holds::default();
        holds.let_through(Hand::Commander, go(&[1]));
        for _ in 0..Hand::Commander.keeps() {
            assert_eq!(holds.holder(&EntityId(1)), Some(Hand::Commander));
            holds.tick();
        }
        assert_eq!(holds.holder(&EntityId(1)), None);
    }
}
