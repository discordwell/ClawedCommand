//! How a puppet moves. A [`Moment`] says what a unit is doing, [`pose`] puts
//! every bone where it belongs then. Nothing is remembered from one picture to
//! the next, so any moment can be drawn at any time.
//!
//! Turns are degrees, clockwise on the screen; places are pixels of the
//! picture, y down. Everybody looks to the right.

use std::f32::consts::TAU;

use glam::{Affine2, Mat2, Vec2, vec2};

use crate::puppet::Puppet;
use crate::rig::{Blow, Fall, Gait, Part};

/// What a unit does at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Seconds, from a start of its own, so that neighbours do not breathe in step.
    pub clock: f32,
    /// Steps taken so far; one is a full round of all legs.
    pub stride: f32,
    /// 0 standing, 1 walking.
    pub walk: f32,
    /// How long the steps are, against the usual ([`lengthened`]).
    pub long: f32,
    /// How far down the screen it goes for each pixel to the side: the feet of
    /// who has knees step along the ground that way.
    pub slope: f32,
    /// 1 while it says something.
    pub talk: f32,
    /// -1 to 0: draws back. 0: the blow lands. Up to 1: comes back from it.
    pub blow: Option<f32>,
    /// 1 while it works: picks, digs, carries out.
    pub work: f32,
    /// 1 when hit, falling to 0.
    pub hit: f32,
    /// 0 when it begins to fall, 1 when it lies there.
    pub fall: f32,
    /// 1 sitting on the ground, less: braced for a blow.
    pub low: f32,
    /// 1 asleep where it is, its head on its chest.
    pub doze: f32,
    /// 1 when it sees stars and can hardly stand.
    pub reel: f32,
    /// 1 while it listens to somebody: ears up, head up.
    pub heed: f32,
    /// 1 when nobody is to hear it go.
    pub tiptoe: f32,
    /// 1 while it dances.
    pub dance: f32,
    /// Different for every unit: who looks around when.
    pub seed: u32,
    /// What it is painted with in its hand lies somewhere else.
    pub empty_handed: bool,
}

impl Default for Moment {
    fn default() -> Self {
        Self {
            clock: 0.0,
            stride: 0.0,
            walk: 0.0,
            long: 1.0,
            slope: 0.0,
            talk: 0.0,
            blow: None,
            work: 0.0,
            hit: 0.0,
            fall: 0.0,
            low: 0.0,
            doze: 0.0,
            reel: 0.0,
            heed: 0.0,
            tiptoe: 0.0,
            dance: 0.0,
            seed: 0,
            empty_handed: false,
        }
    }
}

const PARTS: usize = Part::ALL.len();
/// Links of the longest piece, a tail.
const LINKS: usize = 6;

/// What a pose does to the pieces, added up over all that goes on at once.
struct Moves {
    turn: [[f32; LINKS]; PARTS],
    slide: [Vec2; PARTS],
    /// Longer along the piece, and wider across it.
    long: [f32; PARTS],
    wide: [f32; PARTS],
    /// How far the four feet are from where they stand in the picture.
    foot: [Vec2; 4],
    /// How far the two feet of who has ankles are turned: below 0 the toes point up.
    tilt: [f32; 2],
    /// 1 when the feet go with the body and no longer stand on the ground.
    loose_feet: f32,
    /// Of the whole figure, around a point.
    whole: Affine2,
}

const FEET: [Part; 4] = [Part::LegNear, Part::LegFar, Part::ArmNear, Part::ArmFar];

