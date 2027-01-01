//! The thief who flits from perch to perch, and the glitter she leaves.

use bevy::prelude::*;

use cc_core::commands::GameCommand;
use cc_core::components::{
    Dead, Downed, GridCell, HeroIdentity, HoldPosition, MoveTarget, MovementSpeed, Owner, Position,
    StatModifiers, UnitKind, UnitType, WaveMember,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::hero::HeroId;
use cc_core::math::Fixed;
use cc_core::mission::TriggerAction;

use crate::resources::CommandQueue;

use super::birds::{Flies, fly};
use super::instincts::{DugIn, square};
use super::state::CampaignState;

/// So near (tiles) somebody may come before she is off, and so near somebody
/// must stand to a perch for it to be taken.
const SPOOK: i32 = 4;
/// Ticks she sits before she looks around again.
const REST: u32 = 12;
const THIEF_SPEED: f32 = 0.5;
/// Glitter goes off under who comes this near (tiles), over this many, for so
/// many ticks.
const STEPPED_ON: f32 = 1.2;
const BURST: f32 = 2.5;
const DAZED_TICKS: u32 = 40;
/// A magpie has it before anybody steps on it.
const SNATCH: f32 = 3.0;
/// Jinx drops some of her own when enemies are this near (tiles), every so
/// many ticks.
const PURSUED: i32 = 8;
const PURSE_TICKS: u32 = 90;

/// Sits on one of its perches and flies to another (`WaveAiBehavior::Flit`).
#[derive(Component)]
pub struct Flighty {
    perches: Vec<GridPos>,
    rest: u32,
}

/// A glitter bomb for the enemies of player `by`.
#[derive(Component)]
pub struct Glitter {
    pub by: u8,
}

/// Sees nothing but glitter for a while: stands still and hits nobody.
#[derive(Component)]
pub struct Dazed {
    pub ticks: u32,
}

/// Ticks until Jinx has glitter at hand again.
#[derive(Component, Default)]
pub struct Purse(u32);

/// Message: a glitter bomb went off, or a magpie has it.
#[derive(Message)]
pub struct GlitterGone {
    pub at: WorldPos,
    pub burst: bool,
}

pub fn perch(commands: &mut Commands, unit: Entity, perches: Vec<GridPos>) {
    commands.entity(unit).insert((
        Flighty { perches, rest: 0 },
        Flies,
        HoldPosition,
        MovementSpeed { speed: Fixed::from_num(THIEF_SPEED) },
        StatModifiers { invulnerable: true, cannot_attack: true, ..default() },
    ));
}

fn drop_glitter(commands: &mut Commands, at: GridPos, by: u8) {
    commands.spawn((Glitter { by }, Position { world: WorldPos::from_grid(at) }, GridCell { pos: at }));
}

fn daze(commands: &mut Commands, unit: Entity, ticks: u32) {
    commands.entity(unit).insert((
        Dazed { ticks },
        StatModifiers { immobilized: true, cannot_attack: true, ..default() },
    ));
}

/// Lays the mission's glitter out once, and carries out what triggers say about
/// perches, glitter and dazed waves.
pub fn stage_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut laid_out: Local<u64>,
    old: Query<Entity, With<Glitter>>,
    mut members: Query<(Entity, &WaveMember, Option<&mut Flighty>), Without<Dead>>,
) {
    if *laid_out != campaign.mission_generation {
        *laid_out = campaign.mission_generation;
        for glitter in old.iter() {
            commands.entity(glitter).despawn();
        }
        for at in campaign.current_mission.iter().flat_map(|m| &m.glitter) {
            drop_glitter(&mut commands, *at, 1);
        }
    }
    let mine = |order: &TriggerAction| {
        !matches!(
            order,
            TriggerAction::GrowWave { .. } | TriggerAction::GrowHero { .. } | TriggerAction::Load { .. }
        )
    };
    if !campaign.stage_orders.iter().any(mine) {
        return;
    }
    let (orders, rest) = std::mem::take(&mut campaign.stage_orders).into_iter().partition::<Vec<_>, _>(mine);
    campaign.stage_orders = rest;
    for order in orders {
        match order {
            TriggerAction::Glitter(tiles) => {
                tiles.into_iter().for_each(|at| drop_glitter(&mut commands, at, 1));
            }
            TriggerAction::DazeWave { wave, ticks } => {
                for (unit, ..) in members.iter().filter(|(_, m, _)| m.wave_id == wave) {
                    daze(&mut commands, unit, ticks);
                }
            }
            TriggerAction::Perches { wave, at } => {
                campaign.flags.remove(&format!("caught.{wave}"));
                for (unit, _, flighty) in members.iter_mut().filter(|(_, m, _)| m.wave_id == wave) {
                    let (Some(mut flighty), Some(first)) = (flighty, at.first()) else { continue };
                    fly(&mut commands, unit, *first);
                    *flighty = Flighty { perches: at.clone(), rest: REST };
                }
            }
            _ => {}
        }
    }
}

