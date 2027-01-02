use bevy::prelude::*;

use cc_core::abilities::unit_abilities;
use cc_core::commands::EntityId;
use cc_core::components::{
    AbilitySlots, AttackMoveTarget, AttackStats, AttackTarget, AttackType, AttackTypeMarker,
    Building, BuildingKind, ChasingTarget, Dead, Gathering, Health, MoveTarget, MovementSpeed,
    Owner, Path, Position, ProductionQueue, ResearchQueue, ResourceDeposit, ResourceType,
    UnderConstruction, UnitKind, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::math::Fixed;
use cc_core::status_effects::StatusEffects;
use cc_sim::resources::{PlayerResourceState, PlayerResources};
use serde::{Deserialize, Serialize};

/// Read-only snapshot of a status effect on a unit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusEffectSnapshot {
    pub effect_type: String,
    pub remaining_ticks: u32,
    pub stacks: u32,
}

/// Read-only snapshot of an ability slot on a unit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbilitySnapshot {
    pub slot: u8,
    pub id: String,
    pub cooldown_remaining: u32,
    pub ready: bool,
}

/// Read-only snapshot of a unit's state. Pure data, no ECS references.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitSnapshot {
    pub id: EntityId,
    pub kind: UnitKind,
    pub pos: GridPos,
    pub world_pos: WorldPos,
    pub owner: u8,
    pub health_current: Fixed,
    pub health_max: Fixed,
    pub speed: Fixed,
    pub attack_damage: Fixed,
    pub attack_range: Fixed,
    pub attack_speed: u32,
    pub attack_type: AttackType,
    pub is_moving: bool,
    pub is_attacking: bool,
    pub in_combat: bool,
    pub is_idle: bool,
    pub is_dead: bool,
    pub is_gathering: bool,
    pub status_effects: Vec<StatusEffectSnapshot>,
    pub abilities: Vec<AbilitySnapshot>,
}

/// Read-only snapshot of a building's state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildingSnapshot {
    pub id: EntityId,
    pub kind: BuildingKind,
    pub pos: GridPos,
    pub owner: u8,
    pub health_current: Fixed,
    pub health_max: Fixed,
    pub under_construction: bool,
    pub construction_progress: f32,
    pub production_queue: Vec<UnitKind>,
    pub research_queue: Vec<String>,
}

/// Read-only snapshot of a resource deposit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSnapshot {
    pub id: EntityId,
    pub resource_type: ResourceType,
    pub pos: GridPos,
    pub remaining: u32,
}

/// Complete game state snapshot for a specific player's perspective.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameStateSnapshot {
    pub tick: u64,
    pub map_width: u32,
    pub map_height: u32,
    pub player_id: u8,
    pub my_units: Vec<UnitSnapshot>,
    pub enemy_units: Vec<UnitSnapshot>,
    pub my_buildings: Vec<BuildingSnapshot>,
    pub enemy_buildings: Vec<BuildingSnapshot>,
    pub resource_deposits: Vec<ResourceSnapshot>,
    pub my_resources: PlayerResourceState,
}

impl GameStateSnapshot {
    /// Find a unit by EntityId across both my_units and enemy_units.
    pub fn unit_by_id(&self, id: EntityId) -> Option<&UnitSnapshot> {
        self.my_units
            .iter()
            .chain(self.enemy_units.iter())
            .find(|u| u.id == id)
    }

    /// Find a building by EntityId across both my and enemy buildings.
    pub fn building_by_id(&self, id: EntityId) -> Option<&BuildingSnapshot> {
        self.my_buildings
            .iter()
            .chain(self.enemy_buildings.iter())
            .find(|b| b.id == id)
    }
}

