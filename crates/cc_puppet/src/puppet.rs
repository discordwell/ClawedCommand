//! A figure ready to be moved: bones, and a picture cut into a net of triangles
//! whose corners hang on them.

use glam::{Affine2, Vec2, vec2};

use crate::rig::{Blow, Fall, Gait, Part};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bone {
    pub part: Part,
    /// Which link of a longer piece, from the joint outwards.
    pub link: u8,
    pub links: u8,
    /// Index of the bone it hangs on; the first bone hangs on nothing.
    pub parent: u8,
    pub joint: Vec2,
    pub tip: Vec2,
    /// Cut out of the picture: it can swing far.
    pub cut: bool,
}

/// A corner of the net. Places are pixels of the picture, y down, looking right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: Vec2,
    /// Pixel in the sheet that holds the pieces of many figures.
    pub uv: Vec2,
    pub bones: [u8; 3],
    /// Adds up to 1.
    pub weights: [f32; 3],
}

/// Ends the name of a second puppet of somebody who has words on them: for when
/// they look left. Both have the same bones and the same net.
pub const TO_THE_LEFT: &str = "/left";

#[derive(Clone, Debug)]
pub struct Puppet {
    /// As in `Rig::picture`.
    pub name: String,
    /// Which sheet its pieces are on.
    pub sheet: u8,
    pub gait: Gait,
    pub blow: Blow,
    pub fall: Fall,
    pub step: f32,
    pub heavy: f32,
    /// The point between its feet, its height above it, and the side of a
    /// square with as much area as the figure.
    pub feet: Vec2,
    pub height: f32,
    pub side: f32,
    /// A few of its own colours.
    pub colors: [[u8; 3]; 6],
    /// Parents come before children.
    pub bones: Vec<Bone>,
    pub corners: Vec<Corner>,
    /// Three corners each, back to front.
    pub triangles: Vec<[u16; 3]>,
}

impl Puppet {
    fn bone(&self, part: Part) -> Option<&Bone> {
        self.bones.iter().find(|b| b.part == part && b.link == 0)
    }

    pub fn has(&self, part: Part) -> bool {
        self.bone(part).is_some()
    }

    /// Where a piece points, of length 1, or 0 if there is none.
    pub fn along(&self, part: Part) -> Vec2 {
        self.bone(part).map_or(Vec2::ZERO, |b| (b.tip - b.joint).normalize_or_zero())
    }

    /// It has legs of a thigh, a shin and a foot.
    pub fn kneed(&self) -> bool {
        self.bone(Part::LegNear).is_some_and(|b| b.links == 3) && self.bone(Part::LegFar).is_some_and(|b| b.links == 3)
    }

    /// Where a link of a piece begins in the picture.
    pub fn joint_of(&self, part: Part, link: u8) -> Vec2 {
        self.bones.iter().find(|b| b.part == part && b.link == link).map_or(self.feet, |b| b.joint)
    }

    /// How an arm is painted: how far its upper half is from hanging straight
    /// down, and how far the elbow bends, in degrees.
    pub fn arm(&self, part: Part) -> (f32, f32) {
        let link = |n: u8| self.bones.iter().find(|b| b.part == part && b.link == n).map(|b| b.tip - b.joint);
        let hangs = link(0).map_or(0.0, |upper| Vec2::Y.angle_to(upper).to_degrees());
        let bends = link(0).zip(link(1)).map_or(0.0, |(upper, lower)| upper.angle_to(lower).to_degrees());
        (hangs, bends)
    }

    /// How long a piece is, or 0 if there is none.
    pub fn long(&self, part: Part) -> f32 {
        self.bone(part).map_or(0.0, |b| b.tip.distance(b.joint))
    }

