//! The shape of a map: one mesh with every tile's top, the cliffs between
//! heights, rocks and walls, back to front.

use std::collections::VecDeque;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use cc_core::coords::{GridPos, TILE_HALF_HEIGHT, TILE_HALF_WIDTH};
use cc_core::map::GameMap;
use cc_core::terrain::{
    ELEVATION_PIXEL_OFFSET, FLAG_LAVA, FLAG_TEMP_BLOCKED, FLAG_TOXIC, MAX_ELEVATION, TerrainType,
};

use super::relief::{CORNERS, corner_heights, is_solid};

/// How far the map's front edges go down below level zero, in pixels.
const SLAB: f32 = 30.0;
/// Height of an indoor wall, in pixels.
const WALL: f32 = 18.0;
/// Height steps smaller than this (pixels) are no edge.
const EDGE: f32 = 4.0;

/// What a triangle shows; the shader reads it from the vertex colour.
#[derive(Clone, Copy)]
enum Surface {
    Top = 0,
    /// Side facing front left, in the light.
    CliffLeft = 1,
    /// Side facing front right, in the shade.
    CliffRight = 2,
    Rock = 3,
    /// The outer sides of the map.
    SlabLeft = 4,
    SlabRight = 5,
}

/// The ground under the rocks: rock stands on whatever lies beside it.
pub struct Floor {
    width: i32,
    height: i32,
    tiles: Vec<(TerrainType, u8)>,
}

impl Floor {
    pub fn new(map: &GameMap) -> Self {
        let (width, height) = (map.width as i32, map.height as i32);
        let mut tiles: Vec<Option<(TerrainType, u8)>> = map
            .tiles()
            .iter()
            .map(|t| (t.terrain != TerrainType::Rock).then(|| (t.effective_terrain(), t.elevation)))
            .collect();
        // Lower ground first, so a rock wall between two levels stands on the lower one.
        let mut known: Vec<usize> = (0..tiles.len()).filter(|i| tiles[*i].is_some()).collect();
        known.sort_by_key(|i| tiles[*i].map(|t| t.1));
        let mut queue: VecDeque<usize> = known.into();
        while let Some(i) = queue.pop_front() {
            let (kind, elevation) = tiles[i].expect("queued tiles are known");
            let kind = if is_solid(kind) || kind == TerrainType::Ramp { TerrainType::Dirt } else { kind };
            let (x, y) = (i as i32 % width, i as i32 / width);
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if nx < 0 || ny < 0 || nx >= width || ny >= height {
                    continue;
                }
                let n = (ny * width + nx) as usize;
                if tiles[n].is_none() {
                    tiles[n] = Some((kind, elevation));
                    queue.push_back(n);
                }
            }
        }
        let tiles = tiles.into_iter().map(|t| t.unwrap_or((TerrainType::Dirt, 0))).collect();
        Self { width, height, tiles }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<(TerrainType, u8)> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| self.tiles[(y * self.width + x) as usize])
    }
}

fn is_rock(map: &GameMap, x: i32, y: i32) -> bool {
    map.get(GridPos::new(x, y)).is_some_and(|t| t.terrain == TerrainType::Rock)
}

/// Heights of the ground's four corners as drawn: rock tiles show the floor
/// below the rock, wall tiles the top of the wall.
fn top_heights(map: &GameMap, floor: &Floor, x: i32, y: i32) -> Option<[f32; 4]> {
    let (kind, elevation) = floor.get(x, y)?;
    Some(if is_rock(map, x, y) {
        [f32::from(elevation) * ELEVATION_PIXEL_OFFSET; 4]
    } else if kind == TerrainType::DryWall {
        corner_heights(map, x, y).map(|h| h + WALL)
    } else {
        corner_heights(map, x, y)
    })
}

/// A repeatable number from 0 to 1 for a place on the map.
pub fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ salt.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Which edges of a tile drop to lower ground, and which edges and corners
/// stand against higher ground. Bits: +x, +y, -x, -y; corners +x+y, -x+y,
/// -x-y, +x-y in the upper half.
fn edges(map: &GameMap, floor: &Floor, x: i32, y: i32) -> (u8, u8) {
    let mean = |x: i32, y: i32| Some(top_heights(map, floor, x, y)?.iter().sum::<f32>() / 4.0);
    let own = mean(x, y).unwrap_or(0.0);
    let under_rock = is_rock(map, x, y);
    let (mut low, mut high) = (0, 0);
    let around = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];
    for (bit, (dx, dy)) in around.into_iter().enumerate() {
        match mean(x + dx, y + dy) {
            Some(h) if h > own + EDGE || (!under_rock && is_rock(map, x + dx, y + dy)) => high |= 1 << bit,
            Some(h) if h >= own - EDGE => {}
            _ => low |= 1 << bit,
        }
    }
    (low, high)
}

