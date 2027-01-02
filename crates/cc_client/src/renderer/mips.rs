//! Smooth small sprites. Units and buildings are drawn at a quarter to a half
//! of their picture's size; picking single pixels out of it (the game's
//! default sampler) makes them crawl and sparkle as they move. Every sprite
//! picture gets halved copies of itself when it loads, and the graphics card
//! blends between them.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::renderer::measure::{ArtMeasures, measure};

/// Halved copies per picture. Sheets hold 128 pixel frames side by side; more
/// copies would blend one frame into the next.
pub(super) const LEVELS: u32 = 4;

/// Folders with pictures that stand on the ground, which are measured as they load.
const FIGURES: [&str; 1] = ["sprites/buildings"];

/// Folders with pictures of things.
const SMOOTH: [&str; 13] = [
    "sprites/units",
    "sprites/heroes",
    "sprites/looks",
    "sprites/projectiles",
    "sprites/buildings",
    "sprites/resources",
    "sprites/terrain",
    "sprites/dream",
    "sprites/city",
    "sprites/people",
    "sprites/tricks",
    "sprites/ui",
    "portraits",
];

pub fn smooth_loaded_sprites(
    mut events: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut measures: ResMut<ArtMeasures>,
) {
    for event in events.read() {
        let AssetEvent::LoadedWithDependencies { id } = event else {
            continue;
        };
        let Some(path) = server.get_path(*id) else {
            continue;
        };
        let within = |dirs: &[&str]| dirs.iter().any(|dir| path.path().starts_with(dir));
        if !within(&SMOOTH) {
            continue;
        }
        let Some(image) = images.get_mut(*id) else {
            continue;
        };
        if within(&FIGURES)
            && let Some(data) = &image.data
            && let Some(found) = measure(data, image.width() as usize, image.height() as usize)
        {
            measures.insert(*id, found);
        }
        add_mips(image, LEVELS);
    }
}

pub(super) fn add_mips(image: &mut Image, levels: u32) {
    let size = image.texture_descriptor.size;
    let rgba8 = matches!(
        image.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
    );
    if !rgba8 || image.texture_descriptor.mip_level_count > 1 {
        return;
    }
    let Some(data) = image.data.as_mut() else {
        return;
    };
    let (mut w, mut h) = (size.width as usize, size.height as usize);
    colour_the_clear(data, w, h);
    let mut level = data.clone();
    let mut count = 1;
    while count < levels && w > 1 && h > 1 {
        level = halve(&level, w, h);
        (w, h) = (w / 2, h / 2);
        colour_the_clear(&mut level, w, h);
        data.extend_from_slice(&level);
        count += 1;
    }
    blend(image, count);
}

/// A clear picture to copy others into, with room for the halved copies.
pub(super) fn clear(size: UVec2, levels: u32) -> Image {
    let bytes: u32 = (0..levels).map(|level| (size.x >> level) * (size.y >> level) * 4).sum();
    let mut image = Image::new_uninit(
        Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.data = Some(vec![0; bytes as usize]);
    blend(&mut image, levels);
    image
}

/// Have the graphics card blend between the picture and its halved copies.
fn blend(image: &mut Image, count: u32) {
    image.texture_descriptor.mip_level_count = count;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
}

/// Give (nearly) clear pixels the colour of their neighbours. The graphics card
/// blends colours without regard to how clear they are, so a clear white pixel
/// beside a dark outline showed as a grey speck.
fn colour_the_clear(data: &mut [u8], w: usize, h: usize) {
    const CLEAR: u8 = 24;
    let before = data.to_vec();
    for y in 0..h {
        for x in 0..w {
            let at = (y * w + x) * 4;
            if before[at + 3] >= CLEAR {
                continue;
            }
            let mut sum = [0u32; 4];
            for ny in y.saturating_sub(1)..(y + 2).min(h) {
                for nx in x.saturating_sub(1)..(x + 2).min(w) {
                    let i = (ny * w + nx) * 4;
                    let a = before[i + 3] as u32;
                    if a >= CLEAR as u32 {
                        for c in 0..3 {
                            sum[c] += before[i + c] as u32 * a;
                        }
                        sum[3] += a;
                    }
                }
            }
            if sum[3] > 0 {
                for c in 0..3 {
                    data[at + c] = (sum[c] / sum[3]) as u8;
                }
            }
        }
    }
}

/// Average each 2×2 block, weighing colour by alpha so clear pixels leave no
/// fringe.
fn halve(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (hw, hh) = (w / 2, h / 2);
    let mut out = Vec::with_capacity(hw * hh * 4);
    for y in 0..hh {
        for x in 0..hw {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = ((2 * y + dy) * w + 2 * x + dx) * 4;
                let a = src[i + 3] as u32;
                for c in 0..3 {
                    sum[c] += src[i + c] as u32 * a;
                }
                sum[3] += a;
            }
            let a = sum[3].max(1);
            out.extend([
                (sum[0] / a) as u8,
                (sum[1] / a) as u8,
                (sum[2] / a) as u8,
                (sum[3] / 4) as u8,
            ]);
        }
    }
    out
}
