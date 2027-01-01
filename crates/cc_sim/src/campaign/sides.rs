//! Those who change sides.

use bevy::prelude::*;

use cc_core::components::{
    AttackMoveTarget, AttackTarget, Backdrop, ChasingTarget, Dead, HeroIdentity, HoldPosition, MoveTarget,
    Owner, Path, Selected, StatModifiers, WaveMember,
};
use cc_core::mission::Who;

use super::instincts::{DugIn, Hunting};
use super::state::CampaignState;

/// `ChangeSide`s of this tick: they drop what they were doing and belong to the
/// other side from now on. Who was only there to be seen takes part now.
pub fn change_side_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut units: Query<
        (Entity, &mut Owner, Option<&HeroIdentity>, Option<&WaveMember>, Has<Backdrop>),
        Without<Dead>,
    >,
) {
    if campaign.side_changes.is_empty() {
        return;
    }
    for (who, player) in std::mem::take(&mut campaign.side_changes) {
        for (unit, mut owner, hero, wave, backdrop) in units.iter_mut() {
            let meant = match &who {
                Who::Hero(id) => hero.is_some_and(|h| h.hero_id == *id),
                Who::Wave(id) => wave.is_some_and(|w| w.wave_id == *id),
            };
            if !meant {
                continue;
            }
            owner.player_id = player;
            let mut unit = commands.entity(unit);
            unit.remove::<(AttackTarget, ChasingTarget, AttackMoveTarget, MoveTarget, Path)>();
            unit.remove::<(Selected, Hunting, HoldPosition)>();
            if backdrop {
                unit.remove::<(Backdrop, StatModifiers, DugIn)>();
            }
        }
    }
}
