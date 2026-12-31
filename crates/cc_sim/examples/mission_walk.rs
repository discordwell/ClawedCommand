//! Play campaign missions without a screen, the way a plain newcomer would:
//! the whole army together, at the nearest enemy, else on to the next place a
//! goal names. Shows whether a mission can be won at all, how long it takes
//! and what it costs.
//!
//!     cargo run --example mission_walk -- act2_m5_false_front act2_m6_triangulation
//!     cargo run --example mission_walk            # every mission with a fight
//!
//! One line per mission; `--log` adds one per 30 seconds of play.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{Dead, Health, HeroIdentity, Owner, Position, UnitType};
use cc_core::coords::GridPos;
use cc_core::map::GameMap;
use cc_core::map_gen::{MapGenParams, generate_map};
use cc_core::mission::{MissionDefinition, MissionMap, ObjectiveCondition};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, step};
use cc_sim::resources::CommandQueue;

const CAMPAIGN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/campaign");
const MAX_TICKS: u64 = 12_000;
/// Enemies farther than this do not draw the army off its way.
const SIGHT: i32 = 14;

struct Unit {
    id: EntityId,
    at: GridPos,
    hp: f32,
}

fn units(app: &mut App, mine: bool) -> Vec<Unit> {
    app.world_mut()
        .query_filtered::<(Entity, &Owner, &Position, &Health), (With<UnitType>, Without<Dead>)>()
        .iter(app.world())
        .filter(|(_, o, ..)| (o.player_id == 0) == mine)
        .map(|(e, _, p, h)| Unit {
            id: EntityId::from_entity(e),
            at: p.world.to_grid(),
            hp: h.current.to_num(),
        })
        .collect()
}

fn game_map(map: &MissionMap) -> GameMap {
    match map {
        MissionMap::Inline { width, height, tiles, elevation } => {
            let mut out = GameMap::new(*width, *height);
            for (i, (t, e)) in tiles.iter().zip(elevation).enumerate() {
                let pos = GridPos::new((i as u32 % width) as i32, (i as u32 / width) as i32);
                let tile = out.get_mut(pos).unwrap();
                tile.terrain = *t;
                tile.elevation = *e;
            }
            out
        }
        MissionMap::Generated { seed, width, height } => generate_map(&MapGenParams {
            width: *width,
            height: *height,
            num_players: 2,
            seed: *seed,
            ..Default::default()
        })
        .to_game_map(),
    }
}

fn middle(units: &[Unit]) -> GridPos {
    let n = units.len().max(1) as i32;
    GridPos::new(
        units.iter().map(|u| u.at.x).sum::<i32>() / n,
        units.iter().map(|u| u.at.y).sum::<i32>() / n,
    )
}

fn apart(a: GridPos, b: GridPos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

fn play(id: &str, log: bool) -> Result<String, String> {
    let text = std::fs::read_to_string(format!("{CAMPAIGN}/{id}.ron")).map_err(|e| e.to_string())?;
    let mission: MissionDefinition = ron::from_str(&text).map_err(|e| e.to_string())?;
    let goals = mission.objectives.clone();
    let mut app = headless_sim_app(game_map(&mission.map), 1);
    app.world_mut().resource_mut::<CampaignState>().load_mission(mission);
    app.world_mut().run_system_once(mission_setup_system).map_err(|e| e.to_string())?;
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;

    let start = { step(&mut app); units(&mut app, true).len() };
    let mut hero_low: f32 = f32::MAX;
    let mut idle_since = 0;
    let mut longest_idle = 0;
    let mut tick = 1;
    while tick < MAX_TICKS {
        step(&mut app);
        tick += 1;
        if app.world().resource::<CampaignState>().phase != CampaignPhase::InMission {
            break;
        }
        for (hp, hero, owner) in app
            .world_mut()
            .query::<(&Health, &HeroIdentity, &Owner)>()
            .iter(app.world())
        {
            if owner.player_id == 0 && hero.mission_critical {
                hero_low = hero_low.min(hp.current.to_num::<f32>() / hp.max.to_num::<f32>());
            }
        }
        if tick % 30 != 0 {
            continue;
        }
        let mine = units(&mut app, true);
        let foes = units(&mut app, false);
        let here = middle(&mine);
        let near = foes.iter().min_by_key(|f| apart(f.at, here));
        let campaign = app.world().resource::<CampaignState>();
        let next = goals.iter().find_map(|g| match &g.condition {
            ObjectiveCondition::HeroReachesPos { position, .. }
                if !campaign.objective_status.iter().any(|s| s.id == g.id && s.completed) =>
            {
                Some(*position)
            }
            _ => None,
        });
        let target = match (near, next) {
            (Some(f), Some(_)) if apart(f.at, here) <= SIGHT => Some(f.at),
            (_, Some(place)) => Some(place),
            (Some(f), None) => Some(f.at),
            (None, None) => None,
        };
        match target {
            Some(target) => {
                longest_idle = longest_idle.max(tick - idle_since);
                idle_since = tick;
                let ids = mine.iter().map(|u| u.id).collect();
                app.world_mut()
                    .resource_mut::<CommandQueue>()
                    .push_for_player(0, GameCommand::AttackMove { unit_ids: ids, target });
            }
            None => longest_idle = longest_idle.max(tick - idle_since),
        }
        if log && tick % 300 == 0 {
            println!(
                "    {:>4}s mine {:>2} ({:>5.0} hp) at {},{}  foes {:>2} ({:>5.0} hp)  to {target:?}",
                tick / 10, mine.len(), mine.iter().map(|u| u.hp).sum::<f32>(), here.x, here.y,
                foes.len(), foes.iter().map(|u| u.hp).sum::<f32>(),
            );
        }
    }
    let left = units(&mut app, true).len();
    let campaign = app.world().resource::<CampaignState>();
    let open: Vec<&str> = goals
        .iter()
        .filter(|g| g.primary && !matches!(g.condition, ObjectiveCondition::HeroDied(_)))
        .filter(|g| !campaign.objective_status.iter().any(|s| s.id == g.id && s.completed))
        .map(|g| g.id.as_str())
        .collect();
    Ok(format!(
        "{:<8} {}:{:02}  units {start} -> {left}  kills {:>2}  hero low {:>3.0}%  longest quiet {:>3}s  {}{}",
        match campaign.last_mission_result {
            Some(r) => format!("{r:?}"),
            None => "NO END".into(),
        },
        tick / 600, tick / 10 % 60, campaign.enemy_kill_count, hero_low.min(1.0) * 100.0, longest_idle / 10,
        campaign.last_failure_reason.clone().unwrap_or_default(),
        if open.is_empty() { String::new() } else { format!("  open: {open:?}") },
    ))
}

fn main() {
    let (flags, mut ids): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let log = flags.iter().any(|f| f == "--log");
    if ids.is_empty() {
        ids = std::fs::read_dir(CAMPAIGN)
            .expect("campaign directory")
            .flatten()
            .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".ron")?.to_string()))
            .filter(|id| (id.starts_with("act") && id != "act5_m5_epilogue") || id == "prologue")
            .collect();
        ids.sort();
    }
    // Missions do not share anything: one thread each.
    let runs: Vec<_> = ids
        .into_iter()
        .map(|id| {
            std::thread::spawn(move || {
                let line = play(&id, log).unwrap_or_else(|e| format!("cannot play: {e}"));
                (id, line)
            })
        })
        .collect();
    for run in runs {
        let (id, line) = run.join().expect("mission thread");
        println!("{id:<28} {line}");
    }
}
