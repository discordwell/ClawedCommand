//! A small picture of noise that repeats without a seam. The shaders read it at
//! several sizes at once, so nobody sees it repeat.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::mesh::hash;

const SIZE: usize = 256;

/// Smooth noise from 0 to 1 with `cells` cells across the picture.
fn smooth(x: f32, y: f32, cells: i32, salt: u32) -> f32 {
    let (fx, fy) = (x * cells as f32, y * cells as f32);
    let (cx, cy) = (fx.floor(), fy.floor());
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(fx - cx), ease(fy - cy));
    let at = |dx: i32, dy: i32| {
        hash((cx as i32 + dx).rem_euclid(cells), (cy as i32 + dy).rem_euclid(cells), salt)
    };
    let upper = at(0, 0) + (at(1, 0) - at(0, 0)) * u;
    let lower = at(0, 1) + (at(1, 1) - at(0, 1)) * u;
    upper + (lower - upper) * v
}

/// Four sizes of smooth noise on top of each other.
fn clouds(x: f32, y: f32, salt: u32) -> f32 {
    let sizes = [(5, 0.5), (11, 0.27), (23, 0.15), (47, 0.08)];
    sizes.iter().map(|(cells, share)| smooth(x, y, *cells, salt + *cells as u32) * share).sum()
}

/// Distance to the nearest of `cells` x `cells` scattered points, 1 = a cell.
fn points(x: f32, y: f32, cells: i32, salt: u32) -> f32 {
    let (fx, fy) = (x * cells as f32, y * cells as f32);
    let (cx, cy) = (fx.floor() as i32, fy.floor() as i32);
    let mut nearest = f32::MAX;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (nx, ny) = (cx + dx, cy + dy);
            let (hx, hy) = (nx.rem_euclid(cells), ny.rem_euclid(cells));
            let to = Vec2::new(
                nx as f32 + hash(hx, hy, salt) - fx,
                ny as f32 + hash(hx, hy, salt + 1) - fy,
            );
            nearest = nearest.min(to.length());
        }
    }
    nearest.min(1.0)
}

pub fn picture() -> Image {
    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    for py in 0..SIZE {
        for px in 0..SIZE {
            let (x, y) = (px as f32 / SIZE as f32, py as f32 / SIZE as f32);
            let texel = [clouds(x, y, 1), clouds(x, y, 2), points(x, y, 14, 3), smooth(x, y, 96, 4)];
            data.extend(texel.map(|v| (v * 255.0) as u8));
        }
    }
    let mut image = Image::new(
        Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    crate::renderer::mips::add_mips(&mut image, 6);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}
