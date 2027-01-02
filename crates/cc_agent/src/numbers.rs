//! What a commander and its scripts call a unit, a house or a heap: its number
//! in the battle ([`Born`]). Small to read and to write, and the same in the
//! page and natively, where entity ids are not. A snapshot goes out with
//! numbers, orders come back with them, and here they become entities.

use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{Births, Born};

use crate::snapshot::GameStateSnapshot;

/// The number of a thing. One that was never numbered keeps its entity id.
pub fn number(born: Option<&Born>, entity: Entity) -> EntityId {
    match born {
        Some(Born(n)) if *n > 0 => EntityId(u64::from(*n)),
        _ => EntityId::from_entity(entity),
    }
}

/// Put numbers in the place of entity ids.
pub fn give_numbers<'a>(snap: &mut GameStateSnapshot, born: impl Fn(Entity) -> Option<&'a Born>) {
    let units = snap.my_units.iter_mut().chain(&mut snap.enemy_units).map(|u| &mut u.id);
    let houses = snap.my_buildings.iter_mut().chain(&mut snap.enemy_buildings).map(|b| &mut b.id);
    let heaps = snap.resource_deposits.iter_mut().map(|d| &mut d.id);
    for id in units.chain(houses).chain(heaps) {
        let entity = Entity::from_bits(id.0);
        *id = number(born(entity), entity);
    }
}

/// Who has this number. `None`: nobody ever had it.
pub fn entity(births: &Births, id: EntityId) -> Option<EntityId> {
    births.entity(Born(u32::try_from(id.0).ok()?)).map(EntityId::from_entity)
}

/// The same orders for the simulation. A number that nobody has falls out of
/// them, and an order that is left without somebody falls out whole.
pub fn to_entities(births: &Births, orders: &mut Vec<GameCommand>) {
    orders.retain_mut(|order| order.rename(|id| entity(births, id)));
}
