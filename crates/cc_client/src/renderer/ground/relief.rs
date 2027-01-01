//! Where the ground lies: how high every point of the map is drawn, and which
//! point of the map is under the mouse.
//!
//! The simulation knows three flat levels. On the screen a ramp slopes from one
//! level to the next, so its height comes from its corners. Tile (x, y) covers
//! x - 0.5 to x + 0.5 and y - 0.5 to y + 0.5; the corner (cx, cy) is the point
//! (cx - 0.5, cy - 0.5), shared by the four tiles around it.

use bevy::prelude::*;

use cc_core::coords::{GridPos, ScreenPos, WorldPos, screen_to_world, world_to_screen};
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_core::terrain::{ELEVATION_PIXEL_OFFSET, MAX_ELEVATION, TerrainType};

/// The corners of a tile as steps from its first one: back, right, front, left
/// on the screen.
pub const CORNERS: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];

pub fn is_slope(kind: TerrainType) -> bool {
    matches!(kind, TerrainType::Ramp | TerrainType::Steps)
}

/// Kinds that stand up from the ground they are on.
pub fn is_solid(kind: TerrainType) -> bool {
    matches!(kind, TerrainType::Rock | TerrainType::DryWall | TerrainType::Facade)
}

fn level(elevation: u8) -> f32 {
    f32::from(elevation) * ELEVATION_PIXEL_OFFSET
}

/// Height of a corner that at least one slope touches: that of the highest flat
/// ground there, so a slope always meets the ground it leads up to.
fn slope_corner(map: &GameMap, cx: i32, cy: i32) -> f32 {
    let mut flat: Option<u8> = None;
    let (mut sum, mut slopes) = (0.0, 0.0);
    for (dx, dy) in CORNERS {
        let Some(tile) = map.get(GridPos::new(cx - dx, cy - dy)) else {
            continue;
        };
        if is_slope(tile.terrain) {
            sum += level(tile.elevation);
            slopes += 1.0;
        } else if !is_solid(tile.terrain) {
            flat = flat.max(Some(tile.elevation));
        }
    }
    flat.map_or(if slopes > 0.0 { sum / slopes } else { 0.0 }, level)
}

/// Heights in pixels of a tile's four corners, in the order of [`CORNERS`].
pub fn corner_heights(map: &GameMap, x: i32, y: i32) -> [f32; 4] {
    let Some(tile) = map.get(GridPos::new(x, y)) else {
        return [0.0; 4];
    };
    let own = level(tile.elevation);
    if !is_slope(tile.terrain) {
        return [own; 4];
    }
    CORNERS.map(|(dx, dy)| {
        slope_corner(map, x + dx, y + dy)
            .clamp(own - ELEVATION_PIXEL_OFFSET, own + ELEVATION_PIXEL_OFFSET)
    })
}

/// The tile drawn under a point of the map.
pub fn tile_at(at: WorldPos) -> GridPos {
    let half = Fixed::from_num(0.5);
    WorldPos::new(at.x + half, at.y + half).to_grid()
}

/// How many pixels the ground under a point of the map is raised on the screen.
pub fn height_at(map: &GameMap, at: WorldPos) -> f32 {
    let tile = tile_at(at);
    if !map.terrain_at(tile).is_some_and(is_slope) {
        return level(map.elevation_at(tile));
    }
    let [back, right, front, left] = corner_heights(map, tile.x, tile.y);
    let u = at.x.to_num::<f32>() - tile.x as f32 + 0.5;
    let v = at.y.to_num::<f32>() - tile.y as f32 + 0.5;
    (back * (1.0 - u) + right * u) * (1.0 - v) + (left * (1.0 - u) + front * u) * v
}

/// Bevy position (y up) of something standing on the ground at a map point.
pub fn on_ground(map: &GameMap, at: WorldPos) -> Vec2 {
    let s = world_to_screen(at);
    Vec2::new(s.x, -s.y + height_at(map, at))
}

/// The map point drawn at a Bevy position: the first ground met going down from
/// the highest level. Walls, rocks and house blocks count only when there is no
/// other ground at that place: nobody can go there, and the floor right behind a
/// wall must take clicks.
pub fn pick(map: &GameMap, at: Vec2) -> WorldPos {
    const STEP: f32 = 2.0;
    let mut solid = None;
    let mut height = level(MAX_ELEVATION);
    loop {
        let point = screen_to_world(ScreenPos { x: at.x, y: height - at.y });
        if height_at(map, point) >= height {
            if !map.terrain_at(tile_at(point)).is_some_and(is_solid) {
                return point;
            }
            solid = solid.or(Some(point));
        }
        if height <= 0.0 {
            return solid.unwrap_or(point);
        }
        height = (height - STEP).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Low ground, a ramp at x = 4, high ground from x = 5.
    fn hillside() -> GameMap {
        let mut map = GameMap::new(10, 10);
        for y in 0..10 {
            map.get_mut(GridPos::new(4, y)).unwrap().terrain = TerrainType::Ramp;
            for x in 5..10 {
                map.get_mut(GridPos::new(x, y)).unwrap().elevation = 1;
            }
        }
        map
    }

    fn at(x: f32, y: f32) -> WorldPos {
        WorldPos::new(Fixed::from_num(x), Fixed::from_num(y))
    }

    #[test]
    fn a_ramp_joins_the_two_levels() {
        let map = hillside();
        assert_eq!(height_at(&map, at(3.4, 5.0)), 0.0);
        assert!((height_at(&map, at(4.0, 5.0)) - ELEVATION_PIXEL_OFFSET / 2.0).abs() < 0.1);
        assert_eq!(height_at(&map, at(5.0, 5.0)), ELEVATION_PIXEL_OFFSET);
    }

    #[test]
    fn a_click_lands_on_the_ground_that_is_drawn_there() {
        let map = hillside();
        for (x, y) in [(2.0, 3.0), (4.0, 5.0), (5.0, 5.0), (8.0, 2.0)] {
            let clicked = pick(&map, on_ground(&map, at(x, y)));
            assert_eq!(tile_at(clicked), GridPos::new(x as i32, y as i32));
        }
    }

    #[test]
    fn low_ground_right_behind_high_rock_takes_clicks() {
        // Regression: most maps end in a rim of rock two levels high. Clicks on
        // the last rows of ground before it went to the rock, where nobody can go.
        let mut map = GameMap::new(10, 10);
        for x in 0..10 {
            for y in [7, 8] {
                let rock = map.get_mut(GridPos::new(x, y)).unwrap();
                rock.terrain = TerrainType::Rock;
                rock.elevation = 2;
            }
        }
        for y in [5, 6] {
            let clicked = pick(&map, on_ground(&map, at(4.0, y as f32)));
            assert_eq!(tile_at(clicked), GridPos::new(4, y));
        }
        let old = |at: Vec2| {
            let mut height = level(MAX_ELEVATION);
            loop {
                let point = screen_to_world(ScreenPos { x: at.x, y: height - at.y });
                if height <= 0.0 || height_at(&map, point) >= height { return point; }
                height -= 2.0;
            }
        };
        for y in [5, 6] { eprintln!("OLD {y} -> {:?}", tile_at(old(on_ground(&map, at(4.0, y as f32))))); }
    }
}