    /// The turn that makes a piece point somewhere: 0 ahead, 90 down. An arm
    /// gets there past the front and not round the back.
    pub fn aim(&self, part: Part, at: f32) -> f32 {
        let hangs = self.bone(part).map_or(at, |b| (b.tip - b.joint).to_angle().to_degrees());
        let most = if matches!(part, Part::ArmNear | Part::ArmFar) { 90.0 } else { 180.0 };
        (at - hangs - most).rem_euclid(360.0) + most - 360.0
    }

    /// The arm that holds the weapon, or the one that can strike without.
    pub fn strong_arm(&self) -> Part {
        let holds = self.bone(Part::Weapon).map(|b| self.bones[b.parent as usize].part);
        let cut = |part| self.bone(part).is_some_and(|b| b.cut);
        match holds {
            Some(arm @ (Part::ArmNear | Part::ArmFar)) => arm,
            _ if cut(Part::ArmFar) => Part::ArmFar,
            _ => Part::ArmNear,
        }
    }

    /// 1 if turning it to the right lifts its tip, -1 if it lowers it.
    pub fn lifts(&self, part: Part) -> f32 {
        if self.bone(part).is_some_and(|b| b.tip.x > b.joint.x) { -1.0 } else { 1.0 }
    }

    /// Where the corners are in a pose.
    pub fn bent<'a>(&'a self, pose: &'a [Affine2]) -> impl Iterator<Item = Vec2> + 'a {
        self.corners.iter().map(move |c| {
            let mut at = Vec2::ZERO;
            for (&bone, &weight) in c.bones.iter().zip(&c.weights) {
                if weight > 0.0 {
                    at += pose[bone as usize].transform_point2(c.at) * weight;
                }
            }
            at
        })
    }

    /// 1 for a piece that swings freely, less for one that is only bent: too
    /// far, and it smears what is around it.
    pub fn swing(&self, part: Part) -> f32 {
        if self.bones.iter().any(|b| b.part == part && b.cut) { 1.0 } else { 0.35 }
    }
}

/// A picture with the pieces of many figures, `assets/sprites/puppets/<name>.png`.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub size: Vec2,
}

/// Everybody there is.
#[derive(Clone, Debug, Default)]
pub struct Cast {
    pub sheets: Vec<Sheet>,
    pub puppets: Vec<Puppet>,
}

// ------------------------------------------------------------------ on disk

/// Says which form the file has.
const MARK: &[u8; 4] = b"PUP1";

/// Places fit a byte pair at a sixteenth of a pixel.
const GRAIN: f32 = 16.0;

struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    fn place(&mut self, v: Vec2) {
        for c in [v.x, v.y] {
            self.0.extend(((c * GRAIN).round() as i16).to_le_bytes());
        }
    }
    fn f32(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }
    fn name(&mut self, v: &str) {
        self.u8(v.len() as u8);
        self.0.extend(v.as_bytes());
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn place(&mut self) -> Option<Vec2> {
        let mut c = || self.take().map(|b| f32::from(i16::from_le_bytes(b)) / GRAIN);
        Some(vec2(c()?, c()?))
    }
    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes)
    }
    fn name(&mut self) -> Option<String> {
        let length = self.u8()? as usize;
        let (name, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        String::from_utf8(name.to_vec()).ok()
    }
}

macro_rules! as_number {
    ($kind:ident: $($name:ident),+) => {
        impl $kind {
            const LIST: &'static [$kind] = &[$($kind::$name),+];
            fn number(self) -> u8 {
                Self::LIST.iter().position(|&k| k == self).unwrap_or(0) as u8
            }
            fn of(number: u8) -> Option<Self> {
                Self::LIST.get(number as usize).copied()
            }
        }
    };
}
as_number!(Gait: Trot, Scamper, Slink, Stride, Stomp, Waddle, Hop, Roll, Crawl, Flap, Float, Burrow, Lope, Strut, Plod, Shuffle);
as_number!(Blow: Swipe, Bite, Spit, Shoot, Yell, Slam, Throw, Stab, Cast, Dive, Peck, Ambush, Point, Bristle, Slash, Gulp, Belch, Pounce);
as_number!(Fall: Flop, Topple, Crumple, Drop, Shut);

