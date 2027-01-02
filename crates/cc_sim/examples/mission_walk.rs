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
//! ground only walks there. It looks up every three seconds. Told to "stand
//! still" or to "let them come", it does.
//!
//! One line per mission; `--log` adds the triggers as they fire and one line
//! per 30 seconds of play. `--pick=1` takes the second answer to questions, and
//! the second place where a step has no arrow and names several.
//! `--tries` plays six times, looking up every 2 to 6 seconds: a mission that
//! only a quick hand wins shows here.
//! `--look=25` looks up every 2.5 seconds, to see one of these runs again.
//! `--flag=helped_rex` sets what an earlier mission has left behind, and
//! `--clumsy` misses every third enemy it clicks: then everybody walks there
//! and strikes nobody on the way, as a hand with a mouse does to an army.
//! `--slow` plays six times with a hand that gives an order every 8 to 15
//! seconds, and `--plain` does only what the goal line says and clicks at
//! nobody by itself: somebody new who types an order and watches.
//! `--again` plays like after a defeat, with the help that brings, and
//! `--again=3` like after three.
//! `--mute` never answers a question: each takes its first answer when its time is
//! up, as for somebody who reads nothing.
//! `--talk` prints every line that is heard, when, and whether in a fight, and
//! what of it all: lines and words a minute, and how long one stood there.
//! What breaks the rules of talk stands first, and where the goal line says nothing
//! for more than five seconds it says so.
//! `--chatter=all` or `none` hears it with that setting.
//! `--map=60` draws the map with everybody on it every 60 seconds.
//! In a mission with a base its workers fetch, build and train what the goal line
//! asks for, as soon as there is scrap for it, and its fighters go where an enemy
//! is near a house. Told to "pull out" of a yard, they wait until five are in.
//! `--split`: where a hint speaks of a half, only every other one goes, and the
//! rest stands until a hint calls for everybody. Where a hint speaks of one bird
//! or says to pick three, so many go and stay there.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::abilities::AbilityId;
use cc_core::commands::{AbilityTarget, CommandSource, EntityId, GameCommand};
use cc_core::building_stats::building_stats;
use cc_core::components::{
    AbilitySlots, AttackMoveTarget, AttackTarget, Backdrop, BuildOrder, Building, BuildingKind, Dead, Downed,
    Health, HeroIdentity, MoveTarget, OutOfReach, Owner, Path, Position, Producer, ResourceDeposit,
    ResourceType, UnitKind, UnitType, WaveMember,
};
use cc_core::coords::GridPos;
use cc_core::mission::{
    ChoiceOption, GuideMark, GuideStep, MissionDefinition, ObjectiveCondition, TriggerCondition,
};
use bevy::ecs::message::Messages;
use cc_sim::campaign::air::{Air, Chatter};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::TriggerFiredEvent;
use cc_sim::campaign::wave_spawner::mission_setup_system;
use cc_sim::harness::{headless_sim_app, mission_map, step};
use cc_core::hero::HeroId;
use cc_core::unit_stats::base_stats;
use cc_core::terrain::{FactionId, TerrainType};
use cc_sim::campaign::barriers::Bars;
use cc_sim::campaign::contacts::{Proven, Unproven};
use cc_sim::campaign::front::Marches;
use cc_sim::campaign::instincts::DugIn;
use cc_sim::campaign::junk::Load;
use cc_sim::campaign::levers::Lever;
use cc_sim::campaign::mutator_state::{ControlRestrictions, FogState, MutatorState};
use cc_sim::campaign::mutator_systems::mutator_init;
use cc_sim::pathfinding;
use cc_sim::resources::{CommandQueue, MapResource, PlayerResources};

const CAMPAIGN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/campaign");