/// Somebody came near: off to the perch that is farthest from all of them. One
/// that somebody stands at is none. Without any left she gives up.
#[allow(clippy::type_complexity)]
pub fn flit_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut thieves: Query<
        (Entity, &Position, &WaveMember, &Owner, &mut Flighty),
        (Without<MoveTarget>, Without<Dead>),
    >,
    others: Query<(&Position, &Owner), (With<UnitType>, Without<Flighty>, Without<Dead>, Without<Downed>)>,
) {
    for (unit, pos, wave, owner, mut flighty) in thieves.iter_mut() {
        let caught = format!("caught.{}", wave.wave_id);
        if campaign.flags.contains(&caught) {
            continue;
        }
        if flighty.rest > 0 {
            flighty.rest -= 1;
            continue;
        }
        let nearest = |at: WorldPos| {
            let others = others.iter().filter(|(_, o)| o.player_id != owner.player_id);
            others.map(|(p, _)| p.world.distance_squared(at)).min()
        };
        if nearest(pos.world).is_none_or(|d| d > square(SPOOK)) {
            continue;
        }
        let here = pos.world.to_grid();
        let free = flighty.perches.iter().filter(|p| **p != here).filter_map(|p| {
            let d = nearest(WorldPos::from_grid(*p))?;
            (d > square(SPOOK)).then_some((d, *p))
        });
        match free.max_by_key(|(d, _)| *d) {
            Some((_, next)) => {
                drop_glitter(&mut commands, here, owner.player_id);
                fly(&mut commands, unit, next);
                flighty.rest = REST;
                *campaign.counters.entry(format!("{}.hops", wave.wave_id)).or_insert(0) += 1;
            }
            None => {
                campaign.flags.insert(caught);
            }
        }
    }
}

/// Glitter waits for the other side: a magpie picks it up, everybody else is
/// dazed by it.
#[allow(clippy::type_complexity)]
pub fn glitter_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut gone: MessageWriter<GlitterGone>,
    glitter: Query<(Entity, &Position, &Glitter)>,
    others: Query<
        (Entity, &Position, &Owner, &UnitType, Option<&HeroIdentity>, Has<Dazed>),
        (Without<Flighty>, Without<Dead>, Without<Downed>),
    >,
) {
    let within = |tiles: f32| Fixed::from_num(tiles * tiles);
    for (bomb, at, Glitter { by }) in glitter.iter() {
        let near: Vec<_> = others
            .iter()
            .filter(|(_, _, owner, ..)| owner.player_id != *by)
            .map(|(unit, pos, _, kind, hero, dazed)| {
                let jinx = hero.is_some_and(|h| h.hero_id == HeroId::Jinx);
                let magpie = jinx || matches!(kind.kind, UnitKind::Magpike | UnitKind::Magpyre);
                (unit, pos.world.distance_squared(at.world), magpie && !dazed)
            })
            .filter(|(_, d, _)| *d <= within(SNATCH))
            .collect();
        let burst = if near.iter().any(|(_, _, magpie)| *magpie) {
            false
        } else if near.iter().any(|(_, d, _)| *d <= within(STEPPED_ON)) {
            near.iter().filter(|(_, d, _)| *d <= within(BURST)).for_each(|(unit, ..)| {
                daze(&mut commands, *unit, DAZED_TICKS);
            });
            true
        } else {
            continue;
        };
        if *by != 0 {
            let what = if burst { "glitter.sprung" } else { "glitter.taken" };
            *campaign.counters.entry(what.into()).or_insert(0) += 1;
        }
        gone.write(GlitterGone { at: at.world, burst });
        commands.entity(bomb).despawn();
    }
}

/// The player's Jinx leaves glitter for who is after her.
pub fn jinx_scatters_system(
    mut commands: Commands,
    mut jinx: Query<
        (Entity, &HeroIdentity, &Position, &Owner, Option<&mut Purse>),
        (With<MoveTarget>, Without<Dead>, Without<Downed>),
    >,
    others: Query<(&Position, &Owner), (With<UnitType>, Without<Dead>, Without<Downed>)>,
) {
    for (unit, hero, pos, owner, purse) in jinx.iter_mut() {
        if hero.hero_id != HeroId::Jinx || owner.player_id != 0 {
            continue;
        }
        let Some(mut purse) = purse else {
            commands.entity(unit).insert(Purse::default());
            continue;
        };
        purse.0 = purse.0.saturating_sub(1);
        let pursued = || {
            others.iter().any(|(p, o)| {
                o.player_id != owner.player_id && p.world.distance_squared(pos.world) <= square(PURSUED)
            })
        };
        if purse.0 == 0 && pursued() {
            purse.0 = PURSE_TICKS;
            drop_glitter(&mut commands, pos.world.to_grid(), owner.player_id);
        }
    }
}

pub fn dazed_system(mut commands: Commands, mut dazed: Query<(Entity, &mut Dazed), Without<Downed>>) {
    for (unit, mut dazed) in dazed.iter_mut() {
        dazed.ticks = dazed.ticks.saturating_sub(1);
        if dazed.ticks == 0 {
            commands.entity(unit).remove::<(Dazed, StatModifiers, DugIn)>();
        }
    }
}

/// Nobody can hit the thief. An order to attack her sends them where she sits.
pub fn chase_orders_system(mut queue: ResMut<CommandQueue>, thieves: Query<&Position, With<Flighty>>) {
    if thieves.is_empty() {
        return;
    }
    for order in queue.commands.iter_mut() {
        if let GameCommand::Attack { unit_ids, target } = &order.command
            && let Some(at) = Entity::try_from_bits(target.0).and_then(|e| thieves.get(e).ok())
        {
            order.command =
                GameCommand::Move { unit_ids: unit_ids.clone(), target: at.world.to_grid() };
        }
    }
}
