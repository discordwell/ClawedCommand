//! What a person writes down about a picture: where its joints are.
//!
//! Places are pixels of the 128 by 128 picture, x to the right, y down, as an
//! image editor shows them.

use serde::{Deserialize, Serialize};

/// The moving pieces a figure can have. "Near" is the side towards us.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Part {
    /// Everything that is no other piece. It bends between `Rear` and `Front`.
    Body,
    Rear,
    Front,
    Head,
    Jaw,
    EarNear,
    EarFar,
    Tail,
    /// The legs of who walks on two, the hind legs of who walks on four.
    LegNear,
    LegFar,
    /// Arms, or front legs.
    ArmNear,
    ArmFar,
    WingNear,
    WingFar,
    Weapon,
    Wheel,
    /// Hangs or stands loosely and sways after the rest: a flag, a bag, gills.
    Loose,
    /// Only there while it strikes, and grows out of its joint: rings of sound,
    /// a muzzle flash. Cut it, or its ink stays where it was.
    Burst,
    /// Only there while it runs: what its feet throw up. Cut it, too.
    Dust,
    /// Shuts over who sits in the box below it. Cut it and who sits there, and
    /// put both behind the `trunk`, which is the front of the box.
    Lid,
}

impl Part {
    pub const ALL: [Part; 20] = [
        Part::Body,
        Part::Rear,
        Part::Front,
        Part::Head,
        Part::Jaw,
        Part::EarNear,
        Part::EarFar,
        Part::Tail,
        Part::LegNear,
        Part::LegFar,
        Part::ArmNear,
        Part::ArmFar,
        Part::WingNear,
        Part::WingFar,
        Part::Weapon,
        Part::Wheel,
        Part::Loose,
        Part::Burst,
        Part::Dust,
        Part::Lid,
    ];
}

/// How it gets about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gait {
    /// Four legs, corner to corner.
    Trot,
    /// Four legs in a gallop: the quick and small.
    Scamper,
    /// Four legs, belly low, shoulders rolling.
    Slink,
    /// Two legs.
    Stride,
    /// Two legs and a lot of weight.
    Stomp,
    /// Sits more than it walks: rocks from side to side.
    Waddle,
    /// One jump after the other.
    Hop,
    /// On wheels, or pushed.
    Roll,
    /// Drags itself along.
    Crawl,
    /// Flies with its wings.
    Flap,
    /// Hangs in the air.
    Float,
    /// A heap of earth that wanders, with somebody in it.
    Burrow,
    /// Two legs and the knuckles of the near fist, as apes do.
    Lope,
    /// Two legs of a bird: its head stays where it is, and then catches up.
    Strut,
    /// Four legs and a lot of weight: one foot after the other.
    Plod,
    /// A box with somebody in it, from one lower corner to the other, as one
    /// moves a wardrobe.
    Shuffle,
}

/// How it strikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blow {
    /// A paw with claws, from above.
    Swipe,
    Bite,
    /// Head back, then out with it.
    Spit,
    /// The whole body takes the recoil.
    Shoot,
    /// Head up, mouth open.
    Yell,
    /// Drops its weight on the other.
    Slam,
    Throw,
    Stab,
    /// Both arms up.
    Cast,
    /// Down from the air and up again.
    Dive,
    Peck,
    /// Down into its hole, and out of it head first.
    Ambush,
    /// A weapon that hangs down comes up and points at the other.
    Point,
    /// Draws its head in and bursts out with all its spines.
    Bristle,
    /// What the arm holds goes up and comes down in front.
    Slash,
    /// A mouth that stands open anyway: wider, and shut around the other.
    Gulp,
    /// Blows up its throat, the `Jaw`, and lets go.
    Belch,
    /// Jumps on the other, and back again.
    Pounce,
}

/// How it goes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Fall {
    /// On its side, legs out.
    #[default]
    Flop,
    /// Over like a barrel, and a bounce.
    Topple,
    /// Sinks into itself.
    Crumple,
    /// Out of the air, turning.
    Drop,
    /// Ducks into its box, and the lid comes down.
    Shut,
}

/// How a piece hangs on the figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum How {
    /// Stays in the picture of what it hangs on, which bends there. No seams,
    /// and the best for everything that moves a little.
    #[default]
    Bend,
    /// Cut out along its outline and drawn by itself; what it covered is filled
    /// in. For what swings far: wings, a raised arm, wheels.
    Cut,
    /// Painted by itself, in the picture beside the rig: a column for each such
    /// piece as they come here, then one for the body; the dark rims that go
    /// behind all of them in a second row. It needs no outline. The pictures
    /// come from `tools/draw_cast.py` and `tools/draw_mech.py`.
    Drawn,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Joint {
    pub part: Part,
    /// From the joint to the far end, with bends in between for what is long:
    /// every stretch is a link of its own.
    pub along: Vec<(f32, f32)>,
    /// Around everything that moves with it. Generous where there is nothing.
    #[serde(default)]
    pub outline: Vec<(f32, f32)>,
    #[serde(default)]
    pub how: How,
    /// What it hangs on. The body, if not said.
    #[serde(default = "body")]
    pub on: Part,
    /// Drawn before the body, which covers it.
    #[serde(default)]
    pub behind: bool,
    /// How soft the joint is, in pixels: the body bends into the piece there.
    #[serde(default = "soft")]
    pub soft: f32,
}

fn body() -> Part {
    Part::Body
}

fn soft() -> f32 {
    7.0
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rig {
    /// Below `assets/sprites/`, without `_idle.png`.
    pub picture: String,
    /// The picture looks to the left; all others look right.
    #[serde(default)]
    pub looks_left: bool,
    pub gait: Gait,
    pub blow: Blow,
    #[serde(default)]
    pub fall: Fall,
    /// Around the body alone, as if no piece lay over it: where a cut piece
    /// does, the body is filled in, and it covers what is `behind`. Only needed
    /// when something is cut.
    #[serde(default)]
    pub trunk: Vec<(f32, f32)>,
    /// Around what is painted but is not the figure: ground, a shadow, smoke.
    #[serde(default)]
    pub without: Vec<Vec<(f32, f32)>>,
    /// Boxes around what is written on it, left top and right bottom. A figure is
    /// turned round like in a mirror, and these are turned back.
    #[serde(default)]
    pub words: Vec<((f32, f32), (f32, f32))>,
    /// Where it stands, if the lowest part of the picture tells it wrong.
    #[serde(default)]
    pub feet: Option<(f32, f32)>,
    /// From the seat to the shoulders: the body bends along this line.
    pub spine: ((f32, f32), (f32, f32)),
    /// How far it steps, against others of its gait.
    #[serde(default = "one")]
    pub step: f32,
    /// 0 for a mouse, 1 for a walking house: slower, and lands harder.
    #[serde(default)]
    pub heavy: f32,
    /// Back to front.
    pub joints: Vec<Joint>,
}
