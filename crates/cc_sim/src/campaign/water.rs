//! Water as Croak knows it (`MissionDefinition::swim`): who swims, who is under,
//! and floods that come and go.

use bevy::prelude::*;
use std::collections::VecDeque;

use cc_core::commands::GameCommand;
use cc_core::components::{
    AttackMoveTarget, AttackTarget, Backdrop, ChasingTarget, Dead, Downed, Health, HeroIdentity,
    HoldPosition, MoveTarget, Owner, Path, Position, Swims, UnderWater, UnitKind, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::hero::HeroId;
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_core::mission::Tide;
use cc_core::terrain::{FLAG_WADED, FLAG_WATER_CONVERTED, FactionId, TerrainType};

use crate::pathfinding;
use crate::resources::{CommandQueue, MapResource};

use super::instincts;
use super::state::CampaignState;

/// What a step through water costs a swimmer: less than one on land.
pub const SWIMMING_COST: f32 = 0.72;
/// How much of its health a swimmer gets back in the water, a tick.
const CLOSING_WOUNDS: f32 = 0.0035;
/// How much of its health somebody who cannot swim loses in a flood, a tick.
const SWEPT_AWAY: f32 = 0.12;
/// How fast a flood runs over the ground, in tiles a tick.
const FLOOD_SPEED: f32 = 0.9;

/// Water on its way.
#[derive(Debug, Clone, PartialEq)]
pub struct Flood {
    pub spring: GridPos,
    pub from: GridPos,
    pub to: GridPos,
    pub tide: Tide,
    /// How far from the spring it is by now, in tiles.
    pub reach: f32,
}

/// Was sent together with somebody who cannot swim, and takes their way.
#[derive(Component)]
pub struct OnFoot;

pub fn swims(kind: UnitKind, hero: Option<HeroId>) -> bool {
    use UnitKind::*;
    match hero {
        Some(hero) => matches!(hero, HeroId::Kelpie | HeroId::TheEternal),
        None => matches!(
            kind,
            Ponderer
                | Regeneron
                | Broodmother
                | Gulper
                | Eftsaber
                | Croaker
                | Leapfrog
                | Shellwarden
                | Bogwhisper
                | MurkCommander
        ),
    }
}

/// Whoever just came and is at home in the water is told so.
pub fn learn_to_swim_system(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    new: Query<(Entity, &UnitType, Option<&HeroIdentity>), Added<UnitType>>,
) {
    if !campaign.current_mission.as_ref().is_some_and(|m| m.swim) {
        return;
    }
    for (unit, kind, hero) in new.iter() {
        if swims(kind.kind, hero.map(|h| h.hero_id)) {
            commands.entity(unit).insert(Swims);
        }
    }
}

/// Orders to swimmers go through the water, unless they go with others. Everybody
/// else gets what is left of the order.
pub fn swim_orders_system(
    mut commands: Commands,
    map: Res<MapResource>,
    mut queue: ResMut<CommandQueue>,
    swimmers: Query<(&Owner, &Position, Has<OnFoot>), (With<Swims>, Without<Downed>)>,
) {
    if swimmers.is_empty() {
        return;
    }
    for order in queue.commands.iter_mut() {
        let issuer = order.player_id;
        let (ids, target, fight) = match &mut order.command {
            GameCommand::Move { unit_ids, target } => (unit_ids, *target, false),
            GameCommand::AttackMove { unit_ids, target } => (unit_ids, *target, true),
            _ => continue,
        };
        ids.retain(|id| {
            let unit = Entity::from_bits(id.0);
            let Ok((owner, pos, on_foot)) = swimmers.get(unit) else {
                return true;
            };
            if on_foot && map.map.is_passable(pos.world.to_grid()) && map.map.is_passable(target) {
                return true;
            }
            if issuer.is_some_and(|player| player != owner.player_id) {
                return true;
            }
            commands.entity(unit).remove::<(MoveTarget, Path)>();
            let from = pos.world.to_grid();
            instincts::send_as(&mut commands, &map.map, unit, from, target, FactionId::Croak, fight);
            false
        });
    }
    queue.commands.retain(|order| !order.command.unit_ids().is_some_and(|ids| ids.is_empty()));
}

fn is_deep(map: &GameMap, at: GridPos) -> bool {
    map.terrain_at(at) == Some(TerrainType::Water)
}

/// Swimmers heal in the water, and who keeps still where it is deep is under.
#[allow(clippy::type_complexity)]
pub fn in_the_water_system(
    mut commands: Commands,
    map: Res<MapResource>,
    mut swimmers: Query<
        (
            Entity,
            &Position,
            &mut Health,
            Has<UnderWater>,
            (Has<MoveTarget>, Has<AttackTarget>, Has<HoldPosition>),
        ),
        (With<Swims>, Without<Dead>, Without<Downed>, Without<Backdrop>),
    >,
) {
    for (unit, pos, mut health, under, (moves, fights, holds)) in swimmers.iter_mut() {
        let at = pos.world.to_grid();
        let deep = is_deep(&map.map, at);
        if (deep || map.map.terrain_at(at) == Some(TerrainType::Shallows))
            && health.current < health.max
        {
            let more = health.max * Fixed::from_num(CLOSING_WOUNDS);
            health.current = (health.current + more).min(health.max);
        }
        let dives = deep && !moves && !fights && !holds;
        if dives && !under {
            commands.entity(unit).insert(UnderWater);
        } else if under && !dives {
            commands.entity(unit).remove::<UnderWater>();
        }
    }
}

/// The floods of this tick run on, and take whoever cannot swim.
#[allow(clippy::type_complexity)]
pub fn flood_system(
    mut commands: Commands,
    mut map: ResMut<MapResource>,
    mut campaign: ResMut<CampaignState>,
    mut walkers: Query<
        (Entity, &Position, &Owner, &mut Health, Option<&Path>),
        (With<UnitType>, Without<Swims>, Without<Dead>, Without<Backdrop>),
    >,
) {
    let mut floods = std::mem::take(&mut campaign.floods);
    for flood in &mut floods {
        flood.reach += FLOOD_SPEED;
        run_on(&mut map.map, flood);
    }
    let ran = !floods.is_empty();
    floods.retain(|f| {
        let (w, h) = ((f.to.x - f.from.x) as f32, (f.to.y - f.from.y) as f32);
        f.reach < w.hypot(h) + 2.0
    });
    campaign.floods = floods;

    let came = |map: &GameMap, at: GridPos| {
        map.get(at).is_some_and(|t| t.dynamic_flags & FLAG_WATER_CONVERTED != 0)
    };
    for (unit, pos, owner, mut health, path) in walkers.iter_mut() {
        let here = pos.world.to_grid();
        if came(&map.map, here) {
            let less = health.max * Fixed::from_num(SWEPT_AWAY);
            health.current -= less;
            commands.entity(unit).remove::<(AttackTarget, ChasingTarget)>();
            continue;
        }
        // Who sees the water before them stops and looks for another way.
        if !ran || !path.is_some_and(|p| p.waypoints.iter().any(|t| came(&map.map, *t))) {
            continue;
        }
        let goal = path.and_then(|p| p.waypoints.back().copied()).unwrap_or(here);
        let mut unit = commands.entity(unit);
        unit.remove::<(ChasingTarget, MoveTarget, Path)>();
        let faction = FactionId::for_player(owner.player_id);
        if let Some(way) = pathfinding::find_path(&map.map, here, goal, faction) {
            unit.insert(MoveTarget { target: WorldPos::from_grid(way[0]) });
            unit.insert(Path { waypoints: VecDeque::from(way) });
        } else {
            unit.remove::<AttackMoveTarget>();
        }
    }
}

fn run_on(map: &mut GameMap, flood: &Flood) {
    let level = map.elevation_at(flood.spring);
    for y in flood.from.y..=flood.to.y {
        for x in flood.from.x..=flood.to.x {
            let (dx, dy) = ((x - flood.spring.x) as f32, (y - flood.spring.y) as f32);
            if dx.hypot(dy) > flood.reach {
                continue;
            }
            let Some(tile) = map.get_mut(GridPos::new(x, y)) else { continue };
            if tile.elevation > level || !tile.terrain.base_passable() || tile.terrain == TerrainType::Ramp {
                continue;
            }
            let flags = tile.dynamic_flags & !(FLAG_WATER_CONVERTED | FLAG_WADED);
            tile.dynamic_flags = flags
                | match flood.tide {
                    Tide::Deep => FLAG_WATER_CONVERTED,
                    Tide::Shallow => FLAG_WADED,
                    Tide::Out => 0,
                };
        }
    }
}
