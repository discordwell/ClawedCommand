use bevy::prelude::*;

use cc_core::commands::EntityId;
use cc_core::components::{Backdrop, Dead, Downed, StatModifiers};
use cc_core::status_effects::{Passing, StatusEffectId, StatusEffects};
use cc_core::tuning::{CC_IMMUNITY_TICKS, CORRODED_DECAY_INTERVAL_TICKS};

use crate::campaign::instincts::DugIn;

/// A unit of a mission that is over an effect is as the mission had it.
pub fn give_back_system(
    mut commands: Commands,
    units: Query<(Entity, &StatusEffects, Has<DugIn>, Has<Downed>, Has<Backdrop>), With<Passing>>,
) {
    for (unit, effects, dug_in, down, watches) in units.iter() {
        if !effects.effects.is_empty() {
            continue;
        }
        let mut unit = commands.entity(unit);
        unit.remove::<(StatusEffects, Passing)>();
        if dug_in {
            unit.insert(DugIn::modifiers());
        } else if !down && !watches {
            unit.remove::<StatModifiers>();
        }
    }
}

/// Tick down status effect durations, remove expired, handle CC immunity.
/// Also converts 5 Annoyed stacks into Tilted CC (T1 fix).
pub fn status_effect_system(mut query: Query<&mut StatusEffects, Without<Dead>>) {
    for mut effects in query.iter_mut() {
        let had_cc = effects.has_active_cc();

        // Tick remaining_ticks on all effects
        for instance in effects.effects.iter_mut() {
            if instance.remaining_ticks > 0 {
                instance.remaining_ticks -= 1;
            }

            // Decay Corroded stacks: lose 1 stack per decay interval. Only
            // while active — on the expiry tick (remaining_ticks == 0) the
            // whole instance is removed below, so no extra decay fires.
            if instance.effect == StatusEffectId::Corroded
                && instance.remaining_ticks > 0
                && instance.remaining_ticks % CORRODED_DECAY_INTERVAL_TICKS == 0
            {
                instance.stacks = instance.stacks.saturating_sub(1);
            }
        }

        // T1 Fix: Convert 5 Annoyed stacks -> Tilted CC
        let annoyed_stacks: u32 = effects
            .effects
            .iter()
            .filter(|e| e.effect == StatusEffectId::Annoyed && e.remaining_ticks > 0)
            .map(|e| e.stacks)
            .sum();
        if annoyed_stacks >= 5 {
            effects
                .effects
                .retain(|e| e.effect != StatusEffectId::Annoyed);
            if !effects.is_cc_immune() {
                // Use refresh_or_insert (not a raw push) so a unit that already
                // carries Tilted from another source — e.g. a Jaycaller's
                // MurderRallyCry, which applies Tilted via AoeCcCommand —
                // doesn't end up with two Tilted instances. stat_modifier_system
                // applies Tilted's ×0.70 speed / ×0.80 damage debuff once *per
                // instance*, so a duplicate would compound it to ×0.49 / ×0.64.
                effects.refresh_or_insert(StatusEffectId::Tilted, 40, EntityId(0));
            }
        }

        // Remove expired effects
        effects.effects.retain(|e| e.remaining_ticks > 0);

        // Tick CC immunity
        if effects.cc_immunity_remaining > 0 {
            effects.cc_immunity_remaining -= 1;
        }

        // Grant CC immunity when CC expires
        let has_cc_now = effects.has_active_cc();
        if had_cc && !has_cc_now {
            effects.cc_immunity_remaining = CC_IMMUNITY_TICKS;
        }
    }
}
