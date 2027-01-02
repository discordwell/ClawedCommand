//! The game's own battles for a commander without a screen, in real time, and
//! a diary of them: every call with how long it took, every order, every event
//! and how both sides stood, one JSON line each.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bevy::prelude::*;
use serde_json::{Value, json};

use cc_agent::commander::events::CommanderEvents;
use cc_core::components::*;
use cc_core::mission::MissionDefinition;
use cc_sim::ai::fsm::AiDifficulty;
use cc_sim::harness::battle::{SkirmishMap, mission, skirmish};
use cc_sim::record::{Looker, Setup, orders_from_outside};
use cc_sim::resources::{GameState, PlayerResources, SimClock};

use crate::headless::HeadlessSim;

/// Ticks between two lines about how both sides stand.
const STAND: u64 = 100;

pub fn faction(name: &str) -> Result<Faction, String> {
    Ok(match name {
        "cats" => Faction::CatGpt,
        "mice" => Faction::TheClawed,
        "badgers" => Faction::SeekersOfTheDeep,
        "crows" => Faction::TheMurder,
        "raccoons" => Faction::Llama,
        "frogs" => Faction::Croak,
        other => return Err(format!("'{other}' is no army: cats, mice, badgers, crows, raccoons, frogs")),
    })
}

pub fn level(name: &str) -> Result<AiDifficulty, String> {
    Ok(match name {
        "easy" => AiDifficulty::Easy,
        "normal" => AiDifficulty::Medium,
        "hard" => AiDifficulty::Hard,
        other => return Err(format!("'{other}' is no level: easy, normal, hard")),
    })
}

fn asset(path: &str) -> Result<String, String> {
    let path = format!("{}/../../assets/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
}

pub fn open_skirmish(setup: &Setup) -> Result<HeadlessSim, String> {
    let map: SkirmishMap = ron::from_str(&asset(&format!("skirmish/{}.ron", setup.map))?).map_err(|e| e.to_string())?;
    Ok(HeadlessSim::of_battle(skirmish(&map, setup.mine, setup.enemy, setup.level)))
}

pub fn open_mission(id: &str) -> Result<HeadlessSim, String> {
    let def: MissionDefinition =
        ron::from_str(&asset(&format!("campaign/{id}.ron"))?).map_err(|e| e.to_string())?;
    Ok(HeadlessSim::of_battle(mission(def)?))
}

/// The diary of one battle.
#[derive(Clone)]
pub struct Diary {
    file: Arc<Mutex<std::fs::File>>,
    begun: Instant,
}

impl Diary {
    pub fn new(path: &str) -> std::io::Result<Self> {
        Ok(Self { file: Arc::new(Mutex::new(std::fs::File::create(path)?)), begun: Instant::now() })
    }

    pub fn line(&self, kind: &str, mut what: Value) {
        what["what"] = json!(kind);
        what["at"] = json!(self.begun.elapsed().as_millis() as u64);
        if let Ok(mut file) = self.file.lock() {
            let _ = writeln!(file, "{what}");
        }
    }
}

/// What the diary has written down so far.
#[derive(Default)]
pub struct Written {
    events: u64,
    looker: Looker,
    pub over: bool,
}

/// The orders of the commander and its lieutenants that wait just before a tick,
/// and after it what happened in it. `record` makes a battle to watch of it.
pub fn write_orders(sim: &mut HeadlessSim, diary: &Diary) {
    let world = sim.world_mut();
    let tick = world.resource::<SimClock>().tick;
    if let Some(orders) = world.get_resource::<cc_sim::strait_sim::StraitCommands>() {
        for order in &orders.0 {
            diary.line("order", json!({"tick": tick, "by": "claude", "order": format!("{order:?}")}));
        }
    }
    for (by, order) in orders_from_outside(world) {
        diary.line("order", json!({"tick": tick, "by": by, "order": order}));
    }
}

pub fn write_tick(sim: &mut HeadlessSim, diary: &Diary, written: &mut Written) {
    let world = sim.world_mut();
    let tick = world.resource::<SimClock>().tick;
    let (new, _) = world.resource::<CommanderEvents>().since(written.events, 500);
    if let Some(last) = new.last() {
        written.events = last.seq + 1;
    }
    for event in new {
        diary.line("event", json!({"tick": event.tick, "kind": event.kind, "data": event.data}));
    }
    if let Some(state) = world.get_resource::<cc_sim::strait_sim::StraitState>() {
        if tick % STAND == 0 && !written.over {
            diary.line("board", json!({"tick": tick, "drones": state.drones_alive, "base": state.base_hp, "arrived": state.tankers_arrived,
                                       "sunk": state.tankers_destroyed, "patriots": state.patriot_count, "held": state.convoy_hold}));
        }
        if let Some(outcome) = state.outcome().filter(|_| !written.over) {
            written.over = true;
            let won = matches!(outcome, cc_sim::strait_sim::StraitOutcome::Win { .. });
            diary.line("over", json!({"tick": tick, "won": won, "how": format!("{outcome:?}")}));
        }
        return;
    }
    let over = match *world.resource::<GameState>() {
        GameState::Victory { winner } => Some(json!({"won": winner == 0})),
        _ => world.resource::<cc_sim::campaign::state::CampaignState>().last_mission_result.map(|r| {
            let campaign = world.resource::<cc_sim::campaign::state::CampaignState>();
            json!({"won": r == cc_sim::campaign::state::MissionResult::Victory, "why": campaign.last_failure_reason})
        }),
    };
    if let Some(frame) = (!written.over).then(|| written.looker.look(world, over.is_some())).flatten() {
        diary.line("frame", json!({"frame": frame}));
    }
    if let Some(mut over) = over.filter(|_| !written.over) {
        written.over = true;
        over["tick"] = json!(tick);
        diary.line("over", over);
    }
    if tick % STAND == 0 && !written.over {
        let mut units = world.query_filtered::<(&Owner, &UnitType, &Health), Without<Dead>>();
        let mut sides = [(0u32, 0u32, 0f64); 2];
        for (owner, unit, health) in units.iter(world) {
            let Some(side) = sides.get_mut(owner.player_id as usize) else { continue };
            if unit.kind.is_worker() {
                side.0 += 1;
            } else {
                side.1 += 1;
                side.2 += health.current.to_num::<f64>();
            }
        }
        let mut houses = world.query_filtered::<&Owner, (With<Building>, Without<Dead>)>();
        let houses = [0, 1].map(|p| houses.iter(world).filter(|o| o.player_id == p).count());
        let purses = &world.resource::<PlayerResources>().players;
        let row = |p: usize| {
            json!({"workers": sides[p].0, "army": sides[p].1, "hp": sides[p].2.round(), "houses": houses[p],
                   "food": purses.get(p).map(|r| r.food), "chips": purses.get(p).map(|r| r.gpu_cores)})
        };
        diary.line("stand", json!({"tick": tick, "mine": row(0), "theirs": row(1)}));
    }
}