pub fn write(cast: &Cast) -> Vec<u8> {
    let mut o = Out(MARK.to_vec());
    o.u8(cast.sheets.len() as u8);
    for sheet in &cast.sheets {
        o.name(&sheet.name);
        o.f32(sheet.size.x);
        o.f32(sheet.size.y);
    }
    o.u16(cast.puppets.len() as u16);
    for p in &cast.puppets {
        o.name(&p.name);
        for v in [p.sheet, p.gait.number(), p.blow.number(), p.fall.number()] {
            o.u8(v);
        }
        o.place(p.feet);
        for v in [p.height, p.side, p.step, p.heavy] {
            o.f32(v);
        }
        p.colors.iter().flatten().for_each(|&c| o.u8(c));
        o.u8(p.bones.len() as u8);
        for b in &p.bones {
            let part = Part::ALL.iter().position(|&k| k == b.part).unwrap_or(0) as u8;
            for v in [part, b.link, b.links, b.parent, u8::from(b.cut)] {
                o.u8(v);
            }
            o.place(b.joint);
            o.place(b.tip);
        }
        o.u16(p.corners.len() as u16);
        for c in &p.corners {
            o.place(c.at);
            o.place(c.uv);
            c.bones.iter().for_each(|&b| o.u8(b));
            c.weights.iter().for_each(|&w| o.u8((w * 255.0).round() as u8));
        }
        o.u16(p.triangles.len() as u16);
        p.triangles.iter().flatten().for_each(|&i| o.u16(i));
    }
    o.0
}

/// `None` if the bytes are of another form or cut off.
pub fn read(bytes: &[u8]) -> Option<Cast> {
    let mut i = In(bytes);
    if &i.take::<4>()? != MARK {
        return None;
    }
    let sheets = (0..i.u8()?)
        .map(|_| Some(Sheet { name: i.name()?, size: vec2(i.f32()?, i.f32()?) }))
        .collect::<Option<_>>()?;
    let count = i.u16()?;
    let puppets = (0..count)
        .map(|_| {
            let name = i.name()?;
            let sheet = i.u8()?;
            let (gait, blow, fall) = (Gait::of(i.u8()?)?, Blow::of(i.u8()?)?, Fall::of(i.u8()?)?);
            let feet = i.place()?;
            let (height, side, step, heavy) = (i.f32()?, i.f32()?, i.f32()?, i.f32()?);
            let mut colors = [[0; 3]; 6];
            for c in colors.iter_mut().flatten() {
                *c = i.u8()?;
            }
            let bones = (0..i.u8()?)
                .map(|_| {
                    let part = *Part::ALL.get(i.u8()? as usize)?;
                    let (link, links, parent, cut) = (i.u8()?, i.u8()?, i.u8()?, i.u8()? == 1);
                    Some(Bone { part, link, links, parent, joint: i.place()?, tip: i.place()?, cut })
                })
                .collect::<Option<Vec<_>>>()?;
            let corners = (0..i.u16()?)
                .map(|_| {
                    let (at, uv) = (i.place()?, i.place()?);
                    let bones = i.take::<3>()?;
                    let parts = i.take::<3>()?.map(f32::from);
                    let sum = parts.iter().sum::<f32>().max(1.0);
                    Some(Corner { at, uv, bones, weights: parts.map(|w| w / sum) })
                })
                .collect::<Option<Vec<_>>>()?;
            let triangles = (0..i.u16()?)
                .map(|_| Some([i.u16()?, i.u16()?, i.u16()?]))
                .collect::<Option<Vec<_>>>()?;
            Some(Puppet {
                name,
                sheet,
                gait,
                blow,
                fall,
                step,
                heavy,
                feet,
                height,
                side,
                colors,
                bones,
                corners,
                triangles,
            })
        })
        .collect::<Option<_>>()?;
    Some(Cast { sheets, puppets })
}
