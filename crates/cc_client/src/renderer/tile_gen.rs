use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use cc_core::terrain::TerrainType;

/// Width and height of each tile image in pixels.
const TILE_W: usize = 64;
const TILE_H: usize = 32;

/// Resource holding procedurally generated terrain tile images.
#[derive(Resource)]
pub struct ProceduralTiles {
    /// One image handle per TerrainType (indexed by `terrain as usize`).
    pub terrain: [Handle<Image>; TerrainType::ALL.len()],
    /// Second water variant for animation.
    pub water_alt: Handle<Image>,
    /// Second shallows variant for animation.
    pub shallows_alt: Handle<Image>,
}

/// Generate procedural terrain tile images at startup.
pub fn generate_terrain_tiles(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut handles: Vec<Handle<Image>> = Vec::with_capacity(TerrainType::ALL.len());

    for terrain in TerrainType::ALL {
        let img = generate_tile_image(terrain, 0);
        handles.push(images.add(img));
    }

    let water_alt = images.add(generate_tile_image(TerrainType::Water, 1));
    let shallows_alt = images.add(generate_tile_image(TerrainType::Shallows, 1));

    commands.insert_resource(ProceduralTiles {
        terrain: handles.try_into().expect("one tile per TerrainType"),
        water_alt,
        shallows_alt,
    });
}

