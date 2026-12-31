//! Play campaign missions without a screen, the way a plain newcomer would:
//! the whole army together, at the nearest enemy, else on to the next place a
//! goal names. Shows whether a mission can be won at all, how long it takes
//! and what it costs.
//!
//!     cargo run --example mission_walk -- act2_m5_false_front act2_m6_triangulation
//!     cargo run --example mission_walk            # every mission with a fight
//!
//! In a mission with guide steps it does what the goal line says, by clicks: a
//! right click on an enemy sends everybody at that one, a right click on the
//! ground only walks there. It looks up every three seconds.
//!
//! One line per mission; `--log` adds the triggers as they fire and one line
//! per 30 seconds of play. `--pick=1` takes the second answer to questions.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::commands::{CommandSource, EntityId, GameCommand};
use cc_core::components::{
    Dead, Downed, Health, HeroIdentity, Owner, Position, UnitType, WaveMember,
};
use cc_core::coords::GridPos;
use cc_core::mission::{
    GuideMark, MissionDefinition, ObjectiveCondition, TriggerAction, TriggerCondition,
};
use bevy::ecs::message::Messages;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::{ScriptEffectEvent, TriggerFiredEvent};
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, mission_map, step};
use cc_sim::resources::CommandQueue;

const CAMPAIGN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/campaign");
const MAX_TICKS: u64 = 6_000;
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

/// Does what the goal line of a mission says. `None`: it says nothing now.
fn follow_guide(app: &mut App, mine: &[Unit]) -> Option<GridPos> {
    let ids: Vec<EntityId> = mine.iter().map(|u| u.id).collect();
    let order = |app: &mut App, source, command| {
        app.world_mut().resource_mut::<CommandQueue>().push_sourced(Some(0), source, command);
    };
    let click = CommandSource::PlayerInput;
    let fallen = app
        .world_mut()
        .query_filtered::<&Position, (With<Downed>, Without<Dead>)>()
        .iter(app.world())
        .next()
        .map(|p| p.world.to_grid());
    if let Some(target) = fallen {
        order(app, click, GameCommand::Move { unit_ids: ids, target });
        return Some(target);
    }
    let campaign = app.world().resource::<CampaignState>();
    let mission = campaign.current_mission.clone()?;
    let step = mission.guide.get(campaign.guide_step).filter(|_| campaign.guide_shown)?;
    let mut asks = Vec::new();
    step.done.visit(&mut |c| asks.push(c));
    if asks.iter().any(|c| matches!(c, TriggerCondition::Selected(_))) {
        order(app, click, GameCommand::Select { unit_ids: ids.clone() });
    }
    let here = middle(mine);
    let runs = step.hint.contains("do not stop") || step.hint.contains("trees");
    let near = units(app, false).into_iter().filter(|f| mine.iter().any(|u| apart(u.at, f.at) <= 5));
    if let Some(foe) = near.min_by_key(|f| apart(f.at, here)).filter(|_| !runs) {
        order(app, click, GameCommand::Attack { unit_ids: ids, target: foe.id });
        return Some(foe.at);
    }
    let wave = match step.mark()? {
        GuideMark::Pos(target) => {
            let words = asks.iter().any(|c| matches!(c, TriggerCondition::OrderedInWords));
            if words {
                let command = GameCommand::AttackMove { unit_ids: ids, target };
                order(app, CommandSource::VoiceCommand, command);
            } else {
                order(app, click, GameCommand::Move { unit_ids: ids, target });
            }
            return Some(target);
        }
        GuideMark::Wave(wave) => wave,
        GuideMark::Nowhere => return None,
    };
    let (foe, at) = app
        .world_mut()
        .query_filtered::<(Entity, &Position, &WaveMember), Without<Dead>>()
        .iter(app.world())
        .filter(|(.., w)| w.wave_id == wave)
        .map(|(e, p, _)| (e, p.world.to_grid()))
        .min_by_key(|(_, at)| apart(*at, here))?;
    // One cannot click what the fog hides.
    let command = if mine.iter().any(|u| apart(u.at, at) <= 7) {
        GameCommand::Attack { unit_ids: ids, target: EntityId::from_entity(foe) }
    } else {
        GameCommand::Move { unit_ids: ids, target: at }
    };
    order(app, click, command);
    Some(at)
}

