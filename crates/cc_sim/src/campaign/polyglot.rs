//! Kelpie speaks to every model and can let one of them through for a while
//! (`TriggerAction::Channel`). And what blows up on purpose (`AreaDamage`).

use bevy::prelude::*;

use cc_core::commands::EntityId;
use cc_core::components::{Backdrop, Building, Dead, Downed, Health, Owner, Position, StatModifiers, UnitType};
use cc_core::coords::WorldPos;
use cc_core::math::Fixed;
use cc_core::mission::{TriggerAction, Voice};
use cc_core::status_effects::{StatusEffectId, StatusEffects, StatusInstance};

use super::instincts::square;
use super::state::CampaignState;

/// Hears one of the voices, for so many ticks more.
#[derive(Component, Debug, Clone, Copy)]
pub struct Hears {
    pub voice: Voice,
    left: u32,
}

/// Something blew up.
#[derive(Message, Debug, Clone, Copy)]
pub struct Blast {
    pub at: WorldPos,
    pub radius: u32,
}

/// What a voice does, and whether the player's people hear it or the enemy's.
fn gifts(voice: Voice) -> (bool, &'static [StatusEffectId]) {
    match voice {
        Voice::LeChat => (true, &[StatusEffectId::DamageBuff, StatusEffectId::HarmonicBuff]),
        Voice::Deepseek => (true, &[StatusEffectId::ArmorBuff]),
        Voice::Gemineye => (false, &[StatusEffectId::Disoriented, StatusEffectId::Rattled]),
    }
}

/// `Channel`s of this tick, and the end of those before.
#[allow(clippy::type_complexity)]
pub fn channel_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut units: Query<
        (Entity, &Owner, Option<&mut StatusEffects>, Option<&mut Hears>, Has<StatModifiers>),
        (With<UnitType>, Without<Dead>, Without<Downed>, Without<Backdrop>),
    >,
) {
    for (unit, _, _, hears, _) in units.iter_mut() {
        if let Some(mut hears) = hears {
            hears.left = hears.left.saturating_sub(1);
            if hears.left == 0 {
                commands.entity(unit).remove::<Hears>();
            }
        }
    }
    for (voice, ticks) in std::mem::take(&mut campaign.channels) {
        let (for_mine, effects) = gifts(voice);
        for (unit, owner, had, _, modified) in units.iter_mut() {
            if (owner.player_id == 0) != for_mine {
                continue;
            }
            let source = EntityId::from_entity(unit);
            let new = effects
                .iter()
                .map(|effect| StatusInstance { effect: *effect, remaining_ticks: ticks, stacks: 1, source });
            if let Some(mut had) = had {
                had.effects.retain(|e| !effects.contains(&e.effect));
                had.effects.extend(new);
            } else {
                commands.entity(unit).insert(StatusEffects { effects: new.collect(), ..default() });
            }
            if !modified {
                commands.entity(unit).insert(StatModifiers::default());
            }
            commands.entity(unit).insert(Hears { voice, left: ticks });
        }
    }
}

/// `AreaDamage` of this tick: everybody within reach, and every house.
pub fn blast_system(
    mut campaign: ResMut<CampaignState>,
    mut blasts: MessageWriter<Blast>,
    mut all: Query<
        (&Position, &mut Health, Option<&StatModifiers>),
        (Or<(With<UnitType>, With<Building>)>, Without<Dead>, Without<Backdrop>),
    >,
) {
    for action in std::mem::take(&mut campaign.blasts) {
        let TriggerAction::AreaDamage { center, radius, damage } = action else { continue };
        let middle = WorldPos::from_grid(center);
        blasts.write(Blast { at: middle, radius });
        for (pos, mut health, modifiers) in all.iter_mut() {
            let safe = modifiers.is_some_and(|m| m.invulnerable);
            if !safe && pos.world.distance_squared(middle) <= square(radius as i32) {
                health.current -= Fixed::from_num(damage);
            }
        }
    }
}
