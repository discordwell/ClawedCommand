//! Hairball: a wall of fur. Nobody walks through it, friend or foe, but one
//! can shoot over it, and enemies claw it away.

use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::components::{
    ChasingTarget, Dead, FurWall, GridCell, HeroIdentity, MoveTarget, Owner, Path, Position, Swims, UnderWater, UnitType,
};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_core::terrain::{FLAG_FUR, FactionId};
use cc_core::tuning::{FUR_CLAWS, FUR_LONGEST, FUR_TICKS, THICK_FUR};

use super::{CastTrick, Shown, TrickShown};
use crate::campaign::birds::Flies;
use crate::pathfinding;
use crate::resources::MapResource;

/// So near to the fur one claws at it, in tiles.
const CLAW: f32 = 1.7;

/// The open tile nearest to a place.
fn nearest_open(map: &GameMap, at: GridPos, reach: i32) -> Option<GridPos> {
    (-reach..=reach)
        .flat_map(|y| (-reach..=reach).map(move |x| (x * x + y * y, GridPos::new(at.x + x, at.y + y))))
        .filter(|(_, tile)| map.is_passable(*tile))
        .min_by_key(|(far, tile)| (*far, tile.y, tile.x))
        .map(|(_, tile)| tile)
}

/// One of the open tiles around a place, the one nearest to somebody.
fn beside_towards(map: &GameMap, at: GridPos, whom: GridPos) -> Option<GridPos> {
    let far = |t: GridPos| (t.x - whom.x).pow(2) + (t.y - whom.y).pow(2);
    (-2..=2)
        .flat_map(|y| (-2..=2).map(move |x| GridPos::new(at.x + x, at.y + y)))
        .filter(|tile| map.is_passable(*tile))
        .min_by_key(|tile| (far(*tile), tile.y, tile.x))
}

/// A way this near to where it was aimed is shut, in tiles: nobody hits the
/// middle of a bridge.
const NEAR_ENOUGH: i32 = 2;

/// The tiles a hairball from `from` at `at` shuts: the whole way where that is
/// narrow, as on a bridge, and else three in a row across the throw.
pub fn fur_tiles(map: &GameMap, from: GridPos, at: GridPos) -> Vec<GridPos> {
    let Some(middle) = nearest_open(map, at, 2) else { return Vec::new() };
    // All open tiles to both sides of one, up to where it is shut already.
    let row = |from: GridPos, (dx, dy): (i32, i32)| -> Vec<GridPos> {
        let step = |n: i32| GridPos::new(from.x + dx * n, from.y + dy * n);
        let reach = |side: i32| {
            let open = |n: &i32| {
                let (here, next) = (step(side * (n - 1)), step(side * n));
                map.is_passable(next) && map.can_move_between(here, next)
            };
            (1..=FUR_LONGEST).take_while(open).count() as i32
        };
        (-reach(-1)..=reach(1)).map(step).collect()
    };
    let across = if (at.x - from.x).abs() >= (at.y - from.y).abs() { (0, 1) } else { (1, 0) };
    let sides = [across, (across.1, across.0)];
    let narrow = (-NEAR_ENOUGH..=NEAR_ENOUGH)
        .flat_map(|n| sides.map(|(dx, dy)| (n, GridPos::new(middle.x + dy * n, middle.y + dx * n), (dx, dy))))
        .filter(|(_, tile, _)| map.is_passable(*tile))
        .map(|(n, tile, side)| (n, row(tile, side)))
        .filter(|(_, r)| r.len() as i32 <= FUR_LONGEST)
        .min_by_key(|(n, r)| (n.abs(), r.len()));
    if let Some((_, row)) = narrow {
        return row;
    }
    let beside = |t: &GridPos| (t.x - middle.x).abs() <= 1 && (t.y - middle.y).abs() <= 1;
    row(middle, across).into_iter().filter(beside).collect()
}

pub(super) fn throw(world: &mut World, cast: &CastTrick) {
    let map = &mut world.resource_mut::<MapResource>().map;
    let tiles = fur_tiles(map, cast.from.nearest_tile(), cast.at.nearest_tile());
    let Some(middle) = tiles.get(tiles.len() / 2).copied() else { return };
    for tile in &tiles {
        if let Some(tile) = map.get_mut(*tile) {
            tile.dynamic_flags |= FLAG_FUR;
        }
    }
    make_way(world, &tiles, cast);
    let at = WorldPos::from_grid(middle);
    // No animal has fur as thick as an otter's.
    let hero = world.get_entity(cast.caster).is_ok_and(|e| e.contains::<HeroIdentity>());
    let left = FUR_TICKS * if hero { THICK_FUR } else { 1 };
    world.spawn((Position { world: at }, GridCell { pos: middle }, FurWall { tiles, left, owner: cast.owner }));
    cast.show(world, Shown::FurThrown, at);
}