/// Build a complete game state snapshot from the ECS World for a given player.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn build_snapshot(
    tick: u64,
    map_width: u32,
    map_height: u32,
    player_id: u8,
    player_resources: &PlayerResources,
    units: &[(
        Entity,
        &Position,
        &Owner,
        &UnitType,
        &Health,
        &MovementSpeed,
        Option<&AttackStats>,
        Option<&AttackTypeMarker>,
        Option<&MoveTarget>,
        Option<&AttackTarget>,
        Option<&Path>,
        Option<&Gathering>,
        Option<&ChasingTarget>,
        Option<&AttackMoveTarget>,
        Option<&Dead>,
        Option<&StatusEffects>,
        Option<&AbilitySlots>,
    )],
    buildings: &[(
        Entity,
        &Position,
        &Owner,
        &Building,
        &Health,
        Option<&UnderConstruction>,
        Option<&ProductionQueue>,
        Option<&ResearchQueue>,
    )],
    deposits: &[(Entity, &Position, &ResourceDeposit)],
) -> GameStateSnapshot {
    let mut my_units = Vec::new();
    let mut enemy_units = Vec::new();

    for &(
        entity,
        pos,
        owner,
        unit_type,
        health,
        speed,
        attack_stats,
        attack_type_marker,
        move_target,
        attack_target,
        path,
        gathering,
        chasing,
        attack_move,
        dead,
        status_effects,
        ability_slots,
    ) in units
    {
        let is_moving = move_target.is_some() || path.is_some() || chasing.is_some();
        let is_attacking = attack_target.is_some() || attack_move.is_some();
        let in_combat = attack_target.is_some();
        let is_dead = dead.is_some();
        let is_idle = !is_moving && !is_attacking && !is_dead && gathering.is_none();

        let (atk_damage, atk_range, atk_speed) = attack_stats
            .map(|s| (s.damage, s.range, s.attack_speed))
            .unwrap_or((Fixed::ZERO, Fixed::ZERO, 0));

        let atk_type = attack_type_marker
            .map(|m| m.attack_type)
            .unwrap_or(AttackType::Melee);

        let se_snaps = status_effects
            .map(|se| {
                se.effects
                    .iter()
                    .filter(|e| e.remaining_ticks > 0)
                    .map(|e| StatusEffectSnapshot {
                        effect_type: format!("{:?}", e.effect),
                        remaining_ticks: e.remaining_ticks,
                        stacks: e.stacks,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let ability_snaps = ability_slots
            .map(|slots| {
                slots
                    .slots
                    .iter()
                    .enumerate()
                    .map(|(i, state)| AbilitySnapshot {
                        slot: i as u8,
                        id: format!("{:?}", state.id),
                        cooldown_remaining: state.cooldown_remaining,
                        ready: state.is_ready(),
                    })
                    .collect()
            })
            .unwrap_or_else(|| {
                // Fall back to unit_abilities lookup for units without AbilitySlots component
                let ids = unit_abilities(unit_type.kind);
                ids.iter()
                    .enumerate()
                    .map(|(i, id)| AbilitySnapshot {
                        slot: i as u8,
                        id: format!("{:?}", id),
                        cooldown_remaining: 0,
                        ready: true,
                    })
                    .collect()
            });

        let snap = UnitSnapshot {
            id: EntityId::from_entity(entity),
            kind: unit_type.kind,
            pos: pos.world.to_grid(),
            world_pos: pos.world,
            owner: owner.player_id,
            health_current: health.current,
            health_max: health.max,
            speed: speed.speed,
            attack_damage: atk_damage,
            attack_range: atk_range,
            attack_speed: atk_speed,
            attack_type: atk_type,
            is_moving,
            is_attacking,
            in_combat,
            is_idle,
            is_dead,
            is_gathering: gathering.is_some(),
            status_effects: se_snaps,
            abilities: ability_snaps,
        };

        if owner.player_id == player_id {
            my_units.push(snap);
        } else {
            enemy_units.push(snap);
        }
    }

    let mut my_buildings = Vec::new();
    let mut enemy_buildings = Vec::new();

    for &(
        entity,
        pos,
        owner,
        building,
        health,
        under_construction,
        production_queue,
        research_queue,
    ) in buildings
    {
        let (is_constructing, progress) = under_construction
            .map(|uc| (true, uc.progress_f32()))
            .unwrap_or((false, 1.0));

        let queue = production_queue
            .map(|pq| pq.queue.iter().map(|(kind, _)| *kind).collect())
            .unwrap_or_default();

        let rq = research_queue
            .map(|rq| {
                rq.queue
                    .iter()
                    .map(|(upgrade, _)| format!("{}", upgrade))
                    .collect()
            })
            .unwrap_or_default();

        let snap = BuildingSnapshot {
            id: EntityId::from_entity(entity),
            kind: building.kind,
            pos: pos.world.to_grid(),
            owner: owner.player_id,
            health_current: health.current,
            health_max: health.max,
            under_construction: is_constructing,
            construction_progress: progress,
            production_queue: queue,
            research_queue: rq,
        };

        if owner.player_id == player_id {
            my_buildings.push(snap);
        } else {
            enemy_buildings.push(snap);
        }
    }

    let resource_deposits: Vec<ResourceSnapshot> = deposits
        .iter()
        .map(|&(entity, pos, deposit)| ResourceSnapshot {
            id: EntityId::from_entity(entity),
            resource_type: deposit.resource_type,
            pos: pos.world.to_grid(),
            remaining: deposit.remaining,
        })
        .collect();

    let my_resources = player_resources
        .players
        .get(player_id as usize)
        .cloned()
        .unwrap_or_default();

    GameStateSnapshot {
        tick,
        map_width,
        map_height,
        player_id,
        my_units,
        enemy_units,
        my_buildings,
        enemy_buildings,
        resource_deposits,
        my_resources,
    }
}

/// Build a snapshot for `player_id` straight from a `World` (the live client's,
/// or a headless sim's). Omniscient: it holds every unit; see
/// [`GameStateSnapshot::fog_filtered`] for what a player could see.
/// Everybody in it goes by their number (`crate::numbers`).
pub fn snapshot_from_world(world: &mut World, player_id: u8) -> GameStateSnapshot {
    let tick = world
        .get_resource::<cc_sim::resources::SimClock>()
        .map_or(0, |c| c.tick);
    let (width, height) = world
        .get_resource::<cc_sim::resources::MapResource>()
        .map_or((0, 0), |m| (m.map.width, m.map.height));
    let player_resources = PlayerResources {
        players: world
            .get_resource::<PlayerResources>()
            .map(|r| r.players.clone())
            .unwrap_or_default(),
    };
    let mut units = world.query_filtered::<(
        Entity,
        &Position,
        &Owner,
        &UnitType,
        &Health,
        &MovementSpeed,
        Option<&AttackStats>,
        Option<&AttackTypeMarker>,
        Option<&MoveTarget>,
        Option<&AttackTarget>,
        Option<&Path>,
        Option<&Gathering>,
        (
            Option<&ChasingTarget>,
            Option<&AttackMoveTarget>,
            Option<&Dead>,
            Option<&StatusEffects>,
            Option<&AbilitySlots>,
        ),
    ), With<UnitType>>();
    let mut buildings = world.query_filtered::<(
        Entity,
        &Position,
        &Owner,
        &Building,
        &Health,
        Option<&UnderConstruction>,
        Option<&ProductionQueue>,
        Option<&ResearchQueue>,
    ), With<Building>>();
    let mut deposits = world.query::<(Entity, &Position, &ResourceDeposit)>();
    let world = &*world;
    let unit_data: Vec<_> = units
        .iter(world)
        .map(|(e, pos, own, ut, hp, spd, atk, atk_type, mt, at, path, gath, (chase, amove, dead, se, abs))| {
            (e, pos, own, ut, hp, spd, atk, atk_type, mt, at, path, gath, chase, amove, dead, se, abs)
        })
        .collect();
    let building_data: Vec<_> = buildings.iter(world).collect();
    let deposit_data: Vec<_> = deposits.iter(world).collect();
    let mut snap = build_snapshot(
        tick,
        width,
        height,
        player_id,
        &player_resources,
        &unit_data,
        &building_data,
        &deposit_data,
    );
    crate::numbers::give_numbers(&mut snap, |e| world.get(e));
    snap
}

/// Chebyshev sight radius of a unit and of a building, in tiles: the script
/// API's sight (`ctx:is_visible`, enemy memory) and the commander's.
pub const SIGHT_RANGE_UNIT: i32 = 8;
pub const SIGHT_RANGE_BUILDING: i32 = 6;

/// Tiles of sight a mission's dense fog takes away right now (0 when clear).
pub fn sight_loss(world: &World) -> i32 {
    fog_sight_loss(world.get_resource::<cc_sim::campaign::mutator_state::FogState>())
}

/// [`sight_loss`] from the fog resource, for systems that hold it.
pub fn fog_sight_loss(fog: Option<&cc_sim::campaign::mutator_state::FogState>) -> i32 {
    fog.filter(|f| !f.currently_clear)
        .map_or(0, |f| f.vision_reduction as i32)
}

/// What `player_id` could see now: the snapshot, fog filtered, with dense fog
/// shrinking every sight radius.
pub fn visible_snapshot(world: &mut World, player_id: u8) -> GameStateSnapshot {
    let loss = sight_loss(world);
    snapshot_from_world(world, player_id).fog_filtered(loss)
}

impl GameStateSnapshot {
    /// Whether any living own unit or own building sees `pos`, with each
    /// sight radius shortened by `sight_loss` tiles.
    pub fn sees(&self, pos: GridPos, sight_loss: i32) -> bool {
        let near = |p: GridPos, r: i32| (p.x - pos.x).abs().max((p.y - pos.y).abs()) <= r - sight_loss;
        self.my_units
            .iter()
            .any(|u| !u.is_dead && near(u.pos, SIGHT_RANGE_UNIT))
            || self
                .my_buildings
                .iter()
                .any(|b| near(b.pos, SIGHT_RANGE_BUILDING))
    }

    /// The snapshot a player could see: enemy units and buildings outside every
    /// own unit's and building's sight are dropped. Deposits stay (the map is known).
    pub fn fog_filtered(mut self, sight_loss: i32) -> Self {
        let enemy_units = std::mem::take(&mut self.enemy_units);
        let enemy_buildings = std::mem::take(&mut self.enemy_buildings);
        self.enemy_units = enemy_units
            .into_iter()
            .filter(|u| self.sees(u.pos, sight_loss))
            .collect();
        self.enemy_buildings = enemy_buildings
            .into_iter()
            .filter(|b| self.sees(b.pos, sight_loss))
            .collect();
        self
    }
}

/// Summarize a snapshot into a compact text description for the LLM.
pub fn summarize_snapshot(snap: &GameStateSnapshot) -> String {
    let mut s = format!(
        "Tick: {} | Map: {}x{} | Player: {}\n",
        snap.tick, snap.map_width, snap.map_height, snap.player_id
    );
    s.push_str(&format!(
        "Resources: Food={}, GPU={}, NFTs={}, Supply={}/{}\n",
        snap.my_resources.food,
        snap.my_resources.gpu_cores,
        snap.my_resources.nfts,
        snap.my_resources.supply,
        snap.my_resources.supply_cap,
    ));

    // Unit summary by kind
    let mut unit_counts = std::collections::HashMap::new();
    for u in &snap.my_units {
        if !u.is_dead {
            *unit_counts.entry(format!("{:?}", u.kind)).or_insert(0u32) += 1;
        }
    }
    if !unit_counts.is_empty() {
        s.push_str("My units: ");
        let parts: Vec<String> = unit_counts
            .iter()
            .map(|(k, v)| format!("{}x{}", v, k))
            .collect();
        s.push_str(&parts.join(", "));
        s.push('\n');
    } else {
        s.push_str("My units: none\n");
    }

    // Enemy summary
    let alive_enemies = snap.enemy_units.iter().filter(|u| !u.is_dead).count();
    if alive_enemies > 0 {
        s.push_str(&format!("Visible enemies: {}\n", alive_enemies));
    } else {
        s.push_str("Visible enemies: none\n");
    }

    // Buildings
    let my_buildings: Vec<String> = snap
        .my_buildings
        .iter()
        .map(|b| {
            if b.under_construction {
                format!("{:?}(building)", b.kind)
            } else {
                format!("{:?}", b.kind)
            }
        })
        .collect();
    if !my_buildings.is_empty() {
        s.push_str(&format!("My buildings: {}\n", my_buildings.join(", ")));
    }

    let enemy_buildings = snap.enemy_buildings.len();
    if enemy_buildings > 0 {
        s.push_str(&format!("Visible enemy buildings: {}\n", enemy_buildings));
    }

    // Deposits
    let deposits = snap.resource_deposits.len();
    if deposits > 0 {
        s.push_str(&format!("Resource deposits: {}\n", deposits));
    }

    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::make_unit as make_unit_snapshot;

    #[test]
    fn snapshot_unit_by_id_finds_own_units() {
        let snap = GameStateSnapshot {
            tick: 0,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![make_unit_snapshot(1, UnitKind::Hisser, 5, 5, 0)],
            enemy_units: vec![make_unit_snapshot(2, UnitKind::Chonk, 10, 10, 1)],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![],
            my_resources: PlayerResourceState::default(),
        };

        assert!(snap.unit_by_id(EntityId(1)).is_some());
        assert_eq!(snap.unit_by_id(EntityId(1)).unwrap().kind, UnitKind::Hisser);
    }

    #[test]
    fn snapshot_unit_by_id_finds_enemy_units() {
        let snap = GameStateSnapshot {
            tick: 0,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![make_unit_snapshot(1, UnitKind::Hisser, 5, 5, 0)],
            enemy_units: vec![make_unit_snapshot(2, UnitKind::Chonk, 10, 10, 1)],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![],
            my_resources: PlayerResourceState::default(),
        };

        assert!(snap.unit_by_id(EntityId(2)).is_some());
        assert_eq!(snap.unit_by_id(EntityId(2)).unwrap().kind, UnitKind::Chonk);
    }

    #[test]
    fn snapshot_unit_by_id_returns_none_for_missing() {
        let snap = GameStateSnapshot {
            tick: 0,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![],
            enemy_units: vec![],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![],
            my_resources: PlayerResourceState::default(),
        };

        assert!(snap.unit_by_id(EntityId(999)).is_none());
    }

    #[test]
    fn unit_idle_detection() {
        let mut unit = make_unit_snapshot(1, UnitKind::Pawdler, 0, 0, 0);
        assert!(unit.is_idle);

        unit.is_moving = true;
        unit.is_idle = false;
        assert!(!unit.is_idle);
    }

    #[test]
    fn unit_snapshot_captures_status_effects() {
        let mut unit = make_unit_snapshot(1, UnitKind::Hisser, 5, 5, 0);
        unit.status_effects = vec![
            StatusEffectSnapshot {
                effect_type: "Corroded".into(),
                remaining_ticks: 30,
                stacks: 2,
            },
            StatusEffectSnapshot {
                effect_type: "Stunned".into(),
                remaining_ticks: 10,
                stacks: 1,
            },
        ];

        assert_eq!(unit.status_effects.len(), 2);
        assert_eq!(unit.status_effects[0].effect_type, "Corroded");
        assert_eq!(unit.status_effects[0].remaining_ticks, 30);
        assert_eq!(unit.status_effects[0].stacks, 2);
        assert_eq!(unit.status_effects[1].effect_type, "Stunned");
    }

    #[test]
    fn unit_snapshot_empty_status_effects_when_missing() {
        let unit = make_unit_snapshot(1, UnitKind::Hisser, 5, 5, 0);
        assert!(unit.status_effects.is_empty());
    }

    #[test]
    fn unit_snapshot_captures_ability_cooldowns() {
        let mut unit = make_unit_snapshot(1, UnitKind::Hisser, 5, 5, 0);
        unit.abilities = vec![
            AbilitySnapshot {
                slot: 0,
                id: "CorrosiveSpit".into(),
                cooldown_remaining: 0,
                ready: true,
            },
            AbilitySnapshot {
                slot: 1,
                id: "DisgustMortar".into(),
                cooldown_remaining: 15,
                ready: false,
            },
        ];

        assert_eq!(unit.abilities.len(), 2);
        assert!(unit.abilities[0].ready);
        assert_eq!(unit.abilities[0].id, "CorrosiveSpit");
        assert!(!unit.abilities[1].ready);
        assert_eq!(unit.abilities[1].cooldown_remaining, 15);
    }

    #[test]
    fn unit_snapshot_empty_abilities_when_missing() {
        let unit = make_unit_snapshot(1, UnitKind::Hisser, 5, 5, 0);
        assert!(unit.abilities.is_empty());
    }

    #[test]
    fn building_snapshot_captures_research_queue() {
        let building = BuildingSnapshot {
            id: EntityId(10),
            kind: BuildingKind::ScratchingPost,
            pos: GridPos::new(5, 5),
            owner: 0,
            health_current: cc_core::math::fixed_from_i32(500),
            health_max: cc_core::math::fixed_from_i32(500),
            under_construction: false,
            construction_progress: 1.0,
            production_queue: vec![],
            research_queue: vec!["SharperClaws".into(), "ThickerFur".into()],
        };

        assert_eq!(building.research_queue.len(), 2);
        assert_eq!(building.research_queue[0], "SharperClaws");
        assert_eq!(building.research_queue[1], "ThickerFur");
    }

    #[test]
    fn building_snapshot_empty_research_queue() {
        let building = BuildingSnapshot {
            id: EntityId(10),
            kind: BuildingKind::ScratchingPost,
            pos: GridPos::new(5, 5),
            owner: 0,
            health_current: cc_core::math::fixed_from_i32(500),
            health_max: cc_core::math::fixed_from_i32(500),
            under_construction: false,
            construction_progress: 1.0,
            production_queue: vec![],
            research_queue: vec![],
        };

        assert!(building.research_queue.is_empty());
    }
}
