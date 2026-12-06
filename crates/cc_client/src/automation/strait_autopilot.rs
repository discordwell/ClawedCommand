//! `StraitPolicy(level)`: the hint-ladder policy plays the Strait for a scenario. It sees what
//! the player sees and orders drones with the same gestures the mouse and keys make
//! (`cc_core::strait::group_*`), so a scenario can win or lose the Strait the way a player
//! who knows the first `level` hints would.

use bevy::prelude::*;
use cc_agent::strait_policy::{DECISION_TICKS, HumanPolicy, LADDER};
use cc_sim::strait_sim::{StraitCommands, StraitSimSet, StraitState};

#[derive(Resource)]
pub struct StraitAutopilot {
    policy: HumanPolicy,
    level: usize,
}

impl StraitAutopilot {
    pub fn new(level: usize) -> Result<Self, String> {
        if level > LADDER.len() {
            return Err(format!("StraitPolicy level {level}: the ladder has {} hints", LADDER.len()));
        }
        Ok(Self { policy: HumanPolicy::at_level(level), level })
    }
}

pub fn install(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        play.before(StraitSimSet).run_if(resource_exists::<StraitAutopilot>.and(resource_exists::<StraitState>)),
    );
}

fn play(world: &mut World) {
    let (tick, started) = {
        let s = world.resource::<StraitState>();
        (s.mission_tick, s.outcome.is_none())
    };
    if !started || tick % DECISION_TICKS != 0 {
        return;
    }
    // Every attempt (a retry, the next loop) starts at tick 0 with a fresh policy.
    if tick == 0 {
        let mut pilot = world.resource_mut::<StraitAutopilot>();
        pilot.policy = HumanPolicy::at_level(pilot.level);
    }
    let Some(snap) = cc_agent::strait_bindings::snapshot_from_world(world) else { return };
    let orders = world.resource_mut::<StraitAutopilot>().policy.act(&snap);
    world.resource_mut::<StraitCommands>().0.extend(orders);
}
