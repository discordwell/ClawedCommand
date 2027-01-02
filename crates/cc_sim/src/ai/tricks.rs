//! The computer player uses the tricks that are aimed where a person would:
//! a scream down a row of enemies, a melon on a crowd, a target on the one that
//! is worth it. Never on easy. It buries no bombs: one nobody could have seen is
//! no fun to lose to.

use bevy::prelude::*;

use cc_core::abilities::{AbilityId, Aim, ability_def, aim_of};
use cc_core::commands::{AbilityTarget, EntityId, GameCommand};
use cc_core::components::{
    AbilitySlots, Backdrop, Born, Dead, Health, HeroIdentity, Owner, Position, UnderWater, UnitType,
};
use cc_core::coords::WorldPos;
use cc_core::math::Fixed;
use cc_core::status_effects::{StatusEffectId, StatusEffects};
use cc_core::tuning::FRUIT_RADIUS;

use super::MultiAiState;
use super::fsm::{AiDifficulty, AiState};
use crate::resources::{CommandQueue, PlayerResources, SimClock};
use crate::tricks::in_the_line;

/// So many of them make a melon or a scream worth it.
const A_CROWD: usize = 3;
/// With so much health one is worth a target or a takeover.
const A_BIG_ONE: i32 = 150;
/// How many more tiles than a trick reaches somebody walks for it.
const A_STEP: i32 = 1;

struct Body {
    unit: Entity,
    born: Born,
    at: WorldPos,
    player: u8,
    worker: bool,
    health: Health,
    hero: bool,
    tagged: bool,
}

/// How often it looks for a chance (ticks). One trick a look.
fn looks_every(level: AiDifficulty) -> Option<u64> {
    match level {
        AiDifficulty::Easy => None,
        AiDifficulty::Medium => Some(50),
        AiDifficulty::Hard => Some(20),
    }
}

fn near(a: WorldPos, b: WorldPos, tiles: Fixed) -> bool {
    a.distance_squared(b) <= tiles * tiles
}

/// Where or at whom somebody standing at `at` would use this now.
fn chance(id: AbilityId, at: WorldPos, player: u8, level: AiDifficulty, all: &[Body]) -> Option<AbilityTarget> {
    let reach = ability_def(id).range + Fixed::from_num(A_STEP);
    let foes = || all.iter().filter(|b| b.player != player);
    let close = || foes().filter(|b| near(at, b.at, reach));
    let spot = |foe: &Body| AbilityTarget::Position(foe.at.nearest_tile());
    let one = |foe: &Body| AbilityTarget::Entity(EntityId::from_entity(foe.unit));
    let big = |foe: &&Body| foe.health.max >= Fixed::from_num(A_BIG_ONE);
    let best = |count: &dyn Fn(&Body) -> usize| {
        let (hits, foe) = close().map(|foe| (count(foe), foe)).max_by_key(|(hits, foe)| (*hits, foe.born))?;
        (hits >= A_CROWD).then(|| spot(foe))
    };
    match id {
        AbilityId::SonicBarrage => best(&|aim| foes().filter(|b| in_the_line(at, aim.at, b.at)).count()),
        // Workers stand still for it.
        AbilityId::FruitDrop => best(&|aim| {
            let hit = foes().filter(|b| near(aim.at, b.at, FRUIT_RADIUS));
            hit.map(|b| if b.worker { 2 } else { 1 }).sum()
        }),
        AbilityId::Tag => {
            let friends = all.iter().filter(|b| b.player == player && !b.worker && near(at, b.at, reach)).count();
            let foe = close().filter(big).filter(|b| !b.tagged).max_by_key(|b| (b.health.current, b.born))?;
            (friends >= A_CROWD).then(|| one(foe))
        }
        AbilityId::Override if level == AiDifficulty::Hard => {
            close().filter(big).filter(|b| !b.hero).max_by_key(|b| (b.health.current, b.born)).map(one)
        }
        // Outnumbered, it shuts the way between them and us.
        AbilityId::Hairball => {
            let ours = all.iter().filter(|b| b.player == player && !b.worker && near(at, b.at, reach)).count();
            let theirs = close().filter(|b| !b.worker).count();
            let foe = close().min_by_key(|b| (at.distance_squared(b.at), b.born))?;
            let half = WorldPos::new((at.x + foe.at.x) / 2, (at.y + foe.at.y) / 2);
            (theirs >= A_CROWD && theirs * 2 > ours * 3 && !near(at, foe.at, Fixed::from_num(2)))
                .then(|| AbilityTarget::Position(half.nearest_tile()))
        }
        _ => None,
    }
}

#[allow(clippy::type_complexity)]
pub fn ai_tricks_system(
    clock: Res<SimClock>,
    alone: Res<AiState>,
    several: Res<MultiAiState>,
    purses: Res<PlayerResources>,
    mut queue: ResMut<CommandQueue>,
    units: Query<
        (Entity, &Position, &Owner, &UnitType, &Health, &AbilitySlots, Option<&StatusEffects>, Has<HeroIdentity>, &Born),
        (Without<Dead>, Without<Backdrop>, Without<UnderWater>),
    >,
) {
    let players = if several.players.is_empty() { std::slice::from_ref(&*alone) } else { &several.players[..] };
    let looks = |ai: &&AiState| looks_every(ai.difficulty).is_some_and(|every| clock.tick % every == 0);
    for ai in players.iter().filter(looks) {
        let me = ai.player_id;
        let all: Vec<Body> = units
            .iter()
            .map(|(unit, at, owner, kind, health, _, effects, hero, born)| Body {
                unit,
                born: *born,
                at: at.world,
                player: owner.player_id,
                worker: kind.kind.is_worker(),
                health: *health,
                hero,
                tagged: effects.is_some_and(|e| e.has(StatusEffectId::Tagged)),
            })
            .collect();
        let gpu = purses.players.get(me as usize).map_or(0, |p| p.gpu_cores);
        let trick = units.iter().sort::<&Born>().filter(|(_, _, owner, ..)| owner.player_id == me).find_map(
            |(unit, at, _, _, _, slots, ..)| {
                slots.slots.iter().enumerate().find_map(|(slot, state)| {
                    let can = aim_of(state.id) != Aim::Here && state.is_ready();
                    let paid = ability_def(state.id).gpu_cost <= gpu;
                    let target = (can && paid).then(|| chance(state.id, at.world, me, ai.difficulty, &all))??;
                    Some(GameCommand::ActivateAbility { unit_id: EntityId::from_entity(unit), slot: slot as u8, target })
                })
            },
        );
        if let Some(trick) = trick {
            queue.push_for_player(me, trick);
        }
    }
}