/// Added to a tile's elevation in the picture for the shader.
const SLOPE: u8 = 128;
const LAVA: u8 = 64;
const TOXIC: u8 = 32;
const BLOCKED: u8 = 16;

/// The map as a picture the shader looks tiles up in: kind, elevation with what
/// else is true of the tile, low edges, high edges.
pub fn tile_texels(map: &GameMap, floor: &Floor) -> Vec<u8> {
    let mut data = Vec::with_capacity(floor.tiles.len() * 4);
    for y in 0..floor.height {
        for x in 0..floor.width {
            let (kind, elevation) = floor.get(x, y).expect("inside the map");
            let (low, high) = edges(map, floor, x, y);
            let flags = map.get(GridPos::new(x, y)).map_or(0, |t| t.dynamic_flags);
            let marks = [
                (super::relief::is_slope(kind), SLOPE),
                (flags & FLAG_LAVA != 0, LAVA),
                (flags & FLAG_TOXIC != 0, TOXIC),
                (flags & FLAG_TEMP_BLOCKED != 0 && flags & FLAG_LAVA == 0, BLOCKED),
            ];
            let marks: u8 = marks.iter().filter(|(holds, _)| *holds).map(|(_, mark)| mark).sum();
            data.extend([kind as u8, elevation + marks, low, high]);
        }
    }
    data
}

/// Brightness of a surface that rises by `du` and `dv` pixels over one tile
/// along x and y, 1 on flat ground. The light comes from the left.
fn light(du: f32, dv: f32) -> f32 {
    const PIXELS_PER_TILE: f32 = 39.0;
    const TO_LIGHT: Vec3 = Vec3::new(-0.52, 0.35, 0.77);
    let normal = Vec3::new(-du / PIXELS_PER_TILE, -dv / PIXELS_PER_TILE, 1.0).normalize();
    (normal.dot(TO_LIGHT) / TO_LIGHT.z).clamp(0.45, 1.3)
}

/// Every row of tiles lies this much nearer to the viewer than the one behind it,
/// so that the graphics card keeps the order of the mesh.
const ROW_DEPTH: f32 = 0.01;

#[derive(Default)]
struct Builder {
    depth: f32,
    positions: Vec<[f32; 3]>,
    places: Vec<[f32; 2]>,
    info: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// A point of the mesh: where on the map, how high.
#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    up: f32,
}

impl Builder {
    fn vertex(&mut self, p: Point, info: [f32; 4]) -> u32 {
        self.positions.push([
            (p.x - p.y) * TILE_HALF_WIDTH,
            -(p.x + p.y) * TILE_HALF_HEIGHT + p.up,
            self.depth,
        ]);
        self.places.push([p.x, p.y]);
        self.info.push(info);
        self.positions.len() as u32 - 1
    }

    fn quad(&mut self, corners: [(Point, [f32; 4]); 4]) {
        let [a, b, c, d] = corners.map(|(p, info)| self.vertex(p, info));
        self.indices.extend([a, b, c, a, c, d]);
    }

    fn triangle(&mut self, corners: [Point; 3], info: [f32; 4]) {
        let [a, b, c] = corners.map(|p| self.vertex(p, info));
        self.indices.extend([a, b, c]);
    }

    /// An upright face below the edge from `a` to `b`, down to the given heights.
    fn side(&mut self, surface: Surface, kind: TerrainType, a: Point, b: Point, down: [f32; 2]) {
        if a.up - down[0] < 0.5 && b.up - down[1] < 0.5 {
            return;
        }
        let at = |p: Point, up: f32, whole: f32| {
            let depth = p.up - up;
            (Point { up, ..p }, [surface as u8 as f32, kind as u8 as f32, depth, whole - depth])
        };
        let (da, db) = ((a.up - down[0]).max(0.0), (b.up - down[1]).max(0.0));
        self.quad([at(a, a.up, da), at(b, b.up, db), at(b, b.up - db, db), at(a, a.up - da, da)]);
    }
}

