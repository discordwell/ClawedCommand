//! Draws puppets without a graphics card, to look at them while making them.

use std::path::Path;

use glam::{Affine2, Vec2, vec2};

use crate::bake::Picture;
use crate::puppet::Puppet;

pub fn load(path: &Path) -> Result<Picture, String> {
    let say = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| say(&e))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| say(&e))?;
    let mut data = vec![0; reader.output_buffer_size().ok_or_else(|| say(&"too large"))?];
    let info = reader.next_frame(&mut data).map_err(|e| say(&e))?;
    let px = match info.color_type {
        png::ColorType::Rgba => data.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        other => return Err(say(&format!("unexpected colours {other:?}"))),
    };
    Ok(Picture { w: info.width as usize, h: info.height as usize, px })
}

pub fn save(path: &Path, picture: &Picture) -> Result<(), String> {
    let say = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = std::fs::File::create(path).map_err(|e| say(&e))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), picture.w as u32, picture.h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().map_err(|e| say(&e))?;
    writer.write_image_data(&picture.px.concat()).map_err(|e| say(&e))
}

fn over(under: [u8; 4], top: [f32; 4]) -> [u8; 4] {
    let a = top[3];
    let mix = |u: u8, t: f32| (f32::from(u) * (1.0 - a) + t * a).round() as u8;
    let left = 255.0 - (255.0 - f32::from(under[3])) * (1.0 - a);
    [mix(under[0], top[0]), mix(under[1], top[1]), mix(under[2], top[2]), left as u8]
}

/// A pixel between pixels, clear ones without colour.
fn sample(sheet: &Picture, uv: Vec2) -> [f32; 4] {
    let p = uv - 0.5;
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - x0, p.y - y0);
    let (mut c, mut a) = ([0.0; 3], 0.0);
    for (dx, dy, w) in
        [(0.0, 0.0, (1.0 - fx) * (1.0 - fy)), (1.0, 0.0, fx * (1.0 - fy)), (0.0, 1.0, (1.0 - fx) * fy), (1.0, 1.0, fx * fy)]
    {
        let (x, y) = (x0 + dx, y0 + dy);
        if x < 0.0 || y < 0.0 || x >= sheet.w as f32 || y >= sheet.h as f32 {
            continue;
        }
        let q = sheet.at(x as usize, y as usize);
        let wa = w * f32::from(q[3]) / 255.0;
        (0..3).for_each(|i| c[i] += f32::from(q[i]) * wa);
        a += wa;
    }
    let d = a.max(1e-4);
    [c[0] / d, c[1] / d, c[2] / d, a]
}

pub fn triangle(canvas: &mut Picture, sheet: &Picture, at: [Vec2; 3], uv: [Vec2; 3]) {
    let area = (at[1] - at[0]).perp_dot(at[2] - at[0]);
    if area.abs() < 1e-4 {
        return;
    }
    let low = at[0].min(at[1]).min(at[2]).max(Vec2::ZERO);
    let high = at[0].max(at[1]).max(at[2]).min(vec2(canvas.w as f32, canvas.h as f32));
    for y in low.y as usize..high.y.ceil().max(0.0) as usize {
        for x in low.x as usize..high.x.ceil().max(0.0) as usize {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let a = (at[1] - p).perp_dot(at[2] - p) / area;
            let b = (at[2] - p).perp_dot(at[0] - p) / area;
            let c = 1.0 - a - b;
            // The seam between two triangles belongs to one of them only.
            if a < 0.0 || b < 0.0 || c <= 0.0 {
                continue;
            }
            let color = sample(sheet, uv[0] * a + uv[1] * b + uv[2] * c);
            if color[3] > 0.0 {
                let i = y * canvas.w + x;
                canvas.px[i] = over(canvas.px[i], color);
            }
        }
    }
}

/// Draw a puppet with its feet at `at`, `size` large (the side of a square with its area).
pub fn puppet(canvas: &mut Picture, sheet: &Picture, p: &Puppet, pose: &[Affine2], at: Vec2, size: f32) {
    let k = size / p.side;
    let places: Vec<Vec2> = p.bent(pose).map(|c| at + (c - p.feet) * k).collect();
    for t in &p.triangles {
        let t = t.map(usize::from);
        triangle(canvas, sheet, t.map(|i| places[i]), t.map(|i| p.corners[i].uv));
    }
}

pub fn ellipse(canvas: &mut Picture, at: Vec2, half: Vec2, color: [f32; 4]) {
    for y in (at.y - half.y).max(0.0) as usize..((at.y + half.y) as usize + 1).min(canvas.h) {
        for x in (at.x - half.x).max(0.0) as usize..((at.x + half.x) as usize + 1).min(canvas.w) {
            let d = ((vec2(x as f32, y as f32) - at) / half).length();
            let a = ((1.0 - d) * 4.0).clamp(0.0, 1.0) * color[3];
            let i = y * canvas.w + x;
            canvas.px[i] = over(canvas.px[i], [color[0], color[1], color[2], a]);
        }
    }
}

pub fn stroke(canvas: &mut Picture, a: Vec2, b: Vec2, color: [f32; 4]) {
    let steps = (a.distance(b) * 2.0).ceil().max(1.0) as usize;
    for s in 0..=steps {
        let p = a.lerp(b, s as f32 / steps as f32);
        if p.x >= 0.0 && p.y >= 0.0 && (p.x as usize) < canvas.w && (p.y as usize) < canvas.h {
            let i = p.y as usize * canvas.w + p.x as usize;
            canvas.px[i] = over(canvas.px[i], color);
        }
    }
}

/// Half as large, every pixel the mean of `n` by `n`.
pub fn shrink(p: &Picture, n: usize) -> Picture {
    let mut out = Picture::empty(p.w / n, p.h / n);
    for y in 0..out.h {
        for x in 0..out.w {
            let mut sum = [0u32; 4];
            for (dx, dy) in (0..n).flat_map(|dx| (0..n).map(move |dy| (dx, dy))) {
                let q = p.at(x * n + dx, y * n + dy);
                (0..4).for_each(|c| sum[c] += u32::from(q[c]));
            }
            out.px[y * out.w + x] = sum.map(|s| (s / (n * n) as u32) as u8);
        }
    }
    out
}

/// Small digits, three by five.
pub fn number(canvas: &mut Picture, n: usize, x: usize, y: usize, k: usize) {
    const DIGITS: [u16; 10] = [
        0b111_101_101_101_111, 0b010_110_010_010_111, 0b111_001_111_100_111, 0b111_001_111_001_111,
        0b101_101_111_001_001, 0b111_100_111_001_111, 0b111_100_111_101_111, 0b111_001_001_001_001,
        0b111_101_111_101_111, 0b111_101_111_001_111,
    ];
    for (i, d) in n.to_string().bytes().enumerate() {
        for bit in 0..15usize {
            if DIGITS[(d - b'0') as usize] >> (14 - bit) & 1 == 1 {
                for (sx, sy) in (0..k).flat_map(|sx| (0..k).map(move |sy| (sx, sy))) {
                    let (px, py) = (x + (i * 4 + bit % 3) * k + sx, y + bit / 3 * k + sy);
                    if px < canvas.w && py < canvas.h {
                        canvas.px[py * canvas.w + px] = [255, 255, 255, 255];
                    }
                }
            }
        }
    }
}
