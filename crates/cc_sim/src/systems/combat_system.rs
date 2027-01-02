use bevy::prelude::*;
use std::collections::VecDeque;

use crate::campaign::state::{CampaignState, Talk};
use crate::pathfinding;
use crate::resources::{CombatStats, MapResource};
use crate::systems::damage::{ApplyDamageCommand, ApplyStatusCommand};
use cc_core::abilities::{AbilityId, dream_siege_multiplier};
use cc_core::commands::EntityId;
use cc_core::components::{
    AbilitySlots, AttackMoveTarget, AttackStats, AttackTarget, AttackType, AttackTypeMarker, Building,
    ChasingTarget, Dead, DreamSiegeTimer, HoldPosition, MoveTarget, OutOfReach, Owner, Path,
    Position, Projectile, ProjectileKind, ProjectileTarget, StatModifiers, StationaryTimer, Swims,
    UnitKind, UnitType, Velocity,
};
use cc_core::coords::WorldPos;
use cc_core::math::{FIXED_ONE, Fixed};
use cc_core::status_effects::StatusEffectId;
use cc_core::terrain::FactionId;
use cc_core::tuning::{ANNOYED_DURATION_TICKS, CORRODED_DURATION_TICKS, PROJECTILE_SPEED};

use crate::campaign::birds::Flies;
use crate::campaign::mutator_state::MutatorState;

/// How long a unit forgets about enemies it has no way to.
const OUT_OF_REACH_TICKS: u32 = 30;

/// Half the width of a house, in tiles.
const HOUSE_RADIUS: f32 = 1.0;
/// Who bites and claws does so over the shoulder of a friend, or only the first
/// row of an army would fight (`elbow_room_system` keeps the others out of it).
/// The balance harness knows none of this. In tiles.
const SECOND_ROW: f32 = 0.8;

