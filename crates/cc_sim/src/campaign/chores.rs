//! What the player's workers do in a skirmish without being told: who stands
//! about goes back to the food, and who is new goes where there is too little.

use std::collections::HashSet;

use bevy::prelude::*;

use cc_core::commands::{CommandSource, EntityId, GameCommand};
use cc_core::components::{
    AttackTarget, Born, BuildOrder, Building, Dead, Gathering, HoldPosition, MoveTarget, Owner, Position, ResourceDeposit,
    ResourceType, UnitType,
};
use cc_core::coords::WorldPos;

use crate::resources::{CommandQueue, PlayerResources, SimClock};

const ME: u8 = 0;
/// Ticks between two looks. Who stands there at both of them has nothing to do.
const LOOK: u64 = 20;

/// Back to the nearest food, as after a house was placed.
#[allow(clippy::type_complexity)]
pub fn back_to_work_system(
    clock: Res<SimClock>,
    idle: Query<
        (Entity, &UnitType, &Owner, &Position, &Born),
        (
            Without<MoveTarget>,
            Without<Gathering>,
            Without<BuildOrder>,
            Without<AttackTarget>,
            Without<HoldPosition>,
            Without<Dead>,
        ),
    >,
    deposits: Query<(Entity, &Position, &ResourceDeposit)>,
    houses: Query<(&Position, &Owner), (With<Building>, Without<Dead>)>,
    mut queue: ResMut<CommandQueue>,
    mut before: Local<Vec<Entity>>,
) {
    if clock.tick % LOOK != 0 {
        return;
    }
    let mut now = Vec::new();
    for (worker, unit, owner, at, _) in idle.iter().sort::<&Born>() {
        if owner.player_id != ME || !unit.kind.is_worker() {
            continue;
        }
        now.push(worker);
        let food = deposits
            .iter()
            .filter(|(_, pond, d)| {
                d.resource_type == ResourceType::Food && d.remaining > 0 && on_our_side(pond.world, &houses)
            })
            .min_by_key(|(_, pond, _)| (pond.world.distance_squared(at.world), pond.world.x, pond.world.y));
        if let Some((food, ..)) = food.filter(|_| before.contains(&worker)) {
            send(&mut queue, worker, food);
        }
    }
    *before = now;
}

/// A habit is no order: whoever has the worker keeps it.
fn send(queue: &mut CommandQueue, worker: Entity, heap: Entity) {
    let order = GameCommand::GatherResource {
        unit_ids: vec![EntityId::from_entity(worker)],
        deposit: EntityId::from_entity(heap),
    };
    queue.push_sourced(Some(ME), CommandSource::Script, order);
}

/// Nobody walks to the enemy's pond without being told.
fn on_our_side(at: WorldPos, houses: &Query<(&Position, &Owner), (With<Building>, Without<Dead>)>) -> bool {
    let nearest = |ours: bool| {
        let of_side = houses.iter().filter(|(_, o)| (o.player_id == ME) == ours);
        of_side.map(|(house, _)| house.world.distance_squared(at)).min()
    };
    nearest(false).is_none_or(|theirs| nearest(true).is_some_and(|ours| ours <= theirs))
}

/// A new worker goes for fish, or for chips once there is fish enough. By
/// itself it would take the nearest heap, and a newcomer ends up with chips and
/// no fish.
pub fn where_needed_system(
    clock: Res<SimClock>,
    purses: Res<PlayerResources>,
    new: Query<(Entity, &UnitType, &Owner, &Position, &Gathering, &Born), Added<Gathering>>,
    mut known: Local<HashSet<Entity>>,
    deposits: Query<(Entity, &Position, &ResourceDeposit)>,
    mut queue: ResMut<CommandQueue>,
) {
    if clock.tick <= 1 {
        known.clear();
    }
    for (worker, unit, owner, at, job, _) in new.iter().sort::<&Born>() {
        // Only when it is trained: later the player may have sent it there.
        let first = owner.player_id == ME && unit.kind.is_worker() && known.insert(worker);
        let Some(purse) = purses.players.get(ME as usize).filter(|_| first) else { continue };
        let rich = purse.food > 400 && purse.gpu_cores < 100;
        let needed = if rich { ResourceType::GpuCores } else { ResourceType::Food };
        let nearest = deposits
            .iter()
            .filter(|(.., d)| d.resource_type == needed && d.remaining > 0)
            .min_by_key(|(_, pile, _)| (pile.world.distance_squared(at.world), pile.world.x, pile.world.y));
        if let Some((pile, ..)) = nearest.filter(|_| job.carried_type != needed) {
            send(&mut queue, worker, pile);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::components::{BuildingKind, UnitKind};
    use cc_core::coords::GridPos;

    /// Regression: when their pond was empty, the workers walked to the one in
    /// the enemy's base and died there.
    #[test]
    fn nobody_walks_to_the_enemys_pond_by_themselves() {
        let send_idle_worker = |full: i32| {
            let mut world = World::new();
            world.init_resource::<SimClock>();
            world.init_resource::<CommandQueue>();
            let at = |x: i32| Position { world: WorldPos::from_grid(GridPos::new(x, 5)) };
            let house = |kind| Building { kind };
            world.spawn((at(5), Owner { player_id: ME }, house(BuildingKind::TheBox)));
            world.spawn((at(50), Owner { player_id: 1 }, house(BuildingKind::TheGrotto)));
            world.spawn((at(6), Owner { player_id: ME }, UnitType { kind: UnitKind::Pawdler }));
            for x in [8, 48] {
                let remaining = if x == full { 100 } else { 0 };
                world.spawn((at(x), ResourceDeposit { resource_type: ResourceType::Food, remaining }));
            }
            let mut schedule = Schedule::default();
            schedule.add_systems(back_to_work_system);
            for _ in 0..3 {
                world.resource_mut::<SimClock>().tick += LOOK;
                schedule.run(&mut world);
            }
            !world.resource::<CommandQueue>().commands.is_empty()
        };
        assert!(send_idle_worker(8), "the pond at home is fished");
        assert!(!send_idle_worker(48), "the enemy's pond is left alone");
    }
}
