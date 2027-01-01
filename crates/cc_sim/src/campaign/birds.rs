//! Birds that fly (`MissionDefinition::birds_fly`): straight over rock and
//! water, a little faster than they walk, and never at the pace of who walks.

use bevy::prelude::*;
use std::collections::VecDeque;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    AttackMoveTarget, AttackTarget, ChasingTarget, Downed, GroupPace, HeroIdentity, HoldPosition,
    MoveTarget, Owner, Path, UnitKind, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::hero::HeroId;

use crate::resources::CommandQueue;

use super::state::CampaignState;

/// Crosses everything in a straight line.
#[derive(Component)]
pub struct Flies;

/// How much faster than on foot.
pub const ON_THE_WING: f32 = 1.35;

pub fn has_wings(kind: UnitKind, hero: Option<HeroId>) -> bool {
    use UnitKind::*;
    match hero {
        Some(hero) => matches!(hero, HeroId::RexSolstice | HeroId::Jinx),
        None => matches!(
            kind,
            MurderScrounger | Sentinel | Rookclaw | Magpike | Magpyre | Jaycaller | Jayflicker | Hootseer
        ),
    }
}

/// Gives wings to who just came and has some.
pub fn take_wing_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    new: Query<(Entity, &UnitType, Option<&HeroIdentity>), Added<UnitType>>,
) {
    if !campaign.current_mission.as_ref().is_some_and(|m| m.birds_fly) {
        return;
    }
    for (unit, kind, hero) in new.iter() {
        if has_wings(kind.kind, hero.map(|h| h.hero_id)) {
            commands.entity(unit).insert(Flies);
        }
    }
}

/// On the way to a tile in a straight line.
pub fn fly(commands: &mut Commands, unit: Entity, to: GridPos) {
    commands.entity(unit).insert((
        MoveTarget { target: WorldPos::from_grid(to) },
        Path { waypoints: VecDeque::from([to]) },
    ));
}

/// The player's orders to birds. Whoever walks gets what is left of the order.
pub fn fly_orders_system(
    mut commands: Commands,
    mut queue: ResMut<CommandQueue>,
    birds: Query<&Owner, (With<Flies>, Without<Downed>)>,
) {
    if birds.is_empty() {
        return;
    }
    for order in queue.commands.iter_mut() {
        let issuer = order.player_id;
        let (ids, target, fight) = match &mut order.command {
            GameCommand::Move { unit_ids, target } => (unit_ids, *target, false),
            GameCommand::AttackMove { unit_ids, target } => (unit_ids, *target, true),
            _ => continue,
        };
        ids.retain(|id: &EntityId| {
            let unit = Entity::from_bits(id.0);
            let mine = |owner: &Owner| issuer.is_none_or(|player| player == owner.player_id);
            if !birds.get(unit).is_ok_and(mine) {
                return true;
            }
            commands
                .entity(unit)
                .remove::<(AttackTarget, ChasingTarget, AttackMoveTarget, HoldPosition, GroupPace)>();
            if fight {
                commands.entity(unit).insert(AttackMoveTarget { target });
            }
            fly(&mut commands, unit, target);
            false
        });
    }
    queue.commands.retain(|order| !order.command.unit_ids().is_some_and(|ids| ids.is_empty()));
}

/// A way somebody else found for a bird leads round the rocks. It takes the
/// end of it and nothing else.
pub fn straight_on_system(
    mut commands: Commands,
    birds: Query<(Entity, &Path), (With<Flies>, Changed<Path>)>,
) {
    for (unit, path) in birds.iter() {
        if let Some(end) = path.waypoints.back().filter(|_| path.waypoints.len() > 1) {
            fly(&mut commands, unit, *end);
        }
    }
}
