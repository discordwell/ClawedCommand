//! What lies under and over a unit: its shadow, the ring in the colour of its
//! side, arcs around it while it is selected, a star over a leader, a bar with
//! its health, and over that the signs of what holds it (`renderer::signs`).
//! They are on the sheet of the figures and are drawn with them, so
//! a crowd costs hardly more than one of it. Buildings have theirs in
//! `selection` and `health_bars`.

use bevy::prelude::*;

use cc_core::components::Health;
use cc_sim::resources::Hand;

use super::draw::{Piece, Shape, Troupe, corner};
use crate::renderer::health_bars::{FILL_Z, FRAME_Z, GAP, RIM, fill_color, health_ratio};
use crate::renderer::signs::{Sign, Signs};
use crate::renderer::trick_view::ON_THE_GROUND;
use crate::renderer::selection::{
    BYSTANDER, CLAUDE, FLASH_SECS, RING_Z, SELECT_Z, SHADOW_Z, STAR_Z, Side, side_color,
};

/// Where the pictures of the marks are on the sheet, in parts of it.
#[derive(Clone, Copy, Default)]
pub struct MarkPlaces {
    pub shadow: Rect,
    pub ring: Rect,
    pub select: Rect,
    pub star: Rect,
    pub wave: Rect,
    pub paw: Rect,
    pub dot: Rect,
    pub signs: [Rect; Sign::PICTURES],
    /// The middle of something white.
    pub white: Vec2,
}

/// How a unit stands with the player.
pub struct Standing<'a> {
    pub side: Side,
    pub selected: bool,
    /// It heard a spoken order a moment ago.
    pub heard: bool,
    /// Only there to be seen: nobody's enemy.
    pub only_seen: bool,
    pub leader: bool,
    /// Who leads it, while a Claude commands beside the player.
    pub hand: Option<Hand>,
    /// Nobody takes sides here, or this one does not.
    pub peaceful: bool,
    pub dead: bool,
    /// Seen from so far that only its ring tells where it is.
    pub far: bool,
    /// Its health, if it is to be shown.
    pub health: Option<Health>,
    /// Seconds left of the flash of a fresh selection.
    pub flash: f32,
    pub signs: &'a Signs,
    /// Seconds, for what moves by itself.
    pub clock: f32,
}

/// On the ring, before the feet.
const HAND_Z: f32 = -0.002;
/// Over all units, under the fog.
const SIGN_Z: f32 = 91.0;
/// Half a sign, in map pixels; the two that say whom to hit, or whom not.
const SIGN: f32 = 11.5;
const LARGE_SIGN: f32 = 14.0;
/// More than these over one head nobody reads.
const MOST_SIGNS: usize = 3;

/// `at` is the middle of its feet as drawn, `ground` the spot below, `top` the
/// height of its head.
pub fn lay(
    troupe: &mut Troupe,
    sheet: AssetId<Image>,
    places: &MarkPlaces,
    at: Vec3,
    ground: Vec2,
    (size, top): (f32, f32),
    s: &Standing,
) {
    if s.dead {
        return;
    }
    if let Some((half, color)) = s.signs.song.filter(|_| !s.far) {
        let under = at.truncate() + ground;
        quad(troupe, sheet, under, half, ON_THE_GROUND, places.wave, color.with_alpha(0.3));
        for late in [0.0, 0.5] {
            let t = (s.clock * 0.5 + late).fract();
            quad(troupe, sheet, under, half * t, ON_THE_GROUND, places.wave, color.with_alpha(0.9 * (1.0 - t)));
        }
    }
    let mut put = |middle: Vec2, half: Vec2, z: f32, uv: Rect, color: Color| {
        quad(troupe, sheet, middle, half, at.z + z, uv, color);
    };
    let under = at.truncate() + ground;
    let over = at.truncate() + Vec2::Y * top;
    let width = size * 0.92 + 8.0;
    let round = Vec2::new(width, width * 0.5) / 2.0;
    if !s.far {
        put(under, round * Vec2::new(0.95, 0.9), SHADOW_Z, places.shadow, Color::WHITE);
    }
    if !s.peaceful {
        let side = if s.only_seen && s.side == Side::Enemy { BYSTANDER } else { side_color(s.side) };
        let ring = side.with_alpha(if s.far || s.selected { 1.0 } else { 0.92 });
        put(under, round * if s.far { 1.35 } else { 1.0 }, RING_Z, places.ring, ring);
        if s.selected || s.heard {
            let flash = s.flash / FLASH_SECS;
            // Gold for a moment around those who heard a spoken order.
            let glow = if s.selected { side.mix(&Color::WHITE, 0.75) } else { Color::srgb(1.0, 0.85, 0.3) };
            let half = (round + Vec2::new(6.0, 3.0)) * (1.0 + 0.6 * flash * flash);
            put(under, half, SELECT_Z, places.select, glow);
        }
        // Small, at the front edge of the ring, where no neighbour behind hides it.
        let front = under - Vec2::Y * round.y * if s.far { 1.35 } else { 1.0 };
        match s.hand {
            Some(Hand::Lieutenant) => {
                put(front, Vec2::splat(if s.far { 13.0 } else { 8.5 }), HAND_Z, places.paw, CLAUDE);
            }
            Some(Hand::Person) if !s.far => put(front, Vec2::splat(3.5), HAND_Z, places.dot, Color::WHITE),
            _ => {}
        }
        if s.leader {
            let half = Vec2::splat(if s.far { 13.0 } else { 7.5 });
            put(over + Vec2::Y * 14.0, half, STAR_Z, places.star, Color::srgb(1.0, 0.82, 0.25));
        }
    }
    if let Some(health) = s.health {
        let ratio = health_ratio(&health);
        let half = Vec2::new(size * 0.85, 4.5) / 2.0;
        let middle = over + Vec2::Y * GAP;
        let white = Rect::from_center_size(places.white, Vec2::ZERO);
        put(middle, half + RIM, FRAME_Z, white, Color::srgba(0.05, 0.05, 0.08, 0.9));
        // The fill's left edge stays on the frame's left edge.
        let left = middle - Vec2::X * half.x * (1.0 - ratio);
        put(left, Vec2::new(half.x * ratio, half.y), FILL_Z, white, fill_color(s.side, ratio));
    }
    if !s.far && !s.signs.over.is_empty() {
        hang(troupe, sheet, places, over, size, at.z, s);
    }
}