/// Where the missions lie: here, or where `CC_CAMPAIGN` says.
fn campaign_dir() -> String {
    std::env::var("CC_CAMPAIGN").unwrap_or_else(|_| CAMPAIGN.into())
}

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
        .query_filtered::<(Entity, &Owner, &Position, &Health, Has<Load>, Has<Downed>), (With<UnitType>, Without<Dead>, Without<Backdrop>)>()
        .iter(app.world())
        // An enemy who lies there bound is none.
        .filter(|(_, o, .., down)| o.player_id == 0 || !down)
        // Who carries something for the player goes by himself.
        .filter(|(_, o, .., carries, _)| (o.player_id == 0) == mine && !(mine && *carries))
        .map(|(e, _, p, h, ..)| Unit {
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

/// The map in letters, as the mission file draws it, with the units on it: mine
/// as numbers of how many stand there, theirs as `x`, a tile shut now as `%`.
fn draw(app: &mut App) -> String {
    let (mine, foes) = (units(app, true), units(app, false));
    let map = &app.world().resource::<MapResource>().map;
    let mut out = String::new();
    for y in 0..map.height as i32 {
        out.push_str(&format!("{y:>3} "));
        for x in 0..map.width as i32 {
            let at = GridPos::new(x, y);
            let here = mine.iter().filter(|u| u.at == at).count();
            let tile = map.get(at).expect("inside");
            out.push(match tile.terrain {
                _ if here > 0 => char::from_digit(here.min(9) as u32, 10).unwrap_or('9'),
                _ if foes.iter().any(|u| u.at == at) => 'x',
                _ if tile.is_dynamically_blocked() => '%',
                TerrainType::Grass => '.',
                TerrainType::Dirt => ',',
                TerrainType::Sand => ':',
                TerrainType::Forest => 'T',
                TerrainType::Water => '~',
                TerrainType::Shallows => '-',
                TerrainType::Rock => '#',
                TerrainType::Ramp => '/',
                TerrainType::Road => '=',
                TerrainType::TechRuins => 'R',
                _ => '_',
            });
        }
        out.push('\n');
    }
    out
}

/// Each and all: whose it is, what it is, where, and what it is doing.
fn roll_call(app: &mut App) -> String {
    let mut all = app.world_mut().query_filtered::<
        (
            &UnitType,
            &Owner,
            &Position,
            &Health,
            Option<&AttackTarget>,
            Option<&Path>,
            (Has<MoveTarget>, Has<AttackMoveTarget>, Has<DugIn>, Has<Downed>, Has<OutOfReach>),
        ),
        Without<Dead>,
    >();
    let mut out = String::new();
    for (unit, owner, pos, health, target, path, flags) in all.iter(app.world()) {
        let at = pos.world.to_grid();
        let end = path.and_then(|p| p.waypoints.back()).map(|t| format!(" to {},{}", t.x, t.y));
        let names = ["moves", "attack-moves", "dug in", "down", "walled off"];
        let (a, b, c, d, e) = flags;
        let does = names.iter().zip([a, b, c, d, e]).filter(|(_, on)| *on).map(|(n, _)| *n);
        out.push_str(&format!(
            "    {} {:?} {},{} {:.0} hp{}{} {}\n",
            owner.player_id,
            unit.kind,
            at.x,
            at.y,
            health.current.to_num::<f32>(),
            target
                .and_then(|t| Entity::try_from_bits(t.target.0))
                .and_then(|e| app.world().get::<Position>(e))
                .map(|p| p.world.to_grid())
                .map(|t| format!(" at {},{}", t.x, t.y))
                .unwrap_or_default(),
            end.unwrap_or_default(),
            does.collect::<Vec<_>>().join(", "),
        ));
    }
    out
}

/// Who goes, when half were told to: heroes, and every other one of the rest.
fn half(app: &mut App, mine: &[Unit]) -> Vec<EntityId> {
    let mut heroes = app.world_mut().query_filtered::<Entity, With<HeroIdentity>>();
    let heroes: Vec<EntityId> = heroes.iter(app.world()).map(EntityId::from_entity).collect();
    let (mut party, rest): (Vec<_>, Vec<_>) =
        mine.iter().map(|u| u.id).partition(|id| heroes.contains(id));
    party.extend(rest.into_iter().step_by(2));
    party
}

/// Where a hint speaks of listening: Kelpie goes to the nearest mark nobody
/// knows about, just near enough to hear, and the others go where somebody
/// really is, in as many parts as there are such places, at most three.
fn listen(app: &mut App, mine: &[Unit]) {
    let mut heroes = app.world_mut().query::<(Entity, &HeroIdentity)>();
    let kelpie = heroes.iter(app.world()).find(|(_, h)| h.hero_id == HeroId::Kelpie);
    let kelpie = kelpie.map(|(e, _)| EntityId::from_entity(e));
    let here = mine.iter().find(|u| Some(u.id) == kelpie).map(|u| u.at);
    let mut marks = app.world_mut().query_filtered::<
        (Entity, &WaveMember, &Position, Option<&Unproven>, Has<Proven>),
        Without<Dead>,
    >();
    let mut unknown: Vec<(GridPos, i32)> = Vec::new();
    let mut known: Vec<(String, EntityId, GridPos)> = Vec::new();
    for (e, wave, pos, unproven, proven) in marks.iter(app.world()) {
        let at = pos.world.to_grid();
        if let Some(Unproven(contact)) = unproven {
            unknown.push((at, contact.heard));
        } else if proven && !known.iter().any(|(w, ..)| *w == wave.wave_id) {
            known.push((wave.wave_id.clone(), EntityId::from_entity(e), at));
        }
    }
    let mut orders = Vec::new();
    if let (Some(id), Some(here)) = (kelpie, here)
        && let Some(&(mark, heard)) = unknown.iter().min_by_key(|(at, _)| apart(*at, here))
    {
        let map = &app.world().resource::<MapResource>().map;
        let reach = heard - 1;
        let ear = (-reach..=reach)
            .flat_map(|y| (-reach..=reach).map(move |x| (x, y)))
            .filter(|(x, y)| x * x + y * y <= reach * reach)
            .map(|(x, y)| GridPos::new(mark.x + x, mark.y + y))
            .filter(|at| map.is_passable(*at))
            .min_by_key(|at| (at.x - here.x).pow(2) + (at.y - here.y).pow(2));
        if let Some(target) = ear {
            orders.push(GameCommand::Move { unit_ids: vec![id], target });
        }
    }
    let rest: Vec<&Unit> = mine.iter().filter(|u| Some(u.id) != kelpie).collect();
    known.sort_by(|a, b| a.0.cmp(&b.0));
    let parts = known.len().min(3);
    let foes = units(app, false);
    for (part, (_, _, at)) in known.into_iter().take(3).enumerate() {
        let group: Vec<&&Unit> = rest.iter().skip(part).step_by(parts).collect();
        // Whoever stands before them comes first, whatever mark they were sent to.
        let before = foes
            .iter()
            .map(|f| (group.iter().map(|u| apart(u.at, f.at)).min().unwrap_or(i32::MAX), f.id))
            .min_by_key(|(far, id)| (*far, id.0))
            .filter(|(far, _)| *far <= 6);
        let unit_ids = group.iter().map(|u| u.id).collect();
        orders.push(match before {
            Some((_, target)) => GameCommand::Attack { unit_ids, target },
            None => GameCommand::Move { unit_ids, target: at },
        });
    }
    for command in orders {
        app.world_mut().resource_mut::<CommandQueue>().push_sourced(
            Some(0),
            CommandSource::PlayerInput,
            command,
        );
    }
}

/// So near a house (tiles) an enemy calls the fighters there.
const HOME_GUARD: i32 = 9;

/// The part of the goal line that is work: fetch, build, train. Returns the
/// fighters, who do the rest.
fn run_the_base(app: &mut App, mine: Vec<Unit>, log: bool, tick: u64) -> Vec<Unit> {
    let mut kinds = app.world_mut().query::<&UnitType>();
    let (workers, fighters): (Vec<Unit>, Vec<Unit>) = mine.into_iter().partition(|u| {
        kinds.get(app.world(), Entity::from_bits(u.id.0)).is_ok_and(|k| k.kind.is_worker())
    });
    let campaign = app.world().resource::<CampaignState>();
    let Some(mission) = campaign.current_mission.clone() else { return fighters };
    let step = mission.guide.get(campaign.guide_step).filter(|_| campaign.guide_shown);
    let step = step.map(|s| s.as_shown(campaign.guide_hint));
    let step = step.as_ref();
    let purse = app.world().resource::<PlayerResources>().players[0].clone();
    let mut asks = Vec::new();
    if let Some(step) = step {
        step.done.visit(&mut |c| asks.push(c));
    }
    let deposits: Vec<(Entity, GridPos, bool)> = app
        .world_mut()
        .query::<(Entity, &Position, &ResourceDeposit)>()
        .iter(app.world())
        .map(|(e, p, d)| (e, p.world.to_grid(), d.resource_type == ResourceType::Food))
        .collect();
    let houses: Vec<(Entity, BuildingKind, GridPos, bool)> = app
        .world_mut()
        .query_filtered::<(Entity, &Building, &Position, &Owner, Has<Producer>), Without<Dead>>()
        .iter(app.world())
        .filter(|(_, _, _, o, _)| o.player_id == 0)
        .map(|(e, b, p, _, trains)| (e, b.kind, p.world.to_grid(), trains))
        .collect();
    let order = |app: &mut App, command: GameCommand| {
        if log {
            println!("    {:>5.1}s {command:?}", tick as f32 / 10.0);
        }
        app.world_mut().resource_mut::<CommandQueue>().push_sourced(Some(0), CommandSource::PlayerInput, command);
    };
    let base = houses.first().map_or(GridPos::new(0, 0), |h| h.2);
    for ask in asks {
        match ask {
            TriggerCondition::Working(_) => {
                let at = step.and_then(|s| s.mark()).map_or(base, |m| match m {
                    GuideMark::Pos(at) => at,
                    _ => base,
                });
                if let Some((heap, ..)) = deposits.iter().filter(|d| d.2).min_by_key(|d| apart(d.1, at)) {
                    let unit_ids = workers.iter().map(|u| u.id).collect();
                    order(app, GameCommand::GatherResource { unit_ids, deposit: EntityId::from_entity(*heap) });
                }
                break;
            }
            TriggerCondition::Built { kind, near, radius, at_least, .. } => {
                let price = building_stats(*kind);
                let plans: Vec<(EntityId, GridPos)> = app
                    .world_mut()
                    .query::<(Entity, &BuildOrder)>()
                    .iter(app.world())
                    .map(|(e, plan)| (EntityId::from_entity(e), plan.position))
                    .collect();
                let there = |at: GridPos| near.is_none_or(|n| apart(n, at) <= *radius);
                let rises = houses.iter().filter(|h| h.1 == *kind && there(h.2)).count()
                    + plans.iter().filter(|p| there(p.1)).count();
                if workers.is_empty() {
                    // Nobody is left who could.
                    let home = houses.iter().find_map(|h| {
                        let worker = building_stats(h.1).can_produce.iter().find(|k| k.is_worker())?;
                        Some((h.0, *worker))
                    });
                    if let Some((home, unit_kind)) = home {
                        order(app, GameCommand::TrainUnit { building: EntityId::from_entity(home), unit_kind });
                    }
                    break;
                }
                if rises >= *at_least as usize
                    || purse.food < price.food_cost
                    || purse.gpu_cores < price.gpu_cost
                {
                    break;
                }
                let mark = step.and_then(|s| s.mark()).and_then(|m| match m {
                    GuideMark::Pos(at) => Some(at),
                    _ => None,
                });
                let wish = near.or(mark).unwrap_or(base);
                let map = &app.world().resource::<MapResource>().map;
                let taken = |at: GridPos| {
                    houses.iter().any(|h| apart(h.2, at) < 2)
                        || plans.iter().any(|p| apart(p.1, at) < 2)
                        || deposits.iter().any(|d| apart(d.1, at) < 2)
                };
                let site = (-6..=6)
                    .flat_map(|y| (-6..=6).map(move |x| GridPos::new(wish.x + x, wish.y + y)))
                    .filter(|at| map.is_passable(*at) && !taken(*at))
                    .min_by_key(|at| ((at.x - wish.x).pow(2) + (at.y - wish.y).pow(2), at.y, at.x));
                let builder = workers
                    .iter()
                    .filter(|u| !plans.iter().any(|p| p.0 == u.id))
                    .min_by_key(|u| apart(u.at, wish));
                if let (Some(position), Some(builder)) = (site, builder) {
                    let building_kind = *kind;
                    order(app, GameCommand::Build { builder: builder.id, building_kind, position });
                }
                break;
            }
            TriggerCondition::Has { kinds, .. } => {
                // One of each in turn, as far as the scrap goes.
                let turn = (tick / 30) as usize;
                let kind = kinds[turn % kinds.len()];
                let stats = base_stats(kind);
                let trainer = houses.iter().find(|h| h.3 && building_stats(h.1).can_produce.contains(&kind));
                if let Some((house, ..)) = trainer
                    && purse.food >= stats.food_cost
                    && purse.gpu_cores >= stats.gpu_cost
                {
                    order(app, GameCommand::TrainUnit { building: EntityId::from_entity(*house), unit_kind: kind });
                }
                break;
            }
            _ => {}
        }
    }
    // Told to hold a yard and then to walk out of it, they walk out when five are in.
    let yard = step.filter(|s| s.hint.contains("pull out")).and_then(|s| s.mark());
    if let Some(GuideMark::Pos(yard)) = yard {
        let inside = units(app, false).iter().filter(|f| apart(f.at, yard) <= 6).count();
        let unit_ids = fighters.iter().map(|u| u.id).collect();
        let command = match inside {
            0..5 => GameCommand::AttackMove { unit_ids, target: yard },
            _ => GameCommand::Move { unit_ids, target: base },
        };
        app.world_mut().resource_mut::<CommandQueue>().push_sourced(Some(0), CommandSource::PlayerInput, command);
        return Vec::new();
    }
    // Somebody is at the door. Whom the goal line points at comes first.
    let mut foes = units(app, false);
    if let Some(GuideMark::Wave(wave)) = step.and_then(|s| arrow(app, s)) {
        let mut members = app.world_mut().query::<&WaveMember>();
        let meant = |f: &Unit| {
            members.get(app.world(), Entity::from_bits(f.id.0)).is_ok_and(|m| m.wave_id == wave)
        };
        let (meant, others): (Vec<Unit>, Vec<Unit>) = foes.into_iter().partition(meant);
        foes = if meant.is_empty() { others } else { meant };
    }
    let here = middle(&fighters);
    let visitor = foes
        .iter()
        .filter(|f| houses.iter().any(|h| apart(h.2, f.at) <= HOME_GUARD))
        .min_by_key(|f| apart(f.at, here));
    if let Some(foe) = visitor {
        let unit_ids = fighters.iter().map(|u| u.id).collect();
        let command = match apart(foe.at, here) <= 6 {
            true => GameCommand::Attack { unit_ids, target: foe.id },
            false => GameCommand::AttackMove { unit_ids, target: foe.at },
        };
        app.world_mut().resource_mut::<CommandQueue>().push_sourced(Some(0), CommandSource::PlayerInput, command);
        return Vec::new();
    }
    fighters
}

/// Where the arrow of a step stands: at the first of its waves that lives, at
/// the house of that kind.
fn arrow(app: &mut App, step: &GuideStep) -> Option<GuideMark> {
    if let Some(GuideMark::House(kind)) = step.mark() {
        let mut houses = app.world_mut().query_filtered::<(&Building, &Position, &Owner), Without<Dead>>();
        let house = houses.iter(app.world()).find(|(b, _, o)| b.kind == kind && o.player_id == 0);
        return house.map(|(_, at, _)| GuideMark::Pos(at.world.to_grid()));
    }
    let mut members = app.world_mut().query_filtered::<&WaveMember, Without<Dead>>();
    let lives = |mark: &GuideMark| match mark {
        GuideMark::Wave(wave) => members.iter(app.world()).any(|m| m.wave_id == *wave),
        _ => true,
    };
    step.marks().into_iter().find(lives)
}

/// Does what the goal line of a mission says. `None`: it says nothing now.
fn follow_guide(app: &mut App, mine: &[Unit], pick: usize, plain: bool) -> Option<GridPos> {
    let mut ids: Vec<EntityId> = mine.iter().map(|u| u.id).collect();
    let order = |app: &mut App, source, command| {
        app.world_mut().resource_mut::<CommandQueue>().push_sourced(Some(0), source, command);
    };
    let click = CommandSource::PlayerInput;
    let fallen = app
        .world_mut()
        .query_filtered::<(&Position, &Owner, Option<&HeroIdentity>), (With<Downed>, Without<Dead>)>()
        .iter(app.world())
        .find(|(_, owner, _)| owner.player_id == 0)
        .map(|(p, _, hero)| (p.world.to_grid(), hero.is_none_or(|h| h.mission_critical)));
    // Nobody turns his back on a fight for somebody the mission does not hang on.
    let fights = units(app, false).iter().any(|f| mine.iter().any(|u| apart(u.at, f.at) <= 5));
    if let Some((target, _)) = fallen.filter(|(_, critical)| *critical || !fights) {
        // First who stands over them, then a hand up.
        let over = units(app, false).into_iter().filter(|f| apart(f.at, target) <= 5);
        let command = match over.min_by_key(|f| apart(f.at, target)) {
            Some(foe) => GameCommand::Attack { unit_ids: ids, target: foe.id },
            None => GameCommand::Move { unit_ids: ids, target },
        };
        order(app, click, command);
        return Some(target);
    }
    let campaign = app.world().resource::<CampaignState>();
    let mission = campaign.current_mission.clone()?;
    let step = mission.guide.get(campaign.guide_step).filter(|_| campaign.guide_shown)?;
    let step = &step.as_shown(campaign.guide_hint);
    let other = campaign.guide_hint.and_then(|i| step.hints.get(i));
    let said = other.map_or(&step.hint, |h| &h.hint).clone();
    let mut asks = Vec::new();
    step.done.visit(&mut |c| asks.push(c));
    // That is for the workers.
    let work = |c: &&TriggerCondition| {
        use TriggerCondition::*;
        matches!(c, Working(_) | Built { .. } | Has { .. })
    };
    let breaks = asks.iter().any(|c| matches!(c, TriggerCondition::BuildingAt(_)));
    if mine.is_empty() || !breaks && asks.iter().any(|c| work(&c)) {
        return Some(middle(mine));
    }
    if asks.iter().any(|c| matches!(c, TriggerCondition::Selected(_))) {
        order(app, click, GameCommand::Select { unit_ids: ids.clone() });
    }
    let here = middle(mine);
    let hint = said.to_lowercase();
    let runs = hint.contains("do not stop") || hint.contains("trees");
    // Who was told to stand somewhere stands there and clicks no more.
    let there = match step.mark() {
        Some(GuideMark::Pos(at)) if apart(at, here) <= 3 => Some(at),
        _ => None,
    };
    if hint.contains("listen") {
        listen(app, mine);
        return Some(here);
    }
    // Nobody is near, and they heal.
    if hint.contains("heals") && there.is_some() {
        return there;
    }
    // Kelpie coughs one up where the line says so.
    if step.text.contains("hairball on") && let Some(GuideMark::Pos(at)) = step.mark() {
        let mut heroes = app.world_mut().query::<(Entity, &HeroIdentity, &AbilitySlots)>();
        let kelpie = heroes.iter(app.world()).find(|(_, h, _)| h.hero_id == HeroId::Kelpie);
        let slot = kelpie.and_then(|(e, _, slots)| {
            Some((e, slots.slots.iter().position(|s| s.id == AbilityId::Hairball)? as u8))
        });
        if let Some((kelpie, slot)) = slot {
            let target = AbilityTarget::Position(at);
            order(app, click, GameCommand::ActivateAbility { unit_id: EntityId::from_entity(kelpie), slot, target });
        }
        return Some(at);
    }
    if there.is_some() && (hint.contains("stand still") || hint.contains("let them come")) {
        // Who is still on land is called into the water.
        if let Some(target) = there.filter(|_| hint.contains("deep water")) {
            let away: Vec<EntityId> = mine.iter().filter(|u| apart(u.at, target) > 5).map(|u| u.id).collect();
            if !away.is_empty() {
                order(app, click, GameCommand::Move { unit_ids: away, target });
            }
        }
        return there;
    }
    // One who is no hero stands at each wheel, and waits there for the moment.
    if hint.contains("each wheel") {
        let wheels: Vec<GridPos> = app
            .world_mut()
            .query::<(&Lever, &Position)>()
            .iter(app.world())
            .map(|(_, p)| p.world.to_grid())
            .collect();
        let mut heroes = app.world_mut().query_filtered::<Entity, With<HeroIdentity>>();
        let heroes: Vec<EntityId> = heroes.iter(app.world()).map(EntityId::from_entity).collect();
        for at in wheels {
            let free = mine.iter().filter(|u| ids.contains(&u.id) && !heroes.contains(&u.id));
            if let Some(id) = free.min_by_key(|u| (apart(u.at, at), u.id.0)).map(|u| u.id) {
                ids.retain(|i| *i != id);
                order(app, click, GameCommand::Move { unit_ids: vec![id], target: at });
            }
        }
    }
    // Only those who spit from afar go up there.
    if (hint.contains("double-click a hisser") || hint.starts_with("hissers to")) && let Some(GuideMark::Pos(target)) = step.mark() {
        let mut kinds = app.world_mut().query::<(Entity, &UnitType)>();
        let hissers = kinds.iter(app.world()).filter(|(_, u)| u.kind == UnitKind::Hisser);
        let hissers: Vec<EntityId> = hissers.map(|(e, _)| EntityId::from_entity(e)).collect();
        let away = mine.iter().filter(|u| hissers.contains(&u.id) && apart(u.at, target) > 1);
        let unit_ids: Vec<EntityId> = away.map(|u| u.id).collect();
        if !unit_ids.is_empty() {
            order(app, click, GameCommand::Move { unit_ids, target });
        }
        return Some(target);
    }
    // One goes to the wheel, or Kelpie alone somewhere, and the others stay.
    let sent = match step.mark() {
        Some(GuideMark::Pos(at)) if hint.contains("right-click the wheel") && step.text.contains("verybody") => {
            order(app, click, GameCommand::Move { unit_ids: ids, target: at });
            return Some(at);
        }
        Some(GuideMark::Pos(at)) if hint.contains("right-click the wheel") => {
            mine.iter().min_by_key(|u| (apart(u.at, at), u.id.0)).map(|u| (u.id, at))
        }
        Some(GuideMark::Pos(at)) if hint.contains("click kelpie, right-click") && !runs => {
            let mut heroes = app.world_mut().query::<(Entity, &HeroIdentity)>();
            let kelpie = heroes.iter(app.world()).find(|(_, h)| h.hero_id == HeroId::Kelpie);
            kelpie.map(|(e, _)| (EntityId::from_entity(e), at))
        }
        _ => None,
    };
    if let Some((id, target)) = sent {
        order(app, click, GameCommand::Move { unit_ids: vec![id], target });
        return Some(target);
    }
    let near = units(app, false).into_iter().filter(|f| mine.iter().any(|u| apart(u.at, f.at) <= 5));
    // Told to take the Cragbacks for something, one leaves the others where they are.
    let guns = hint.contains("cragback");
    // Behind a wall is not near.
    let foe = near.min_by_key(|f| apart(f.at, here)).filter(|foe| {
        let map = &app.world().resource::<MapResource>().map;
        let first = mine.iter().min_by_key(|u| apart(u.at, foe.at)).map_or(here, |u| u.at);
        let way = pathfinding::find_path(map, first, foe.at, FactionId::for_player(0));
        way.is_some_and(|w| w.len() <= 14) && !runs && !guns && !hint.contains("the gate")
    });
    if let Some(foe) = foe.filter(|_| !plain) {
        order(app, click, GameCommand::Attack { unit_ids: ids, target: foe.id });
        return Some(foe.at);
    }
    let wave = match arrow(app, step).or(step.mark.clone())? {
        GuideMark::Pos(target) => {
            let mut buildings =
                app.world_mut().query_filtered::<(Entity, &Position, &Owner), (With<Building>, Without<Dead>)>();
            let theirs = buildings
                .iter(app.world())
                .find(|(_, p, o)| o.player_id != 0 && p.world.to_grid() == target)
                .map(|(e, ..)| EntityId::from_entity(e));
            if let Some(target_id) = theirs.filter(|_| hint.contains("right-click the") || hint.contains("right-click it")) {
                let mut kinds = app.world_mut().query::<(Entity, &UnitType)>();
                let far: Vec<EntityId> = kinds
                    .iter(app.world())
                    .filter(|(_, u)| u.kind == UnitKind::Cragback)
                    .map(|(e, _)| EntityId::from_entity(e))
                    .collect();
                let guns = guns && ids.iter().any(|id| far.contains(id));
                let unit_ids = ids.into_iter().filter(|id| !guns || far.contains(id)).collect();
                order(app, click, GameCommand::Attack { unit_ids, target: target_id });
                return Some(target);
            }
            let ids: Vec<EntityId> = mine.iter().map(|u| u.id).collect();
            // "... then Ironjaw to the pillar": he goes exactly there.
            if hint.contains("ironjaw to") {
                let mut heroes = app.world_mut().query::<(Entity, &HeroIdentity)>();
                let him = heroes.iter(app.world()).find(|(_, h)| h.hero_id == HeroId::Ironjaw);
                if let Some(him) = him.map(|(e, _)| EntityId::from_entity(e)) {
                    order(app, click, GameCommand::Move { unit_ids: vec![him], target });
                }
            }
            let words = asks.iter().any(|c| matches!(c, TriggerCondition::OrderedInWords));
            if words {
                let command = GameCommand::AttackMove { unit_ids: ids, target };
                order(app, CommandSource::VoiceCommand, command);
            } else {
                // Who is there already is left alone. A few stand nearer to it than many.
                let room = (mine.len() as i32 / 2).min(4);
                let away = mine.iter().filter(|u| apart(u.at, target) > room).map(|u| u.id).collect();
                order(app, click, GameCommand::Move { unit_ids: away, target });
            }
            return Some(target);
        }
        GuideMark::Wave(wave) => wave,
        GuideMark::House(_) => return None,
        // No arrow, but several places to choose from.
        GuideMark::Nowhere => {
            let places: Vec<GridPos> = asks
                .iter()
                .filter_map(|c| match c {
                    TriggerCondition::UnitsAt { player: 0, position, .. } => Some(*position),
                    _ => None,
                })
                .collect();
            // A step that names none: one of those the mission has names for.
            let places = if places.is_empty() { mission.places.iter().map(|p| p.at).collect() } else { places };
            let target = *places.get(pick.min(places.len().max(1) - 1))?;
            // The door before it first, while it is shut.
            let map = &app.world().resource::<MapResource>().map;
            let shut = pathfinding::find_path(map, here, target, FactionId::for_player(0)).is_none();
            let mut doors = app.world_mut().query_filtered::<(Entity, &Position), (With<Bars>, Without<Dead>)>();
            let door = doors
                .iter(app.world())
                .map(|(e, p)| (p.world.to_grid(), EntityId::from_entity(e)))
                .map(|(at, id)| (apart(at, target) + apart(at, here) / 4, id))
                .min_by_key(|(far, id)| (*far, id.0));
            if let Some((_, door)) = door.filter(|_| shut) {
                order(app, click, GameCommand::Attack { unit_ids: ids, target: door });
                return Some(target);
            }
            order(app, click, GameCommand::AttackMove { unit_ids: ids, target });
            return Some(target);
        }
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

/// The clicks of this look hit the ground beside the enemy.
fn miss(app: &mut App) {
    let mut orders = std::mem::take(&mut app.world_mut().resource_mut::<CommandQueue>().commands);
    for order in &mut orders {
        if let GameCommand::Attack { unit_ids, target } = &order.command
            && let Some(at) = Entity::try_from_bits(target.0).and_then(|e| app.world().get::<Position>(e))
        {
            let target = at.world.to_grid();
            order.command = GameCommand::Move { unit_ids: unit_ids.clone(), target };
        }
    }
    app.world_mut().resource_mut::<CommandQueue>().commands = orders;
}

/// Answers a question of the mission's, as a click on the button does.
fn answer(app: &mut App, pick: usize, log: bool, tick: u64) {
    let mut campaign = app.world_mut().resource_mut::<CampaignState>();
    for asked in campaign.questions.clone() {
        let n = pick.min(asked.options.len() - 1);
        // Who walked up to something has made up their mind, but nobody blows up their own.
        let goes = |o: &ChoiceOption| asked.options[n].id == "wait" && o.id != "wait" && !o.label.contains("Ours go up");
        let n = asked.options.iter().position(goes).unwrap_or(n);
        if log {
            println!("    {:>5.1}s {}: {}", tick as f32 / 10.0, asked.id, asked.options[n].label);
        }
        campaign.answer(&asked.id, n);
    }
}

/// So long the goal line may say nothing, in ticks.
const NOTHING_TO_DO: u64 = 50;

/// What a player would hear.
#[derive(Default)]
struct Ears {
    number: u64,
    lines: usize,
    words: usize,
    /// Lines that came while somebody fought, and ticks in which one stood there.
    in_a_fight: usize,
    stood: u64,
    stood_in_a_fight: u64,
    fought: u64,
    /// Since when the goal line says nothing.
    empty: Option<u64>,
}

impl Ears {
    fn listen(&mut self, app: &App, tick: u64, print: bool) {
        let air = app.world().resource::<Air>();
        self.fought += u64::from(air.fighting());
        let campaign = app.world().resource::<CampaignState>();
        let says = campaign.guide_shown || campaign.won_at.is_some();
        match self.empty {
            None if !says => self.empty = Some(tick),
            Some(since) if says => {
                if tick - since > NOTHING_TO_DO && print {
                    println!("    {:>5.1}s   goal line empty for {} s", since as f32 / 10.0, (tick - since) / 10);
                }
                self.empty = None;
            }
            _ => {}
        }
        let Some(line) = air.line() else { return };
        self.stood += 1;
        self.stood_in_a_fight += u64::from(air.fighting());
        if air.number != self.number {
            self.number = air.number;
            self.lines += 1;
            self.words += line.text.split_whitespace().count();
            self.in_a_fight += usize::from(air.fighting());
            if print {
                let fight = if air.fighting() { "!" } else { " " };
                println!("    {:>5.1}s {fight} {}: {}", tick as f32 / 10.0, line.speaker, line.text);
            }
        }
    }

    fn sum(&self, app: &App, tick: u64) -> String {
        let minutes = tick as f32 / 600.0;
        let missed = app.world().resource::<Air>().log.iter().filter(|s| !s.heard).count();
        let share = |a: u64, b: u64| if b == 0 { 0 } else { 100 * a / b };
        format!(
            "{:>2} lines ({:.1} a minute, {:.0} words), {} in a fight, {missed} left out; one stood there {}% of the time, {}% of the fights",
            self.lines, self.lines as f32 / minutes, self.words as f32 / minutes, self.in_a_fight,
            share(self.stood, tick), share(self.stood_in_a_fight, self.fought),
        )
    }
}

fn play(
    id: &str,
    log: bool,
    pick: usize,
    split: bool,
    seconds: Option<u64>,
    look_up: u64,
    left: &[String],
    clumsy: bool,
    plain: bool,
    mute: bool,
    talk: Option<Chatter>,
) -> Result<String, String> {
    let text = std::fs::read_to_string(format!("{}/{id}.ron", campaign_dir())).map_err(|e| e.to_string())?;
    let mission: MissionDefinition = ron::from_str(&text).map_err(|e| e.to_string())?;
    if talk.is_some() {
        mission.validate().map_err(|e| e.join("\n"))?;
        mission.talk_in_the_way().iter().for_each(|wrong| println!("{id}: {wrong}"));
    }
    let goals = mission.objectives.clone();
    let guided = !mission.guide.is_empty();
    let critical = mission.player_setup.heroes.iter().filter(|h| h.mission_critical).count();
    let mut app = headless_sim_app(mission_map(&mission.map), 1);
    for purse in app.world_mut().resource_mut::<PlayerResources>().players.iter_mut() {
        purse.food = mission.player_setup.starting_food;
        purse.gpu_cores = mission.player_setup.starting_gpu;
    }
    let base = !mission.deposits.is_empty();
    app.world_mut().resource_mut::<CampaignState>().load_mission(mission);
    for flag in left {
        let mut campaign = app.world_mut().resource_mut::<CampaignState>();
        if let Some((counter, n)) = flag.split_once(':') {
            campaign.persistent.set_counter(counter, n.parse().unwrap_or(1));
        } else {
            campaign.persistent.set_flag(flag.clone());
        }
    }
    app.world_mut().run_system_once(mission_setup_system).map_err(|e| e.to_string())?;
    // The client does this when it loads a mission.
    let armed = app.world_mut().run_system_once(
        |campaign: Res<CampaignState>,
         mut restrictions: ResMut<ControlRestrictions>,
         mut state: ResMut<MutatorState>,
         mut fog: ResMut<FogState>| {
            if let Some(mission) = &campaign.current_mission {
                mutator_init(&campaign, mission, &mut restrictions, &mut state, &mut fog);
            }
        },
    );
    armed.map_err(|e| e.to_string())?;
    app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
    app.insert_resource(talk.unwrap_or_default());
    let mut ears = Ears::default();

    step(&mut app);
    let start = units(&mut app, true).len();
    let mut hero_low: f32 = f32::MAX;
    let mut idle_since = 0;
    let mut longest_idle = 0;
    let mut party: Option<Vec<EntityId>> = None;
    let mut posted: Vec<(usize, EntityId)> = Vec::new();
    let mut gathered = None;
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
        let gathers = app.world().resource::<Marches>().gathering(0).next().map(|g| (g.middle, g.there, g.of));
        if log && gathers.is_some() != gathered.is_some() {
            let what = if gathers.is_some() { "they gather at" } else { "they go in from" };
            if let Some((at, there, of)) = gathers.or(gathered) {
                println!("    {:>5.1}s {what} {},{}: {there} of {of}", tick as f32 / 10.0, at.x, at.y);
            }
        }
        gathered = gathers;
        if !mute {
            answer(&mut app, pick, log, tick);
        }
        ears.listen(&app, tick, talk.is_some());
        if tick % look_up != 0 {
            continue;
        }
        if seconds.is_some_and(|s| tick % (s * 10) == 0) {
            println!("{}s\n{}{}", tick / 10, draw(&mut app), roll_call(&mut app));
        }
        let mut mine = units(&mut app, true);
        if guided {
            let campaign = app.world().resource::<CampaignState>();
            let hint = campaign.current_mission.as_ref().and_then(|m| m.guide.get(campaign.guide_step));
            let hint = hint.map(|s| s.as_shown(campaign.guide_hint).hint.to_lowercase()).unwrap_or_default();
            if hint.contains("half") && split && party.is_none() {
                party = Some(half(&mut app, &mine));
            } else if hint.contains("everybody") {
                party = None;
            }
            // Whoever lies there needs everybody.
            let down = app.world_mut().query_filtered::<(), With<Downed>>().iter(app.world()).next().is_some();
            if !down && hint.starts_with("click kelpie") && !hint.contains("listen") {
                let mut heroes = app.world_mut().query::<(Entity, &HeroIdentity)>();
                let kelpie = heroes.iter(app.world()).find(|(_, h)| h.hero_id == HeroId::Kelpie);
                let kelpie = kelpie.map(|(e, _)| EntityId::from_entity(e));
                mine.retain(|u| Some(u.id) == kelpie);
            }
            if let Some(party) = &party {
                mine.retain(|u| party.contains(&u.id));
            }
            let step = app.world().resource::<CampaignState>().guide_step;
            let few = match () {
                _ if !split => 0,
                _ if hint.contains("one bird") => 1,
                _ if hint.contains("pick three") => 3,
                _ => 0,
            };
            if few > 0 {
                if !posted.iter().any(|(at, _)| *at == step) {
                    // No hero is left behind.
                    let mut heroes = app.world_mut().query_filtered::<Entity, With<HeroIdentity>>();
                    let heroes: Vec<EntityId> = heroes.iter(app.world()).map(EntityId::from_entity).collect();
                    let free = mine.iter().rev().filter(|u| {
                        !heroes.contains(&u.id) && !posted.iter().any(|(_, id)| *id == u.id)
                    });
                    let free: Vec<EntityId> = free.take(few).map(|u| u.id).collect();
                    posted.extend(free.into_iter().map(|id| (step, id)));
                }
                mine.retain(|u| posted.iter().any(|(at, id)| *at == step && *id == u.id));
            } else if hint.contains("everybody") {
                posted.clear();
            } else if hint.contains("the others") {
                mine.retain(|u| !posted.iter().any(|(_, id)| *id == u.id));
            }
            if base {
                mine = run_the_base(&mut app, mine, log, tick);
            }
            let did = follow_guide(&mut app, &mine, pick, plain);
            if clumsy && (tick / look_up).is_multiple_of(3) {
                miss(&mut app);
            }
            match did {
                Some(_) => {
                    longest_idle = longest_idle.max(tick - idle_since);
                    idle_since = tick;
                }
                None => longest_idle = longest_idle.max(tick - idle_since),
            }
            if log && tick % (look_up * 2) == 0 {
                let health: f32 = mine.iter().map(|u| u.hp).sum();
                let foes = units(&mut app, false);
                let step = app.world().resource::<CampaignState>().guide_step;
                let purse = &app.world().resource::<PlayerResources>().players[0];
                let scrap = if base { format!("  scrap {} gpu {}", purse.food, purse.gpu_cores) } else { String::new() };
                println!(
                    "    {:>4}s step {step}  mine {} ({health:.0} hp)  foes {} ({:.0} hp, the strongest {:.0}){scrap}",
                    tick / 10,
                    mine.len(),
                    foes.len(),
                    foes.iter().map(|u| u.hp).sum::<f32>(),
                    foes.iter().map(|u| u.hp).fold(0.0, f32::max),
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
    if talk.is_some() {
        return Ok(ears.sum(&app, tick));
    }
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
    let seconds = flags.iter().find_map(|f| f.strip_prefix("--map=")?.parse().ok());
    let split = flags.iter().any(|f| f == "--split");
    let clumsy = flags.iter().any(|f| f == "--clumsy");
    let again: Option<u32> = flags.iter().find_map(|f| match f.strip_prefix("--again")? {
        "" => Some(1),
        n => n.strip_prefix('=')?.parse().ok(),
    });
    let plain = flags.iter().any(|f| f == "--plain");
    let mute = flags.iter().any(|f| f == "--mute");
    let chatter = match flags.iter().find_map(|f| f.strip_prefix("--chatter=")) {
        Some("all") => Chatter::All,
        Some("none") => Chatter::None,
        _ => Chatter::Some,
    };
    let talk = flags.iter().any(|f| f == "--talk").then_some(chatter);
    let left: Vec<String> = flags.iter().filter_map(|f| Some(f.strip_prefix("--flag=")?.to_string())).collect();
    let pick = flags.iter().find_map(|f| f.strip_prefix("--pick=")?.parse().ok()).unwrap_or(0);
    if ids.is_empty() {
        ids = std::fs::read_dir(campaign_dir())
            .expect("campaign directory")
            .flatten()
            .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".ron")?.to_string()))
            .filter(|id| (id.starts_with("act") && id != "act5_m5_epilogue") || id == "prologue")
            .collect();
        ids.sort();
    }
    let one = flags.iter().find_map(|f| f.strip_prefix("--look=")?.parse().ok());
    let one: &[u64] = &[one.unwrap_or(30)];
    let look_ups: &[u64] = match () {
        _ if flags.iter().any(|f| f == "--tries") => &[20, 25, 30, 35, 45, 60],
        _ if flags.iter().any(|f| f == "--slow") => &[80, 90, 100, 120, 135, 150],
        _ => one,
    };
    // Missions do not share anything: one thread each.
    let runs: Vec<_> = ids
        .into_iter()
        .flat_map(|id| look_ups.iter().map(move |look_up| (id.clone(), *look_up)))
        .map(|(id, look_up)| {
            let mut left = left.clone();
            if let Some(times) = again {
                left.push(format!("{id}.failures:{times}"));
            }
            std::thread::spawn(move || {
                let line = play(&id, log, pick, split, seconds, look_up, &left, clumsy, plain, mute, talk);
                (id, line.unwrap_or_else(|e| format!("cannot play: {e}")))
            })
        })
        .collect();
    for run in runs {
        let (id, line) = run.join().expect("mission thread");
        println!("{id:<28} {line}");
    }
}