/// Core combat system: tick cooldowns, fire when ready, chase when out of range.
pub fn combat_system(
    mut commands: Commands,
    map_res: Res<MapResource>,
    mut combat_stats: ResMut<CombatStats>,
    mutator_state: Option<Res<MutatorState>>,
    (campaign, screen): (Option<Res<CampaignState>>, Option<Res<Talk>>),
    mut attackers: Query<
        (
            Entity,
            &Position,
            &mut AttackStats,
            &AttackTypeMarker,
            Option<&AttackTarget>,
            Option<&Owner>,
            (
                Option<&HoldPosition>,
                Option<&AttackMoveTarget>,
                Has<OutOfReach>,
                Has<Flies>,
                Has<Swims>,
                Option<&AbilitySlots>,
            ),
            Option<&StatModifiers>,
            &UnitType,
            Option<&mut DreamSiegeTimer>,
        ),
        Without<Dead>,
    >,
    targets: Query<
        (
            Entity,
            &Position,
            Option<&StatModifiers>,
            Option<&StationaryTimer>,
            Has<Building>,
        ),
        (Or<(With<UnitType>, With<Building>)>, Without<Dead>),
    >,
) {
    let watched = screen.is_some() || campaign.is_some_and(|c| c.current_mission.is_some());
    let second_row = if watched { Fixed::from_num(SECOND_ROW) } else { Fixed::ZERO };
    for (
        entity,
        pos,
        mut stats,
        atk_type,
        attack_target,
        owner,
        (hold, attack_move, walled_off, flies, swims, slots),
        attacker_mods,
        unit_type,
        mut dream_siege_timer,
    ) in attackers.iter_mut()
    {
        // Tick cooldown
        if stats.cooldown_remaining > 0 {
            stats.cooldown_remaining -= 1;
        }

        // Cannot attack (e.g. Zoomies)
        if attacker_mods.is_some_and(|m| m.cannot_attack) {
            continue;
        }

        let Some(target) = attack_target else {
            continue;
        };

        let target_entity = Entity::from_bits(target.target.0);
        let Ok((_, target_pos, target_mods, target_stationary, house)) = targets.get(target_entity)
        else {
            // Target doesn't exist or is dead
            continue;
        };

        // Target is invulnerable (Zoomies, PlayingDead, NineLivesReviving) — it cannot be
        // damaged, so give up the chase entirely instead of clearing only AttackTarget.
        // A lingering ChasingTarget/MoveTarget/Path would march the attacker toward the
        // target's (often fled — Zoomies grants +100% speed) position and mark it as
        // perpetually "moving" in the AI snapshot, the same stale-chase pattern fixed for
        // dead targets in target_acquisition_system. That system also skips invulnerable
        // candidates, so it normally clears this a tick earlier; this is the in-combat
        // backstop (and the guard that actually prevents damage — see damage.rs).
        if target_mods.is_some_and(|m| m.invulnerable) {
            let mut ec = commands.entity(entity);
            ec.remove::<AttackTarget>();
            ec.remove::<ChasingTarget>();
            ec.remove::<MoveTarget>();
            ec.remove::<Path>();
            continue;
        }

        let dist_sq = pos.world.distance_squared(target_pos.world);
        // Apply range_multiplier from attacker's stat modifiers
        let effective_range = if let Some(mods) = attacker_mods {
            stats.range * mods.range_multiplier
        } else {
            stats.range
        };
        // A house is hit at its walls, not in its middle: there is room for a
        // whole army around it.
        let walls = if house { Fixed::from_num(HOUSE_RADIUS) } else { Fixed::ZERO };
        let row = if atk_type.attack_type == AttackType::Melee { second_row } else { Fixed::ZERO };
        let effective_range = effective_range + walls + row;
        let range_sq = effective_range * effective_range;

        if dist_sq <= range_sq {
            // In range — attack if cooldown is ready
            if stats.cooldown_remaining == 0 {
                // Apply attack_speed_multiplier to cooldown reset
                let base_cooldown = stats.attack_speed;
                let cooldown = if let Some(mods) = attacker_mods {
                    let adjusted =
                        Fixed::from_num(base_cooldown as i32) * mods.attack_speed_multiplier;
                    adjusted.to_num::<u32>().max(1)
                } else {
                    base_cooldown
                };
                stats.cooldown_remaining = cooldown;

                // Calculate damage with cover + elevation modifiers
                let target_grid = target_pos.world.to_grid();
                let attacker_grid = pos.world.to_grid();

                let cover_mult = map_res
                    .map
                    .terrain_at(target_grid)
                    .map(|t| t.cover().damage_multiplier())
                    .unwrap_or(FIXED_ONE);

                let elev_advantage = map_res.map.elevation_advantage(attacker_grid, target_grid);
                let elev_mult = cc_core::terrain::elevation_damage_multiplier(elev_advantage);

                let mut final_damage = stats.damage * cover_mult * elev_mult;

                // Apply attacker's damage_multiplier
                if let Some(mods) = attacker_mods {
                    final_damage *= mods.damage_multiplier;

                    // Anti-static bonus: extra damage vs stationary targets (>=30 ticks = 3s)
                    if mods.anti_static_bonus > Fixed::ZERO {
                        let target_is_stationary =
                            target_stationary.is_some_and(|t| t.ticks_stationary >= 30);
                        if target_is_stationary {
                            final_damage *= FIXED_ONE + mods.anti_static_bonus;
                        }
                    }
                }

                // DreamSiege passive (Catnapper): ramp damage on same target
                // Increment by attack_speed to approximate elapsed ticks between attacks
                if unit_type.kind == UnitKind::Catnapper
                    && let Some(ref mut siege_timer) = dream_siege_timer
                {
                    if siege_timer.current_target == Some(EntityId::from_entity(target_entity)) {
                        siege_timer.ticks_on_target += stats.attack_speed;
                    } else {
                        siege_timer.current_target = Some(EntityId::from_entity(target_entity));
                        siege_timer.ticks_on_target = 0;
                    }
                    let siege_mult = dream_siege_multiplier(siege_timer.ticks_on_target);
                    final_damage *= siege_mult;
                }

                // Apply target's damage_reduction
                if let Some(mods) = target_mods {
                    final_damage *= mods.damage_reduction;
                }

                // Mission-level damage multiplier (per-side)
                if let Some(ref ms) = mutator_state {
                    let is_player = owner.map(|o| o.player_id == 0).unwrap_or(false);
                    let mult = if is_player {
                        ms.player_damage_multiplier
                    } else {
                        ms.enemy_damage_multiplier
                    };
                    final_damage *= mult;
                }

                // JunkMortarMode: GreaseMonkey gains 2-tile AoE splash when deployed
                let aoe_splash = if unit_type.kind == UnitKind::GreaseMonkey
                    && attacker_mods.is_some_and(|m| m.range_multiplier > FIXED_ONE)
                {
                    Fixed::from_num(2) // 2-tile splash radius
                } else {
                    Fixed::ZERO
                };

                let owner_id = owner.map(|o| o.player_id).unwrap_or(0);

                match atk_type.attack_type {
                    AttackType::Melee => {
                        commands.queue(ApplyDamageCommand {
                            target: target_entity,
                            damage: final_damage,
                        });
                        combat_stats.melee_attack_count += 1;
                    }
                    AttackType::Ranged => {
                        commands.spawn((
                            Position { world: pos.world },
                            Velocity::zero(),
                            Projectile {
                                damage: final_damage,
                                speed: PROJECTILE_SPEED,
                                aoe_splash_radius: aoe_splash,
                                source_owner: owner_id,
                            },
                            ProjectileTarget {
                                target: EntityId::from_entity(target_entity),
                            },
                            ProjectileKind::from_unit_kind(unit_type.kind),
                        ));
                        combat_stats.ranged_attack_count += 1;
                    }
                }

                // In a mission they have the tricks that are aimed and no passives.
                let has = |id: AbilityId| slots.is_some_and(|s| s.slots.iter().any(|slot| slot.id == id));

                // AnnoyanceStacks passive (Nuisance): each attack applies Annoyed
                if has(AbilityId::AnnoyanceStacks) {
                    commands.queue(ApplyStatusCommand {
                        target: target_entity,
                        effect: StatusEffectId::Annoyed,
                        duration: ANNOYED_DURATION_TICKS,
                        stacks: 1,
                        max_stacks: 5,
                        source: EntityId::from_entity(entity),
                    });
                }

                // CorrosiveSpit passive (Hisser): each attack applies Corroded
                if has(AbilityId::CorrosiveSpit) {
                    commands.queue(ApplyStatusCommand {
                        target: target_entity,
                        effect: StatusEffectId::Corroded,
                        duration: CORRODED_DURATION_TICKS,
                        stacks: 1,
                        max_stacks: 6,
                        source: EntityId::from_entity(entity),
                    });
                }
            }
        } else if hold.is_none() && !walled_off {
            // Out of range and not holding — chase
            let faction = FactionId::of_walker(owner.map_or(0, |o| o.player_id), swims);

            let start = pos.world.to_grid();
            let target_grid = target_pos.world.to_grid();

            let map = &map_res.map;
            let way = if flies {
                Some(vec![target_grid])
            } else {
                pathfinding::find_way_up_to(map, start, target_grid, faction)
            };
            if start == target_grid {
                // On the same tile already, but at the other end of it: right up to
                // it. Its middle would not be near enough.
                let mut unit = commands.entity(entity);
                unit.remove::<Path>();
                unit.insert((ChasingTarget { target: target.target }, MoveTarget { target: target_pos.world }));
            } else if let Some(waypoints) = way {
                let first_waypoint = waypoints[0];
                commands.entity(entity).insert(ChasingTarget {
                    target: target.target,
                });
                commands.entity(entity).insert(Path {
                    waypoints: VecDeque::from(waypoints),
                });
                commands.entity(entity).insert(MoveTarget {
                    target: WorldPos::from_grid(first_waypoint),
                });
            } else {
                // No way there, and a straight line would lead through the rock.
                // Who only met it goes on to where they were going; who was sent
                // at it goes as near as the walls let them.
                let mut unit = commands.entity(entity);
                unit.remove::<(ChasingTarget, MoveTarget, Path)>();
                unit.insert(OutOfReach { ticks: OUT_OF_REACH_TICKS });
                if attack_move.is_some() {
                    unit.remove::<AttackTarget>();
                }
                let goal = attack_move.map_or(target_grid, |a| a.target);
                if let Some(way) = pathfinding::find_way(map, start, goal, faction) {
                    unit.insert(MoveTarget { target: WorldPos::from_grid(way[0]) });
                    unit.insert(Path { waypoints: VecDeque::from(way) });
                } else {
                    unit.remove::<AttackMoveTarget>();
                }
            }
        }
    }
}
