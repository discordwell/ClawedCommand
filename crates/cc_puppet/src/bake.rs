//! From a picture and its rig to a puppet: cut the pieces out, fill in what
//! they covered, lay a net over each and hang its corners on the bones.

use glam::{Vec2, vec2};

use crate::puppet::{Bone, Corner, Puppet};
use crate::rig::{Gait, How, Joint, Part, Rig};

#[derive(Clone)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    /// Red, green, blue, opacity.
    pub px: Vec<[u8; 4]>,
}

impl Picture {
    pub fn empty(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0; 4]; w * h] }
    }
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        self.px[y * self.w + x]
    }
    fn mirrored(&self) -> Self {
        let mut out = self.clone();
        for row in out.px.chunks_mut(self.w) {
            row.reverse();
        }
        out
    }
    /// Each of the boxes as in a mirror, in its place.
    pub fn with_words_turned(&self, boxes: &[((f32, f32), (f32, f32))]) -> Self {
        let mut out = self.clone();
        for &((left, top), (right, bottom)) in boxes {
            for y in top as usize..bottom as usize {
                out.px[y * self.w..][left as usize..right as usize].reverse();
            }
        }
        out
    }
}

/// A piece cut out of the picture, still in its place.
struct Piece {
    picture: Picture,
    corners: Vec<Corner>,
    triangles: Vec<[u16; 3]>,
    /// The ink of it: left, top, right, bottom.
    frame: [usize; 4],
}

/// A puppet whose pieces are not on a sheet yet.
pub struct Cut {
    puppet: Puppet,
    pieces: Vec<Piece>,
}

/// Empty space around a piece on the sheet: the net reaches into it, and small
/// copies of the sheet blend neighbours.
const GAP: usize = 14;
/// How far the net reaches past the ink. The outline of a figure is drawn there.
const RIM: f32 = 4.5;
/// Side of a mesh of the net, in pixels.
const MESH: f32 = 9.0;
/// Opacity from which a pixel counts as ink.
const SOLID: u8 = 110;

