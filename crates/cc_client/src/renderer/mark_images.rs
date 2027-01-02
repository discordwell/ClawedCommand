//! Small white pictures the game tints and lays on the map: rings, arrows,
//! puffs. Drawn once at startup from distances, so their edges are smooth.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::renderer::mips::{LEVELS, add_mips};

#[derive(Resource, Clone)]
pub struct MarkImages {
    /// Side ring: a band with a dark rim and a faint filled middle.
    pub ring: Handle<Image>,
    /// Four arcs around the ring of a selected unit.
    pub select: Handle<Image>,
    /// Soft dark spot.
    pub shadow: Handle<Image>,
    /// Star over a leader.
    pub star: Handle<Image>,
    /// Order on the ground: four arrowheads pointing in.
    pub arrows: Handle<Image>,
    /// Order on an enemy: a ring cut by a cross.
    pub cross: Handle<Image>,
    /// Round dot of a path.
    pub dot: Handle<Image>,
    /// Little cloud.
    pub puff: Handle<Image>,
    /// Star of a blow.
    pub burst: Handle<Image>,
    /// Ring that runs out over the ground: bright at its edge, faint within.
    pub wave: Handle<Image>,
    /// Claude's sign: a paw whose toes fly off like sparks.
    pub paw: Handle<Image>,
}

const N: u32 = 128;

/// White level and opacity at a point; the picture reaches from -1 to 1.
type Ink = (f32, f32);

/// 1 inside a shape, 0 outside, smooth over one pixel, from its signed distance.
fn cover(distance: f32) -> f32 {
    (0.5 - distance * N as f32 / 2.0).clamp(0.0, 1.0)
}

/// White shape with a dark rim `rim` wide.
fn rimmed(distance: f32, rim: f32) -> Ink {
    (cover(distance), cover(distance - rim))
}

fn band(r: f32, middle: f32, half: f32) -> f32 {
    (r - middle).abs() - half
}

/// Distance to a star with `points` tips at `outer` and notches at `inner`.
fn star(p: Vec2, points: f32, outer: f32, inner: f32) -> f32 {
    let half = std::f32::consts::PI / points;
    let mut a = p.x.atan2(p.y).rem_euclid(2.0 * half);
    a = (a - half).abs();
    // From notch (a = 0) to tip (a = half).
    let q = Vec2::new(a.cos(), a.sin()) * p.length();
    let notch = Vec2::new(inner, 0.0);
    let tip = Vec2::new(half.cos(), half.sin()) * outer;
    let edge = (tip - notch).normalize();
    let to = q - notch;
    to.x * edge.y - to.y * edge.x
}

/// Distance to a toe: a drop from the ball of the paw outwards, wider there.
fn toe(p: Vec2, angle: f32) -> f32 {
    let way = Vec2::new(angle.sin(), angle.cos());
    let (from, to) = (way * 0.5, way * 0.98);
    let along = ((p - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
    p.distance(from.lerp(to, along)) - (0.06 + 0.11 * along)
}

/// Distance to the sign of Claude.
fn paw(p: Vec2) -> f32 {
    let p = p + Vec2::new(0.0, 0.34);
    let ball = (p * Vec2::new(1.0, 1.18)).length() - 0.36;
    [-1.28, -0.44, 0.44, 1.28].iter().map(|angle| toe(p, *angle)).fold(ball, f32::min)
}

fn paint(ink: impl Fn(Vec2) -> Ink) -> Image {
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let at = |v: u32| (v as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let (white, alpha) = ink(Vec2::new(at(x), -at(y)));
            let v = (white.clamp(0.0, 1.0) * 255.0) as u8;
            data.extend([v, v, v, (alpha.clamp(0.0, 1.0) * 255.0) as u8]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: N,
            height: N,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    add_mips(&mut image, LEVELS);
    image
}

pub fn make_mark_images(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut add = |ink: &dyn Fn(Vec2) -> Ink| images.add(paint(ink));
    let marks = MarkImages {
        ring: add(&|p| {
            let r = p.length();
            let line = rimmed(band(r, 0.86, 0.065), 0.045);
            let middle = 0.5 * cover(r - 0.86);
            (if line.1 > middle { line.0 } else { 1.0 }, line.1.max(middle))
        }),
        select: add(&|p| {
            let r = p.length();
            // Open at the four corners.
            let angle = (p.y.atan2(p.x).rem_euclid(std::f32::consts::FRAC_PI_2)
                - std::f32::consts::FRAC_PI_4)
                .abs();
            let gap = (0.3 - angle) * r;
            rimmed(band(r, 0.86, 0.06).max(gap), 0.045)
        }),
        shadow: add(&|p| {
            let r = p.length();
            (0.0, 0.5 * (1.0 - r).clamp(0.0, 1.0).powf(0.7) * cover(r - 1.0))
        }),
        star: add(&|p| rimmed(star(p, 5.0, 0.8, 0.38), 0.13)),
        arrows: add(&|p| {
            // The arrowhead nearest to this point, turned to point down.
            let q = if p.x.abs() > p.y.abs() {
                Vec2::new(p.y, p.x.abs())
            } else {
                Vec2::new(p.x, p.y.abs())
            };
            let head = (q.x.abs() * 0.8 + (0.3 - q.y) * 0.6).max(q.y - 0.86);
            rimmed(head, 0.06)
        }),
        cross: add(&|p| {
            let r = p.length();
            let ring = band(r, 0.66, 0.06);
            let bars = p.x.abs().min(p.y.abs()) - 0.05;
            rimmed(ring.min(bars.max(r - 0.92).max(0.42 - r)), 0.045)
        }),
        dot: add(&|p| rimmed(p.length() - 0.7, 0.2)),
        puff: add(&|p| {
            let blobs = [
                (0.0, -0.05, 0.6),
                (-0.42, -0.2, 0.42),
                (0.42, -0.18, 0.44),
                (-0.18, 0.35, 0.42),
                (0.25, 0.32, 0.38),
            ];
            let near = blobs
                .iter()
                .map(|&(x, y, r)| p.distance(Vec2::new(x, y)) - r)
                .fold(f32::MAX, f32::min);
            (0.86 + 0.2 * p.y, 0.92 * cover(near))
        }),
        burst: add(&|p| rimmed(star(p, 8.0, 0.92, 0.42), 0.07)),
        wave: add(&|p| {
            let r = p.length();
            (1.0, cover(r - 0.96) * (0.1 + 0.9 * (r / 0.96).powi(9)))
        }),
        paw: add(&|p| rimmed(paw(p), 0.1)),
    };
    commands.insert_resource(marks);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_has_tips_and_notches() {
        let tip = Vec2::new(0.0, 0.78);
        assert!(star(tip, 5.0, 0.8, 0.38) < 0.0);
        let notch = Vec2::from_angle(std::f32::consts::FRAC_PI_2 + std::f32::consts::PI / 5.0);
        assert!(star(notch * 0.5, 5.0, 0.8, 0.38) > 0.0);
        assert!(star(notch * 0.3, 5.0, 0.8, 0.38) < 0.0);
    }
}