/// Generate a single 64x32 RGBA tile image for the given terrain type.
fn generate_tile_image(terrain: TerrainType, variant: u8) -> Image {
    let mut data = vec![0u8; TILE_W * TILE_H * 4];

    for py in 0..TILE_H {
        for px in 0..TILE_W {
            // Diamond mask: |px-32|/32 + |py-16|/16 <= 1.0
            let dx = (px as f32 - 32.0).abs() / 32.0;
            let dy = (py as f32 - 16.0).abs() / 16.0;
            if dx + dy > 1.0 {
                continue; // Outside diamond — leave transparent
            }

            let (r, g, b) = terrain_pixel(terrain, px, py, variant);
            let idx = (py * TILE_W + px) * 4;
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
            data[idx + 3] = 255;
        }
    }

    Image::new(
        Extent3d {
            width: TILE_W as u32,
            height: TILE_H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
}

/// Compute the pixel color for a terrain type at position (px, py) within the tile.
fn terrain_pixel(terrain: TerrainType, px: usize, py: usize, variant: u8) -> (u8, u8, u8) {
    let noise = pseudo_noise(px, py);
    let fine = fine_noise(px, py);

    match terrain {
        TerrainType::Grass => {
            let base_r = 90u8;
            let base_g = 154u8;
            let base_b = 50u8;
            // Perlin-ish noise with darker blade clusters
            let blade = if noise > 200 { -20i16 } else { 0 };
            let variation = ((fine as i16) - 128) / 8;
            (
                clamp_u8(base_r as i16 + variation + blade),
                clamp_u8(base_g as i16 + variation * 2 + blade),
                clamp_u8(base_b as i16 + variation + blade),
            )
        }
        TerrainType::Dirt => {
            let base_r = 196u8;
            let base_g = 162u8;
            let base_b = 101u8;
            // Coarse noise with small pebble dots
            let variation = ((noise as i16) - 128) / 6;
            let pebble = if fine > 240 { -25i16 } else { 0 };
            (
                clamp_u8(base_r as i16 + variation + pebble),
                clamp_u8(base_g as i16 + variation + pebble),
                clamp_u8(base_b as i16 + variation / 2 + pebble),
            )
        }
        TerrainType::Sand => {
            let base_r = 232u8;
            let base_g = 213u8;
            let base_b = 163u8;
            // Fine noise with subtle wavy lines
            let variation = ((fine as i16) - 128) / 12;
            let wave = if (py + px / 4).is_multiple_of(6) {
                -8i16
            } else {
                0
            };
            (
                clamp_u8(base_r as i16 + variation + wave),
                clamp_u8(base_g as i16 + variation + wave),
                clamp_u8(base_b as i16 + variation / 2 + wave),
            )
        }
        TerrainType::Forest => {
            let base_r = 74u8;
            let base_g = 122u8;
            let base_b = 46u8;
            // Dense dark clusters for canopy shadows
            let shadow = if noise > 160 && fine > 100 { -30i16 } else { 0 };
            let variation = ((fine as i16) - 128) / 10;
            (
                clamp_u8(base_r as i16 + variation + shadow),
                clamp_u8(base_g as i16 + variation * 2 + shadow),
                clamp_u8(base_b as i16 + variation + shadow),
            )
        }
        TerrainType::Water => {
            let base_r = 74u8;
            let base_g = 144u8;
            let base_b = 217u8;
            // Wave line pattern with highlights
            let wave_offset = if variant == 0 { 0 } else { 3 };
            let wave = if (py + wave_offset + px / 8).is_multiple_of(5) {
                15i16
            } else {
                0
            };
            let ripple = if fine > 230 { 20i16 } else { 0 };
            let variation = ((noise as i16) - 128) / 12;
            (
                clamp_u8(base_r as i16 + variation + ripple),
                clamp_u8(base_g as i16 + variation + wave + ripple),
                clamp_u8(base_b as i16 + variation / 2 + wave + ripple),
            )
        }
        TerrainType::Shallows => {
            let base_r = 106u8;
            let base_g = 180u8;
            let base_b = 232u8;
            // Sparse waves, ground color bleed-through
            let wave_offset = if variant == 0 { 0 } else { 2 };
            let wave = if (py + wave_offset + px / 6).is_multiple_of(7) {
                10i16
            } else {
                0
            };
            let ground_bleed = if fine < 40 { 15i16 } else { 0 };
            let variation = ((noise as i16) - 128) / 14;
            (
                clamp_u8(base_r as i16 + variation + ground_bleed),
                clamp_u8(base_g as i16 + variation + wave - ground_bleed / 2),
                clamp_u8(base_b as i16 + variation / 2 + wave),
            )
        }
        TerrainType::Rock => {
            let base_r = 140u8;
            let base_g = 140u8;
            let base_b = 140u8;
            // Angular noise with dark crack lines
            let variation = ((noise as i16) - 128) / 5;
            let crack = if (px.wrapping_mul(3) ^ py.wrapping_mul(7)).is_multiple_of(17) {
                -40i16
            } else {
                0
            };
            (
                clamp_u8(base_r as i16 + variation + crack),
                clamp_u8(base_g as i16 + variation + crack),
                clamp_u8(base_b as i16 + variation + crack),
            )
        }
        TerrainType::Ramp => {
            let base_r = 170u8;
            let base_g = 155u8;
            let base_b = 130u8;
            // Diagonal chevron/stripe pattern
            let stripe = if (px + py) % 8 < 3 { -12i16 } else { 0 };
            let variation = ((fine as i16) - 128) / 10;
            (
                clamp_u8(base_r as i16 + variation + stripe),
                clamp_u8(base_g as i16 + variation + stripe),
                clamp_u8(base_b as i16 + variation / 2 + stripe),
            )
        }
        TerrainType::Road => {
            let base_r = 158u8;
            let base_g = 138u8;
            let base_b = 107u8;
            // Smooth with cobblestone dot pattern
            let variation = ((fine as i16) - 128) / 16;
            let cobble = if px % 8 < 2 && py % 6 < 2 { -15i16 } else { 0 };
            (
                clamp_u8(base_r as i16 + variation + cobble),
                clamp_u8(base_g as i16 + variation + cobble),
                clamp_u8(base_b as i16 + variation / 2 + cobble),
            )
        }
        TerrainType::TechRuins => {
            let base_r = 110u8;
            let base_g = 110u8;
            let base_b = 122u8;
            // Grid circuit lines with cyan accent dots
            let grid_line = if px.is_multiple_of(8) || py.is_multiple_of(8) {
                -15i16
            } else {
                0
            };
            let accent = px % 16 == 4 && py % 8 == 4;
            if accent {
                (80, 220, 220) // Cyan accent dot
            } else {
                let variation = ((noise as i16) - 128) / 10;
                (
                    clamp_u8(base_r as i16 + variation + grid_line),
                    clamp_u8(base_g as i16 + variation + grid_line),
                    clamp_u8(base_b as i16 + variation / 2 + grid_line),
                )
            }
        }
        TerrainType::Concrete => {
            let base_r = 184u8;
            let base_g = 179u8;
            let base_b = 173u8;
            // Subtle crack lines and aggregate texture
            let crack = if (px + py * 7) % 31 == 0 { -18i16 } else { 0 };
            let variation = ((noise as i16) - 128) / 12;
            (
                clamp_u8(base_r as i16 + variation + crack),
                clamp_u8(base_g as i16 + variation + crack),
                clamp_u8(base_b as i16 + variation + crack),
            )
        }
        TerrainType::Linoleum => {
            let base_r = 199u8;
            let base_g = 189u8;
            let base_b = 166u8;
            // Faint grid lines every 16px
            let grid = if px.is_multiple_of(16) || py.is_multiple_of(16) {
                -8i16
            } else {
                0
            };
            let variation = ((fine as i16) - 128) / 16;
            (
                clamp_u8(base_r as i16 + variation + grid),
                clamp_u8(base_g as i16 + variation + grid),
                clamp_u8(base_b as i16 + variation + grid),
            )
        }
        TerrainType::CarpetTile => {
            let base_r = 115u8;
            let base_g = 122u8;
            let base_b = 140u8;
            // Fine carpet fiber noise
            let variation = ((noise as i16) - 128) / 10;
            let fiber = ((fine as i16) - 128) / 14;
            (
                clamp_u8(base_r as i16 + variation + fiber),
                clamp_u8(base_g as i16 + variation + fiber),
                clamp_u8(base_b as i16 + variation / 2 + fiber),
            )
        }
        TerrainType::MetalGrate => {
            let base_r = 97u8;
            let base_g = 102u8;
            let base_b = 107u8;
            // Diamond-plate cross-hatch pattern
            let diamond = if ((px + py) % 8 < 2) || ((px.wrapping_add(8).wrapping_sub(py)) % 8 < 2) {
                12i16
            } else {
                0
            };
            let variation = ((noise as i16) - 128) / 14;
            (
                clamp_u8(base_r as i16 + variation + diamond),
                clamp_u8(base_g as i16 + variation + diamond),
                clamp_u8(base_b as i16 + variation + diamond),
            )
        }
        TerrainType::DryWall => {
            // Wall face with baseboard: lighter top (wall), darker bottom (baseboard/shadow)
            let base_r = 210u8;
            let base_g = 205u8;
            let base_b = 198u8;
            // Vertical panel lines every 12px
            let panel_line = if px.is_multiple_of(12) { -12i16 } else { 0 };
            // Baseboard at bottom 6 rows: darker
            let baseboard = if py > TILE_H - 6 { -30i16 } else { 0 };
            // Top edge highlight
            let top_edge = if py < 2 { 15i16 } else { 0 };
            let variation = ((fine as i16) - 128) / 24;
            (
                clamp_u8(base_r as i16 + variation + panel_line + baseboard + top_edge),
                clamp_u8(base_g as i16 + variation + panel_line + baseboard + top_edge),
                clamp_u8(base_b as i16 + variation + panel_line + baseboard + top_edge),
            )
        }
        TerrainType::Sidewalk => {
            // Square paving slabs with dark joints every 16px.
            let joint = if px.is_multiple_of(16) || py.is_multiple_of(16) {
                -26i16
            } else {
                0
            };
            let variation = ((noise as i16) - 128) / 14;
            (
                clamp_u8(196 + variation + joint),
                clamp_u8(192 + variation + joint),
                clamp_u8(184 + variation + joint),
            )
        }
        TerrainType::Boardwalk => {
            // Planks running across the tile, seams every 8px, staggered butt joints.
            let seam = if py.is_multiple_of(8) { -34i16 } else { 0 };
            let butt = if (px + (py / 8) * 13) % 40 == 0 { -28i16 } else { 0 };
            let grain = ((fine as i16) - 128) / 9;
            (
                clamp_u8(150 + grain + seam + butt),
                clamp_u8(112 + grain + seam + butt),
                clamp_u8(74 + grain / 2 + seam + butt),
            )
        }
        TerrainType::Asphalt => {
            // Dark tarmac with grit and a pale lane dash down the tile's long axis.
            let grit = ((noise as i16) - 128) / 12;
            let speck = if fine > 246 { 22i16 } else { 0 };
            let on_axis = (py as i16 - 16).abs() <= 1;
            let dash = on_axis && (px % 32) >= 8 && (px % 32) < 22;
            if dash {
                (214, 206, 170)
            } else {
                (
                    clamp_u8(72 + grit + speck),
                    clamp_u8(74 + grit + speck),
                    clamp_u8(80 + grit + speck),
                )
            }
        }
        TerrainType::Steps => {
            // Concrete treads: a bright nosing and a shadowed riser every 6px.
            let band = py % 6;
            let shade = match band {
                0 => 26i16,
                1 => 8,
                5 => -30,
                _ => 0,
            };
            let variation = ((noise as i16) - 128) / 16;
            (
                clamp_u8(170 + variation + shade),
                clamp_u8(166 + variation + shade),
                clamp_u8(158 + variation + shade),
            )
        }
        TerrainType::Facade => {
            // Painted clapboard: horizontal boards with a dark lap line every 4px,
            // and white trim at the tile's crown.
            let lap = if py % 4 == 3 { -34i16 } else { 0 };
            let trim = py < 3;
            let grain = ((fine as i16) - 128) / 20;
            if trim {
                (238, 232, 222)
            } else {
                (
                    clamp_u8(204 + grain + lap),
                    clamp_u8(156 + grain + lap),
                    clamp_u8(166 + grain + lap),
                )
            }
        }
    }
}

/// Pseudo-random noise based on pixel position (deterministic hash).
fn pseudo_noise(px: usize, py: usize) -> u8 {
    let h = px.wrapping_mul(374761393) ^ py.wrapping_mul(668265263);
    let h = h.wrapping_mul(h).wrapping_shr(16);
    (h & 0xFF) as u8
}

/// Fine-grained noise with different seed.
fn fine_noise(px: usize, py: usize) -> u8 {
    let h = px.wrapping_mul(1103515245).wrapping_add(12345)
        ^ py.wrapping_mul(214013).wrapping_add(2531011);
    let h = h.wrapping_shr(8);
    (h & 0xFF) as u8
}

fn clamp_u8(v: i16) -> u8 {
    v.clamp(0, 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diamond_mask_center_inside() {
        // Center of 64x32 tile should be inside
        let dx = (32.0f32 - 32.0).abs() / 32.0;
        let dy = (16.0f32 - 16.0).abs() / 16.0;
        assert!(dx + dy <= 1.0);
    }

    #[test]
    fn diamond_mask_corners_outside() {
        // Corners of the tile should be outside
        for (px, py) in [(0, 0), (63, 0), (0, 31), (63, 31)] {
            let dx = (px as f32 - 32.0).abs() / 32.0;
            let dy = (py as f32 - 16.0).abs() / 16.0;
            assert!(dx + dy > 1.0, "({px},{py}) should be outside diamond");
        }
    }

    #[test]
    fn diamond_mask_edges_inside() {
        // Points on the diamond edge should be inside (or exactly on boundary)
        // Left point: (0, 16)
        let dx = (0.0f32 - 32.0).abs() / 32.0;
        let dy = (16.0f32 - 16.0).abs() / 16.0;
        assert!(dx + dy <= 1.0, "Left edge should be inside");
        // Top point: (32, 0)
        let dx = (32.0f32 - 32.0).abs() / 32.0;
        let dy = (0.0f32 - 16.0).abs() / 16.0;
        assert!(dx + dy <= 1.0, "Top edge should be inside");
    }

    #[test]
    fn all_terrain_types_generate() {
        for terrain in TerrainType::ALL {
            let img = generate_tile_image(terrain, 0);
            assert_eq!(img.width(), TILE_W as u32);
            assert_eq!(img.height(), TILE_H as u32);
        }
    }

    #[test]
    fn every_terrain_gets_a_tile_handle() {
        // Regression: the handle table was a hand-written array of 15, so a
        // map with the 16th terrain (Sidewalk) panicked while spawning tiles.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_systems(Update, generate_terrain_tiles);
        app.update();
        let tiles = app.world().resource::<ProceduralTiles>();
        for terrain in TerrainType::ALL {
            assert!(tiles.terrain.get(terrain as usize).is_some(), "{terrain:?}");
        }
    }
}
