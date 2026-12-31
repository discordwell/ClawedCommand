//! The small things on the ground: trees, grass, flowers, stones, reeds, ruins.
//! One mesh for all of them, back to front, with pictures from one sheet
//! (drawn by tools/draw_ground.py).
//!
//! A second mesh holds the lower part of everything tall. It is drawn first and
//! writes depth, so a unit behind a tree has its feet in the leaves and the
//! rest of it in the open: the woods never hide anybody.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite_render::AlphaMode2d;

use cc_core::components::{Building, GridCell, ResourceDeposit};
use cc_core::coords::{GridPos, TILE_HALF_HEIGHT, TILE_HALF_WIDTH};
use cc_core::map::GameMap;
use cc_core::terrain::{ELEVATION_PIXEL_OFFSET, TerrainType};
use cc_sim::resources::MapResource;

use super::MapVisual;
use super::detail::{Detail, Level};
use super::mesh::hash;
use super::scatter_sheet::{CELL_PIXELS, USED};

const SHEET: &str = "sprites/terrain/scatter.png";
const COLUMNS: f32 = 8.0;
const ROWS: f32 = 4.0;
/// Size of a cell of the sheet in the world, in pixels.
const CELL: f32 = 51.2;
/// Where in its cell a thing touches the ground, as a share of the cell.
const FOOT: Vec2 = Vec2::new(0.5, 0.875);
/// How much of a tall thing hides what is behind it, in pixels above its foot.
const HIDES: f32 = 20.0;
/// Behind every unit; the vertices carry their own depth.
const SCATTER_Z: f32 = -5.0;

/// Marks the drawings of small things among the map's.
#[derive(Component)]
pub struct Scatter;

/// Share of the trees left when a computer cannot draw them all.
const SPARSE: f32 = 0.4;

/// A cell of the sheet: column, row.
type Picture = (u8, u8);

const LEAFY: [Picture; 3] = [(0, 0), (1, 0), (2, 0)];
const PINES: [Picture; 3] = [(3, 0), (4, 0), (3, 0)];
const BUSHES: [Picture; 2] = [(5, 0), (6, 0)];
const STUMP: Picture = (7, 0);
const TUFTS: [Picture; 2] = [(0, 1), (1, 1)];
const FLOWERS: [Picture; 2] = [(2, 1), (3, 1)];
const PEBBLES: Picture = (4, 1);
const STONES: Picture = (5, 1);
const REEDS: Picture = (6, 1);
const LILIES: Picture = (7, 1);
const RUINS: [Picture; 8] = [(0, 2), (1, 2), (2, 2), (3, 2), (4, 2), (5, 2), (6, 2), (7, 2)];
const WET_STONES: Picture = (0, 3);
const DRIFTWOOD: Picture = (1, 3);
const DEAD_TREE: Picture = (2, 3);
const MUSHROOMS: Picture = (3, 3);

struct Thing {
    /// Place on the map.
    at: Vec2,
    /// Height of the ground there, in pixels.
    up: f32,
    picture: Picture,
    scale: f32,
    tint: f32,
    tall: bool,
}

