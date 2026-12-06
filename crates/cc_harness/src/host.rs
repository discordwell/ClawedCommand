//! The headless sim as a commander host: the tool core runs on it under a
//! mutex, `time(advance)` steps it directly, and `sandbox` sets up fights.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use cc_agent::commander::host::{GameHost, WorldJob};
use cc_agent::commander::session::{CommanderSession, TimeMode};
use cc_agent::commander::{Commander, Profile, ToolOutput};
use cc_core::components::{BuildingKind, ResourceType, UnitKind};
use cc_core::coords::GridPos;

use crate::headless::HeadlessSim;

#[derive(Clone)]
pub struct HeadlessHost {
    sim: Arc<Mutex<HeadlessSim>>,
}

impl HeadlessHost {
    /// Wrap a sim. A headless commander starts in commander's pause: the sim
    /// waits for `time(advance)` unless the commander asks for real time.
    pub fn new(mut sim: HeadlessSim) -> Self {
        sim.world_mut().insert_resource(CommanderSession {
            mode: TimeMode::Paused,
            ..Default::default()
        });
        Self {
            sim: Arc::new(Mutex::new(sim)),
        }
    }

    pub fn commander(&self, profile: Profile) -> Commander {
        Commander::new(Arc::new(self.clone()), profile)
    }

    /// Run the sim at 10 ticks per second (times the session speed) whenever
    /// the session is in real-time mode. Runs until the process exits.
    pub fn start_clock(&self) {
        let sim = self.sim.clone();
        std::thread::spawn(move || {
            loop {
                let speed = {
                    let mut sim = sim.lock().unwrap();
                    let session = sim.world_mut().resource::<CommanderSession>().clone();
                    if session.mode == TimeMode::Realtime {
                        sim.advance(1);
                    }
                    session.speed.max(0.25)
                };
                std::thread::sleep(Duration::from_secs_f32(0.1 / speed));
            }
        });
    }

    pub fn with_sim<R>(&self, f: impl FnOnce(&mut HeadlessSim) -> R) -> R {
        f(&mut self.sim.lock().unwrap())
    }
}

impl GameHost for HeadlessHost {
    fn run(&self, job: WorldJob) -> Result<(), String> {
        job(self.sim.lock().map_err(|_| "sim lock poisoned")?.world_mut());
        Ok(())
    }

    fn step(&self, ticks: u32) -> Option<Result<(), String>> {
        Some(match self.sim.lock() {
            Ok(mut sim) => {
                sim.advance(ticks);
                Ok(())
            }
            Err(_) => Err("sim lock poisoned".into()),
        })
    }

    fn has_sandbox(&self) -> bool {
        true
    }

    fn sandbox(&self, args: &Value) -> ToolOutput {
        match sandbox(&mut self.sim.lock().unwrap(), args) {
            Ok(v) => ToolOutput::json(v),
            Err(e) => ToolOutput::error(e),
        }
    }
}

fn pos(args: &Value) -> Result<GridPos, String> {
    match (args["x"].as_i64(), args["y"].as_i64()) {
        (Some(x), Some(y)) => Ok(GridPos::new(x as i32, y as i32)),
        _ => Err("needs x and y".into()),
    }
}

fn sandbox(sim: &mut HeadlessSim, args: &Value) -> Result<Value, String> {
    let player = args["player"].as_u64().unwrap_or(0) as u8;
    match args["op"].as_str().unwrap_or("") {
        "spawn_unit" => {
            let kind: UnitKind = args["kind"].as_str().unwrap_or("").parse().map_err(|_| "unknown unit kind")?;
            Ok(json!({"id": sim.spawn_unit(kind, pos(args)?, player)}))
        }
        "spawn_building" => {
            let kind: BuildingKind = args["kind"].as_str().unwrap_or("").parse().map_err(|_| "unknown building kind")?;
            Ok(json!({"id": sim.spawn_building(kind, pos(args)?, player)}))
        }
        "spawn_deposit" => {
            let kind = match args["resource"].as_str().unwrap_or("Food") {
                "Food" => ResourceType::Food,
                "GpuCores" => ResourceType::GpuCores,
                "Nft" => ResourceType::Nft,
                other => return Err(format!("unknown resource '{other}': Food, GpuCores or Nft")),
            };
            let amount = args["amount"].as_u64().unwrap_or(500) as u32;
            Ok(json!({"id": sim.spawn_deposit(kind, pos(args)?, amount)}))
        }
        "reset" => {
            let w = args["width"].as_u64().unwrap_or(64) as u32;
            let h = args["height"].as_u64().unwrap_or(64) as u32;
            reset(sim, w, h);
            Ok(json!({"reset": [w, h]}))
        }
        "skirmish" => {
            skirmish(sim);
            Ok(json!({"skirmish": "player 0 base at (6,6), player 1 base at (41,41)"}))
        }
        other => Err(format!(
            "unknown op '{other}': spawn_unit, spawn_building, spawn_deposit, reset, skirmish"
        )),
    }
}

/// Reset the map, keeping the commander session's settings.
fn reset(sim: &mut HeadlessSim, w: u32, h: u32) {
    let session = sim.world_mut().resource::<CommanderSession>().clone();
    sim.reset(w, h);
    sim.world_mut().insert_resource(session);
}

/// A small, even fight: two bases, workers, a few soldiers each, deposits.
pub fn skirmish(sim: &mut HeadlessSim) {
    reset(sim, 48, 48);
    sim.spawn_building(BuildingKind::TheBox, GridPos::new(6, 6), 0);
    sim.spawn_building(BuildingKind::CatTree, GridPos::new(10, 5), 0);
    sim.spawn_building(BuildingKind::TheBox, GridPos::new(41, 41), 1);
    sim.spawn_building(BuildingKind::CatTree, GridPos::new(37, 42), 1);
    for (x, y) in [(8, 9), (9, 9)] {
        sim.spawn_unit(UnitKind::Pawdler, GridPos::new(x, y), 0);
    }
    for (x, y) in [(39, 38), (38, 38)] {
        sim.spawn_unit(UnitKind::Pawdler, GridPos::new(x, y), 1);
    }
    for (i, kind) in [UnitKind::Chonk, UnitKind::Chonk, UnitKind::Hisser, UnitKind::Hisser, UnitKind::Hisser]
        .into_iter()
        .enumerate()
    {
        let i = i as i32;
        sim.spawn_unit(kind, GridPos::new(12 + i, 12), 0);
        sim.spawn_unit(kind, GridPos::new(35 - i, 35), 1);
    }
    sim.spawn_deposit(ResourceType::Food, GridPos::new(4, 12), 1500);
    sim.spawn_deposit(ResourceType::Food, GridPos::new(43, 35), 1500);
    sim.spawn_deposit(ResourceType::GpuCores, GridPos::new(24, 24), 800);
    for p in sim.world_mut().resource_mut::<cc_sim::resources::PlayerResources>().players.iter_mut() {
        p.food += 300;
    }
}
