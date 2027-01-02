//! The one seam between the tool core and a running game.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use serde_json::{Value, json};

use super::call::Call;
use super::{Profile, ResourceSpec, Seat, ToolOutput, ToolSpec, docs};

/// Work to run on the game's own thread with the whole `World`.
pub type WorldJob = Box<dyn FnOnce(&mut World) + Send>;

/// A running game that is reached from another thread: the client on a desk,
/// or a headless sim. In the page the game answers by itself, between two
/// pictures.
pub trait GameHost: Send + Sync {
    /// Run `job` on the game world and return once it has run.
    fn run(&self, job: WorldJob) -> Result<(), String>;

    /// A call waits for something: let a moment pass. A sim that stands still
    /// until the commander lets it run runs here.
    fn rest(&self) {
        std::thread::sleep(Duration::from_millis(50));
    }

    /// The commander calls a tool.
    fn called(&self, _tool: &str) {}

    /// It was answered, after so long.
    fn answered(&self, _tool: &str, _args: &Value, _out: &ToolOutput, _took: Duration) {}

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

/// A commander's seat at a game on another thread.
#[derive(Clone)]
pub struct Commander {
    pub host: Arc<dyn GameHost>,
    pub seat: Seat,
}

/// Real seconds since the first call, as [`Seat::call`] takes them.
fn now() -> f64 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_secs_f64()
}

impl Commander {
    pub fn new(host: Arc<dyn GameHost>, profile: Profile) -> Self {
        Self { host, seat: Seat::new(profile) }
    }

    /// The in-game assistant's commander: its lieutenants unlock behaviors
    /// with the campaign, as the player's own scripts do.
    pub fn with_campaign_tiers(mut self) -> Self {
        self.seat.campaign_tiers = true;
        self
    }

    pub fn tools(&self) -> Vec<ToolSpec> {
        let mut tools = self.seat.tools();
        if self.host.has_sandbox() {
            tools.push(sandbox_spec());
        }
        tools
    }

    /// Run one tool call to completion. Blocks the calling thread (never the
    /// game's frame loop).
    pub fn call(&self, name: &str, args: &Value) -> ToolOutput {
        let since = Instant::now();
        self.host.called(name);
        let out = if name == "sandbox" && self.host.has_sandbox() {
            self.host.sandbox(args)
        } else {
            self.wait_for(name, args).unwrap_or_else(ToolOutput::error)
        };
        self.host.answered(name, args, &out, since.elapsed());
        out
    }

    fn wait_for(&self, name: &str, args: &Value) -> Result<ToolOutput, String> {
        let (seat, name, args) = (self.seat.clone(), name.to_string(), args.clone());
        let mut call = with_world(&*self.host, move |w| seat.call(w, now(), &name, &args))?;
        loop {
            match call {
                Call::Done(out) => return Ok(out),
                Call::Waits(mut look) => {
                    self.host.rest();
                    call = with_world(&*self.host, move |w| match look(w, now()) {
                        Some(out) => Call::Done(out),
                        None => Call::Waits(look),
                    })?;
                }
            }
        }
    }

    pub fn resources(&self) -> Vec<ResourceSpec> {
        docs::resources()
    }

    pub fn read_resource(&self, uri: &str) -> Result<String, String> {
        let uri = uri.to_string();
        with_world(&*self.host, move |w| docs::read(w, &uri))?
    }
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