/// The signs over a head in a row, stars around it, and the letters of sleep on
/// their way up from it.
fn hang(
    troupe: &mut Troupe,
    sheet: AssetId<Image>,
    places: &MarkPlaces,
    over: Vec2,
    size: f32,
    depth: f32,
    s: &Standing,
) {
    let in_row = |sign: Sign| !matches!(sign, Sign::Stunned | Sign::Asleep);
    let half_of = |sign: Sign| if matches!(sign, Sign::Tagged | Sign::Taken) { LARGE_SIGN } else { SIGN };
    let row = || s.signs.over.iter().filter(|(sign, _)| in_row(*sign)).take(MOST_SIGNS);
    let wide: f32 = row().map(|(sign, _)| 2.0 * half_of(*sign) - 1.0).sum();
    let mut left = over.x - wide / 2.0;
    let up = over.y + GAP + if s.leader { 30.0 } else { 17.0 };
    for (sign, age) in row() {
        let half = half_of(*sign);
        // Slapped on: large, then its size.
        let now = half * (1.0 + 1.5 * (1.0 - age / 0.18).max(0.0));
        let middle = Vec2::new(left + half, up + 1.5 * (age * 4.0).sin());
        quad(troupe, sheet, middle, Vec2::splat(now), SIGN_Z, places.signs[*sign as usize], Color::WHITE);
        left += 2.0 * half - 1.0;
    }
    for (sign, age) in &s.signs.over {
        match sign {
            Sign::Stunned => {
                for i in 0..3 {
                    let around = s.clock * 4.5 + i as f32 * std::f32::consts::TAU / 3.0;
                    let way = Vec2::from_angle(around) * Vec2::new(size * 0.4, size * 0.13);
                    // Those behind the head are smaller, and behind it.
                    let near = way.y < 0.0;
                    let (half, z) = if near { (6.5, SIGN_Z) } else { (5.0, depth - 0.0005) };
                    let yellow = Color::srgb(1.0, 0.88, 0.25);
                    quad(troupe, sheet, over + way - Vec2::Y, Vec2::splat(half), z, places.star, yellow);
                }
            }
            Sign::Asleep => {
                for i in 0..3 {
                    let t = (age * 0.45 + i as f32 / 3.0).fract();
                    let place = over + Vec2::new(size * 0.22 + 13.0 * t, 30.0 * t - 4.0);
                    let there = (t * 6.0).min((1.0 - t) * 4.0).min(1.0);
                    let color = Color::WHITE.with_alpha(there);
                    quad(troupe, sheet, place, Vec2::splat(5.0 + 5.0 * t), SIGN_Z, places.signs[*sign as usize], color);
                }
            }
            _ => {}
        }
    }
}

fn quad(troupe: &mut Troupe, sheet: AssetId<Image>, middle: Vec2, half: Vec2, z: f32, uv: Rect, color: Color) {
    let first = troupe.corners.len() as u32;
    let color = color.to_linear().to_u8_array();
    for (x, y) in [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let place = middle + half * Vec2::new(x, y);
        let pixel = uv.center() + uv.half_size() * Vec2::new(x, -y);
        troupe.corners.push(corner(place.extend(z), pixel, color, 0.0));
    }
    troupe.pieces.push(Piece { depth: z, sheet, shape: Shape::Quad, first });
}