/// `drawn` holds the pieces that were painted by themselves, see `How::Drawn`.
pub fn cut(rig: &Rig, picture: &Picture, drawn: Option<&Picture>, sheet: u8) -> Cut {
    let (rig, mut picture) = if rig.looks_left {
        (turned(rig, picture.w as f32), picture.mirrored())
    } else {
        (rig.clone(), picture.clone())
    };
    rub_out(&mut picture, rig.without.iter());
    let (feet, height, side) = {
        // What comes and goes is no part of its size.
        let mut alone = picture.clone();
        let passing = rig.joints.iter().filter(|j| matches!(j.part, Part::Burst | Part::Dust));
        rub_out(&mut alone, passing.map(|j| &j.outline));
        let (feet, height, side) = measure(&alone);
        (rig.feet.map_or(feet, v), height, side)
    };
    let (low, high) = (v(rig.spine.0), v(rig.spine.1));
    let middle = (low + high) / 2.0;
    let root = match rig.gait {
        Gait::Trot | Gait::Scamper | Gait::Slink | Gait::Plod | Gait::Flap | Gait::Float => middle,
        _ => feet,
    };
    let bone = |part, parent, joint, tip| Bone { part, link: 0, links: 1, parent, joint, tip, cut: false };
    let mut bones = vec![
        bone(Part::Body, 0, root, root - vec2(0.0, 30.0)),
        bone(Part::Rear, 0, middle, low),
        bone(Part::Front, 0, middle, high),
    ];
    let along_spine = |at: Vec2| (at - low).dot(high - low) / (high - low).length_squared().max(1.0);

    // Bones, each after what it hangs on.
    let mut first_bone = vec![usize::MAX; rig.joints.len()];
    let mut waiting: Vec<usize> = (0..rig.joints.len()).collect();
    while !waiting.is_empty() {
        let before = waiting.len();
        waiting.retain(|&i| {
            let joint = &rig.joints[i];
            let hip = v(joint.along[0]);
            let parent = match joint.on {
                Part::Body if along_spine(hip) < 0.5 => 1,
                Part::Body => 2,
                other => match bones.iter().rposition(|b| b.part == other) {
                    Some(b) => b,
                    None => return true,
                },
            };
            first_bone[i] = bones.len();
            let links = (joint.along.len() - 1) as u8;
            for (n, ends) in joint.along.windows(2).enumerate() {
                bones.push(Bone {
                    part: joint.part,
                    link: n as u8,
                    links,
                    parent: if n == 0 { parent } else { bones.len() - 1 } as u8,
                    joint: v(ends[0]),
                    tip: v(ends[1]),
                    cut: joint.how != How::Bend,
                });
            }
            false
        });
        assert!(waiting.len() < before, "{}: a piece hangs on one that is not there", rig.picture);
    }

    // Who owns each pixel: the topmost piece whose outline holds it.
    let order: Vec<Option<usize>> = {
        let cut = |behind: bool| {
            let joints = rig.joints.iter().enumerate();
            joints.filter(move |(_, j)| j.how == How::Cut && j.behind == behind).map(|(i, _)| Some(i))
        };
        cut(true).chain([None]).chain(cut(false)).collect()
    };
    let trunk_at = order.iter().position(Option::is_none).unwrap_or(0);
    let owner: Vec<usize> = (0..picture.w * picture.h)
        .map(|i| {
            let at = vec2((i % picture.w) as f32 + 0.5, (i / picture.w) as f32 + 0.5);
            let deep = |n: &usize| match order[*n] {
                Some(j) => depth(&rig.joints[j].outline, at),
                None if trunk_at > 0 => depth(&rig.trunk, at),
                None => f32::MIN,
            };
            if let Some(n) = (0..order.len()).rev().find(|n| deep(n) > 0.0) {
                return n;
            }
            // Crumbs of a piece's rim go with the piece and do not stay behind.
            let nearest = (0..order.len()).max_by(|a, b| deep(a).total_cmp(&deep(b)));
            let stray = |n: &usize| !rig.trunk.is_empty() && depth(&rig.trunk, at) < 0.0 && deep(n) > -2.5;
            nearest.filter(stray).unwrap_or(trunk_at)
        })
        .collect();

    let mut images: Vec<(Option<usize>, Picture)> = match drawn {
        Some(all) => apart(&rig, all),
        None => order
            .iter()
            .enumerate()
            .map(|(n, &joint)| match joint {
                Some(j) => (joint, limb(&picture, &owner, n, &rig.joints[j])),
                None => (joint, trunk(&picture, &owner, n, &rig.trunk)),
            })
            .collect(),
    };
    if rig.gait == Gait::Burrow {
        images.insert(0, (None, hollow(&picture, &owner, trunk_at)));
    }
    if rig.joints.iter().any(|j| j.part == Part::Lid) {
        images.insert(0, (None, opening(&picture, &rig.trunk)));
    }
    let pieces = images
        .into_iter()
        .filter_map(|(joint, image)| {
            let frame = ink(&image)?;
            let hang = |at: Vec2| weights(&rig, &bones, &first_bone, joint, along_spine(at), at);
            let (mut corners, mut triangles) = net(&image, frame, MESH, hang);
            if corners.iter().all(|c| c.weights[0] == 1.0 && c.bones == corners[0].bones) {
                // Nothing bends in it: two triangles do.
                (corners, triangles) = net(&image, frame, f32::MAX, hang);
            }
            Some(Piece { picture: image, corners, triangles, frame })
        })
        .collect();

    Cut {
        puppet: Puppet {
            name: rig.picture.clone(),
            sheet,
            gait: rig.gait,
            blow: rig.blow,
            fall: rig.fall,
            step: rig.step,
            heavy: rig.heavy,
            feet,
            height,
            side,
            colors: colors(&picture),
            bones,
            corners: Vec::new(),
            triangles: Vec::new(),
        },
        pieces,
    }
}

fn v(p: (f32, f32)) -> Vec2 {
    vec2(p.0, p.1)
}

/// The rig of the mirrored picture.
fn turned(rig: &Rig, width: f32) -> Rig {
    let turn = |p: &mut (f32, f32)| p.0 = width - p.0;
    let mut out = rig.clone();
    turn(&mut out.spine.0);
    turn(&mut out.spine.1);
    out.feet.iter_mut().for_each(turn);
    out.trunk.iter_mut().chain(out.without.iter_mut().flatten()).for_each(turn);
    for joint in &mut out.joints {
        joint.along.iter_mut().for_each(turn);
        joint.outline.iter_mut().for_each(turn);
    }
    out
}

