//! The one seam between the tool core and a running game.

use std::time::Duration;

use bevy::prelude::*;
use serde_json::{Value, json};

use super::{ToolOutput, ToolSpec};

/// Work to run on the game's own thread with the whole `World`.
pub type WorldJob = Box<dyn FnOnce(&mut World) + Send>;

/// A running game the tools can reach: the live client or a headless sim.
pub trait GameHost: Send + Sync {
    /// Run `job` on the game world and return once it has run.
    fn run(&self, job: WorldJob) -> Result<(), String>;

    /// Step the sim `ticks` ticks right now, if this host owns its clock
    /// (a headless sim). `None` when a frame loop runs time (the client): the
    /// caller then asks through [`super::session::CommanderSession`] and waits.
    fn step(&self, _ticks: u32) -> Option<Result<(), String>> {
        None
    }

    /// A PNG of what the player sees.
    fn screenshot(&self) -> Result<Vec<u8>, String> {
        Err("this game has no screen (headless sim): use observe".into())
    }

    /// Whether this host has the `sandbox` tool (spawn and reset; headless only).
    fn has_sandbox(&self) -> bool {
        false
    }

    fn sandbox(&self, _args: &Value) -> ToolOutput {
        ToolOutput::error("no sandbox in the live game")
    }
}

/// Run `f` on the world and hand back what it returned.
pub fn with_world<R: Send + 'static>(
    host: &dyn GameHost,
    f: impl FnOnce(&mut World) -> R + Send + 'static,
) -> Result<R, String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    host.run(Box::new(move |world| {
        let _ = tx.send(f(world));
    }))?;
    rx.recv_timeout(Duration::from_secs(30))
        .map_err(|_| "the game did not answer within 30 s (is it frozen or closing?)".to_string())
}

/// The `sandbox` tool a headless host adds.
pub fn sandbox_spec() -> ToolSpec {
    ToolSpec::new(
        "sandbox",
        "Headless test sim only. Set up a fight. op: 'spawn_unit' {kind, x, y, player}, \
         'spawn_building' {kind, x, y, player}, 'spawn_deposit' {resource: Food|GpuCores|Nft, x, y, amount}, \
         'reset' {width, height}, 'skirmish' {} (two small armies and bases on a 48x48 map). \
         Example: {\"op\":\"spawn_unit\",\"kind\":\"Hisser\",\"x\":10,\"y\":10,\"player\":0}",
        json!({
            "type": "object",
            "properties": {
                "op": {"type": "string", "enum": ["spawn_unit", "spawn_building", "spawn_deposit", "reset", "skirmish"]},
                "kind": {"type": "string"},
                "resource": {"type": "string"},
                "x": {"type": "integer"}, "y": {"type": "integer"},
                "player": {"type": "integer"},
                "amount": {"type": "integer"},
                "width": {"type": "integer"}, "height": {"type": "integer"}
            },
            "required": ["op"]
        }),
    )
}

// ---------------------------------------------------------------------------
// The live game: jobs go to the frame loop over a channel.
// ---------------------------------------------------------------------------

/// A host for a Bevy app: tool calls send jobs over a channel and an
/// exclusive system runs them between frames. The frame never waits.
#[derive(Clone)]
pub struct ChannelHost {
    tx: crossbeam_channel::Sender<WorldJob>,
}

/// The receiving end, as a resource of the app.
#[derive(Resource)]
pub struct HostJobs(pub crossbeam_channel::Receiver<WorldJob>);

/// Screenshot replies the renderer owes.
#[derive(Resource, Default)]
pub struct ScreenshotRequests(pub Vec<std::sync::mpsc::SyncSender<Result<Vec<u8>, String>>>);

impl ChannelHost {
    pub fn new() -> (Self, HostJobs) {
        let (tx, rx) = crossbeam_channel::unbounded();
        (Self { tx }, HostJobs(rx))
    }
}

impl GameHost for ChannelHost {
    fn run(&self, job: WorldJob) -> Result<(), String> {
        self.tx
            .send(job)
            .map_err(|_| "the game has closed".to_string())
    }

    fn screenshot(&self) -> Result<Vec<u8>, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.run(Box::new(move |world| {
            world
                .get_resource_or_insert_with(ScreenshotRequests::default)
                .0
                .push(tx);
        }))?;
        rx.recv_timeout(Duration::from_secs(10))
            .map_err(|_| "no frame was captured within 10 s".to_string())?
    }
}

/// Exclusive system: run every queued job. Jobs are short (a snapshot, a
/// budgeted Lua run), so the frame never waits on a model.
pub fn run_host_jobs(world: &mut World) {
    let jobs: Vec<WorldJob> = match world.get_resource::<HostJobs>() {
        Some(jobs) => jobs.0.try_iter().collect(),
        None => return,
    };
    for job in jobs {
        job(world);
    }
}