/// Who stood where the fur lies now steps beside it, friends to the side of the
/// one who threw it. Who was on the way through goes round it, or as near as it
/// lets them.
fn make_way(world: &mut World, fur: &[GridPos], cast: &CastTrick) {
    let map = world.resource::<MapResource>().map.clone();
    let mut units = world.query_filtered::<
        (Entity, &mut Position, &Owner, Option<&Path>, Has<Swims>),
        (With<UnitType>, Without<Dead>, Without<Flies>, Without<UnderWater>),
    >();
    let mut ways = Vec::new();
    for (unit, mut at, owner, path, swims) in units.iter_mut(world) {
        let here = at.world.nearest_tile();
        if (fur.contains(&here) || fur.contains(&at.world.to_grid()))
            && let Some(beside) = if owner.player_id == cast.owner {
                beside_towards(&map, here, cast.from.nearest_tile())
            } else {
                nearest_open(&map, here, 3)
            }
        {
            at.world = WorldPos::from_grid(beside);
        }
        let shut = path.filter(|p| p.waypoints.iter().any(|t| fur.contains(t)));
        if let Some(goal) = shut.and_then(|p| p.waypoints.back()) {
            let walker = FactionId::of_walker(owner.player_id, swims);
            ways.push((unit, pathfinding::find_way(&map, at.world.to_grid(), *goal, walker)));
        }
    }
    for (unit, way) in ways {
        let mut unit = world.entity_mut(unit);
        unit.remove::<(ChasingTarget, MoveTarget, Path)>();
        if let Some(way) = way {
            unit.insert((
                MoveTarget { target: WorldPos::from_grid(way[0]) },
                Path { waypoints: VecDeque::from(way) },
            ));
        }
    }
}

/// Fur goes by itself after a while, and sooner the more enemies claw at it.
pub fn fur_system(
    mut commands: Commands,
    mut map: ResMut<MapResource>,
    mut shown: MessageWriter<TrickShown>,
    mut walls: Query<(Entity, &Position, &mut FurWall)>,
    claws: Query<(&Position, &Owner), (With<UnitType>, Without<Dead>, Without<Flies>)>,
) {
    let near = Fixed::from_num(CLAW * CLAW);
    let mut gone = Vec::new();
    for (entity, at, mut wall) in walls.iter_mut() {
        let at_it = |place: &Position| {
            wall.tiles.iter().any(|t| place.world.distance_squared(WorldPos::from_grid(*t)) <= near)
        };
        let clawing = claws.iter().filter(|(place, owner)| owner.player_id != wall.owner && at_it(place)).count();
        wall.left = wall.left.saturating_sub(1 + clawing as u32 / FUR_CLAWS);
        if wall.left > 0 {
            continue;
        }
        gone.extend(wall.tiles.iter().copied());
        commands.entity(entity).despawn();
        shown.write(TrickShown { what: Shown::FurGone, from: at.world, at: at.world, by: wall.owner });
    }
    // Where two lie on each other the way is shut until both are gone.
    for at in gone {
        let more = walls.iter().any(|(.., wall)| wall.left > 0 && wall.tiles.contains(&at));
        if let Some(tile) = map.map.get_mut(at).filter(|_| !more) {
            tile.dynamic_flags &= !FLAG_FUR;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::terrain::TerrainType;

    /// A river from north to south with a bridge three tiles wide.
    fn river() -> GameMap {
        let mut map = GameMap::new(20, 20);
        for y in (0..20).filter(|y| !(8..11).contains(y)) {
            for x in 9..12 {
                map.get_mut(GridPos::new(x, y)).unwrap().terrain = TerrainType::Water;
            }
        }
        map
    }

    #[test]
    fn fur_shuts_a_whole_bridge_from_wherever_it_is_thrown() {
        let bridge: Vec<GridPos> = (8..11).map(|y| GridPos::new(10, y)).collect();
        for from in [GridPos::new(6, 9), GridPos::new(10, 4), GridPos::new(15, 14)] {
            assert_eq!(fur_tiles(&river(), from, GridPos::new(10, 9)), bridge, "from {from:?}");
        }
        // Aimed at the water beside it, too, or at its end.
        assert_eq!(fur_tiles(&river(), GridPos::new(6, 9), GridPos::new(10, 12)), bridge);
        let end: Vec<GridPos> = bridge.iter().map(|t| GridPos::new(9, t.y)).collect();
        assert_eq!(fur_tiles(&river(), GridPos::new(4, 9), GridPos::new(7, 9)), end);
    }

    /// Regression: the first of two hairballs on one bridge took the other's
    /// wall along when it went.
    #[test]
    fn two_on_one_bridge_hold_until_both_are_gone() {
        let mut app = App::new();
        let bridge: Vec<GridPos> = (8..11).map(|y| GridPos::new(10, y)).collect();
        app.insert_resource(MapResource { map: river() }).add_message::<TrickShown>().add_systems(Update, fur_system);
        for left in [1, 2] {
            let fur = FurWall { tiles: bridge.clone(), left, owner: 0 };
            app.world_mut().spawn((Position { world: WorldPos::from_grid(bridge[1]) }, fur));
        }
        for at in &bridge {
            app.world_mut().resource_mut::<MapResource>().map.get_mut(*at).unwrap().dynamic_flags |= FLAG_FUR;
        }
        app.update();
        let open = |app: &App| app.world().resource::<MapResource>().map.is_passable(bridge[1]);
        assert!(!open(&app), "the second one still lies there");
        app.update();
        assert!(open(&app));
    }

    #[test]
    fn in_the_open_it_lies_across_the_throw() {
        let map = GameMap::new(20, 20);
        let tiles = |from| fur_tiles(&map, from, GridPos::new(10, 10));
        assert_eq!(tiles(GridPos::new(6, 11)), [9, 10, 11].map(|y| GridPos::new(10, y)));
        assert_eq!(tiles(GridPos::new(10, 14)), [9, 10, 11].map(|x| GridPos::new(x, 10)));
    }
}
