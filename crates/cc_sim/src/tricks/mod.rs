//! The tricks that change how one plays: those that are aimed at a place or at
//! somebody (`cc_core::abilities::aim_of`). Who is too far away goes there
//! first ([`errand_system`]); then [`CastTrick`] does it, and [`TrickShown`]
//! tells the picture and the sound.

mod barrage;
mod fruit;
mod hairball;
mod overriding;
mod trap;

use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::abilities::{AbilityId, Strike, ability_def, strikes};
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::{
    AbilityErrand, AbilitySlots, AttackMoveTarget, Dead, MoveTarget, Owner, Path, Position, Swims, VisibleThroughFog,
};
use cc_core::coords::WorldPos;
use cc_core::status_effects::StatusEffectId;
use cc_core::terrain::FactionId;

use crate::campaign::birds::Flies;
use crate::pathfinding;
use crate::resources::{CommandQueue, MapResource, SimClock};
use crate::systems::damage::{
    AoeCcCommand, AoeDamageCommand, DeathOmenDamageCommand, EcholocationRevealCommand, RevulsionAoeCommand, afflict,
};

pub use barrage::in_the_line;
pub use fruit::fruit_system;
pub use hairball::{fur_system, fur_tiles};
pub use overriding::override_system;
pub use trap::trap_system;

/// Somebody has used a trick, whichever it is, or has switched one on or off.
#[derive(Message, Debug, Clone, Copy)]
pub struct TrickDone {
    pub by: Entity,
    pub trick: AbilityId,
    pub on: bool,
}

/// What there is to see and to hear of one that is aimed, in the tick it happens.
#[derive(Message, Debug, Clone, Copy)]
pub struct TrickShown {
    pub what: Shown,
    /// Where it comes from.
    pub from: WorldPos,
    pub at: WorldPos,
    /// Whose trick it is.
    pub by: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    FurThrown,
    FurGone,
    FruitFalls,
    FruitLands,
    Tagged,
    TrapLaid,
    TrapSprung,
    Overridden,
    /// Its own side has it back.
    Returned,
    Barrage,
}

impl Shown {
    /// The trick that was used just now, if this is what one sees of that.
    pub fn used(self) -> Option<AbilityId> {
        Some(match self {
            Self::FurThrown => AbilityId::Hairball,
            Self::FruitFalls => AbilityId::FruitDrop,
            Self::Tagged => AbilityId::Tag,
            Self::TrapLaid => AbilityId::BoobyTrap,
            Self::Overridden => AbilityId::Override,
            Self::Barrage => AbilityId::SonicBarrage,
            Self::FurGone | Self::FruitLands | Self::TrapSprung | Self::Returned => return None,
        })
    }
}

/// A trick that is paid for and near enough.
pub struct CastTrick {
    pub trick: AbilityId,
    pub caster: Entity,
    pub owner: u8,
    pub from: WorldPos,
    pub at: WorldPos,
    /// For those aimed at somebody.
    pub foe: Option<Entity>,
}

impl CastTrick {
    fn show(&self, world: &mut World, what: Shown, at: WorldPos) {
        world.write_message(TrickShown { what, from: self.from, at, by: self.owner });
    }
}

impl Command for CastTrick {
    fn apply(self, world: &mut World) {
        match self.trick {
            AbilityId::Hairball => hairball::throw(world, &self),
            AbilityId::FruitDrop => fruit::drop(world, &self),
            AbilityId::BoobyTrap => trap::lay(world, &self),
            AbilityId::SonicBarrage => barrage::scream(world, &self),
            AbilityId::Override => overriding::take_over(world, &self),
            AbilityId::Tag => tag(world, &self),
            _ => {}
        }
    }
}

