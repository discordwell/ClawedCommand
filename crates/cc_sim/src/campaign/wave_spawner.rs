use std::collections::{HashMap, HashSet, VecDeque};

use bevy::prelude::*;

use cc_core::abilities::{Aim, aim_of, unit_abilities};
use cc_core::building_stats::building_stats;
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::hero::{hero_base_kind, hero_modifiers};
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_core::mission::{Contact, WaveAiBehavior, WaveTrigger};
use cc_core::status_effects::StatusEffects;
use cc_core::terrain::FactionId;
use cc_core::unit_stats::base_stats;

use crate::pathfinding;
use crate::resources::{MapResource, PlayerResources, SimClock};

use super::barriers::Bars;
use super::contacts;
use super::thief;
use super::instincts::{self, Hunting, Lookout};
use super::levers::{self, Lever};
use super::state::{CampaignPhase, CampaignState};
use super::yard;

/// Tracks per-wave entity counts for WaveEliminated condition.
#[derive(Resource, Default)]
pub struct WaveTracker {
    /// wave_id -> (total_spawned, alive_count)
    pub waves: HashMap<String, (u32, u32)>,
    /// Wave IDs already processed by the spawner (prevent double-spawn).
    pub processed: HashSet<String>,
}

impl WaveTracker {
    /// Hostile units that no longer need anything to come: their time is set,
    /// or their trigger has fired. They count as enemies already, so a mission
    /// is not won in the pause between two waves.
    pub fn on_their_way(&self, campaign: &CampaignState) -> u32 {
        let Some(mission) = &campaign.current_mission else {
            return 0;
        };
        let coming = mission.enemy_waves.iter().filter(|wave| {
            !self.processed.contains(&wave.wave_id)
                && match &wave.trigger {
                    WaveTrigger::AtTick(_) | WaveTrigger::Immediate => true,
                    WaveTrigger::OnTrigger(id) => {
                        campaign.spawned_waves.contains(id)
                            || campaign.spawned_waves.contains(&wave.wave_id)
                    }
                }
        });
        coming.flat_map(|w| &w.units).filter(|u| u.player_id != 0).count() as u32
    }
}

/// Tracks whether the current mission has been initialized (player setup spawned, immediate waves fired).
/// Resets whenever `CampaignState::load_mission` runs (detected by the mission
/// generation), so a retry of the same mission spawns its setup again.
#[derive(Resource, Default)]
pub struct MissionStarted {
    pub started: bool,
    pub mission_id: Option<String>,
    pub generation: u64,
}

