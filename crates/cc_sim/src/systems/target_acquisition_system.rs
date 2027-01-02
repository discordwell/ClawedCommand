use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::commands::EntityId;
use cc_core::components::{
    AbilityErrand, AttackMoveTarget, AttackStats, AttackTarget, Born, Building, ChasingTarget, Dead, Downed, HoldPosition,
    MoveTarget, OutOfReach, Owner, Path, Position, StatModifiers, Swims, UnderWater, UnitType,
};
use cc_core::coords::WorldPos;
use cc_core::math::Fixed;
use cc_core::terrain::FactionId;
use cc_core::tuning::ATTACK_MOVE_SIGHT_RANGE;

use crate::campaign::barriers::Bars;
use crate::campaign::front::Place;
use crate::campaign::instincts::Lookout;
use crate::pathfinding;
use crate::resources::MapResource;

/// This near to where an attack was sent it has arrived, in tiles: a crowd has
/// no room on one.
const THERE: i32 = 4;

/// An army that met somebody on its way goes on to where it was sent once the
/// fight is over.
#[allow(clippy::type_complexity)]
pub fn carry_on_system(
    mut commands: Commands,
    map: Res<MapResource>,
    stopped: Query<
        (Entity, &Position, &Owner, &AttackMoveTarget, Has<Swims>),
        (
            With<UnitType>,
            Without<Dead>,
            Without<Downed>,
            Without<AttackTarget>,
            Without<MoveTarget>,
            Without<Path>,
            Without<HoldPosition>,
            Without<OutOfReach>,
            Without<Place>,
        ),
    >,
) {
    for (unit, at, owner, sent, swims) in stopped.iter() {
        let here = at.world.to_grid();
        if (here.x - sent.target.x).abs().max((here.y - sent.target.y).abs()) <= THERE {
            continue;
        }
        let walker = FactionId::of_walker(owner.player_id, swims);
        if let Some(way) = pathfinding::find_way(&map.map, here, sent.target, walker) {
            commands.entity(unit).insert((
                MoveTarget { target: WorldPos::from_grid(way[0]) },
                Path { waypoints: VecDeque::from(way) },
            ));
        }
    }
}