/// The pieces that were painted one by one, back to front: all rims, then all
/// pieces, the body before the first that is not behind it.
fn apart(rig: &Rig, all: &Picture) -> Vec<(Option<usize>, Picture)> {
    let drawn: Vec<usize> = (0..rig.joints.len()).filter(|&j| rig.joints[j].how == How::Drawn).collect();
    let (w, h) = (all.w / (drawn.len() + 1), all.h / 2);
    let piece = |column: usize, row: usize| {
        let px = (0..w * h).map(|i| all.at(column * w + i % w, row * h + i / w)).collect();
        Picture { w, h, px }
    };
    let front = drawn.iter().position(|&j| !rig.joints[j].behind).unwrap_or(drawn.len());
    let mut order: Vec<(Option<usize>, usize)> = drawn.iter().enumerate().map(|(n, &j)| (Some(j), n)).collect();
    order.insert(front, (None, drawn.len()));
    let rows = [1, 0].into_iter();
    rows.flat_map(|row| order.iter().map(move |&(joint, n)| (joint, n, row)))
        .map(|(joint, n, row)| (joint, piece(n, row)))
        .collect()
}

fn rub_out<'a>(picture: &mut Picture, outlines: impl Iterator<Item = &'a Vec<(f32, f32)>>) {
    for outline in outlines {
        for (i, px) in picture.px.iter_mut().enumerate() {
            let at = vec2((i % picture.w) as f32 + 0.5, (i / picture.w) as f32 + 0.5);
            let left = (0.5 - depth(outline, at)).clamp(0.0, 1.0);
            px[3] = (f32::from(px[3]) * left) as u8;
        }
    }
}

/// How deep a point lies inside an outline; negative outside of it.
fn depth(o: &[(f32, f32)], at: Vec2) -> f32 {
    let (mut inside, mut near) = (false, f32::MAX);
    for i in 0..o.len() {
        let (a, b) = (v(o[i]), v(o[(i + 1) % o.len()]));
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        let t = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
        near = near.min(at.distance(a + (b - a) * t));
    }
    if inside { near } else { -near }
}

/// A piece: its own pixels, and where something lies over it a guess.
fn limb(picture: &Picture, owner: &[usize], own: usize, joint: &Joint) -> Picture {
    let mut out = Picture::empty(picture.w, picture.h);
    let mut covered = Vec::new();
    for (i, px) in picture.px.iter().enumerate() {
        let at = vec2((i % picture.w) as f32 + 0.5, (i / picture.w) as f32 + 0.5);
        let deep = depth(&joint.outline, at);
        if px[3] == 0 || deep <= 0.0 && owner[i] != own {
            continue;
        }
        if owner[i] == own {
            // Where the cut goes through ink its edge is soft.
            let soft = if deep <= 0.0 { 1.0 } else { ((deep + 0.4) / 1.4).min(1.0) };
            out.px[i] = [px[0], px[1], px[2], (f32::from(px[3]) * soft) as u8];
        } else if px[3] > SOLID {
            covered.push(i);
        }
    }
    if joint.part == Part::Lid {
        // Its rim is light and its inside dark: what is covered is inside.
        let own: Vec<_> = out.px.iter().filter(|p| p[3] > SOLID).copied().collect();
        let mean = |c: usize| own.iter().map(|p| u32::from(p[c])).sum::<u32>() / own.len().max(1) as u32;
        let dark = [0, 1, 2].map(|c| (mean(c) * 3 / 5) as u8);
        covered.drain(..).for_each(|i| out.px[i] = [dark[0], dark[1], dark[2], 255]);
    }
    guess(&mut out, covered);
    out
}

/// The body: what no piece owns, and a guess at what they cover of it.
fn trunk(picture: &Picture, owner: &[usize], own: usize, outline: &[(f32, f32)]) -> Picture {
    let mut out = Picture::empty(picture.w, picture.h);
    let mut covered = Vec::new();
    for (i, px) in picture.px.iter().enumerate() {
        if owner[i] == own {
            out.px[i] = *px;
            continue;
        }
        let at = vec2((i % picture.w) as f32 + 0.5, (i / picture.w) as f32 + 0.5);
        let deep = depth(outline, at);
        if px[3] > SOLID && deep > 0.0 {
            covered.push(i);
        }
    }
    guess(&mut out, covered);
    out
}

/// The dark inside of a heap, along its edge, behind who sits in it.
fn hollow(picture: &Picture, owner: &[usize], heap: usize) -> Picture {
    const DEEP: i32 = 7;
    let mut out = Picture::empty(picture.w, picture.h);
    let solid = |i: usize| picture.px[i][3] > SOLID;
    for i in (0..owner.len()).filter(|&i| owner[i] < heap && solid(i)) {
        let (x, y) = ((i % picture.w) as i32, (i / picture.w) as i32);
        let mut near = (0..=DEEP).flat_map(|dy| (-DEEP..=DEEP).map(move |dx| (dx, dy)));
        let edge = near.any(|(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            let there = (ny * picture.w as i32 + nx) as usize;
            let inside = nx >= 0 && ny >= 0 && nx < picture.w as i32 && ny < picture.h as i32;
            inside && dx * dx + dy * dy <= DEEP * DEEP && owner[there] == heap && solid(there)
        });
        if edge {
            out.px[i] = [48, 30, 18, 255];
        }
    }
    out
}

