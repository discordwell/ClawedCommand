//! Headless strait simulation for Lua scripts and policies.
//!
//! Wraps `cc_sim::strait_sim::build_headless_world()`: the same systems the
//! client runs on `FixedUpdate`, one `advance(1)` per sim tick.

use bevy::prelude::*;

use cc_agent::strait_bindings::{snapshot_from_world, StraitSnapshot};
use cc_core::strait::*;
use cc_sim::strait_sim::*;

pub struct StraitHeadlessSim {
    world: World,
    schedule: Schedule,
    config: StraitConfig,
}

impl StraitHeadlessSim {
    pub fn new(config: StraitConfig) -> Self {
        let (world, schedule) = build_headless_world(config.clone());
        Self { world, schedule, config }
    }

    pub fn config(&self) -> &StraitConfig {
        &self.config
    }

    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// Advance the simulation by N ticks.
    pub fn advance(&mut self, n_ticks: u32) {
        for _ in 0..n_ticks {
            self.schedule.run(&mut self.world);
        }
    }

    pub fn state(&self) -> &StraitState {
        self.world.resource::<StraitState>()
    }

    pub fn is_complete(&self) -> bool {
        self.state().mission_complete
    }

    pub fn outcome(&self) -> Option<StraitOutcome> {
        self.state().outcome()
    }

    /// What a script (or a player) can see right now.
    pub fn snapshot(&mut self) -> StraitSnapshot {
        snapshot_from_world(&mut self.world).expect("strait sim running")
    }

    /// Queue an order for the next tick, as the client's input does.
    pub fn order(&mut self, cmd: StraitCommand) {
        self.world.resource_mut::<StraitCommands>().0.push(cmd);
    }

    /// Run a Lua script against the current state and queue its orders.
    pub fn run_script(&mut self, lua_source: &str) -> Result<(), String> {
        let snapshot = self.snapshot();
        let empty_snapshot = cc_agent::snapshot::GameStateSnapshot {
            tick: self.state().mission_tick,
            map_width: self.config.map_width,
            map_height: self.config.map_height,
            player_id: 0,
            my_units: Vec::new(),
            enemy_units: Vec::new(),
            my_buildings: Vec::new(),
            enemy_buildings: Vec::new(),
            resource_deposits: Vec::new(),
            my_resources: cc_sim::resources::PlayerResourceState::default(),
        };
        let map = cc_core::map::GameMap::new(self.config.map_width, self.config.map_height);
        let mut ctx = cc_agent::script_context::ScriptContext::new(
            &empty_snapshot,
            &map,
            0,
            cc_core::terrain::FactionId::CatGPT,
        )
        .with_strait_snapshot(snapshot);

        cc_agent::lua_runtime::execute_script_with_context_tiered(
            lua_source,
            &mut ctx,
            cc_agent::tool_tier::ToolTier::Advanced,
        )
        .map_err(|e| e.to_string())?;
        for cmd in std::mem::take(&mut ctx.strait_commands) {
            self.order(cmd);
        }
        Ok(())
    }

    pub fn status_line(&self) -> String {
        let s = self.state();
        format!(
            "T{:>5} | D:{:>2} | P:{:>2} | B:{:>2}/{} | S:{}/{} A:{}/{} | boats: {}/{}",
            s.mission_tick,
            s.drones_alive,
            s.patriot_count,
            s.base_hp,
            self.config.base_hp,
            s.tankers_arrived,
            self.config.total_tankers,
            s.tankers_destroyed,
            self.config.max_tankers_lost(),
            if s.convoy_hold { "HELD" } else { "RUNNING" },
            s.tankers_spawned,
        )
    }
}

/// Play one game to the end with a human-like policy deciding every
/// `DECISION_TICKS` ticks, the same cadence the client demo uses.
pub fn play(
    config: StraitConfig,
    mut policy: cc_agent::strait_policy::HumanPolicy,
    max_ticks: u64,
) -> (Option<StraitOutcome>, LossCauses, u32) {
    let mut sim = StraitHeadlessSim::new(config);
    for _ in 0..max_ticks {
        if sim.state().mission_tick % cc_agent::strait_policy::DECISION_TICKS == 0 {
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
    (sim.outcome(), sim.state().lost_to, sim.state().tankers_arrived)
}