/// Choose what stands on every tile. The middle of a tile stays free: that is
/// where units walk and stand.
fn choose(map: &GameMap, taken: &[GridPos], share: f32) -> Vec<Thing> {
    let mut things = Vec::new();
    for y in 0..map.height as i32 {
        for x in 0..map.width as i32 {
            let tile = GridPos::new(x, y);
            let (Some(kind), false) = (map.terrain_at(tile), taken.contains(&tile)) else {
                continue;
            };
            let up = f32::from(map.elevation_at(tile)) * ELEVATION_PIXEL_OFFSET;
            let roll = |salt: u32| hash(x, y, 100 + salt);
            let pick = |list: &[Picture], salt: u32| list[(roll(salt) * list.len() as f32) as usize % list.len()];
            let mut put = |dx: f32, dy: f32, picture: Picture, scale: f32, tall: bool| {
                things.push(Thing {
                    at: Vec2::new(x as f32 + dx, y as f32 + dy),
                    up,
                    picture,
                    scale,
                    tint: 0.92 + 0.14 * roll(1),
                    tall,
                });
            };
            // Anywhere on the tile but in its middle.
            let edge = Vec2::from_angle(roll(2) * std::f32::consts::TAU) * (0.28 + 0.16 * roll(3));
            let near = |dx: i32, dy: i32| map.terrain_at(GridPos::new(x + dx, y + dy));
            match kind {
                TerrainType::Forest => {
                    // Woods change their trees every few tiles.
                    let pines = hash(x.div_euclid(5), y.div_euclid(6), 150) + 0.5 * (roll(4) - 0.5) > 0.62;
                    let trees: &[Picture] = if pines { &PINES } else { &LEAFY };
                    let open = |k: Option<TerrainType>| k.is_some_and(|k| {
                        !matches!(k, TerrainType::Forest | TerrainType::Grass | TerrainType::Rock)
                    });
                    // At the back corner, or inside the tile beside water and roads.
                    let inset = if open(near(-1, 0)) || open(near(0, -1)) || open(near(-1, -1)) { 0.24 } else { 0.0 };
                    let (jx, jy) = ((roll(5) - 0.5) * 0.4, (roll(6) - 0.5) * 0.4);
                    if roll(7) < 0.93 {
                        put(-0.5 + inset + jx, -0.5 + inset + jy, pick(trees, 8), 0.86 + 0.30 * roll(9), true);
                    } else {
                        put(-0.35, -0.35, STUMP, 0.8, false);
                    }
                    if roll(10) < 0.34 {
                        put(-0.42 + 0.1 * jx, 0.12 + jy, pick(&BUSHES, 11), 0.7 + 0.3 * roll(12), true);
                    } else if roll(10) > 0.94 {
                        put(edge.x, edge.y, MUSHROOMS, 0.7, false);
                    }
                }
                TerrainType::Grass => {
                    // Grass grows in patches.
                    let lush = hash(x.div_euclid(3), y.div_euclid(3), 151);
                    let r = roll(13);
                    if r < 0.10 + 0.34 * lush {
                        put(edge.x, edge.y, pick(&TUFTS, 14), 0.75 + 0.35 * roll(15), false);
                        if roll(16) < 0.35 {
                            put(-edge.y, edge.x, TUFTS[1], 0.8, false);
                        }
                    } else if r > 0.985 {
                        put(edge.x, edge.y, STONES, 0.6 + 0.3 * roll(15), false);
                    } else if r > 0.95 && lush > 0.45 {
                        put(edge.x, edge.y, pick(&FLOWERS, 14), 0.8, false);
                    } else if r > 0.935 && lush > 0.7 {
                        put(-0.4, -0.4, pick(&BUSHES, 14), 0.75, true);
                    }
                }
                TerrainType::Dirt | TerrainType::Sand => {
                    let r = roll(13);
                    if r < 0.12 {
                        put(edge.x, edge.y, PEBBLES, 0.7 + 0.3 * roll(15), false);
                    } else if r > 0.985 {
                        put(-0.4, -0.4, if kind == TerrainType::Dirt { DEAD_TREE } else { DRIFTWOOD }, 0.85, true);
                    } else if r > 0.95 && kind == TerrainType::Dirt {
                        put(edge.x, edge.y, TUFTS[1], 0.8, false);
                    }
                }
                TerrainType::Shallows => {
                    let shore = [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().find(|&(dx, dy)| {
                        near(dx, dy).is_some_and(|k| matches!(k, TerrainType::Grass | TerrainType::Forest | TerrainType::Ramp))
                    });
                    let r = roll(13);
                    match shore {
                        Some((dx, dy)) if r < 0.30 => {
                            let along = (roll(14) - 0.5) * 0.7;
                            let (dx, dy) = (dx as f32 * 0.3, dy as f32 * 0.3);
                            put(dx + if dx == 0.0 { along } else { 0.0 }, dy + if dy == 0.0 { along } else { 0.0 },
                                REEDS, 0.65 + 0.25 * roll(15), true);
                        }
                        _ if r > 0.93 => put(edge.x, edge.y, WET_STONES, 0.7 + 0.3 * roll(15), false),
                        _ if r > 0.89 => put(edge.x, edge.y, LILIES, 0.75, false),
                        _ => {}
                    }
                }
                TerrainType::TechRuins => {
                    if roll(13) < 0.8 {
                        put(-0.36, -0.36, pick(&RUINS, 14), 0.95, true);
                    }
                }
                _ => {}
            }
        }
    }
    if share < 1.0 {
        things.retain(|t| hash((t.at.x * 8.0) as i32, (t.at.y * 8.0) as i32, 160) < share);
    }
    things.sort_by(|a, b| (a.at.x + a.at.y).total_cmp(&(b.at.x + b.at.y)));
    things
}

/// A quad per thing; with `lower_part`, only the tall ones and only as much of
/// them as may hide a unit.
fn mesh<'a>(things: impl Iterator<Item = &'a Thing>, lower_part: bool) -> Mesh {
    let (mut positions, mut uvs, mut colours, mut indices) = (vec![], vec![], vec![], vec![]);
    for thing in things {
        let size = CELL * thing.scale;
        let foot = Vec2::new(
            (thing.at.x - thing.at.y) * TILE_HALF_WIDTH,
            -(thing.at.x + thing.at.y) * TILE_HALF_HEIGHT + thing.up,
        );
        // The same depth a unit at this place has (`depth_z`).
        let z = (thing.at.x + thing.at.y) * 0.01 - SCATTER_Z;
        // Only the used part of the cell: empty pixels cost as much as full ones.
        let used = USED[thing.picture.1 as usize][thing.picture.0 as usize];
        let [left, mut top, right, bottom] =
            [used.0, used.1, used.2, used.3].map(|p| f32::from(p) / CELL_PIXELS);
        if lower_part {
            top = top.max(FOOT.y - HIDES / size);
        }
        let first = positions.len() as u32;
        for (u, v) in [(left, top), (right, top), (right, bottom), (left, bottom)] {
            positions.push([foot.x + (u - FOOT.x) * size, foot.y - (v - FOOT.y) * size, z]);
            uvs.push([(f32::from(thing.picture.0) + u) / COLUMNS, (f32::from(thing.picture.1) + v) / ROWS]);
            colours.push([thing.tint, thing.tint, thing.tint, 1.0]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn spawn_scatter(
    mut commands: Commands,
    map_res: Res<MapResource>,
    server: Res<AssetServer>,
    taken: Query<&GridCell, Or<(With<ResourceDeposit>, With<Building>)>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    detail: Res<Detail>,
) {
    let share = if detail.level == Level::Sparse { SPARSE } else { 1.0 };
    let taken: Vec<GridPos> = taken.iter().map(|cell| cell.pos).collect();
    let things = choose(&map_res.map, &taken, share);
    let sheet: Handle<Image> = server.load(SHEET);
    for (lower_part, alpha_mode) in [(false, AlphaMode2d::Blend), (true, AlphaMode2d::Mask(0.6))] {
        let shown = things.iter().filter(|t| !lower_part || t.tall);
        if shown.clone().next().is_none() {
            continue;
        }
        commands.spawn((
            MapVisual,
            Scatter,
            Mesh2d(meshes.add(mesh(shown, lower_part))),
            MeshMaterial2d(materials.add(ColorMaterial {
                alpha_mode,
                texture: Some(sheet.clone()),
                ..default()
            })),
            Transform::from_xyz(0.0, 0.0, SCATTER_Z),
            NoFrustumCulling,
        ));
    }
}
