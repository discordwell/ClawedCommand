//! Override: one of theirs is ours for a while, then goes back.

use bevy::prelude::*;

use cc_core::abilities::{AbilityId, ability_def};
use cc_core::commands::EntityId;
use cc_core::components::{
    AbilityErrand, AttackMoveTarget, AttackTarget, ChasingTarget, Dead, Gathering, HeroIdentity, HoldPosition,
    MoveTarget, Overridden, Owner, Path, Position, Selected,
};
use cc_core::coords::GridPos;
use cc_core::status_effects::{StatusEffectId, StatusEffects};

use super::{CastTrick, Shown, TrickShown};

/// What one side told it is nothing to the other.
type Orders = (
    (AttackTarget, ChasingTarget, AttackMoveTarget, MoveTarget, Path),
    (HoldPosition, Gathering, AbilityErrand, Selected),
);

pub(super) fn take_over(world: &mut World, cast: &CastTrick) {
    let Some(foe) = cast.foe else { return };
    let left = ability_def(AbilityId::Override).duration_ticks;
    let then: Option<GridPos> = world.get::<AttackMoveTarget>(foe).map(|a| a.target);
    let Ok(mut unit) = world.get_entity_mut(foe) else { return };
    // Two at one tick: the second is too late.
    if unit.contains::<HeroIdentity>() || unit.contains::<Dead>() {
        return;
    }
    let Some(mut owner) = unit.get_mut::<Owner>().filter(|o| o.player_id != cast.owner) else { return };
    let from = std::mem::replace(&mut owner.player_id, cast.owner);
    // Taken from one who had taken it, it still belongs to the first.
    let before = unit.get::<Overridden>().copied();
    let (from, then) = before.map_or((from, then), |b| (b.from, b.then));
    unit.remove::<Orders>().insert(Overridden { left, from, then });
    if let Some(mut effects) = unit.get_mut::<StatusEffects>() {
        effects.refresh_or_insert(StatusEffectId::Overridden, left, EntityId::from_entity(cast.caster));
    }
    cast.show(world, Shown::Overridden, cast.at);
}

pub fn override_system(
    mut commands: Commands,
    mut shown: MessageWriter<TrickShown>,
    mut taken: Query<(Entity, &Position, &mut Owner, &mut Overridden), Without<Dead>>,
) {
    for (unit, at, mut owner, mut taken) in taken.iter_mut() {
        taken.left = taken.left.saturating_sub(1);
        if taken.left > 0 {
            continue;
        }
        let by = std::mem::replace(&mut owner.player_id, taken.from);
        let mut unit = commands.entity(unit);
        unit.remove::<Orders>().remove::<Overridden>();
        if let Some(target) = taken.then {
            unit.insert(AttackMoveTarget { target });
        }
        shown.write(TrickShown { what: Shown::Returned, from: at.world, at: at.world, by });
    }
}