/// Corner (cx, cy) of the rocks. Where rock meets other ground its foot lies on
/// the ground, drawn in a little so the outline is not the tile grid's; inside
/// a mass of rock the corners rise to crests.
fn rock_corner(map: &GameMap, floor: &Floor, cx: i32, cy: i32) -> Point {
    let (mut foot, mut open, mut outside) = (f32::MIN, false, false);
    let (mut pull, mut rocks, mut under) = (Vec2::ZERO, 0.0, f32::MAX);
    let mut top = 0;
    for (dx, dy) in CORNERS {
        let (x, y) = (cx - dx, cy - dy);
        if is_rock(map, x, y) {
            let elevation = map.elevation_at(GridPos::new(x, y));
            top = top.max(elevation);
            under = under.min(f32::from(floor.get(x, y).map_or(0, |t| t.1)) * ELEVATION_PIXEL_OFFSET);
            pull += Vec2::new(0.5 - dx as f32, 0.5 - dy as f32);
            rocks += 1.0;
        } else if let Some(heights) = top_heights(map, floor, x, y) {
            open = true;
            let corner = CORNERS.iter().position(|c| *c == (dx, dy)).expect("one of the corners");
            foot = foot.max(heights[corner]);
        } else {
            outside = true;
        }
    }
    let (x, y) = (cx as f32 - 0.5, cy as f32 - 0.5);
    if open {
        let pull = pull / rocks * (0.2 + 0.35 * hash(cx, cy, 1));
        return Point { x: x + pull.x, y: y + pull.y, up: foot };
    }
    let highest = f32::from(top.min(MAX_ELEVATION)) * ELEVATION_PIXEL_OFFSET;
    let crest = (highest - under).clamp(16.0, 26.0) * (0.75 + 0.6 * hash(cx, cy, 2));
    if outside {
        return Point { x, y, up: under + crest * 0.5 };
    }
    Point {
        x: x + (hash(cx, cy, 3) - 0.5) * 0.4,
        y: y + (hash(cx, cy, 4) - 0.5) * 0.4,
        up: under + crest,
    }
}

/// Whether ground other than rock touches a corner.
fn corner_is_open(map: &GameMap, cx: i32, cy: i32) -> bool {
    CORNERS.iter().any(|(dx, dy)| {
        let tile = GridPos::new(cx - dx, cy - dy);
        map.in_bounds(tile) && !is_rock(map, tile.x, tile.y)
    })
}

fn add_rock(b: &mut Builder, map: &GameMap, floor: &Floor, x: i32, y: i32) {
    let corners = CORNERS.map(|(dx, dy)| rock_corner(map, floor, x + dx, y + dy));
    let under = f32::from(floor.get(x, y).map_or(0, |t| t.1)) * ELEVATION_PIXEL_OFFSET;
    let mean = corners.iter().map(|c| c.up).sum::<f32>() / 4.0;
    let middle = Point {
        x: corners.iter().map(|c| c.x).sum::<f32>() / 4.0 + (hash(x, y, 5) - 0.5) * 0.25,
        y: corners.iter().map(|c| c.y).sum::<f32>() / 4.0 + (hash(x, y, 6) - 0.5) * 0.25,
        up: (mean + 7.0 * hash(x, y, 7)).max(under + 11.0 + 8.0 * hash(x, y, 8)),
    };
    let mut facet = |p: Point, q: Point, r: Point, salt: u32| {
        let (e1, e2) = (
            Vec3::new(q.x - p.x, q.y - p.y, q.up - p.up),
            Vec3::new(r.x - p.x, r.y - p.y, r.up - p.up),
        );
        let n = e1.cross(e2);
        // Softer than real light: a field of rock is background too.
        let bright = if n.z.abs() < 1e-3 { 1.0 } else { light(-n.x / n.z, -n.y / n.z) };
        let bright = 0.93 + 0.62 * (bright - 1.0);
        let tone = hash(x, y, salt);
        b.triangle([p, q, r], [Surface::Rock as u8 as f32, TerrainType::Rock as u8 as f32, bright, tone]);
    };
    // Back faces first: the front ones may cover them.
    let on_ground = CORNERS
        .iter()
        .filter(|(dx, dy)| corner_is_open(map, x + dx, y + dy))
        .count();
    if on_ground < 3 {
        for i in [0, 3, 1, 2] {
            facet(middle, corners[i], corners[(i + 1) % 4], 9 + i as u32);
        }
    } else {
        // A rock on its own is a boulder with a flat top, not a pyramid.
        let shoulder = [0, 1, 2, 3].map(|i| {
            let share = 0.45 + 0.25 * hash(x, y, 20 + i as u32);
            Point {
                x: middle.x + (corners[i].x - middle.x) * share,
                y: middle.y + (corners[i].y - middle.y) * share,
                up: middle.up - 5.0 * hash(x, y, 30 + i as u32),
            }
        });
        for i in [0, 3, 1, 2] {
            let j = (i + 1) % 4;
            facet(corners[i], corners[j], shoulder[j], 9 + i as u32);
            facet(corners[i], shoulder[j], shoulder[i], 9 + i as u32);
        }
        facet(shoulder[0], shoulder[1], shoulder[2], 40);
        facet(shoulder[0], shoulder[2], shoulder[3], 40);
    }
    for (surface, slab, next, i, j) in [
        (Surface::CliffRight, Surface::SlabRight, (1, 0), 1, 2),
        (Surface::CliffLeft, Surface::SlabLeft, (0, 1), 3, 2),
    ] {
        let (nx, ny) = (x + next.0, y + next.1);
        if is_rock(map, nx, ny) {
            continue;
        }
        let (a, z) = (corners[i], corners[j]);
        match top_heights(map, floor, nx, ny) {
            Some(_) => b.side(surface, TerrainType::Rock, a, z, [under.min(a.up), under.min(z.up)]),
            None => b.side(slab, TerrainType::Rock, a, z, [-SLAB, -SLAB]),
        }
    }
}

