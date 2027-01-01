//! What somebody of the player's is sent to, to do something there: wheels
//! (`BuildingSpawn::lever`) and stations (`MissionDefinition::stations`).

use bevy::prelude::*;

use cc_core::commands::GameCommand;
use cc_core::components::{Backdrop, Dead, Downed, MoveTarget, Owner, Position, UnitType};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::math::Fixed;
use cc_core::mission::{LeverSpawn, MissionDefinition, Station, TriggerCondition};

use crate::resources::CommandQueue;

use super::state::CampaignState;
use super::triggers::{Facts, holds};

/// So near to a wheel (tiles) an order means it, and somebody can work it.
const ARM: i32 = 1;
/// A station is a picture that stands higher than its tile, and is clicked
/// there.
const STATION_ARM: i32 = 2;
/// An enemy this near keeps hands off a wheel, in tiles times themselves.
const IN_THE_WAY: f32 = 2.5;
/// Who stands at a station this long (ticks) without an order has come for it.
pub const PATIENCE: u32 = 80;
/// Until the same station asks again, in ticks.
const STATION_REST: u32 = 5;

/// What a wheel does right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Turning {
    #[default]
    Still,
    /// Somebody has their paws on it and waits for the right moment.
    Ready,
    Turns,
    /// Somebody would turn it, but enemies stand there.
    Hindered,
}

#[derive(Component, Debug, Clone)]
pub struct Lever {
    pub name: String,
    pub rest: u32,
    /// Ticks until it can be worked again.
    pub wait: u32,
    /// Ticks of work it takes, and how many are done.
    pub work: u32,
    pub done: u32,
    pub turning: Turning,
    /// Nobody starts before this holds.
    when: TriggerCondition,
    arm: i32,
}

impl Lever {
    pub fn wheel(of: &LeverSpawn) -> Self {
        Self {
            name: of.name.clone(),
            rest: of.rest,
            wait: 0,
            work: of.work,
            done: 0,
            turning: Turning::Still,
            when: of.when.clone(),
            arm: ARM,
        }
    }

    /// How much of the work is done, 0 to 1.
    pub fn share(&self) -> f32 {
        self.done as f32 / self.work.max(1) as f32
    }
}

/// A place somebody can do something at, and how long somebody has stood there.
#[derive(Component, Debug)]
pub struct StationHere {
    pub station: Station,
    stood: u32,
}

impl StationHere {
    /// It is there, and can be used.
    pub fn is_open(&self, campaign: &CampaignState) -> bool {
        let fired = |id: &Option<String>| id.as_ref().map(|id| campaign.fired_triggers.contains(id));
        fired(&self.station.from) != Some(false) && fired(&self.station.until) != Some(true)
    }
}

/// Was sent to the lever on this tile.
#[derive(Component)]
pub struct SentTo(pub GridPos);

pub fn spawn_stations(commands: &mut Commands, mission: &MissionDefinition) {
    for station in &mission.stations {
        commands.spawn((
            Position { world: WorldPos::from_grid(station.at) },
            Lever {
                name: station.name.clone(),
                rest: STATION_REST,
                wait: 0,
                work: 0,
                done: 0,
                turning: Turning::Still,
                when: TriggerCondition::Always,
                arm: STATION_ARM,
            },
            StationHere { station: station.clone(), stood: 0 },
        ));
    }
}

fn near(a: GridPos, b: GridPos, tiles: i32) -> bool {
    (a.x - b.x).abs() <= tiles && (a.y - b.y).abs() <= tiles
}

/// Keeps in mind who was sent to a lever. Any other order takes it back. Who is
/// there already and is sent there once more means it again.
pub fn lever_orders_system(
    mut commands: Commands,
    queue: Res<CommandQueue>,
    levers: Query<(&Position, &Lever)>,
) {
    if levers.is_empty() {
        return;
    }
    for order in queue.commands.iter().filter(|o| o.player_id.unwrap_or(0) == 0) {
        if matches!(order.command, GameCommand::Select { .. }) {
            continue;
        }
        let to = match order.command {
            GameCommand::Move { target, .. } | GameCommand::AttackMove { target, .. } => levers
                .iter()
                .map(|(pos, lever)| (pos.world.to_grid(), lever.arm))
                .filter(|(at, arm)| near(*at, target, *arm))
                .min_by_key(|(at, _)| (at.x - target.x).pow(2) + (at.y - target.y).pow(2))
                .map(|(at, _)| at),
            _ => None,
        };
        for id in order.command.unit_ids().into_iter().flatten() {
            let Ok(mut unit) = commands.get_entity(Entity::from_bits(id.0)) else { continue };
            match to {
                Some(at) => unit.insert(SentTo(at)),
                None => unit.remove::<SentTo>(),
            };
        }
    }
}

/// The first who gets there works it: when the work is done, the flag
/// `lever.<name>` is set. While enemies are in the way `hindered.<name>` is.
#[allow(clippy::type_complexity)]
pub fn lever_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    facts: Facts,
    mut levers: Query<(&mut Lever, &Position, Option<&mut StationHere>)>,
    people: Query<
        (Entity, Option<&SentTo>, &Position, &Owner, Has<MoveTarget>),
        (With<UnitType>, Without<Dead>, Without<Downed>, Without<Backdrop>),
    >,
) {
    for (mut lever, pos, mut station) in levers.iter_mut() {
        if lever.wait > 0 {
            lever.wait -= 1;
        }
        if station.as_ref().is_some_and(|s| !s.is_open(&campaign)) {
            continue;
        }
        let at = pos.world.to_grid();
        let mine = || people.iter().filter(|(.., owner, _)| owner.player_id == 0);
        let here = |pos: &Position| near(pos.world.to_grid(), at, lever.arm);
        let mut there = mine().any(|(_, to, pos, ..)| to.is_some_and(|to| to.0 == at) && here(pos));
        if let Some(station) = &mut station {
            let stands = mine().any(|(_, _, pos, _, moves)| !moves && here(pos));
            station.stood = if stands { station.stood + 1 } else { 0 };
            there |= station.stood >= PATIENCE;
        }
        let hindered = there
            && lever.work > 0
            && people.iter().any(|(_, _, p, owner, _)| {
                owner.player_id != 0 && p.world.distance_squared(pos.world) <= Fixed::from_num(IN_THE_WAY)
            });
        let now = match (there && lever.wait == 0, hindered) {
            (false, _) => Turning::Still,
            (true, true) => Turning::Hindered,
            (true, false) if holds(&lever.when, &campaign, &facts) => Turning::Turns,
            (true, false) => Turning::Ready,
        };
        if lever.turning != now {
            lever.turning = now;
            let flag = format!("hindered.{}", lever.name);
            if now == Turning::Hindered {
                campaign.flags.insert(flag);
            } else {
                campaign.flags.remove(&flag);
            }
        }
        if now != Turning::Turns {
            // Let go, it runs back; only held up, it stays.
            if now == Turning::Still {
                lever.done = lever.done.saturating_sub(1);
            }
            continue;
        }
        lever.done += 1;
        if lever.done < lever.work {
            continue;
        }
        lever.done = 0;
        lever.wait = lever.rest;
        lever.turning = Turning::Still;
        campaign.flags.insert(format!("lever.{}", lever.name));
        if let Some(station) = &mut station {
            station.stood = 0;
        }
        for (unit, to, ..) in people.iter() {
            if to.is_some_and(|to| to.0 == at) {
                commands.entity(unit).remove::<SentTo>();
            }
        }
    }
}
