//! The game's own skirmishes and missions without a screen, set up as the page
//! sets them up (`cc_client`'s `skirmish.rs` and `mission_loader.rs`): the same
//! bases, the same computer player, the same instincts of the player's army.

use std::collections::HashSet;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::commands::{CommandSource, EntityId, GameCommand};
use cc_core::components::*;
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map_format::ResourceKind;
use cc_core::mission::{MissionDefinition, MissionMap};
use cc_core::unit_stats::base_stats;

use super::{headless_sim_app, mission_map};
use crate::ai::fsm::{AiDifficulty, AiState, faction_map};
use crate::ai::head_start::{give_head_start, temper, who_begins};
use crate::campaign::mutator_state::{ControlRestrictions, FogState, MutatorState};
use crate::campaign::mutator_systems::mutator_init;
use crate::campaign::state::{CampaignPhase, CampaignState, Talk};
use crate::campaign::wave_spawner::mission_setup_system;
use crate::resources::{CommandQueue, PlayerResources, SpawnPositions};
use crate::systems::production_system::spawn_unit;

/// The seed the page plays every battle with (`SimRng::default`).
const SEED: u64 = 42;

/// A file in `assets/skirmish`.
#[derive(serde::Deserialize)]
pub struct SkirmishMap {
    pub name: String,
    pub map: MissionMap,
    /// Where each player's house stands, the human's first.
    pub homes: Vec<GridPos>,
    pub deposits: Vec<(ResourceKind, GridPos)>,
}

/// One base each. Player 0 is whoever gives orders, player 1 the computer.
pub fn skirmish(map: &SkirmishMap, mine: Faction, enemy: Faction, level: AiDifficulty) -> App {
    let mut app = headless_sim_app(mission_map(&map.map), SEED);
    let world = app.world_mut();
    world.init_resource::<Talk>();
    world.insert_resource(PlayerResources::default());
    world.insert_resource(AiState {
        player_id: 1,
        difficulty: level,
        profile: temper(enemy, level),
        fmap: faction_map(enemy),
        ..Default::default()
    });
    for (kind, at) in &map.deposits {
        let (resource_type, remaining) = match kind {
            ResourceKind::FishPond => (ResourceType::Food, 1500),
            ResourceKind::BerryBush => (ResourceType::Food, 800),
            ResourceKind::GpuDeposit => (ResourceType::GpuCores, 1000),
            ResourceKind::MonkeyMine => (ResourceType::Nft, 500),
        };
        world.spawn((
            Position { world: WorldPos::from_grid(*at) },
            Velocity::zero(),
            GridCell { pos: *at },
            ResourceDeposit { resource_type, remaining },
        ));
    }
    let mut positions = Vec::new();
    for (player_id, home) in (0u8..).zip(&map.homes) {
        let side = faction_map(if player_id == 0 { mine } else { enemy });
        let house = building_stats(side.hq);
        positions.push((player_id, *home));
        world.spawn((
            Position { world: WorldPos::from_grid(*home) },
            Velocity::zero(),
            GridCell { pos: *home },
            Owner { player_id },
            Building { kind: side.hq },
            Health { current: house.health, max: house.health },
            Producer,
            ProductionQueue::default(),
        ));
        let mut workers = Vec::new();
        let mut supply = 0;
        for (dx, dy, kind) in who_begins(&side) {
            let at = GridPos::new(home.x + dx, home.y + dy);
            if !world.resource::<crate::resources::MapResource>().map.is_passable(at) {
                continue;
            }
            supply += base_stats(kind).supply_cost;
            let unit = spawn_unit(&mut world.commands(), kind, player_id, at, &HashSet::new());
            world.flush();
            if kind == side.worker {
                workers.push(EntityId::from_entity(unit));
            }
        }
        let purse = &mut world.resource_mut::<PlayerResources>().players[player_id as usize];
        purse.supply_cap += house.supply_provided;
        purse.supply = supply;
        // The player's workers go for the nearest food at once.
        if player_id == 0 {
            let here = WorldPos::from_grid(*home);
            let mut ponds = world.query::<(Entity, &Position, &ResourceDeposit)>();
            let pond = ponds
                .iter(world)
                .filter(|(.., d)| d.resource_type == ResourceType::Food)
                .min_by_key(|(_, at, _)| (at.world.distance_squared(here), at.world.x, at.world.y))
                .map(|(pond, ..)| EntityId::from_entity(pond));
            if let Some(deposit) = pond {
                let order = GameCommand::GatherResource { unit_ids: workers, deposit };
                world.resource_mut::<CommandQueue>().push_sourced(Some(0), CommandSource::Script, order);
            }
        }
    }
    world.insert_resource(SpawnPositions { positions });
    give_head_start(world, 1, map.homes[1], &faction_map(enemy), level);
    app
}

/// A mission from its first tick, without its briefing.
pub fn mission(mission: MissionDefinition) -> Result<App, String> {
    let mut app = headless_sim_app(mission_map(&mission.map), SEED);
    let world = app.world_mut();
    for purse in world.resource_mut::<PlayerResources>().players.iter_mut() {
        purse.food = mission.player_setup.starting_food;
        purse.gpu_cores = mission.player_setup.starting_gpu;
        purse.nfts = mission.player_setup.starting_nfts;
    }
    world.insert_resource(AiState { player_id: mission.skirmish_ai_player.unwrap_or(1), ..Default::default() });
    world.resource_mut::<CampaignState>().load_mission(mission);
    world
        .run_system_once(
            |campaign: Res<CampaignState>,
             mut restrictions: ResMut<ControlRestrictions>,
             mut state: ResMut<MutatorState>,
             mut fog: ResMut<FogState>| {
                if let Some(mission) = &campaign.current_mission {
                    mutator_init(&campaign, mission, &mut restrictions, &mut state, &mut fog);
                }
            },
        )
        .map_err(|e| e.to_string())?;
    world.run_system_once(mission_setup_system).map_err(|e| e.to_string())?;
    world.resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
    Ok(app)
}
