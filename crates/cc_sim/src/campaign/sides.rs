//! Those who change sides.

use bevy::prelude::*;

use cc_core::components::{
    AttackMoveTarget, AttackTarget, Backdrop, ChasingTarget, Dead, Downed, HeroIdentity, HoldPosition, MoveTarget,
    Overridden, Owner, Path, Position, Selected, StatModifiers, WaveMember,
};
use cc_core::mission::Who;

use super::contacts::Unproven;
use super::instincts::{DugIn, Hunting, send};
use super::front::OnAMarch;
use super::state::CampaignState;
use crate::resources::MapResource;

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
            unit.remove::<(AttackTarget, ChasingTarget, AttackMoveTarget, MoveTarget, Path)>().remove::<OnAMarch>();
            unit.remove::<(Selected, Hunting, HoldPosition, Overridden)>();
            if backdrop {
                unit.remove::<(Backdrop, StatModifiers, DugIn)>();
            }
        }
    }
}

/// `BowOut`s of this tick: they run where they are told and only watch then.
pub fn bow_out_system(
    mut commands: Commands,
    map: Res<MapResource>,
    mut campaign: ResMut<CampaignState>,
    units: Query<
        (Entity, &Position, &Owner, Option<&HeroIdentity>, Option<&WaveMember>, Has<Downed>),
        Without<Dead>,
    >,
) {
    for (who, to) in std::mem::take(&mut campaign.bow_outs) {
        for (unit, pos, owner, hero, wave, down) in units.iter() {
            let meant = match &who {
                Who::Hero(id) => hero.is_some_and(|h| h.hero_id == *id),
                Who::Wave(id) => wave.is_some_and(|w| w.wave_id == *id),
            };
            if !meant {
                continue;
            }
            if down {
                commands.entity(unit).remove::<Downed>();
            }
            send(&mut commands, &map.map, unit, pos.world.to_grid(), to, owner.player_id, false);
            let watches = StatModifiers { invulnerable: true, cannot_attack: true, ..default() };
            commands.entity(unit).remove::<(Selected, DugIn, Hunting, AttackTarget, ChasingTarget, Unproven)>().insert((Backdrop, watches));
        }
    }
}