/// Spawn the loaded mission's player setup and Immediate waves, once per
/// `load_mission`. The client's start-mission path calls this through
/// [`mission_setup_system`] before the briefing; headless sims get it on the
/// first `InMission` tick of [`wave_spawner_system`].
pub fn ensure_mission_setup(
    commands: &mut Commands,
    campaign: &CampaignState,
    map: &GameMap,
    wave_tracker: &mut WaveTracker,
    mission_started: &mut MissionStarted,
    player_resources: &mut PlayerResources,
) {
    let Some(mission) = campaign.current_mission.clone() else {
        return;
    };

    // Detect a new load (new mission or retry) and reset per-mission state
    if mission_started.generation != campaign.mission_generation
        || mission_started.mission_id.as_deref() != Some(mission.id.as_str())
    {
        mission_started.started = false;
        mission_started.generation = campaign.mission_generation;
        mission_started.mission_id = Some(mission.id.clone());
        wave_tracker.waves.clear();
        wave_tracker.processed.clear();
    }

    // Spawn player setup + Immediate waves
    if !mission_started.started {
        mission_started.started = true;

        // Where the mission begins this time. The others stand around as drawn.
        let setup = &mission.player_setup;
        let first = setup.heroes.iter().find(|h| h.player_id == 0).map(|h| h.position);
        let moved = mission.start_for(campaign).zip(first);
        let stands = |at: GridPos, player: u8| match moved {
            Some((start, first)) if player == 0 && start != first => {
                let there = GridPos::new(at.x + start.x - first.x, at.y + start.y - first.y);
                instincts::open_tile_near(map, there, FactionId::CatGPT)
            }
            _ => at,
        };

        // Spawn player heroes
        for hero_spawn in &mission.player_setup.heroes {
            let at = stands(hero_spawn.position, hero_spawn.player_id);
            let kind = hero_spawn.rides.unwrap_or(hero_base_kind(hero_spawn.hero_id));
            let base = base_stats(kind);
            let mods = hero_modifiers(hero_spawn.hero_id);

            let boosted_hp = base.health + mods.health_bonus;
            let boosted_speed = base.speed * mods.speed_multiplier;
            let boosted_damage = base.damage + mods.damage_bonus;
            let boosted_range = base.range + mods.range_bonus;

            let mut hero = commands.spawn((
                Position {
                    world: WorldPos::from_grid(at),
                },
                Velocity::zero(),
                GridCell {
                    pos: at,
                },
                MovementSpeed {
                    speed: boosted_speed,
                },
                Owner {
                    player_id: hero_spawn.player_id,
                },
                UnitType { kind },
                Health {
                    current: boosted_hp,
                    max: boosted_hp,
                },
                AttackStats {
                    damage: boosted_damage,
                    range: boosted_range,
                    attack_speed: base.attack_speed,
                    cooldown_remaining: 0,
                },
                AttackTypeMarker {
                    attack_type: base.attack_type,
                },
                HeroIdentity {
                    hero_id: hero_spawn.hero_id,
                    mission_critical: hero_spawn.mission_critical,
                },
            ));
            if instincts::digs_in(kind) {
                hero.insert(StationaryTimer::default());
            }
            hero.insert(aimed_tricks(kind));
        }

        // Spawn player regular units (allied units keep their own owner)
        for unit_spawn in &mission.player_setup.units {
            spawn_unit(
                commands,
                unit_spawn.kind,
                stands(unit_spawn.position, unit_spawn.player_id),
                unit_spawn.player_id,
                unit_spawn.look,
                None,
            );
        }

        levers::spawn_stations(commands, &mission);
        yard::spawn_deposits(commands, &mission);

        // Spawn player buildings (from mission setup)
        let houses = yard::houses(&mission, &campaign.persistent);
        for (player, purse) in player_resources.players.iter_mut().enumerate() {
            purse.supply_cap += yard::room(&houses, player as u8);
        }
        for bspawn in &houses {
            let bstats = building_stats(bspawn.kind);
            let health = bspawn.health.map_or(bstats.health, Fixed::from_num);
            let mut building = commands.spawn((
                Position {
                    world: WorldPos::from_grid(bspawn.position),
                },
                Velocity::zero(),
                GridCell {
                    pos: bspawn.position,
                },
                Owner {
                    player_id: bspawn.player_id,
                },
                Building { kind: bspawn.kind },
                Health {
                    current: health,
                    max: health,
                },
            ));
            if !bstats.can_produce.is_empty() {
                building.insert((Producer, ProductionQueue::default()));
            }
            if bspawn.bars {
                building.insert(Bars { door: bspawn.door.clone() });
            }
            if let Some(lever) = &bspawn.lever {
                let unbreakable = StatModifiers { invulnerable: true, ..default() };
                building.insert((Lever::wheel(lever), unbreakable));
            }
            if let Some(stats) = tower_stats(bspawn.kind).filter(|_| bspawn.armed) {
                building.insert((stats, AttackTypeMarker { attack_type: AttackType::Ranged }));
            }
        }

        // Spawn Immediate waves
        for wave in &mission.enemy_waves {
            if matches!(wave.trigger, WaveTrigger::Immediate) {
                spawn_wave_entities(
                    commands,
                    &wave.wave_id,
                    &wave.units,
                    &wave.ai_behavior,
                    wave.eyes,
                    wave.look,
                    wave.contact,
                    wave_tracker,
                    map,
                );
                wave_tracker.processed.insert(wave.wave_id.clone());
            }
        }
    }
}

