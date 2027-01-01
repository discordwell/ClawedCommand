//! What the Junkyard King builds: machines that grow with every part, and the
//! player's fallen put together again on his side.

use bevy::prelude::*;

use cc_core::components::{
    AttackStats, Backdrop, Dead, Downed, Health, HeroIdentity, Owner, Position, UnitType, WaveMember,
};
use cc_core::math::{FIXED_ZERO, Fixed};
use cc_core::mission::TriggerAction;

use super::instincts::{Hunting, square};
use super::state::CampaignState;
use super::wave_spawner::spawn_unit;

/// How near (tiles) somebody must fall for him to get hold of them, and how
/// much of their health they get up with.
const HIS_REACH: i32 = 8;
const PATCHED_UP: f32 = 0.5;
/// So many of them he keeps running at a time. Without a limit every loss
/// counts twice, and a fight that turns once is over.
const HANDS: usize = 3;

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

/// Carries something (`TriggerAction::Load`): a picture of the scenery.
#[derive(Component)]
pub struct Load(pub String);

/// `GrowWave` and `Load` of this tick.
pub fn grow_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut units: Query<
        (Entity, &WaveMember, &mut Health, &mut AttackStats, Option<&Grown>),
        Without<Dead>,
    >,
) {
    for order in std::mem::take(&mut campaign.stage_orders) {
        let (wave, percent) = match order {
            TriggerAction::GrowWave { wave, percent } => (wave, percent),
            TriggerAction::Load { wave, picture } => {
                for (unit, ..) in units.iter().filter(|(_, member, ..)| member.wave_id == wave) {
                    match &picture {
                        Some(picture) => commands.entity(unit).insert(Load(picture.clone())),
                        None => commands.entity(unit).remove::<Load>(),
                    };
                }
                continue;
            }
            _ => continue,
        };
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
    members: Query<(&WaveMember, &Position, &Owner, &Health), (Without<Dead>, Without<Backdrop>)>,
    heroes: Query<(&HeroIdentity, &Position, &Owner, &Health), (Without<Dead>, Without<Downed>)>,
    rewired: Query<(), (With<Rewired>, Without<Dead>)>,
) {
    let Some(mission) = campaign.current_mission.clone() else { return };
    let theirs = mission.raises_fallen.as_ref().and_then(|king| {
        let king = members.iter().find(|(member, _, owner, health)| {
            member.wave_id == *king && owner.player_id != 0 && health.current > FIXED_ZERO
        });
        king.map(|(_, at, his, _)| (at, his))
    });
    let mine = mission.raises_for_me.and_then(|king| {
        let king = heroes.iter().find(|(hero, _, owner, health)| {
            hero.hero_id == king && owner.player_id == 0 && health.current > FIXED_ZERO
        });
        king.map(|(_, at, his, _)| (at, his))
    });
    let Some((at, his)) = mine.or(theirs) else { return };
    let mut free = HANDS.saturating_sub(rewired.iter().count());
    for (kind, pos, owner, health) in fallen.iter() {
        if free == 0 {
            return;
        }
        if (owner.player_id == 0) == (his.player_id == 0)
            || health.current > FIXED_ZERO
            || pos.world.distance_squared(at.world) > square(HIS_REACH)
        {
            continue;
        }
        free -= 1;
        let unit = spawn_unit(&mut commands, kind.kind, pos.world.to_grid(), his.player_id, None, None);
        let patched = health.max * Fixed::from_num(PATCHED_UP);
        let mut unit = commands.entity(unit);
        unit.insert((Rewired, Health { current: patched, max: health.max }));
        // The player's get their orders from the player.
        if his.player_id != 0 {
            unit.insert(Hunting);
        }
        *campaign.counters.entry("raised".into()).or_insert(0) += 1;
    }
}