/// The dark inside of a box: what its front, the trunk, leaves open at the top.
fn opening(picture: &Picture, front: &[(f32, f32)]) -> Picture {
    let mut out = Picture::empty(picture.w, picture.h);
    // The highest edge over each column, as a cord from one end to the other spans it.
    let highest = |x: f32| {
        let pairs = front.iter().flat_map(|&a| front.iter().map(move |&b| (v(a), v(b))));
        let over = pairs.filter(|(a, b)| a.x < x && b.x > x);
        over.map(|(a, b)| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)).fold(f32::MAX, f32::min)
    };
    for x in 0..picture.w {
        let top = highest(x as f32 + 0.5) + 2.0;
        for y in 0..picture.h {
            let (i, at) = (y * picture.w + x, vec2(x as f32 + 0.5, y as f32 + 0.5));
            if at.y > top && at.y < 0.75 * picture.h as f32 && depth(front, at) < 1.0 && picture.px[i][3] > SOLID {
                out.px[i] = [26, 20, 20, 255];
            }
        }
    }
    out
}

/// Fill pixels from their neighbours inwards, past dark outlines.
fn guess(out: &mut Picture, mut holes: Vec<usize>) {
    let (w, h) = (out.w as i32, out.h as i32);
    let dark = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 130;
    let mut take_dark = false;
    while !holes.is_empty() {
        let mut found = Vec::new();
        for &i in &holes {
            let (x, y) = (i as i32 % w, i as i32 / w);
            let (mut sum, mut count) = ([0u32; 3], 0);
            for (dx, dy) in (-2..=2).flat_map(|dx| (-2..=2).map(move |dy| (dx, dy))) {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let p = out.at(nx as usize, ny as usize);
                if p[3] > SOLID && (take_dark || !dark(p)) {
                    (0..3).for_each(|c| sum[c] += u32::from(p[c]));
                    count += 1;
                }
            }
            if count > 0 {
                found.push((i, sum.map(|s| (s / count) as u8)));
            }
        }
        if found.is_empty() {
            if take_dark {
                break;
            }
            take_dark = true;
            continue;
        }
        for &(i, c) in &found {
            out.px[i] = [c[0], c[1], c[2], 255];
        }
        holes.retain(|i| !found.iter().any(|(f, _)| f == i));
    }
}

fn ink(picture: &Picture) -> Option<[usize; 4]> {
    let mut f = [usize::MAX, usize::MAX, 0, 0];
    for (i, px) in picture.px.iter().enumerate() {
        if px[3] > 8 {
            let (x, y) = (i % picture.w, i / picture.w);
            f = [f[0].min(x), f[1].min(y), f[2].max(x), f[3].max(y)];
        }
    }
    (f[0] != usize::MAX).then_some(f)
}