fn add_tile(b: &mut Builder, map: &GameMap, floor: &Floor, x: i32, y: i32) {
    let (kind, _) = floor.get(x, y).expect("inside the map");
    let heights = top_heights(map, floor, x, y).expect("inside the map");
    let [back, right, front, left] = heights;
    let (along_x, along_y) = ((right - back + front - left) / 2.0, (left - back + front - right) / 2.0);
    // A slope is a way up, not a cliff: it stays nearly as light as flat ground.
    let bright = 1.0 + 0.3 * (light(along_x, along_y) - 1.0);
    // Which way the ground climbs, for the treads of ramps and steps.
    let axis = match (along_x.abs() > 1.0, along_x.abs() >= along_y.abs(), along_y.abs() > 1.0) {
        (true, true, _) => 1.0,
        (_, _, true) => 2.0,
        _ => 0.0,
    };
    let point = |i: usize| Point {
        x: x as f32 - 0.5 + CORNERS[i].0 as f32,
        y: y as f32 - 0.5 + CORNERS[i].1 as f32,
        up: heights[i],
    };
    let info = [Surface::Top as u8 as f32, kind as u8 as f32, bright, axis];
    b.quad([0, 1, 2, 3].map(|i| (point(i), info)));

    // The right side runs from the right corner to the front one, the left side
    // from the left corner to the front one; the neighbour's edge is given in
    // the same direction.
    for (surface, slab, next, [i, j], [ni, nj]) in [
        (Surface::CliffRight, Surface::SlabRight, (1, 0), [1, 2], [0, 3]),
        (Surface::CliffLeft, Surface::SlabLeft, (0, 1), [3, 2], [0, 1]),
    ] {
        match top_heights(map, floor, x + next.0, y + next.1) {
            Some(n) => b.side(surface, kind, point(i), point(j), [n[ni], n[nj]]),
            None => b.side(slab, kind, point(i), point(j), [-SLAB, -SLAB]),
        }
    }
}

/// Build the mesh. UVs are map coordinates; the vertex colour holds the
/// surface, the kind of ground, and per surface two numbers (tops: brightness and
/// the way they climb; rocks: brightness and tone; sides: pixels below the upper
/// and above the lower edge).
pub fn build(map: &GameMap, floor: &Floor) -> Mesh {
    let mut b = Builder::default();
    let (w, h) = (floor.width, floor.height);
    for diagonal in 0..w + h - 1 {
        let columns = (diagonal - h + 1).max(0)..=diagonal.min(w - 1);
        for x in columns.clone() {
            add_tile(&mut b, map, floor, x, diagonal - x);
        }
        b.depth += ROW_DEPTH / 2.0;
        for x in columns {
            if is_rock(map, x, diagonal - x) {
                add_rock(&mut b, map, floor, x, diagonal - x);
            }
        }
        b.depth += ROW_DEPTH / 2.0;
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, b.info)
        .with_inserted_indices(Indices::U32(b.indices))
}
