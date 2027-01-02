//! The headless sim as a commander host: the tool core runs on it under a
//! mutex, `time(advance)` steps it directly, and `sandbox` sets up fights.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use cc_agent::commander::events::WATCH_INTERVAL;
use cc_agent::commander::host::{GameHost, WorldJob};
use cc_agent::commander::session::{CommanderSession, TimeMode};
use cc_agent::commander::{Commander, Content, Profile, ToolOutput};
use cc_core::components::{BuildingKind, ResourceType, UnitKind};
use cc_core::coords::GridPos;

use crate::battle::{Diary, Written, write_orders, write_tick};
use crate::headless::HeadlessSim;

#[derive(Clone)]
pub struct HeadlessHost {
    sim: Arc<Mutex<HeadlessSim>>,
    /// The commander has called for the first time.
    begun: Arc<AtomicBool>,
    left: Arc<AtomicBool>,
    over: Arc<AtomicBool>,
    /// One of the game's own battles: nobody may set up anything in it.
    battle: bool,
    diary: Option<Diary>,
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
            begun: Arc::new(AtomicBool::new(true)),
            left: Arc::default(),
            over: Arc::default(),
            battle: false,
            diary: None,
        }
    }

    /// A battle that waits for nobody. It begins with the commander's first call.
    pub fn battle(sim: HeadlessSim, diary: Option<Diary>) -> Self {
        let host = Self::new(sim);
        host.with_sim(|s| {
            s.world_mut().insert_resource(CommanderSession {
                mode: TimeMode::Realtime,
                waits_for_nobody: true,
                ..Default::default()
            })
        });
        Self { begun: Arc::new(AtomicBool::new(false)), battle: true, diary, ..host }
    }

    /// Nobody commands any more: what still stands fights it out at once.
    pub fn hurry(&self) {
        self.left.store(true, Ordering::Relaxed);
    }

    pub fn is_over(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }

    pub fn commander(&self, profile: Profile) -> Commander {
        Commander::new(Arc::new(self.clone()), profile)
    }

    /// Run the sim at 10 ticks per second (times the session speed) whenever
    /// the session is in real-time mode. Runs until the process exits.
    pub fn start_clock(&self) {
        let host = self.clone();
        std::thread::spawn(move || {
            let mut written = Written::default();
            let mut next = Instant::now();
            loop {
                let speed = {
                    let mut sim = host.sim.lock().unwrap();
                    let session = sim.world_mut().resource::<CommanderSession>().clone();
                    if session.mode == TimeMode::Realtime && host.begun.load(Ordering::Relaxed) {
                        host.tick(&mut sim, &mut written);
                    }
                    session.sim_speed()
                };
                if host.left.load(Ordering::Relaxed) {
                    continue;
                }
                // By the clock: the work of a tick does not make the next one late.
                next = (next + Duration::from_secs_f32(0.1 / speed)).max(Instant::now() - Duration::from_secs(1));
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
            }
        });
    }

    /// One tick of a battle, and what the diary says of it.
    pub fn tick(&self, sim: &mut HeadlessSim, written: &mut Written) {
        let Some(diary) = &self.diary else { return sim.advance(1) };
        write_orders(sim, diary);
        sim.advance(1);
        write_tick(sim, diary, written);
        self.over.store(written.over, Ordering::Relaxed);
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

    /// In the commander's pause the sim runs here, a look at a time, as far as
    /// the commander lets it.
    fn rest(&self) {
        let ran = self.with_sim(|sim| {
            let session = sim.world_mut().resource::<CommanderSession>().clone();
            let to = session.run_until.filter(|_| session.mode == TimeMode::Paused).unwrap_or(0);
            let ticks = to.saturating_sub(sim.tick()).min(WATCH_INTERVAL);
            sim.advance(ticks as u32);
            ticks > 0
        });
        if !ran {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn called(&self, _tool: &str) {
        self.begun.store(true, Ordering::Relaxed);
    }

    fn answered(&self, tool: &str, args: &Value, out: &ToolOutput, took: Duration) {
        let Some(diary) = &self.diary else { return };
        let reply = match out.content.first() {
            Some(Content::Text(text)) => text.as_str(),
            _ => "",
        };
        let took = took.as_millis() as u64;
        diary.line("call", json!({"tick": self.with_sim(|s| s.tick()), "took": took, "tool": tool, "args": args,
                                  "reply": reply, "error": out.is_error}));
    }

    fn has_sandbox(&self) -> bool {
        !self.battle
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