impl Moves {
    fn new() -> Self {
        Self {
            turn: [[0.0; LINKS]; PARTS],
            slide: [Vec2::ZERO; PARTS],
            long: [1.0; PARTS],
            wide: [1.0; PARTS],
            foot: [Vec2::ZERO; 4],
            tilt: [0.0; 2],
            loose_feet: 0.0,
            whole: Affine2::IDENTITY,
        }
    }
    fn turn(&mut self, part: Part, by: f32) {
        self.turn[part as usize][0] += by;
    }
    fn slide(&mut self, part: Part, x: f32, y: f32) {
        self.slide[part as usize] += vec2(x, y);
    }
    /// Lower and wider, or the other way round. The area stays.
    fn squash(&mut self, part: Part, by: f32) {
        self.long[part as usize] *= 1.0 - by;
        self.wide[part as usize] *= 1.0 + by;
    }
    fn grow(&mut self, part: Part, by: f32) {
        self.long[part as usize] = by;
        self.wide[part as usize] = by;
    }
    /// A wave that runs out along a piece.
    fn wave(&mut self, part: Part, size: f32, at: f32, lag: f32) {
        for (i, turn) in self.turn[part as usize].iter_mut().enumerate() {
            *turn += size * (at - lag * i as f32).sin();
        }
    }
    /// A lid seen from its side turns, one seen from the front gets lower.
    fn shut(&mut self, p: &Puppet, by: f32) {
        let along = p.along(Part::Lid);
        self.turn(Part::Lid, -36.0 * by * along.x * along.x * p.lifts(Part::Lid));
        self.long[Part::Lid as usize] -= by * (1.5 * along.y * along.y - 0.75).max(0.0);
    }
    /// Who sits in a box goes down behind its front.
    fn duck(&mut self, p: &Puppet, by: f32) {
        self.slide(Part::Head, 0.0, 0.2 * p.height * by);
        self.long[Part::Head as usize] *= 1.0 - 0.7 * by;
        self.wide[Part::Head as usize] *= 1.0 - 0.7 * by;
    }
    /// The same turn in every link.
    fn curl(&mut self, part: Part, by: f32) {
        self.turn[part as usize].iter_mut().for_each(|t| *t += by);
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fast first.
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// 0 to 1 with two smaller and smaller bounces at the end.
fn bounce(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.55 {
        (t / 0.55).powi(2)
    } else if t < 0.82 {
        let u = (t - 0.685) / 0.135;
        1.0 - 0.16 * (1.0 - u * u)
    } else {
        let u = (t - 0.91) / 0.09;
        1.0 - 0.04 * (1.0 - u * u)
    }
}

/// Cheap spread: 0 to 1, different for each `n`.
fn scatter(n: u32) -> f32 {
    let h = n.wrapping_mul(0x9E37_79B1);
    ((h ^ (h >> 15)).wrapping_mul(0x85EB_CA77) >> 8) as f32 / (1u32 << 24) as f32
}

/// Where a foot is in its round: on the ground it goes back, in the air forward.
fn tread(at: f32, length: f32, height: f32, ground: f32) -> Vec2 {
    let at = at.rem_euclid(1.0);
    if at < ground {
        vec2(length * (0.5 - at / ground), 0.0)
    } else {
        let t = (at - ground) / (1.0 - ground);
        vec2(length * (smooth(t) - 0.5), -height * (t * TAU / 2.0).sin())
    }
}

/// How a foot of a person rolls in its round, in degrees: down on the heel with
/// the toes up, flat under the body, off on the toes, and the toes up again
/// before it comes down.
fn roll(at: f32, ground: f32) -> f32 {
    let at = at.rem_euclid(1.0);
    let off = ground * 0.6;
    if at < ground * 0.2 {
        -16.0 * (1.0 - smooth(at / (ground * 0.2)))
    } else if at < off {
        0.0
    } else if at < ground {
        34.0 * smooth((at - off) / (ground - off))
    } else {
        let t = (at - ground) / (1.0 - ground);
        34.0 * (1.0 - smooth(t / 0.45)) - 16.0 * smooth((t - 0.55) / 0.45)
    }
}

/// Map pixels one round of steps covers, in sizes of the figure.
pub fn reach(gait: Gait) -> f32 {
    match gait {
        Gait::Scamper => 1.4,
        Gait::Trot => 1.0,
        Gait::Slink => 1.1,
        Gait::Stride => 0.95,
        Gait::Stomp => 0.95,
        Gait::Waddle => 0.75,
        Gait::Hop => 1.5,
        Gait::Roll => 1.2,
        Gait::Crawl => 0.8,
        Gait::Flap | Gait::Float => 2.0,
        Gait::Burrow => 0.9,
        Gait::Lope => 1.3,
        Gait::Strut => 0.85,
        Gait::Plod => 0.8,
        Gait::Shuffle => 0.8,
    }
}

/// Rounds of steps a second at a speed, in sizes of the figure per second.
pub fn cadence(p: &Puppet, speed: f32) -> f32 {
    let fastest = 2.9 - 1.3 * p.heavy;
    (speed / (reach(p.gait) * p.step.max(0.3)) / lengthened(p, speed)).clamp(0.5, fastest)
}

/// How much longer than usual the steps are at a speed. Who has knees takes
/// longer ones before the legs go faster than legs can, and shorter ones for a
/// stroll.
pub fn lengthened(p: &Puppet, speed: f32) -> f32 {
    if !p.kneed() {
        return 1.0;
    }
    let usual = speed / (reach(p.gait) * p.step.max(0.3));
    (0.62 + 0.38 * usual).clamp(0.75, 1.45)
}

/// [`Moment::slope`] of a way on the screen, y down.
pub fn slope(way: Vec2) -> f32 {
    if way.length() < 0.01 { 0.0 } else { (0.8 * way.y / way.x.abs().max(0.5 * way.y.abs()).max(0.01)).clamp(-0.45, 0.45) }
}

/// Whether its front feet stand on the ground: then they are legs, no arms.
fn on_four(gait: Gait) -> bool {
    matches!(gait, Gait::Trot | Gait::Scamper | Gait::Slink | Gait::Plod)
}

/// The pieces that reach from the body to a place on the ground.
fn stands_on(gait: Gait, part: Part) -> Option<usize> {
    let feet = match gait {
        _ if on_four(gait) => 4,
        Gait::Lope => 3,
        Gait::Flap | Gait::Float | Gait::Shuffle => 0,
        _ => 2,
    };
    FEET[..feet].iter().position(|&f| f == part)
}

/// Put every bone where it belongs. `out` gets one transform per bone, from
/// the picture to the figure as it stands then, still in picture pixels.
pub fn pose(p: &Puppet, m: &Moment, out: &mut Vec<Affine2>) {
    let mut v = Moves::new();
    let alive = 1.0 - smooth(m.fall * 5.0);
    stand(p, m, (1.0 - m.walk) * alive, &mut v);
    walk(p, m, m.walk * alive, &mut v);
    toil(p, m, m.work * (1.0 - m.walk) * alive, &mut v);
    speak(p, m, m.talk * alive, &mut v);
    sit(p, m.low * alive, &mut v);
    nod(p, m, m.doze * alive, &mut v);
    sway(p, m, m.reel * alive, &mut v);
    heed(p, m, m.heed * alive, &mut v);
    tiptoe(p, m, m.tiptoe * alive, &mut v);
    dance(p, m, m.dance * alive, &mut v);
    // Out at once, and gone before the next blow is drawn back.
    let burst = m.blow.filter(|&b| b > 0.0).map_or(0.0, |b| (0.4 + 0.7 * ease_out(b / 0.15)) * (1.0 - smooth((b - 0.5) / 0.2)));
    v.grow(Part::Burst, burst);
    // A cloud with every round of steps, which stays behind.
    let t = m.stride.rem_euclid(1.0);
    v.grow(Part::Dust, m.walk * alive * smooth(t / 0.3) * (1.0 - smooth((t - 0.6) / 0.4)));
    v.slide(Part::Dust, -16.0 * t, -2.0 * t);
    if let Some(b) = m.blow {
        strike(p, b, alive, &mut v);
    }
    flinch(p, m.hit * alive, &mut v);
    if m.fall > 0.0 {
        go_down(p, m, &mut v);
    }
    if m.empty_handed {
        v.grow(Part::Weapon, 0.0);
    }
    place(p, &v, out);
}

/// Breathing, a tail that will not be still, and now and then something else:
/// an ear, a look around, a stretch.
fn stand(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    let breath = (m.clock * (2.3 - 0.9 * p.heavy)).sin() * much;
    v.slide(Part::Body, 0.0, -0.9 * breath);
    v.squash(Part::Body, -0.012 * breath);
    v.slide(Part::Head, 0.0, -0.5 * breath);
    v.wave(Part::Tail, 7.0 * much, m.clock * 1.7, 0.8);
    v.wave(Part::Loose, 3.5 * much, m.clock * 1.9, 0.6);
    if p.blow == Blow::Belch {
        v.grow(Part::Jaw, 1.0 + 0.07 * (m.clock * 3.1).sin().max(-0.3) * much);
    }
    v.turn(Part::ArmFar, if on_four(p.gait) { 0.0 } else { 1.8 * breath });
    v.turn(Part::ArmNear, if on_four(p.gait) { 0.0 } else { -2.2 * breath });
    match p.gait {
        Gait::Flap => flap(m.clock, 1.0, much, v),
        Gait::Float => v.slide(Part::Body, 0.0, 2.6 * (m.clock * 1.8).sin() * much),
        Gait::Roll => v.slide(Part::Head, 0.0, -0.8 * breath),
        _ => {}
    }

    // Every few seconds something else, each unit at times of its own.
    let every = 3.4 + 2.2 * scatter(m.seed);
    let round = (m.clock / every).floor();
    let t = (m.clock - round * every) / 1.25;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let much = much * (1.0 - m.hit).max(0.0);
    let hold = (smooth(t * 5.0) * smooth((1.0 - t) * 5.0)) * much;
    let flick = (t * TAU * 3.0).sin() * (1.0 - t) * much;
    match (scatter(m.seed.wrapping_mul(7).wrapping_add(round as u32)) * 5.0) as u32 {
        0 => {
            v.turn(Part::EarNear, 24.0 * flick);
            v.turn(Part::Head, -3.0 * hold);
        }
        1 => {
            v.turn(Part::Head, -11.0 * hold);
            v.slide(Part::Head, -2.0 * hold, -1.5 * hold);
            v.turn(Part::EarFar, 14.0 * flick);
        }
        2 => {
            v.turn(Part::Head, 9.0 * hold);
            v.slide(Part::Head, 1.5 * hold, 1.5 * hold);
            v.turn(Part::EarNear, -12.0 * hold);
        }
        3 if on_four(p.gait) => {
            // Front down, seat up, as cats do.
            v.turn(Part::Body, 7.0 * hold);
            v.slide(Part::Body, -3.0 * hold, 2.0 * hold);
            v.curl(Part::Tail, 9.0 * hold);
            v.turn(Part::Head, -13.0 * hold);
        }
        3 => {
            v.squash(Part::Body, -0.05 * hold);
            v.turn(Part::ArmNear, -14.0 * hold);
            v.turn(Part::Head, -6.0 * hold);
        }
        _ => {
            v.wave(Part::Tail, 15.0 * hold, t * TAU * 2.5, 1.0);
            v.turn(Part::EarFar, 16.0 * flick);
            v.turn(Part::EarNear, -10.0 * flick);
        }
    }
}

/// Small nods with the words, and the hands say it too, now and then.
fn speak(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    // Two rhythms that do not meet, so that no nod is like the last.
    let word = (m.clock * 7.3).sin() * (0.6 + 0.4 * (m.clock * 2.9).sin());
    let point = smooth(((m.clock * 1.35).sin() - 0.15) * 1.6) * much;
    v.turn(Part::Head, 2.6 * word * much);
    v.slide(Part::Head, 0.0, 0.5 * word.max(0.0) * much);
    v.turn(Part::Weapon, -7.0 * point);
    let (_, bends) = p.arm(Part::ArmNear);
    if bends != 0.0 {
        let free = 1.0 - 0.75 * m.walk;
        v.turn(Part::ArmNear, -9.0 * point * free);
        v.turn[Part::ArmNear as usize][1] -= 34.0 * point * free;
    }
}

/// Bends down to what it gathers, pulls, straightens up again.
fn toil(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    // Down slowly, up with a jerk.
    let t = (m.clock * 0.95).fract();
    let down = if t < 0.6 { smooth(t / 0.6) } else { 1.0 - ease_out((t - 0.6) / 0.25) } * much;
    let pull = if t > 0.55 { (1.0 - (t - 0.55) / 0.45) * ((t - 0.55) * 42.0).sin() } else { 0.0 } * much;
    v.turn(Part::Body, 18.0 * down - 4.0 * pull);
    v.slide(Part::Body, 3.0 * down, 2.5 * down);
    v.squash(Part::Body, 0.05 * down);
    v.turn(Part::Head, 9.0 * down + 5.0 * pull);
    v.turn(Part::ArmNear, (-34.0 * down - 16.0 * pull) * p.swing(Part::ArmNear).max(0.5));
    v.turn(Part::ArmFar, (-30.0 * down + 14.0 * pull) * p.swing(Part::ArmFar).max(0.5));
    v.turn(Part::Weapon, 12.0 * down);
    v.curl(Part::Tail, 8.0 * down);
    v.turn(Part::EarNear, 9.0 * pull);
}

/// Down on its seat, its feet drawn in, everything it has pulled close.
fn sit(p: &Puppet, low: f32, v: &mut Moves) {
    if low <= 0.0 {
        return;
    }
    // No lower than its legs let it: short ones would tear off.
    let leg = if stands_on(p.gait, Part::LegNear).is_some() { p.long(Part::LegNear) * 0.4 } else { p.height };
    v.slide(Part::Body, 0.0, (0.1 * p.height).min(leg) * low);
    v.squash(Part::Body, 0.15 * low);
    v.slide(Part::Head, 0.0, 0.03 * p.height * low);
    v.turn(Part::EarNear, -16.0 * low);
    v.turn(Part::EarFar, -12.0 * low);
    v.curl(Part::Tail, 11.0 * low);
    let in_by = [3.0, 3.0, -3.0, -3.0];
    v.foot.iter_mut().zip(in_by).for_each(|(foot, x)| foot.x += x * low);
    let arms = if on_four(p.gait) { 0.0 } else { 16.0 * low };
    v.turn(Part::ArmNear, arms * p.swing(Part::ArmNear));
    v.turn(Part::ArmFar, -arms * p.swing(Part::ArmFar));
}

/// The head goes down slowly and comes up with a jerk, again and again.
fn nod(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    let t = (m.clock * 0.45).fract();
    let down = if t < 0.85 { 0.6 + 0.4 * smooth(t / 0.85) } else { 1.0 - 0.4 * ease_out((t - 0.85) / 0.15) };
    v.turn(Part::Head, 20.0 * down * much);
    v.slide(Part::Head, 1.5 * much, 0.05 * p.height * down * much);
    v.turn(Part::Body, 4.0 * much);
}

/// The feet stand, what is above them goes round.
fn sway(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    let (x, y) = ((m.clock * 5.2).sin() * much, (m.clock * 5.2).cos() * much);
    v.turn(Part::Body, 11.0 * x);
    v.slide(Part::Body, 3.0 * x, 0.8 * y.abs());
    v.turn(Part::Head, 15.0 * y);
    v.turn(Part::EarNear, -14.0 * much);
    v.turn(Part::EarFar, 14.0 * much);
    let arms = if on_four(p.gait) { 0.0 } else { 14.0 };
    v.turn(Part::ArmNear, arms * x);
    v.turn(Part::ArmFar, arms * y);
}

/// All ears: as tall as it gets, the head turned up to who speaks.
fn heed(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    v.squash(Part::Body, -0.07 * much);
    v.slide(Part::Head, -0.02 * p.height * much, -0.05 * p.height * much);
    v.turn(Part::Head, (-13.0 + 2.0 * (m.clock * 6.0).sin()) * much);
    for ear in [Part::EarNear, Part::EarFar] {
        v.long[ear as usize] *= 1.0 + 0.35 * much;
    }
    v.turn(Part::EarNear, 7.0 * (m.clock * 19.0).sin() * much);
    v.curl(Part::Tail, -7.0 * much);
}

/// Who goes on four legs stalks, close to the ground. Who goes on two draws up its arms and its toes.
fn tiptoe(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    let careful = (m.clock * 3.0).sin() * much;
    v.turn(Part::EarNear, -18.0 * much);
    v.turn(Part::EarFar, -14.0 * much);
    if on_four(p.gait) {
        v.slide(Part::Body, 0.0, (0.07 * p.height).min(p.long(Part::LegNear) * 0.35) * much);
        v.squash(Part::Body, 0.10 * much);
        v.slide(Part::Head, 0.03 * p.height * much, 0.06 * p.height * much);
        v.wave(Part::Tail, 11.0 * much, m.clock * 5.0, 1.3);
    } else {
        v.slide(Part::Body, 0.0, (-0.05 * p.height + 0.8 * careful) * much);
        v.squash(Part::Body, -0.09 * much);
        v.turn(Part::ArmNear, -42.0 * much * p.swing(Part::ArmNear).max(0.5));
        v.turn(Part::ArmFar, -38.0 * much * p.swing(Part::ArmFar).max(0.5));
        v.turn(Part::Head, 6.0 * careful);
    }
}

/// From one foot to the other, twice a second, everybody on the same beat.
fn dance(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    let beat = m.clock * TAU;
    let (side, down) = (beat.sin(), (2.0 * beat).cos());
    v.turn(Part::Body, 13.0 * side * much);
    v.slide(Part::Body, 3.5 * side * much, 1.6 * down * much);
    v.squash(Part::Body, 0.05 * down * much);
    v.turn(Part::Head, -17.0 * side * much);
    let arms = if on_four(p.gait) { 16.0 } else { 46.0 };
    v.turn(Part::ArmNear, -arms * side.max(0.0) * much);
    v.turn(Part::ArmFar, -arms * (-side).max(0.0) * much);
    v.wave(Part::Tail, 24.0 * much, beat, 0.9);
    v.turn(Part::EarNear, 14.0 * side * much);
    v.turn(Part::EarFar, -14.0 * side * much);
}

fn flap(clock: f32, speed: f32, much: f32, v: &mut Moves) {
    let beat = (clock * TAU * 2.1 * speed).sin();
    v.turn(Part::WingNear, 34.0 * beat * much);
    v.turn(Part::WingFar, -30.0 * beat * much);
    v.slide(Part::Body, 0.0, 2.6 * (clock * TAU * 2.1 * speed - 0.9).cos() * much);
}

/// The walk of a person, with knees and elbows.
fn go(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    const GROUND: f32 = 0.58;
    let at = m.stride * TAU;
    let long = m.long.clamp(0.5, 1.6);
    for (i, part) in [Part::LegNear, Part::LegFar].into_iter().enumerate() {
        let round = m.stride + 0.5 * i as f32;
        let (hip, ankle) = (p.joint_of(part, 0), p.joint_of(part, 2));
        let tilt = roll(round, GROUND) * long.min(1.15);
        // Under the hip and not where the picture has put it. The heel comes up
        // over the toes.
        let under = vec2((hip.x - ankle.x) * 0.8, -8.0 * tilt.max(0.0).to_radians().sin());
        let step = tread(round, 24.0 * p.step * long, 4.5 + 2.0 * long, GROUND);
        v.foot[i] += (step + vec2(0.0, step.x * m.slope) + under) * much;
        v.tilt[i] += tilt * much;
    }
    // Lowest with both feet on the ground, highest over the standing leg.
    let low = (2.0 * at - 0.35).cos();
    v.slide(Part::Body, 0.0, (1.3 + 1.5 * low * long) * much);
    v.turn(Part::Body, (1.4 * long + 0.9 * (2.0 * at + 0.6).sin()) * much);
    v.turn(Part::Head, (-1.0 - 1.1 * (2.0 * at + 0.2).sin()) * much);
    // Each arm goes with the other leg, the forearm a little after it.
    for (part, side) in [(Part::ArmNear, 1.0), (Part::ArmFar, -1.0)] {
        let swing = 17.0 * long * side * (at + 0.1).cos();
        let after = 17.0 * long * side * (at - 0.5).cos();
        let (hangs, bends) = p.arm(part);
        v.turn(part, (swing - 0.85 * hangs) * much);
        v.turn[part as usize][1] += (-13.0 + 0.5 * after - bends) * much;
    }
    v.turn(Part::Weapon, (3.5 * (at - 0.4).cos() + 1.5 * low) * much);
}

fn walk(p: &Puppet, m: &Moment, much: f32, v: &mut Moves) {
    if much <= 0.0 {
        return;
    }
    let at = m.stride * TAU;
    let k = p.step * much;
    let light = 1.0 - p.heavy;
    if p.kneed() {
        return go(p, m, much, v);
    }
    let mut feet = |offsets: [f32; 4], length: f32, height: f32, ground: f32, lifted: f32| {
        for (foot, offset) in v.foot.iter_mut().zip(offsets) {
            *foot += tread(m.stride + offset, length * p.step, height, ground) * much
                + vec2(0.0, lifted * much);
        }
    };
    match p.gait {
        Gait::Scamper => {
            // Gathers, pushes off, flies a little, lands on its front.
            let up = (at + 0.5).sin().max(0.0);
            feet([0.0, 0.08, 0.46, 0.55], 32.0, 9.0, 0.44, -3.2 * up);
            v.slide(Part::Body, 0.0, (-5.5 * up + 1.5) * much);
            let tilt = 6.5 * (at + 2.0).sin() * much;
            v.turn(Part::Body, tilt);
            v.turn(Part::Rear, 7.0 * at.sin() * k);
            v.turn(Part::Front, -6.0 * at.sin() * k);
            v.turn(Part::Head, -0.9 * tilt + 3.0 * much);
            v.slide(Part::Head, 1.5 * much, 0.0);
            v.turn(Part::EarNear, (-16.0 - 6.0 * up) * much);
            v.turn(Part::EarFar, (-12.0 - 6.0 * up) * much);
            v.wave(Part::Tail, 11.0 * much, at - 0.6, 0.9);
        }
        Gait::Trot => {
            feet([0.5, 0.0, 0.0, 0.5], 27.0, 8.0, 0.56, 0.0);
            let bob = (2.0 * at).cos();
            v.slide(Part::Body, 0.0, (1.9 * light + 1.4) * bob * much - 0.8 * much);
            v.turn(Part::Body, 1.8 * at.sin() * much);
            v.turn(Part::Rear, 3.5 * at.sin() * k);
            v.turn(Part::Front, -3.5 * at.sin() * k);
            v.turn(Part::Head, (-4.0 * (2.0 * at - 0.7).cos()) * much);
            v.turn(Part::EarNear, -7.0 * much + 4.0 * bob * much);
            v.turn(Part::EarFar, -5.0 * much + 3.0 * bob * much);
            v.wave(Part::Tail, 8.0 * much, at - 0.4, 0.8);
        }
        Gait::Slink => {
            feet([0.5, 0.0, 0.0, 0.5], 31.0, 5.5, 0.58, 0.0);
            // Belly down; the shoulder blades go up and down in turn.
            v.slide(Part::Body, 0.0, 2.6 * much);
            v.slide(Part::Rear, 0.0, 2.2 * at.sin() * k);
            v.slide(Part::Front, 0.0, -2.2 * at.sin() * k);
            v.turn(Part::Front, 2.5 * (at + 0.8).sin() * k);
            v.slide(Part::Head, 2.5 * much, 1.6 * at.sin() * much);
            v.turn(Part::EarNear, -14.0 * much);
            v.turn(Part::EarFar, -10.0 * much);
            v.wave(Part::Tail, 10.0 * much, at * 0.5, 0.9);
        }
        Gait::Stride | Gait::Stomp => {
            let heavy = if p.gait == Gait::Stomp { 1.0 } else { p.heavy * 0.6 };
            feet([0.0, 0.5, 0.0, 0.0], 24.0 - 5.0 * heavy, 7.5, 0.55, 0.0);
            v.foot[2] = Vec2::ZERO;
            v.foot[3] = Vec2::ZERO;
            let high = (2.0 * at - 0.6).cos();
            // Somebody heavy falls into each step and the ground gives back.
            let land = ((1.0 - high) / 2.0).powi(4) * heavy;
            v.slide(Part::Body, 0.0, (-2.6 * (1.0 + high) * 0.7 + 1.0) * much);
            v.squash(Part::Body, 0.06 * land * much);
            v.turn(Part::Body, (3.5 * light + 3.2 * (at + 0.4).sin() * (0.5 + heavy)) * much);
            v.turn(Part::Head, (-2.0 - 3.0 * (at + 0.1).sin()) * much);
            v.turn(Part::ArmNear, 24.0 * (at + 0.2).cos() * k * (1.0 - 0.5 * heavy));
            v.turn(Part::ArmFar, -20.0 * (at + 0.2).cos() * k * (1.0 - 0.5 * heavy));
            // Who carries something with both hands keeps it before the chest.
            v.turn(Part::Weapon, 4.0 * (2.0 * at - 1.0).cos() * much);
            v.turn(Part::EarNear, -6.0 * much + 5.0 * high * much);
            v.turn(Part::EarFar, -5.0 * much + 4.0 * high * much);
            v.wave(Part::Tail, 10.0 * much, at - 0.3, 0.7);
            v.wave(Part::Loose, 7.0 * much, 2.0 * at - 1.2, 0.6);
        }
        Gait::Waddle => {
            // From one side of its seat to the other, everything loose comes after.
            let roll = at.sin();
            let side = roll.signum() * roll.abs().powf(0.7);
            v.turn(Part::Body, 6.5 * side * k);
            v.slide(Part::Body, 1.8 * side * much, -2.6 * at.cos().abs().powi(2) * much);
            v.squash(Part::Body, (0.05 * (1.0 - at.cos().abs()) - 0.01) * much);
            v.turn(Part::Head, (-5.5 * (at - 0.5).sin()) * much);
            v.turn(Part::Front, 2.5 * (at - 0.9).sin() * much);
            v.foot[0] += vec2(3.5 * (at + 1.2).cos(), -6.5 * (-roll).max(0.0)) * much;
            v.foot[1] += vec2(-3.5 * (at + 1.2).cos(), -6.5 * roll.max(0.0)) * much;
            v.turn(Part::ArmNear, 9.0 * (at - 0.8).sin() * much);
            v.turn(Part::ArmFar, 9.0 * (at - 0.8).sin() * much);
            v.turn(Part::EarNear, 6.0 * (at - 1.0).sin() * much);
            v.turn(Part::EarFar, 6.0 * (at - 1.0).sin() * much);
            v.wave(Part::Tail, 12.0 * much, at - 0.8, 0.8);
            v.wave(Part::Loose, 6.0 * much, at - 1.2, 0.6);
        }
        Gait::Hop => {
            let t = m.stride.rem_euclid(1.0);
            let air = ((t - 0.28) / 0.6).clamp(0.0, 1.0);
            let high = 4.0 * air * (1.0 - air);
            let crouch = (1.0 - ((t - 0.14) / 0.16).abs()).max(0.0) + (1.0 - ((t - 0.94) / 0.08).abs()).max(0.0);
            v.slide(Part::Body, 0.0, (-17.0 * light - 7.0) * high * k);
            v.squash(Part::Body, (0.14 * crouch - 0.07 * high) * much);
            v.turn(Part::Body, 15.0 * (air - 0.45) * f32::from(air > 0.0 && air < 1.0) * much);
            for (i, back) in [-9.0, -7.0, 5.0, 6.0].into_iter().enumerate() {
                v.foot[i] += vec2(back * high, (-15.0 * light - 5.0) * high * p.step) * much;
            }
            v.turn(Part::WingNear, 32.0 * high * p.lifts(Part::WingNear) * much);
            v.turn(Part::WingFar, 28.0 * high * p.lifts(Part::WingFar) * much);
            v.turn(Part::Head, (-7.0 * high + 6.0 * crouch) * much);
            v.turn(Part::EarNear, -14.0 * (air - 0.3) * much);
            v.turn(Part::EarFar, -14.0 * (air - 0.3) * much);
            v.curl(Part::Tail, (9.0 * high - 5.0 * crouch) * much);
            v.curl(Part::Loose, (7.0 * high - 6.0 * crouch) * much);
            v.shut(p, 0.6 * crouch * much);
        }
        Gait::Roll => {
            let jolt = (at * 1.5).sin() * (at * 2.3).cos();
            v.slide(Part::Body, 0.0, -1.6 * jolt.abs() * much);
            v.turn(Part::Body, 1.8 * jolt * much - 1.5 * much);
            v.turn(Part::Wheel, 360.0 * m.stride * much.min(1.0));
            v.turn(Part::Head, 2.5 * (at * 1.5 - 0.6).sin() * much);
            v.wave(Part::Tail, 9.0 * much, at * 1.5, 0.7);
            v.wave(Part::Loose, 9.0 * much, at * 1.5 - 0.8, 0.6);
            v.turn(Part::ArmNear, 7.0 * (at * 1.5).sin() * much);
        }
        Gait::Crawl => {
            // Reaches out, pulls itself after.
            let pull = at.sin();
            v.long[Part::Body as usize] *= 1.0 - 0.05 * pull * much;
            v.wide[Part::Body as usize] *= 1.0 + 0.09 * pull * much;
            v.slide(Part::Body, 2.5 * pull * much, -1.5 * at.cos().max(0.0) * much);
            v.turn(Part::ArmNear, 20.0 * (at - 0.9).sin() * k);
            v.turn(Part::ArmFar, -20.0 * (at - 0.9).sin() * k);
            v.turn(Part::Head, 5.0 * (at - 0.6).sin() * much);
            v.slide(Part::Head, 2.0 * pull * much, 0.0);
        }
        Gait::Flap => {
            flap(m.clock, 1.25, much, v);
            v.turn(Part::Body, 9.0 * much);
            v.turn(Part::Head, -6.0 * much);
            v.curl(Part::Tail, -4.0 * much);
            v.turn(Part::LegNear, 20.0 * much);
            v.turn(Part::LegFar, 20.0 * much);
        }
        Gait::Float => {
            v.slide(Part::Body, 0.0, 2.2 * (m.clock * 2.4).sin() * much);
            v.turn(Part::Body, (6.0 + 2.0 * (m.clock * 2.0).sin()) * much);
            v.wave(Part::Tail, 12.0 * much, m.clock * 4.0, 0.8);
            v.wave(Part::Loose, 10.0 * much, m.clock * 4.0, 0.8);
        }
        Gait::Lope => {
            // Fist and far foot together; the back rocks over them.
            feet([0.0, 0.5, 0.5, 0.0], 27.0, 8.5, 0.55, 0.0);
            v.foot[3] = Vec2::ZERO;
            let high = (2.0 * at - 0.6).cos();
            v.slide(Part::Body, 0.0, (-2.2 * high - 0.5) * much);
            v.turn(Part::Body, (4.0 + 6.0 * (at + 0.4).sin()) * much);
            v.turn(Part::Head, (-3.0 - 6.0 * (at + 0.1).sin()) * much);
            v.turn(Part::ArmFar, -9.0 * (at + 0.2).cos() * k);
            v.turn(Part::Weapon, 6.0 * (2.0 * at - 1.2).cos() * much);
            v.turn(Part::EarNear, 4.0 * high * much);
            v.turn(Part::EarFar, 4.0 * high * much);
            v.wave(Part::Tail, 10.0 * much, at - 0.3, 0.7);
        }
        Gait::Strut => {
            feet([0.0, 0.5, 0.0, 0.0], 22.0, 8.0, 0.6, 0.0);
            v.foot[2] = Vec2::ZERO;
            v.foot[3] = Vec2::ZERO;
            let t = (2.0 * m.stride).rem_euclid(1.0);
            let back = if t < 0.65 { t / 0.65 } else { 1.0 - smooth((t - 0.65) / 0.35) };
            v.slide(Part::Head, (4.5 - 9.0 * back) * much, 0.8 * back * much);
            v.turn(Part::Head, (-4.0 + 5.0 * back) * much);
            let high = (2.0 * at - 0.6).cos();
            v.slide(Part::Body, 0.0, (-1.8 * high * light - 0.8 * high) * much);
            v.turn(Part::Body, (2.0 + 3.5 * (at + 0.4).sin()) * much);
            v.curl(Part::Tail, 5.0 * high * much);
            v.wave(Part::Loose, 5.0 * much, 2.0 * at - 1.0, 0.6);
            v.turn(Part::WingNear, 3.0 * high * much);
        }
        Gait::Plod => {
            // Hind foot, front foot, hind foot, front foot; the body falls into each.
            feet([0.0, 0.5, 0.25, 0.75], 23.0, 8.0, 0.7, 0.0);
            let land = (0.5 + 0.5 * (4.0 * at + 0.6).cos()).powi(3);
            v.slide(Part::Body, 1.2 * (2.0 * at).sin() * much, (1.8 * land - 1.0) * much);
            v.squash(Part::Body, 0.035 * land * much);
            v.turn(Part::Body, 2.2 * at.sin() * much);
            v.slide(Part::Rear, 0.0, 1.6 * (2.0 * at).sin() * k);
            v.slide(Part::Front, 0.0, -1.6 * (2.0 * at).sin() * k);
            v.turn(Part::Head, (-2.5 * at.sin() + 3.5 * (2.0 * at - 0.8).sin()) * much);
            v.wave(Part::Tail, 8.0 * much, at - 0.4, 0.8);
            v.wave(Part::Loose, 5.0 * much, 2.0 * at - 1.0, 0.6);
        }
        Gait::Shuffle => {
            let roll = at.sin();
            let tilt = (8.0 * roll * k).to_radians();
            // It stands on one corner while the other goes up and ahead.
            let corner = vec2(p.side * 0.4 * roll.signum(), 0.0);
            let lift = corner - Vec2::from_angle(tilt).rotate(corner);
            v.slide(Part::Body, lift.x + 1.5 * (2.0 * at).sin() * much, lift.y);
            v.turn(Part::Body, tilt.to_degrees());
            let land = at.cos().abs().powi(6);
            v.squash(Part::Body, 0.05 * land * much);
            v.turn(Part::Head, -7.0 * (at - 0.5).sin() * much);
            v.slide(Part::Head, 0.0, 2.5 * (at - 0.6).cos().abs().powi(4) * much);
            v.turn(Part::ArmNear, 6.0 * (at - 0.8).sin() * much);
            v.wave(Part::Tail, 8.0 * much, at - 0.8, 0.8);
            v.wave(Part::Loose, 9.0 * much, at - 1.0, 0.6);
            v.shut(p, 0.4 * (at - 0.5).cos().abs().powi(4) * much);
        }
        Gait::Burrow => {
            // The heap heaves along like a wave; who is in it ducks and digs.
            let duck = (0.5 - 0.5 * at.cos()).powi(2);
            v.slide(Part::Rear, 0.0, 2.4 * at.sin() * k);
            v.slide(Part::Front, 1.5 * at.cos() * k, -2.4 * at.sin() * k);
            v.squash(Part::Body, 0.05 * at.cos() * k);
            v.slide(Part::Head, 1.5 * at.sin() * k, 11.0 * duck * k);
            v.turn(Part::Head, (5.0 - 7.0 * at.sin()) * much);
            v.turn(Part::ArmNear, 17.0 * (at + 0.6).sin() * k);
            v.turn(Part::ArmFar, -17.0 * (at + 0.6).sin() * k);
        }
    }
}

/// `b` from -1 to 1; the blow lands at 0.
fn strike(p: &Puppet, b: f32, much: f32, v: &mut Moves) {
    let (wind, out) = if b < 0.0 {
        (smooth(b + 1.0), 0.0)
    } else {
        (1.0 - ease_out(b / 0.14), ease_out(b / 0.14) * (1.0 - smooth((b - 0.3) / 0.7)))
    };
    let (wind, out) = (wind * much, out * much);
    let mass = 1.0 - 0.4 * p.heavy;
    let four = on_four(p.gait);
    let (near, far) = (p.swing(Part::ArmNear), p.swing(Part::ArmFar));
    v.turn(Part::EarNear, -18.0 * (wind + out));
    v.turn(Part::EarFar, -14.0 * (wind + out));
    match p.blow {
        Blow::Swipe => {
            v.slide(Part::Body, (-5.0 * wind + 10.0 * out) * mass, -2.0 * wind);
            v.turn(Part::Body, -8.0 * wind + 6.0 * out);
            v.turn(Part::Head, 5.0 * wind - 5.0 * out);
            if four {
                v.foot[2] += vec2(-2.0, -21.0) * wind + vec2(23.0, -9.0) * out;
            } else {
                // An arm that swings freely goes up and comes down in front.
                let swipe = |part, raised, struck| {
                    if p.swing(part) < 1.0 {
                        return (raised * wind + struck * out) * 0.4;
                    }
                    p.aim(part, raised).max(-170.0) * wind + p.aim(part, struck) * out
                };
                v.turn(Part::ArmNear, swipe(Part::ArmNear, -72.0, 24.0));
                v.turn(Part::ArmFar, swipe(Part::ArmFar, -50.0, 30.0));
            }
            v.turn(Part::WingNear, (30.0 * wind - 30.0 * out) * p.lifts(Part::WingNear));
            v.curl(Part::Tail, 9.0 * wind - 6.0 * out);
        }
        Blow::Bite => {
            v.slide(Part::Body, (-5.0 * wind + 8.0 * out) * mass, 1.0 * wind);
            v.turn(Part::Body, -4.0 * wind + 5.0 * out);
            v.turn(Part::Head, -12.0 * wind + 9.0 * out);
            v.slide(Part::Head, -4.0 * wind + 9.0 * out, -2.0 * wind + 1.0 * out);
            v.turn(Part::Jaw, 26.0 * wind);
            v.curl(Part::Tail, 8.0 * wind - 6.0 * out);
        }
        Blow::Spit => {
            v.slide(Part::Body, -3.0 * wind - 3.0 * out, 0.0);
            v.turn(Part::Body, -6.0 * wind + 3.0 * out);
            v.turn(Part::Head, -21.0 * wind + 12.0 * out);
            v.slide(Part::Head, -5.0 * wind + 7.0 * out, -2.5 * wind);
            v.turn(Part::Jaw, 14.0 * wind + 20.0 * out);
            v.curl(Part::Tail, 12.0 * wind - 7.0 * out);
            v.wave(Part::Loose, 8.0 * out, b * 20.0, 0.5);
        }
        Blow::Shoot => {
            v.slide(Part::Weapon, -8.0 * out, 0.0);
            v.slide(Part::Body, 1.5 * wind - 5.5 * out * mass, 0.0);
            v.turn(Part::Body, 2.0 * wind - 6.0 * out * mass);
            v.turn(Part::ArmFar, 3.0 * wind - 11.0 * out);
            v.turn(Part::ArmNear, 3.0 * wind - 9.0 * out);
            v.turn(Part::Head, 3.0 * wind + 4.0 * out);
            v.squash(Part::Body, 0.05 * out);
        }
        Blow::Yell => {
            let shake = (b * 55.0).sin() * out;
            v.turn(Part::Head, -9.0 * wind - 17.0 * out + 2.0 * shake);
            v.slide(Part::Head, 2.0 * out, -2.0 * wind - 1.0 * out);
            v.turn(Part::Jaw, 30.0 * out);
            v.squash(Part::Body, 0.06 * wind - 0.07 * out);
            v.turn(Part::Body, 3.0 * wind - 5.0 * out + shake);
            v.turn(Part::ArmNear, 12.0 * wind - 20.0 * out);
            v.curl(Part::Tail, 10.0 * out + 3.0 * shake);
        }
        Blow::Slam => {
            v.slide(Part::Body, (-3.0 * wind + 9.0 * out) * mass, -11.0 * wind);
            v.turn(Part::Body, -11.0 * wind + 10.0 * out);
            v.squash(Part::Body, -0.08 * wind + 0.15 * out);
            v.turn(Part::ArmNear, (-80.0 * wind + 30.0 * out) * near);
            v.turn(Part::ArmFar, (-70.0 * wind + 25.0 * out) * far);
            v.turn(Part::Head, 8.0 * wind - 4.0 * out);
            if four {
                v.foot[2] += vec2(4.0, -16.0) * wind + vec2(8.0, 0.0) * out;
                v.foot[3] += vec2(4.0, -16.0) * wind + vec2(8.0, 0.0) * out;
            } else {
                v.foot[0] += vec2(0.0, -6.0) * wind;
                v.foot[1] += vec2(0.0, -6.0) * wind;
            }
        }
        Blow::Throw => {
            v.turn(Part::ArmNear, (-120.0 * wind + 35.0 * out) * near);
            v.turn(Part::ArmFar, (-60.0 * wind + 30.0 * out) * far);
            v.turn(Part::Weapon, -30.0 * wind + 15.0 * out);
            v.slide(Part::Body, -4.0 * wind + 5.0 * out, 0.0);
            v.turn(Part::Body, -11.0 * wind + 9.0 * out);
            v.turn(Part::Head, 6.0 * wind - 5.0 * out);
            v.curl(Part::Tail, 6.0 * wind - 6.0 * out);
            v.shut(p, -0.15 * wind + 0.15 * out);
        }
        Blow::Stab => {
            v.slide(Part::Body, (-5.0 * wind + 9.0 * out) * mass, 0.0);
            v.turn(Part::Body, -7.0 * wind + 8.0 * out);
            v.turn(Part::ArmFar, 14.0 * wind - 10.0 * out);
            v.slide(Part::ArmFar, -6.0 * wind + 8.0 * out, 0.0);
            v.turn(Part::ArmNear, 18.0 * wind - 16.0 * out);
            v.slide(Part::Weapon, -4.0 * wind + 9.0 * out, 0.0);
            v.turn(Part::Head, 4.0 * wind - 6.0 * out);
            v.curl(Part::Tail, 5.0 * wind - 8.0 * out);
        }
        Blow::Cast => {
            let up = wind + out;
            v.turn(Part::ArmNear, (-55.0 * up + 6.0 * (b * 30.0).sin() * out) * near.max(0.5));
            v.turn(Part::ArmFar, (-45.0 * up - 6.0 * (b * 30.0).sin() * out) * far.max(0.5));
            v.turn(Part::WingNear, (40.0 * up + 7.0 * (b * 30.0).sin() * out) * p.lifts(Part::WingNear));
            v.turn(Part::WingFar, (40.0 * up - 7.0 * (b * 30.0).sin() * out) * p.lifts(Part::WingFar));
            v.slide(Part::Body, 0.0, -4.0 * out);
            v.squash(Part::Body, 0.05 * wind - 0.06 * out);
            v.turn(Part::Head, -6.0 * up);
            v.wave(Part::Loose, 14.0 * out, b * 16.0, 0.6);
            v.turn(Part::Weapon, -12.0 * wind + 16.0 * out);
        }
        Blow::Dive => {
            v.slide(Part::Body, -5.0 * wind + 14.0 * out, -9.0 * wind + 15.0 * out);
            v.turn(Part::Body, -12.0 * wind + 24.0 * out);
            v.turn(Part::WingNear, -30.0 * wind + 26.0 * out);
            v.turn(Part::WingFar, 26.0 * wind - 22.0 * out);
            v.turn(Part::LegNear, 10.0 * wind - 32.0 * out);
            v.turn(Part::LegFar, 10.0 * wind - 38.0 * out);
            v.turn(Part::Head, -10.0 * out);
        }
        Blow::Peck => {
            // Twice, quickly.
            let twice = if b < 0.0 { 0.0 } else { (b * 9.0).sin().abs() * (1.0 - smooth((b - 0.5) / 0.3)) };
            v.turn(Part::Head, (-16.0 * wind + 30.0 * twice * much) * mass);
            v.slide(Part::Head, -3.0 * wind + 5.0 * twice * much, 3.0 * twice * much);
            v.turn(Part::Body, -5.0 * wind + 9.0 * twice * much);
            v.turn(Part::WingNear, -14.0 * out);
            v.turn(Part::WingFar, 12.0 * out);
            v.curl(Part::Tail, 8.0 * twice * much);
        }
        Blow::Ambush => {
            v.slide(Part::Head, 5.0 * out, 13.0 * wind - 2.0 * out);
            v.turn(Part::Head, 6.0 * wind + 13.0 * out);
            v.squash(Part::Body, 0.1 * wind - 0.09 * out);
            v.slide(Part::Body, 4.0 * out, 0.0);
            v.turn(Part::ArmNear, 15.0 * wind - 24.0 * out);
            v.turn(Part::ArmFar, -15.0 * wind + 24.0 * out);
        }
        Blow::Point => {
            if p.has(Part::Weapon) {
                v.turn(Part::ArmNear, 16.0 * wind - 30.0 * out);
                v.turn(Part::ArmFar, 14.0 * wind - 20.0 * out);
            } else {
                // Empty hands give the order.
                let ahead = p.aim(p.strong_arm(), -8.0);
                v.turn(p.strong_arm(), 0.55 * ahead * wind + ahead * out);
            }
            let level = p.aim(Part::Weapon, 4.0);
            v.turn(Part::Weapon, (0.4 * level - 10.0) * wind + level * out);
            v.slide(Part::Weapon, -4.0 * wind, 0.0);
            v.slide(Part::Body, (-4.0 * wind + 6.0 * out) * mass, -2.0 * out);
            v.turn(Part::Body, -5.0 * wind + 5.0 * out);
            v.turn(Part::Head, -3.0 * wind - 6.0 * out);
            v.curl(Part::Loose, 5.0 * wind - 8.0 * out);
        }
        Blow::Slash => {
            // Where arm and blade point, whatever else turns them.
            let arm = p.strong_arm();
            let lean = -10.0 * wind + 11.0 * out;
            let arm_turn = (p.aim(arm, -62.0) + 10.0) * wind + (p.aim(arm, 22.0) - 11.0) * out;
            v.turn(arm, arm_turn * p.swing(arm));
            let blade = (p.aim(Part::Weapon, -118.0) + 10.0) * wind + (p.aim(Part::Weapon, 30.0) - 11.0) * out;
            v.turn(Part::Weapon, blade - arm_turn * p.swing(arm));
            let other = if arm == Part::ArmFar { Part::ArmNear } else { Part::ArmFar };
            v.turn(other, (-16.0 * wind + 30.0 * out) * p.swing(other));
            v.slide(Part::Body, (-5.0 * wind + 9.0 * out) * mass, -3.0 * wind + 1.5 * out);
            v.turn(Part::Body, lean);
            v.squash(Part::Body, -0.04 * wind + 0.06 * out);
            v.turn(Part::Head, 6.0 * wind - 8.0 * out);
            v.curl(Part::Tail, 8.0 * wind - 8.0 * out);
            v.wave(Part::Loose, 6.0 * out, b * 14.0, 0.5);
        }
        Blow::Gulp => {
            // Seen from the front its jaws meet all along.
            v.turn(Part::Head, -10.0 * wind + 2.0 * out);
            v.slide(Part::Head, 0.0, -4.0 * wind + 5.0 * out);
            v.turn(Part::Jaw, 1.5 * wind - 3.0 * out);
            v.slide(Part::Jaw, 0.0, -16.0 * out);
            v.slide(Part::Body, -5.0 * wind + 13.0 * out, 0.0);
            v.squash(Part::Body, 0.05 * wind - 0.04 * out);
            v.turn(Part::Body, -3.0 * wind + 2.0 * out);
        }
        Blow::Belch => {
            let shake = (b * 50.0).sin() * out;
            v.grow(Part::Jaw, 1.0 + 0.24 * wind - 0.3 * out);
            v.turn(Part::Jaw, 2.5 * shake);
            v.slide(Part::Head, 0.0, -2.0 * wind + 2.5 * out);
            v.turn(Part::Head, -6.0 * wind + 9.0 * out);
            v.slide(Part::Body, -3.0 * wind + 4.0 * out, 0.0);
            v.turn(Part::Body, -7.0 * wind + 6.0 * out);
            v.squash(Part::Body, -0.05 * wind + 0.1 * out);
        }
        Blow::Pounce => {
            // In the air when the blow lands, so it crouches early.
            let there = if b < 0.0 { smooth((b + 0.45) / 0.45) } else { 1.0 - smooth((b - 0.2) / 0.5) };
            let crouch = smooth((b + 1.0) / 0.35) * (1.0 - smooth((b + 0.5) / 0.2));
            let high = 4.0 * there * (1.0 - there);
            let land = smooth((b + 0.06) / 0.06) * (1.0 - smooth((b - 0.06) / 0.2));
            let leap = vec2(24.0 * there - 5.0 * crouch, -19.0 * high) * much;
            v.slide(Part::Body, leap.x, leap.y);
            v.foot.iter_mut().for_each(|f| *f += leap);
            v.squash(Part::Body, (0.14 * crouch - 0.08 * high + 0.15 * land) * much);
            v.turn(Part::Body, (-16.0 * high * if b < 0.0 { 1.0 } else { -0.6 } + 6.0 * land) * much);
            v.turn(Part::Head, (5.0 * crouch + 6.0 * land) * much);
            v.curl(Part::Tail, (7.0 * high - 6.0 * crouch) * much);
        }
        Blow::Bristle => {
            let shake = (b * 50.0).sin() * out;
            v.slide(Part::Head, -7.0 * wind + 5.0 * out, 2.0 * wind);
            v.turn(Part::Head, 10.0 * wind - 5.0 * out);
            v.slide(Part::Body, -6.0 * wind + 10.0 * out, -5.0 * out);
            v.squash(Part::Body, 0.1 * wind - 0.06 * out);
            v.turn(Part::Body, 3.0 * wind - 4.0 * out + 1.5 * shake);
            v.grow(Part::Loose, 1.0 - 0.05 * wind + 0.13 * out);
            v.turn(Part::Loose, 3.0 * shake);
        }
    }
}

fn flinch(p: &Puppet, hit: f32, v: &mut Moves) {
    if hit <= 0.0 {
        return;
    }
    let h = hit * hit * (1.0 - 0.55 * p.heavy);
    v.slide(Part::Body, -6.0 * h, 0.0);
    v.turn(Part::Body, -9.0 * h);
    v.squash(Part::Body, 0.09 * h);
    v.turn(Part::Head, -13.0 * h);
    v.turn(Part::EarNear, -26.0 * h);
    v.turn(Part::EarFar, -22.0 * h);
    v.curl(Part::Tail, 13.0 * h);
    v.turn(Part::ArmNear, if on_four(p.gait) { 0.0 } else { -22.0 * h });
    v.turn(Part::ArmFar, if on_four(p.gait) { 0.0 } else { 18.0 * h });
    v.turn(Part::WingNear, -24.0 * h);
    v.turn(Part::WingFar, 20.0 * h);
    if p.has(Part::Lid) {
        v.duck(p, 0.6 * h);
        v.shut(p, 0.4 * h);
    }
}

fn go_down(p: &Puppet, m: &Moment, v: &mut Moves) {
    let t = m.fall.clamp(0.0, 1.0);
    v.loose_feet = smooth(t * 5.0);
    let middle = p.feet - vec2(0.0, p.height * 0.45);
    let around = |point: Vec2, turn: f32, size: Vec2| {
        Affine2::from_translation(point)
            * Affine2::from_angle(turn.to_radians())
            * Affine2::from_scale(size)
            * Affine2::from_translation(-point)
    };
    // What still moves when it lies there.
    let twitch = (t * 40.0).sin() * smooth((t - 0.5) * 4.0) * (1.0 - t);
    match p.fall {
        Fall::Flop if on_four(p.gait) || matches!(p.gait, Gait::Hop | Gait::Crawl | Gait::Strut) => {
            // A hop, half a turn, and four legs in the air.
            let hop = 4.0 * ease_out(t * 1.7) * (1.0 - ease_out(t * 1.7));
            let land = smooth((t - 0.42) * 8.0);
            let up = vec2(0.0, -p.height * 0.35 * hop + p.height * 0.1 * land);
            v.whole = Affine2::from_translation(up)
                * around(middle, -180.0 * smooth(t * 2.1), vec2(1.0 + 0.06 * land, 1.0 - 0.1 * land));
            v.curl(Part::Tail, -8.0 * land);
            v.turn(Part::Head, -14.0 * land);
            for (i, x) in [-5.0, -2.0, 5.0, 2.0].into_iter().enumerate() {
                v.foot[i] += vec2(x * land + 5.0 * twitch * (i as f32 - 1.5), -2.0 * land);
            }
        }
        Fall::Flop | Fall::Topple => {
            let heavy = if p.fall == Fall::Topple { bounce(t) } else { bounce(t * 1.15) };
            // Over its heel and onto its back.
            let heel = p.feet - vec2(p.side * 0.2, 0.0);
            let squash = smooth((t - 0.45) * 7.0) * (1.0 - smooth((t - 0.62) * 5.0));
            // It lies where it stood, and not behind its ring.
            let back = Affine2::from_translation(vec2(p.height * 0.38 * heavy, 0.0));
            v.whole = back * around(heel, -86.0 * heavy, vec2(1.0 - 0.1 * squash, 1.0));
            v.turn(Part::ArmNear, (-50.0 * heavy + 9.0 * twitch) * p.swing(Part::ArmNear));
            v.turn(Part::ArmFar, (-70.0 * heavy - 9.0 * twitch) * p.swing(Part::ArmFar));
            v.turn(Part::Head, -10.0 * heavy);
            v.curl(Part::Tail, 6.0 * heavy);
            v.foot[0] += vec2(9.0 * heavy + 6.0 * twitch, 0.0);
            v.foot[1] += vec2(3.0 * heavy - 6.0 * twitch, 0.0);
        }
        Fall::Crumple => {
            let down = bounce(t);
            v.whole = around(p.feet, 11.0 * down, vec2(1.0 + 0.1 * down, 1.0 - 0.34 * down));
            v.turn(Part::Head, 16.0 * down);
            // Who sits in a heap goes down into it.
            v.slide(Part::Head, 2.0 * down, if p.gait == Gait::Burrow { 15.0 } else { 4.0 } * down);
            v.turn(Part::ArmNear, 30.0 * down);
            v.turn(Part::ArmFar, -30.0 * down);
            v.curl(Part::Tail, -7.0 * down);
            v.curl(Part::Loose, 9.0 * down);
        }
        Fall::Drop => {
            let down = smooth(t * 1.9);
            let land = smooth((t - 0.5) * 8.0);
            v.whole = around(middle, -200.0 * down, vec2(1.0 + 0.1 * land, 1.0 - 0.16 * land));
            v.turn(Part::WingNear, -60.0 * down + 14.0 * twitch);
            v.turn(Part::WingFar, 55.0 * down - 14.0 * twitch);
            v.turn(Part::Head, -18.0 * down);
        }
        Fall::Shut => {
            let down = bounce((t - 0.12) * 1.5);
            let slam = smooth((t - 0.42) * 10.0) * (1.0 - smooth((t - 0.55) * 5.0));
            v.duck(p, smooth(t * 4.0));
            v.shut(p, down);
            v.squash(Part::Body, 0.1 * slam);
            v.turn(Part::Body, -4.0 * down + 3.0 * twitch);
        }
    }
}

/// From the moves of the pieces to one transform per bone.
fn place(p: &Puppet, v: &Moves, out: &mut Vec<Affine2>) {
    out.clear();
    let mut leg = [Affine2::IDENTITY; 3];
    for (i, bone) in p.bones.iter().enumerate() {
        let part = bone.part as usize;
        let own = if bone.link == 0 {
            let along = (bone.tip - bone.joint).normalize_or(Vec2::NEG_Y);
            bend(bone.joint, along, v.turn[part][0], v.slide[part], v.long[part], v.wide[part])
        } else {
            let turn = v.turn[part][(bone.link as usize).min(LINKS - 1)];
            bend(bone.joint, Vec2::NEG_Y, turn, Vec2::ZERO, 1.0, 1.0)
        };
        if bone.part == Part::Body {
            out.push(v.whole * own);
            continue;
        }
        let parent = out[bone.parent as usize];
        if p.kneed() && matches!(bone.part, Part::LegNear | Part::LegFar) {
            if bone.link == 0 {
                let foot = usize::from(bone.part == Part::LegFar);
                let ankle = p.bones[i + 1].tip + v.foot[foot];
                let ankle = ankle.lerp(parent.transform_point2(ankle), v.loose_feet);
                let tilt = v.tilt[foot].to_radians() + v.loose_feet * parent.matrix2.x_axis.to_angle();
                leg = kneel([bone.joint, bone.tip, p.bones[i + 1].tip], parent.transform_point2(bone.joint), ankle, tilt);
            }
            out.push(leg[(bone.link as usize).min(2)]);
            continue;
        }
        let Some(foot) = stands_on(p.gait, bone.part).filter(|_| bone.link == 0) else {
            out.push(parent * own);
            continue;
        };
        // A leg reaches from its hip, wherever that is now, to where the foot
        // stands. A short one takes short steps.
        let step = v.foot[foot] * ((bone.tip - bone.joint).length() / 24.0).min(1.0);
        let with_body = parent.transform_point2(bone.tip + step);
        let on_ground = bone.tip + step;
        let target = on_ground.lerp(with_body, v.loose_feet);
        let hip = parent.transform_point2(bone.joint);
        let (was, is) = (bone.tip - bone.joint, target - hip);
        let long = (is.length() / was.length().max(1.0)).clamp(0.72, 1.28);
        let turn = was.angle_to(is);
        let along = was.normalize_or(Vec2::Y);
        out.push(
            Affine2::from_translation(hip)
                * Affine2::from_mat2(Mat2::from_angle(turn) * stretch(along, long, 1.0))
                * Affine2::from_translation(-bone.joint),
        );
    }
}

/// A leg from where the hip is to where the ankle is to be: thigh, shin and
/// foot. The knee goes forward, to the right. `from`: hip, knee and ankle as in
/// the picture.
fn kneel(from: [Vec2; 3], hip: Vec2, ankle: Vec2, tilt: f32) -> [Affine2; 3] {
    let (thigh, shin) = (from[1] - from[0], from[2] - from[1]);
    let (a, b) = (thigh.length().max(1.0), shin.length().max(1.0));
    let way = ankle - hip;
    let far = way.length().max(1.0);
    // A leg that is too short for it gets a little longer and does not tear off.
    let long = (far / (a + b) * 1.001).clamp(1.0, 1.2);
    let (a, b) = (a * long, b * long);
    let far = far.clamp((a - b).abs() + 0.5, a + b);
    let ahead = (far * far + a * a - b * b) / (2.0 * far);
    let out = (a * a - ahead * ahead).max(0.0).sqrt();
    let along = way.normalize_or(Vec2::Y);
    // To the right of somebody who looks right: up the other side of the leg.
    let front = if along.perp().x > 0.0 { along.perp() } else { -along.perp() };
    let knee = hip + along * ahead + front * out;
    let link = |was: Vec2, at: Vec2, start: Vec2, is: Vec2| {
        Affine2::from_translation(start)
            * Affine2::from_mat2(Mat2::from_angle(was.angle_to(is)) * stretch(was.normalize_or(Vec2::Y), long, 1.0))
            * Affine2::from_translation(-at)
    };
    let end = hip + along * far;
    [
        link(thigh, from[0], hip, knee - hip),
        link(shin, from[1], knee, end - knee),
        Affine2::from_translation(end) * Affine2::from_angle(tilt) * Affine2::from_translation(-from[2]),
    ]
}

/// `long` along a direction, `wide` across it.
fn stretch(along: Vec2, long: f32, wide: f32) -> Mat2 {
    let frame = Mat2::from_cols(along, along.perp());
    frame * Mat2::from_diagonal(vec2(long, wide)) * frame.transpose()
}

fn bend(joint: Vec2, along: Vec2, turn: f32, slide: Vec2, long: f32, wide: f32) -> Affine2 {
    Affine2::from_translation(joint + slide)
        * Affine2::from_mat2(Mat2::from_angle(turn.to_radians()) * stretch(along, long, wide))
        * Affine2::from_translation(-joint)
}