/// What a trick does to the enemies around a place, in the moment it is used.
pub fn strike(commands: &mut Commands, trick: AbilityId, source_entity: Entity, source_owner: u8, source_pos: WorldPos) {
    for strike in strikes(trick) {
        match strike {
            Strike::Hurts { radius, damage, .. } if trick == AbilityId::DeathOmen => commands.queue(
                DeathOmenDamageCommand { source_entity, center_pos: source_pos, radius, damage, source_owner },
            ),
            Strike::Hurts { radius, damage, houses } => commands.queue(AoeDamageCommand {
                source_entity,
                source_pos,
                radius,
                damage,
                building_multiplier: houses,
                source_owner,
            }),
            Strike::Puts { radius, effect, ticks } => commands.queue(AoeCcCommand {
                source_entity,
                source_pos,
                radius,
                effect,
                duration: ticks,
                source_owner,
            }),
            Strike::Pushes { radius, tiles } => commands.queue(RevulsionAoeCommand {
                source_entity,
                source_pos,
                radius,
                push_distance: tiles,
                source_owner,
            }),
            Strike::Shows { radius, ticks } => {
                commands.queue(EcholocationRevealCommand { source_pos, radius, reveal_ticks: ticks, source_owner })
            }
        }
    }
}

/// Everybody hits the tagged one harder, and the fog does not hide it.
fn tag(world: &mut World, cast: &CastTrick) {
    let Some(foe) = cast.foe else { return };
    let ticks = ability_def(AbilityId::Tag).duration_ticks;
    if world.get_entity(foe).is_err() {
        return;
    }
    afflict(world, foe, StatusEffectId::Tagged, ticks, EntityId::from_entity(cast.caster));
    world.entity_mut(foe).insert(VisibleThroughFog { remaining_ticks: ticks });
    cast.show(world, Shown::Tagged, cast.at);
}

/// How often who walks up to somebody looks where they are now (ticks).
const LOOK_AGAIN: u64 = 5;

/// Those on the way to use an ability go on, and use it once they are near.
#[allow(clippy::type_complexity)]
pub fn errand_system(
    mut commands: Commands,
    mut queue: ResMut<CommandQueue>,
    clock: Res<SimClock>,
    map: Res<MapResource>,
    walkers: Query<
        (Entity, &Position, &Owner, &AbilityErrand, &AbilitySlots, Has<Path>, Has<Flies>, Has<Swims>),
        Without<Dead>,
    >,
    places: Query<&Position, Without<Dead>>,
) {
    for (unit, at, owner, errand, slots, walks, flies, swims) in walkers.iter() {
        let goal = match errand.target {
            AbilityTarget::Position(tile) => Some(WorldPos::from_grid(tile)),
            AbilityTarget::Entity(id) => {
                Entity::try_from_bits(id.0).and_then(|e| places.get(e).ok()).map(|p| p.world)
            }
            AbilityTarget::SelfCast => Some(at.world),
        };
        let range = slots.slots.get(errand.slot as usize).map(|s| ability_def(s.id).range);
        let (Some(goal), Some(range)) = (goal, range) else {
            commands.entity(unit).remove::<(AbilityErrand, Path, MoveTarget)>();
            continue;
        };
        if at.world.distance_squared(goal) <= range * range {
            let order = GameCommand::ActivateAbility {
                unit_id: EntityId::from_entity(unit),
                slot: errand.slot,
                target: errand.target,
            };
            queue.push_sourced(Some(owner.player_id), errand.source, order);
            let mut unit = commands.entity(unit);
            unit.remove::<(AbilityErrand, Path, MoveTarget)>();
            if let Some(target) = errand.then {
                unit.insert(AttackMoveTarget { target });
            }
            continue;
        }
        let moves = matches!(errand.target, AbilityTarget::Entity(_)) && clock.tick % LOOK_AGAIN == 0;
        if walks && !moves {
            continue;
        }
        let (here, tile) = (at.world.to_grid(), goal.nearest_tile());
        let way = if flies {
            Some(vec![tile])
        } else {
            let walker = FactionId::of_walker(owner.player_id, swims);
            pathfinding::find_way_up_to(&map.map, here, tile, walker)
        };
        let mut unit = commands.entity(unit);
        // No nearer than this, and still too far: it gives up.
        match way.filter(|way| way[0] != here || here == tile) {
            Some(way) => unit.insert((
                MoveTarget { target: WorldPos::from_grid(way[0]) },
                Path { waypoints: VecDeque::from(way) },
            )),
            None => unit.remove::<(AbilityErrand, Path, MoveTarget)>(),
        };
    }
}