/// What a finished tower of this kind shoots with.
fn tower_stats(kind: BuildingKind) -> Option<AttackStats> {
    use cc_core::tuning::*;
    let (damage, range, attack_speed) = match kind {
        BuildingKind::LaserPointer => {
            (TOWER_DAMAGE_LASER_POINTER, TOWER_RANGE_LASER_POINTER, TOWER_ATTACK_SPEED_LASER_POINTER)
        }
        BuildingKind::SqueakTower => {
            (TOWER_DAMAGE_SQUEAK_TOWER, TOWER_RANGE_SQUEAK_TOWER, TOWER_ATTACK_SPEED_SQUEAK_TOWER)
        }
        BuildingKind::Watchtower => {
            (TOWER_DAMAGE_WATCHTOWER, TOWER_RANGE_WATCHTOWER, TOWER_ATTACK_SPEED_WATCHTOWER)
        }
        BuildingKind::SlagThrower => {
            (TOWER_DAMAGE_SLAG_THROWER, TOWER_RANGE_SLAG_THROWER, TOWER_ATTACK_SPEED_SLAG_THROWER)
        }
        BuildingKind::SporeTower => {
            (TOWER_DAMAGE_SPORE_TOWER, TOWER_RANGE_SPORE_TOWER, TOWER_ATTACK_SPEED_SPORE_TOWER)
        }
        BuildingKind::TetanusTower => {
            (TOWER_DAMAGE_TETANUS_TOWER, TOWER_RANGE_TETANUS_TOWER, TOWER_ATTACK_SPEED_TETANUS_TOWER)
        }
        _ => return None,
    };
    Some(AttackStats { damage, range, attack_speed, cooldown_remaining: 0 })
}

/// System form of [`ensure_mission_setup`] for any phase (used by the
/// client's start-mission path while the briefing is up).
pub fn mission_setup_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    map_res: Res<MapResource>,
    mut wave_tracker: ResMut<WaveTracker>,
    mut mission_started: ResMut<MissionStarted>,
    mut player_resources: ResMut<PlayerResources>,
) {
    ensure_mission_setup(
        &mut commands,
        &campaign,
        &map_res.map,
        &mut wave_tracker,
        &mut mission_started,
        &mut player_resources,
    );
}

/// System: spawn entities from wave definitions.
///
/// On first tick of InMission (if the setup was not spawned yet): spawn player
/// heroes/units/buildings and Immediate waves.
/// Each tick: check AtTick waves against SimClock, check spawned_waves for trigger-spawned waves.
pub fn wave_spawner_system(
    mut commands: Commands,
    clock: Res<SimClock>,
    campaign: Res<CampaignState>,
    map_res: Res<MapResource>,
    mut wave_tracker: ResMut<WaveTracker>,
    mut mission_started: ResMut<MissionStarted>,
    mut player_resources: ResMut<PlayerResources>,
) {
    if campaign.phase != CampaignPhase::InMission {
        return;
    }

    let Some(mission) = campaign.current_mission.clone() else {
        return;
    };

    ensure_mission_setup(
        &mut commands,
        &campaign,
        &map_res.map,
        &mut wave_tracker,
        &mut mission_started,
        &mut player_resources,
    );

    // Check AtTick waves
    for wave in &mission.enemy_waves {
        if let WaveTrigger::AtTick(tick) = wave.trigger
            && clock.tick == tick
            && !wave_tracker.processed.contains(&wave.wave_id)
        {
            spawn_wave_entities(
                &mut commands,
                &wave.wave_id,
                &wave.units,
                &wave.ai_behavior,
                wave.eyes,
                wave.look,
                wave.contact,
                &mut wave_tracker,
                &map_res.map,
            );
            wave_tracker.processed.insert(wave.wave_id.clone());
        }
    }

    // Check trigger-spawned waves (OnTrigger waves marked in spawned_waves by trigger system)
    let spawned_waves = campaign.spawned_waves.clone();
    for wave in &mission.enemy_waves {
        if let WaveTrigger::OnTrigger(trigger_id) = &wave.trigger
            && spawned_waves.contains(trigger_id)
            && !wave_tracker.processed.contains(&wave.wave_id)
        {
            spawn_wave_entities(
                &mut commands,
                &wave.wave_id,
                &wave.units,
                &wave.ai_behavior,
                wave.eyes,
                wave.look,
                wave.contact,
                &mut wave_tracker,
                &map_res.map,
            );
            wave_tracker.processed.insert(wave.wave_id.clone());
        }
    }

    // Also check waves explicitly pushed to spawned_waves by wave_id
    for wave in &mission.enemy_waves {
        if campaign.spawned_waves.contains(&wave.wave_id)
            && !wave_tracker.processed.contains(&wave.wave_id)
        {
            spawn_wave_entities(
                &mut commands,
                &wave.wave_id,
                &wave.units,
                &wave.ai_behavior,
                wave.eyes,
                wave.look,
                wave.contact,
                &mut wave_tracker,
                &map_res.map,
            );
            wave_tracker.processed.insert(wave.wave_id.clone());
        }
    }
}

