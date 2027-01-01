//! Wheels and switches the player sends somebody to (`BuildingSpawn::lever`).

use bevy::prelude::*;

use cc_core::commands::GameCommand;
use cc_core::components::{Dead, Downed, Owner, Position, UnitType};
use cc_core::coords::GridPos;

use crate::resources::CommandQueue;

use super::state::CampaignState;

/// So near to a lever (tiles) an order means it, and somebody can work it.
const ARM: i32 = 1;

#[derive(Component, Debug, Clone)]
pub struct Lever {
    pub name: String,
    pub rest: u32,
    /// Ticks until it can be worked again.
    pub wait: u32,
}

/// Was sent to the lever on this tile.
#[derive(Component)]
pub struct SentTo(pub GridPos);

fn near(a: GridPos, b: GridPos, tiles: i32) -> bool {
    (a.x - b.x).abs() <= tiles && (a.y - b.y).abs() <= tiles
}

/// Keeps in mind who was sent to a lever. Any other order takes it back.
pub fn lever_orders_system(
    mut commands: Commands,
    queue: Res<CommandQueue>,
    levers: Query<&Position, With<Lever>>,
) {
    if levers.is_empty() {
        return;
    }
    for order in queue.commands.iter().filter(|o| o.player_id.unwrap_or(0) == 0) {
        if matches!(order.command, GameCommand::Select { .. }) {
            continue;
        }
        let to = match order.command {
            GameCommand::Move { target, .. } | GameCommand::AttackMove { target, .. } => {
                levers.iter().map(|p| p.world.to_grid()).find(|at| near(*at, target, ARM))
            }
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

/// The first who gets there works it: the flag `lever.<name>` is set.
pub fn lever_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut levers: Query<(&mut Lever, &Position)>,
    sent: Query<
        (Entity, &SentTo, &Position, &Owner),
        (With<UnitType>, Without<Dead>, Without<Downed>),
    >,
) {
    for (mut lever, pos) in levers.iter_mut() {
        if lever.wait > 0 {
            lever.wait -= 1;
        }
        let at = pos.world.to_grid();
        let there = sent
            .iter()
            .filter(|(_, to, _, owner)| to.0 == at && owner.player_id == 0)
            .any(|(_, _, pos, _)| near(pos.world.to_grid(), at, ARM));
        if !there || lever.wait > 0 {
            continue;
        }
        lever.wait = lever.rest;
        campaign.flags.insert(format!("lever.{}", lever.name));
        for (unit, ..) in sent.iter().filter(|(_, to, ..)| to.0 == at) {
            commands.entity(unit).remove::<SentTo>();
        }
    }
}
