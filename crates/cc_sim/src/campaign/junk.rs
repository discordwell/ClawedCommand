//! What the Junkyard King builds: machines that grow with every part, and the
//! player's fallen put together again on his side.

use bevy::prelude::*;

use cc_core::components::{AttackStats, Dead, Downed, Health, HeroIdentity, Owner, Position, UnitType, WaveMember};
use cc_core::math::{FIXED_ZERO, Fixed};
use cc_core::mission::TriggerAction;

use super::instincts::{Hunting, square};
use super::state::CampaignState;
use super::wave_spawner::spawn_unit;

/// How near (tiles) somebody must fall for him to get hold of them, and how
/// much of their health they get up with.
const HIS_REACH: i32 = 8;
const PATCHED_UP: f32 = 0.5;

/// Has grown so often (`TriggerAction::GrowWave`).
#[derive(Component)]
pub struct Grown {
    pub times: u32,
    health: Fixed,
    damage: Fixed,
}

/// Was the player's, and gets its orders from the King now.
#[derive(Component)]
pub struct Rewired;

pub fn grow_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut units: Query<
        (Entity, &WaveMember, &mut Health, &mut AttackStats, Option<&Grown>),
        Without<Dead>,
    >,
) {
    for order in std::mem::take(&mut campaign.stage_orders) {
        let TriggerAction::GrowWave { wave, percent } = order else { continue };
        let part = Fixed::from_num(percent) / Fixed::from_num(100);
        for (unit, member, mut health, mut stats, grown) in units.iter_mut() {
            if member.wave_id != wave {
                continue;
            }
            let (times, base_health, base_damage) =
                grown.map_or((0, health.max, stats.damage), |g| (g.times, g.health, g.damage));
            health.max += base_health * part;
            health.current += base_health * part;
            stats.damage += base_damage * part;
            commands.entity(unit).insert(Grown {
                times: times + 1,
                health: base_health,
                damage: base_damage,
            });
        }
    }
}

/// Runs before the cleanup, which takes the fallen away.
#[allow(clippy::type_complexity)]
pub fn raise_fallen_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    fallen: Query<(&UnitType, &Position, &Owner, &Health), (Without<Dead>, Without<HeroIdentity>)>,
    heroes: Query<(&HeroIdentity, &Position, &Owner, &Health), (Without<Dead>, Without<Downed>)>,
) {
    let Some(king) = campaign.current_mission.as_ref().and_then(|m| m.raises_fallen) else {
        return;
    };
    let king = heroes.iter().find(|(h, _, owner, health)| {
        h.hero_id == king && owner.player_id != 0 && health.current > FIXED_ZERO
    });
    let Some((_, at, his, _)) = king else { return };
    for (kind, pos, owner, health) in fallen.iter() {
        if owner.player_id != 0
            || health.current > FIXED_ZERO
            || pos.world.distance_squared(at.world) > square(HIS_REACH)
        {
            continue;
        }
        let unit = spawn_unit(&mut commands, kind.kind, pos.world.to_grid(), his.player_id, None, None);
        let patched = health.max * Fixed::from_num(PATCHED_UP);
        commands
            .entity(unit)
            .insert((Rewired, Hunting, Health { current: patched, max: health.max }));
        *campaign.counters.entry("raised".into()).or_insert(0) += 1;
    }
}