/// Spawn all entities for a wave, tagging them with WaveMember.
fn spawn_wave_entities(
    commands: &mut Commands,
    wave_id: &str,
    units: &[cc_core::mission::UnitSpawn],
    ai_behavior: &WaveAiBehavior,
    eyes: Option<u32>,
    wave_look: Option<Look>,
    contact: Option<Contact>,
    wave_tracker: &mut WaveTracker,
    map: &GameMap,
) {
    let count = units.len() as u32;

    for unit_spawn in units {
        let wave_membership = WaveMember {
            wave_id: wave_id.to_string(),
        };
        let entity_id = spawn_unit(
            commands,
            unit_spawn.kind,
            unit_spawn.position,
            unit_spawn.player_id,
            unit_spawn.look.or(wave_look),
            Some(wave_membership),
        );

        if let Some(sight) = eyes {
            commands.entity(entity_id).insert(Lookout { sight, noticed: 0 });
        }
        if let Some(contact) = contact {
            contacts::mark(commands, entity_id, contact);
        }

        // Apply AI behavior
        match ai_behavior {
            WaveAiBehavior::AttackMove(target) => {
                commands
                    .entity(entity_id)
                    .insert(AttackMoveTarget { target: *target });

                // Pathfind toward the attack-move destination
                let faction = FactionId::for_player(unit_spawn.player_id);
                let start = unit_spawn.position;
                if let Some(waypoints) = pathfinding::find_path(map, start, *target, faction) {
                    let first_waypoint = waypoints[0];
                    commands.entity(entity_id).insert(Path {
                        waypoints: VecDeque::from(waypoints),
                    });
                    commands.entity(entity_id).insert(MoveTarget {
                        target: WorldPos::from_grid(first_waypoint),
                    });
                }
            }
            WaveAiBehavior::Defend => {
                commands.entity(entity_id).insert(HoldPosition);
            }
            WaveAiBehavior::Idle => {
                // No additional components needed
            }
            WaveAiBehavior::Backdrop => {
                let still = StatModifiers { invulnerable: true, cannot_attack: true, ..default() };
                commands.entity(entity_id).insert((HoldPosition, Backdrop, still));
            }
            WaveAiBehavior::Flit(perches) => thief::perch(commands, entity_id, perches.clone()),
            WaveAiBehavior::Hunt => {
                commands.entity(entity_id).insert(Hunting);
            }
            WaveAiBehavior::Raid(place) => {
                commands.entity(entity_id).insert(Hunting);
                instincts::send(
                    commands,
                    map,
                    entity_id,
                    unit_spawn.position,
                    *place,
                    unit_spawn.player_id,
                    true,
                );
            }
            WaveAiBehavior::Patrol(waypoints) => {
                if !waypoints.is_empty() {
                    commands.entity(entity_id).insert(PatrolWaypoints {
                        waypoints: waypoints.clone(),
                        current_index: 0,
                    });
                    // Pathfind to first waypoint
                    let faction =
                        FactionId::for_player(unit_spawn.player_id);
                    let start = unit_spawn.position;
                    if let Some(path_wps) =
                        pathfinding::find_path(map, start, waypoints[0], faction)
                    {
                        let first = path_wps[0];
                        commands.entity(entity_id).insert(Path {
                            waypoints: VecDeque::from(path_wps),
                        });
                        commands.entity(entity_id).insert(MoveTarget {
                            target: WorldPos::from_grid(first),
                        });
                    }
                }
            }
        }
    }

    wave_tracker
        .waves
        .insert(wave_id.to_string(), (count, count));
}