/// A net of square meshes over the ink of a piece; empty meshes are left out.
fn net(
    picture: &Picture,
    frame: [usize; 4],
    mesh: f32,
    hang: impl Fn(Vec2) -> ([u8; 3], [f32; 3]),
) -> (Vec<Corner>, Vec<[u16; 3]>) {
    let (left, top) = (frame[0] as f32 - RIM, frame[1] as f32 - RIM);
    let (wide, tall) = (frame[2] as f32 + 1.0 + RIM - left, frame[3] as f32 + 1.0 + RIM - top);
    let (nx, ny) = ((wide / mesh).ceil().max(1.0) as usize, (tall / mesh).ceil().max(1.0) as usize);
    let (sx, sy) = (wide / nx as f32, tall / ny as f32);
    let mut number = vec![u16::MAX; (nx + 1) * (ny + 1)];
    let (mut corners, mut triangles) = (Vec::new(), Vec::new());
    for (cy, cx) in (0..ny).flat_map(|y| (0..nx).map(move |x| (y, x))) {
        let (x0, y0) = (left + cx as f32 * sx, top + cy as f32 * sy);
        let inside = |v: f32, max: usize| (v.max(0.0) as usize).min(max);
        let mut cells = (inside(y0 - RIM, picture.h - 1)..=inside(y0 + sy + RIM, picture.h - 1))
            .flat_map(|y| (inside(x0 - RIM, picture.w - 1)..=inside(x0 + sx + RIM, picture.w - 1)).map(move |x| (x, y)));
        if !cells.any(|(x, y)| picture.at(x, y)[3] > 8) {
            continue;
        }
        let mut corner = |x: usize, y: usize| {
            let slot = &mut number[y * (nx + 1) + x];
            if *slot == u16::MAX {
                let at = vec2(left + x as f32 * sx, top + y as f32 * sy);
                let (bones, weights) = hang(at);
                *slot = corners.len() as u16;
                corners.push(Corner { at, uv: at, bones, weights });
            }
            *slot
        };
        let c = [corner(cx, cy), corner(cx + 1, cy), corner(cx + 1, cy + 1), corner(cx, cy + 1)];
        triangles.push([c[0], c[1], c[2]]);
        triangles.push([c[0], c[2], c[3]]);
    }
    (corners, triangles)
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a place each link of a joint holds.
fn links_at(joint: &Joint, first: usize, at: Vec2) -> Vec<(usize, f32)> {
    // Where along the piece the place is, in pixels from the joint.
    let (mut run, mut best, mut here) = (0.0, f32::MAX, 0.0);
    let mut ends = vec![0.0];
    for (n, pair) in joint.along.windows(2).enumerate() {
        let (a, b) = (v(pair[0]), v(pair[1]));
        let length = a.distance(b);
        let t = (at - a).dot(b - a) / length.max(1e-3);
        let last = n + 2 == joint.along.len();
        let on = t.clamp(if n == 0 { f32::MIN } else { 0.0 }, if last { f32::MAX } else { length });
        let off = at.distance(a + (b - a) * (on.clamp(0.0, length) / length.max(1e-3)));
        if off < best {
            (best, here) = (off, run + on);
        }
        run += length;
        ends.push(run);
    }
    let limb = !matches!(joint.part, Part::Head | Part::Jaw | Part::Weapon | Part::Wheel);
    let hold = match joint.how {
        How::Bend => smoothstep(-joint.soft * 0.5, joint.soft * 0.5, here),
        How::Cut if limb => smoothstep(-joint.soft * 0.5, joint.soft * 0.5, here),
        How::Cut | How::Drawn => 1.0,
    };
    let links = joint.along.len() - 1;
    (0..links)
        .map(|n| {
            let soft = (ends[n + 1] - ends[n]).min(10.0) * 0.5;
            let enter = if n == 0 { 1.0 } else { smoothstep(ends[n] - soft, ends[n] + soft, here) };
            let leave = if n + 1 == links {
                0.0
            } else {
                smoothstep(ends[n + 1] - soft, ends[n + 1] + soft, here)
            };
            (first + n, hold * (enter - leave).max(0.0))
        })
        .collect()
}

fn weights(
    rig: &Rig,
    bones: &[Bone],
    first: &[usize],
    piece: Option<usize>,
    along_spine: f32,
    at: Vec2,
) -> ([u8; 3], [f32; 3]) {
    let mut held = vec![0.0f32; bones.len()];
    let front = smoothstep(0.2, 0.8, along_spine);
    let lay = |held: &mut Vec<f32>, joint: usize, much: f32| {
        let links = links_at(&rig.joints[joint], first[joint], at);
        let total: f32 = links.iter().map(|l| l.1).sum::<f32>() * much;
        held.iter_mut().for_each(|h| *h *= 1.0 - total);
        links.into_iter().for_each(|(bone, w)| held[bone] += w * much);
    };
    let on = match piece {
        None => {
            (held[1], held[2]) = (1.0 - front, front);
            Part::Body
        }
        Some(j) => {
            held[bones[first[j]].parent as usize] = 1.0;
            lay(&mut held, j, 1.0);
            rig.joints[j].part
        }
    };
    // What bends within this piece, and what bends within that.
    let mut hosts = vec![on];
    for _ in 0..3 {
        let bent = rig.joints.iter().enumerate().filter(|(_, j)| j.how == How::Bend && hosts.contains(&j.on));
        let found: Vec<usize> = bent.filter(|(_, j)| !hosts.contains(&j.part)).map(|(i, _)| i).collect();
        for i in found {
            // Corners just outside of the outline hold its rim.
            let much = smoothstep(-4.0, 0.0, depth(&rig.joints[i].outline, at));
            if much > 0.0 {
                lay(&mut held, i, much);
            }
            hosts.push(rig.joints[i].part);
        }
    }
    let mut most: Vec<(usize, f32)> = held.into_iter().enumerate().filter(|h| h.1 > 0.01).collect();
    most.sort_by(|a, b| b.1.total_cmp(&a.1));
    most.truncate(3);
    let sum: f32 = most.iter().map(|m| m.1).sum();
    let mut out = ([0; 3], [0.0; 3]);
    for (n, (bone, w)) in most.into_iter().enumerate() {
        out.0[n] = bone as u8;
        out.1[n] = w / sum;
    }
    out
}

/// The point between the feet, the height above it and the side of a square
/// with the figure's area. The same rule as `renderer::measure` in the client.
fn measure(p: &Picture) -> (Vec2, f32, f32) {
    let solid = |x: usize, y: usize| p.at(x, y)[3] >= SOLID;
    let rows: Vec<usize> = (0..p.h).map(|y| (0..p.w).filter(|&x| solid(x, y)).count()).collect();
    let top = rows.iter().position(|&n| n >= 3).unwrap_or(0);
    let bottom = rows.iter().rposition(|&n| n >= 3).unwrap_or(p.h - 1);
    let (mut sum, mut count) = (0, 0);
    for y in bottom - (bottom - top) / 5..=bottom {
        for x in (0..p.w).filter(|&x| solid(x, y)) {
            sum += x;
            count += 1;
        }
    }
    let feet = vec2(sum as f32 / count.max(1) as f32, bottom as f32);
    (feet, (bottom - top) as f32, (rows.iter().sum::<usize>() as f32).sqrt())
}

/// Along a slanted line through the figure.
fn colors(p: &Picture) -> [[u8; 3]; 6] {
    let mut out = [[128, 115, 102]; 6];
    let Some([_, top, _, bottom]) = ink(p) else {
        return out;
    };
    for (i, color) in out.iter_mut().enumerate() {
        let y = top + (bottom - top) * (2 * i + 1) / 12;
        let inked: Vec<usize> = (0..p.w).filter(|&x| p.at(x, y)[3] >= SOLID).collect();
        if let Some(&x) = inked.get(inked.len() * (i + 2) / 9) {
            let c = p.at(x, y);
            *color = [c[0], c[1], c[2]];
        }
    }
    out
}

/// Lay the pieces of many figures onto one sheet.
pub fn pack(cuts: Vec<Cut>, width: usize) -> (Picture, Vec<Puppet>) {
    let mut all: Vec<(usize, usize)> =
        cuts.iter().enumerate().flat_map(|(c, cut)| (0..cut.pieces.len()).map(move |p| (c, p))).collect();
    let tall = |&(c, p): &(usize, usize)| {
        let f = cuts[c].pieces[p].frame;
        f[3] - f[1] + 1
    };
    all.sort_by_key(|at| std::cmp::Reverse(tall(at)));
    // Rows as high as the first piece in them.
    let (mut x, mut y, mut row) = (GAP, GAP, 0);
    let mut places = std::collections::HashMap::new();
    for at in &all {
        let f = cuts[at.0].pieces[at.1].frame;
        let (w, h) = (f[2] - f[0] + 1, f[3] - f[1] + 1);
        if x + w + GAP > width {
            (x, y, row) = (GAP, y + row + GAP, 0);
        }
        places.insert(*at, (x, y));
        x += w + GAP;
        row = row.max(h);
    }
    // Sides that halve evenly.
    let mut sheet = Picture::empty(width, (y + row + GAP).next_multiple_of(16));
    let puppets = cuts
        .into_iter()
        .enumerate()
        .map(|(c, Cut { mut puppet, pieces })| {
            for (n, piece) in pieces.into_iter().enumerate() {
                let f = piece.frame;
                let (px, py) = places[&(c, n)];
                for y in f[1]..=f[3] {
                    for x in f[0]..=f[2] {
                        sheet.px[(py + y - f[1]) * width + px + x - f[0]] = piece.picture.at(x, y);
                    }
                }
                let moved = vec2(px as f32 - f[0] as f32, py as f32 - f[1] as f32);
                let base = puppet.corners.len() as u16;
                puppet.corners.extend(piece.corners.into_iter().map(|k| Corner { uv: k.uv + moved, ..k }));
                puppet.triangles.extend(piece.triangles.into_iter().map(|t| t.map(|i| i + base)));
            }
            puppet
        })
        .collect();
    (sheet, puppets)
}