/// Auto-acquire enemy targets and clean up stale ones.
pub fn target_acquisition_system(
    mut commands: Commands,
    mut units: Query<
        (
            Entity,
            &Position,
            &Owner,
            &AttackStats,
            Option<&AttackTarget>,
            Option<&HoldPosition>,
            Option<&AttackMoveTarget>,
            Option<&MoveTarget>,
            Option<&ChasingTarget>,
            Option<&StatModifiers>,
            Option<&mut OutOfReach>,
            Option<&Path>,
        ),
        (With<UnitType>, Without<Dead>, Without<UnderWater>, Without<AbilityErrand>),
    >,
    potential_targets: Query<
        (Entity, &Position, &Owner, Option<&StatModifiers>, Has<Bars>, Has<Lookout>, &Born),
        (Or<(With<UnitType>, With<Building>)>, Without<Dead>, Without<UnderWater>),
    >,
) {
    let candidates: Vec<_> = potential_targets.iter().sort::<&Born>().collect();
    for (
        entity,
        pos,
        owner,
        stats,
        current_target,
        hold,
        atk_move,
        move_target,
        chasing,
        stat_mods,
        out_of_reach,
        path,
    ) in units.iter_mut()
    {
        let walled_off = out_of_reach.is_some();
        if let Some(mut wait) = out_of_reach {
            wait.ticks = wait.ticks.saturating_sub(1);
            if wait.ticks == 0 {
                commands.entity(entity).remove::<OutOfReach>();
            }
        }
        // Check if the current target is still alive and engageable.
        if let Some(target) = current_target {
            let target_entity = Entity::from_bits(target.target.0);
            // Engageable = an enemy who exists, not dead/despawned, and not invulnerable. An
            // invulnerable target (e.g. it popped Zoomies) cannot be damaged, so treat it
            // exactly like a dead one and give up the chase.
            // Nor does anybody go on hitting one who has come over to their side.
            let engageable = potential_targets.get(target_entity).is_ok_and(|(_, _, whose, mods, ..)| {
                whose.player_id != owner.player_id && !mods.is_some_and(|m| m.invulnerable)
            });
            if !engageable {
                // Target is dead, despawned, or now invulnerable — give up the chase
                // entirely.
                //
                // Clearing only AttackTarget would leave ChasingTarget/MoveTarget/Path
                // pointing at the target's last position, so the chaser would (a) keep
                // marching to a corpse (or a fled, invulnerable unit) and (b) be reported
                // as perpetually "moving" by the AI snapshot (where
                // `is_moving = chasing.is_some()`), so idle-unit queries would never see it
                // again. Reset it to idle instead. The local `chasing` binding stays `Some`
                // for the rest of this tick, so the re-scan below can still immediately
                // re-acquire a new in-range enemy (and re-establish the chase via
                // combat_system / the attack-move branch if needed).
                let mut ec = commands.entity(entity);
                ec.remove::<AttackTarget>();
                ec.remove::<ChasingTarget>();
                ec.remove::<MoveTarget>();
                ec.remove::<Path>();
            } else {
                // Already have a valid target
                continue;
            }
        }

        // Units executing a pure Move command (right-click ground) should not
        // auto-acquire targets. Only idle, hold-position, attack-move, and
        // chasing units should scan for enemies.
        if move_target.is_some() && atk_move.is_none() && chasing.is_none() {
            continue;
        }

        // Determine scan radius: weapon range for idle/hold, sight range for AttackMove
        // Apply range_multiplier from stat modifiers (e.g. SiegeNap, JunkMortarMode)
        let effective_range = if let Some(mods) = stat_mods {
            stats.range * mods.range_multiplier
        } else {
            stats.range
        };
        let scan_range_sq = if atk_move.is_some() && hold.is_none() && !walled_off {
            let sight = Fixed::from_num(ATTACK_MOVE_SIGHT_RANGE);
            sight * sight
        } else {
            effective_range * effective_range
        };

        let mut best_dist_sq = scan_range_sq;
        let mut best_target = None;

        // A door is broken by who wants through it, and passed by who has a way.
        let wants_in = walled_off
            || atk_move.is_some_and(|a| {
                path.and_then(|p| p.waypoints.back()).is_some_and(|end| *end != a.target)
            });

        for &(candidate, candidate_pos, candidate_owner, candidate_mods, bars, looks_out, _) in &candidates {
            if bars && !wants_in {
                continue;
            }
            // Who sneaks past a watcher does not hit it unasked.
            if looks_out && atk_move.is_none() {
                continue;
            }
            // Skip friendlies
            if candidate_owner.player_id == owner.player_id {
                continue;
            }
            // Skip self
            if candidate == entity {
                continue;
            }
            // Skip invulnerable candidates (Zoomies, PlayingDead, NineLivesReviving) — they
            // can't be damaged, so acquiring one wastes attacks and, for a chase, leaves
            // stale pursuit state. They become acquirable again automatically once the
            // invulnerability expires.
            if candidate_mods.is_some_and(|m| m.invulnerable) {
                continue;
            }

            let dist_sq = pos.world.distance_squared(candidate_pos.world);
            if dist_sq <= best_dist_sq {
                best_dist_sq = dist_sq;
                best_target = Some(candidate);
            }
        }

        if let Some(target_entity) = best_target {
            commands.entity(entity).insert(AttackTarget {
                target: EntityId::from_entity(target_entity),
            });
            // For AttackMove units, also chase the target (clear stale path first)
            if atk_move.is_some()
                && hold.is_none()
                && let Ok((_, target_pos, ..)) = potential_targets.get(target_entity)
            {
                commands.entity(entity).remove::<Path>();
                commands.entity(entity).insert(ChasingTarget {
                    target: EntityId::from_entity(target_entity),
                });
                commands.entity(entity).insert(MoveTarget {
                    target: target_pos.world,
                });
            }
        }
    }
}