/// Spawn a single combat unit with base stats.
pub fn spawn_unit(
    commands: &mut Commands,
    kind: UnitKind,
    pos: cc_core::coords::GridPos,
    player_id: u8,
    look: Option<Look>,
    wave_membership: Option<WaveMember>,
) -> Entity {
    let stats = base_stats(kind);
    let mut entity = commands.spawn((
        Position {
            world: WorldPos::from_grid(pos),
        },
        Velocity::zero(),
        GridCell { pos },
        MovementSpeed { speed: stats.speed },
        Owner { player_id },
        UnitType { kind },
        Health {
            current: stats.health,
            max: stats.health,
        },
        AttackStats {
            damage: stats.damage,
            range: stats.range,
            attack_speed: stats.attack_speed,
            cooldown_remaining: 0,
        },
        AttackTypeMarker {
            attack_type: stats.attack_type,
        },
    ));

    if instincts::digs_in(kind) {
        entity.insert(StationaryTimer::default());
    }
    entity.insert(aimed_tricks(kind));
    if let Some(look) = look {
        entity.insert(look);
    }
    if let Some(wm) = wave_membership {
        entity.insert(wm);
    }

    entity.id()
}

/// What one can do in a mission: the tricks that are aimed. The other abilities
/// take chips, which most missions have none of.
fn aimed_tricks(kind: UnitKind) -> AbilitySlots {
    let aimed = unit_abilities(kind).iter().copied().filter(|id| aim_of(*id) != Aim::Here);
    AbilitySlots::from_abilities(&aimed.collect::<Vec<_>>())
}

/// In a sandbox (`MissionDefinition::sandbox`) the player's have every trick,
/// and nobody's blows hurt.
pub fn sandbox_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    mut new: Query<(Entity, &UnitType, &Owner, &mut AttackStats), Added<UnitType>>,
) {
    if !campaign.current_mission.as_ref().is_some_and(|m| m.sandbox) {
        return;
    }
    for (unit, kind, owner, mut attack) in new.iter_mut() {
        attack.damage = Fixed::ZERO;
        if owner.player_id == 0 {
            let all = AbilitySlots::from_abilities(unit_abilities(kind.kind));
            commands.entity(unit).insert((all, StatusEffects::default(), StatModifiers::default()));
        }
    }
}

/// System: track wave entity deaths and update WaveTracker counts.
///
/// Runs after cleanup_system so Dead markers are set. Decrements alive counts and
/// increments campaign enemy_kill_count for units that were not the player's own.
pub fn wave_tracking_system(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut wave_tracker: ResMut<WaveTracker>,
    dead_wave_units: Query<(Entity, &WaveMember, &Owner), With<Dead>>,
) {
    if campaign.phase != CampaignPhase::InMission {
        return;
    }

    for (entity, membership, owner) in dead_wave_units.iter() {
        // Decrement alive count
        if let Some((_total, alive)) = wave_tracker.waves.get_mut(&membership.wave_id) {
            *alive = alive.saturating_sub(1);
        }

        if owner.player_id != 0 {
            campaign.enemy_kill_count += 1;
        }

        // Remove WaveMember from dead entity to avoid re-counting
        commands.entity(entity).remove::<WaveMember>();
    }
}