/// Answers a question of the mission's, as a click on the button does.
fn answer(app: &mut App, pick: usize, log: bool, tick: u64) {
    let asked: Vec<TriggerAction> = app
        .world_mut()
        .resource_mut::<Messages<ScriptEffectEvent>>()
        .drain()
        .flat_map(|e| e.effects)
        .collect();
    for action in asked {
        if let TriggerAction::Choice { id, options, .. } = action {
            let option = &options[pick.min(options.len() - 1)];
            if log {
                println!("    {:>5.1}s {id}: {}", tick as f32 / 10.0, option.label);
            }
            let flag = format!("{id}.{}", option.id);
            app.world_mut().resource_mut::<CampaignState>().flags.insert(flag);
        }
    }
}

fn play(id: &str, log: bool, pick: usize) -> Result<String, String> {
    let text = std::fs::read_to_string(format!("{CAMPAIGN}/{id}.ron")).map_err(|e| e.to_string())?;
    let mission: MissionDefinition = ron::from_str(&text).map_err(|e| e.to_string())?;
    let goals = mission.objectives.clone();
    let guided = !mission.guide.is_empty();
    let critical = mission.player_setup.heroes.iter().filter(|h| h.mission_critical).count();
    let mut app = headless_sim_app(mission_map(&mission.map), 1);
    app.world_mut().resource_mut::<CampaignState>().load_mission(mission);
    app.world_mut().run_system_once(mission_setup_system).map_err(|e| e.to_string())?;
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;

    step(&mut app);
    let start = units(&mut app, true).len();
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
        // Without a screen the dead are gone at once, before the goals look.
        let heroes_left = app
            .world_mut()
            .query_filtered::<&HeroIdentity, Without<Dead>>()
            .iter(app.world())
            .filter(|h| h.mission_critical)
            .count();
        if heroes_left < critical {
            hero_low = 0.0;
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
        let fired: Vec<String> = app
            .world_mut()
            .resource_mut::<Messages<TriggerFiredEvent>>()
            .drain()
            .map(|e| e.trigger_id)
            .collect();
        if log && !fired.is_empty() {
            println!("    {:>5.1}s {}", tick as f32 / 10.0, fired.join(", "));
        }
        answer(&mut app, pick, log, tick);
        if tick % 30 != 0 {
            continue;
        }
        let mine = units(&mut app, true);
        if guided {
            match follow_guide(&mut app, &mine) {
                Some(_) => {
                    longest_idle = longest_idle.max(tick - idle_since);
                    idle_since = tick;
                }
                None => longest_idle = longest_idle.max(tick - idle_since),
            }
            if log && tick % 300 == 0 {
                let health: f32 = mine.iter().map(|u| u.hp).sum();
                let foes: Vec<_> = units(&mut app, false).iter().map(|u| (u.at.x, u.at.y)).collect();
                let step = app.world().resource::<CampaignState>().guide_step;
                println!(
                    "    {:>4}s step {step}  mine {} ({health:.0} hp)  foes {foes:?}",
                    tick / 10,
                    mine.len(),
                );
            }
            continue;
        }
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
        "{:<9} {}:{:02}  units {start} -> {left}  kills {:>2}  hero low {:>3.0}%  longest quiet {:>3}s  {}{}",
        match campaign.last_mission_result {
            Some(r) => format!("{r:?}"),
            None if hero_low == 0.0 => "HERO DEAD".into(),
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
    let pick = flags.iter().find_map(|f| f.strip_prefix("--pick=")?.parse().ok()).unwrap_or(0);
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
                let line = play(&id, log, pick).unwrap_or_else(|e| format!("cannot play: {e}"));
                (id, line)
            })
        })
        .collect();
    for run in runs {
        let (id, line) = run.join().expect("mission thread");
        println!("{id:<28} {line}");
    }
}
