//! Units as puppets: one picture each, bent at its joints for every picture on
//! the screen (crate `cc_puppet`). [`Figure`] is what a unit has instead of a
//! sprite; `tweens` tells it what the unit does, [`lay_out`] bends it.

pub mod draw;
mod dust;
mod marks;

use std::collections::HashMap;
use std::sync::Arc;

use bevy::camera::CameraUpdateSystems;
use bevy::camera::visibility::VisibilitySystems;
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use cc_core::components::{Backdrop, Dead, Health, Owner, Selected, VoiceBuffed};
use cc_puppet::motion::{Moment, pose};
use cc_puppet::puppet::{Cast, Puppet, TO_THE_LEFT, read};
use cc_sim::resources::Holds;

use crate::explore::ExploreState;
use crate::orders_given::Led;
use crate::renderer::health_bars::FEW;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::mips::{LEVELS, add_mips, clear};
use crate::renderer::selection::{FLASH_SECS, side_of};
use crate::renderer::signs::Signs;
use crate::renderer::tweens::{TweenState, move_figures};
use crate::renderer::measure::ArtMeasure;
use crate::renderer::units::Facing;
use crate::renderer::zoom_lod::{self, ZoomTier};
use crate::setup::UnitMesh;
use crate::who::Who;
use crate::yard_view::LookedAfter;
use draw::{FigureDrawPlugin, Piece, Shape, Troupe, corner};
use marks::{MarkPlaces, Standing};

/// How far outside of the window a figure may stand and still show, in map pixels.
const RIM: f32 = 70.0;
/// Seconds of a turn from one side to the other.
const TURN_SECS: f32 = 0.16;
/// Ends the name of a second picture of somebody: from behind, as they go up the
/// screen. It looks to the same side and has the same joints.
const FROM_BEHIND: &str = "_back";
/// A third one: from behind, with the head turned to who goes beside them.
const ASIDE: &str = "_aside";

/// Everybody who has joints. All their pieces and the marks around them go onto
/// one large picture, army by army as they arrive: what shares a picture is
/// drawn in one go.
#[derive(Resource)]
pub struct Figures {
    puppets: Arc<Vec<Puppet>>,
    by_name: HashMap<String, usize>,
    /// Who stands in for each puppet that looks left: itself, or one whose words read right.
    to_the_left: Vec<usize>,
    /// Each puppet as one sees it from behind, if somebody has drawn that.
    from_behind: Vec<Option<usize>>,
    aside: Vec<Option<usize>>,
    sheet: Handle<Image>,
    size: Vec2,
    /// Per army, and last the signs: where its picture goes, and the picture
    /// until it is there.
    armies: Vec<(UVec2, Option<Handle<Image>>)>,
    marks: MarkPlaces,
}

impl Figures {
    pub fn of(&self, who: Who) -> Option<usize> {
        self.named(&who.art())
    }

    /// By its picture, without the ending.
    pub fn named(&self, picture: &str) -> Option<usize> {
        self.by_name.get(puppet_name(picture)?).copied()
    }

    pub fn puppet_at(&self, number: usize) -> &Puppet {
        &self.puppets[number]
    }

    /// As `renderer::measure` has it for a picture of a building.
    pub fn measure(&self, puppet: usize) -> ArtMeasure {
        let p = &self.puppets[puppet];
        ArtMeasure {
            feet: Vec2::new(p.feet.x - 64.0, 64.0 - p.feet.y),
            height: p.height,
            side: p.side,
            colors: p.colors.map(|[r, g, b]| Color::srgb_u8(r, g, b)),
        }
    }
}

/// The puppet of a picture. The picture of a hero says that it stands.
fn puppet_name(picture: &str) -> Option<&str> {
    let name = picture.strip_prefix("sprites/")?;
    Some(name.strip_suffix("_idle").unwrap_or(name))
}

/// A unit drawn as a puppet, and what it is doing now.
#[derive(Component)]
pub struct Figure {
    pub puppet: usize,
    pub moment: Moment,
    /// How large, against its usual size.
    pub grown: f32,
    pub tint: LinearRgba,
    /// Shapes of it in one colour, for this picture only: colour, depth against it, outline.
    pub glows: Vec<(LinearRgba, f32, f32)>,
    /// Treads so far, for the dust.
    tread: u32,
    /// Seconds left of the flash of a fresh selection.
    flash: f32,
    pub signs: Signs,
    /// From -1, to the left, to 1.
    side: f32,
    /// One sees its back.
    back: bool,
    /// It looks at who goes beside it.
    pub aside: bool,
    pose: Vec<Affine2>,
}

impl Figure {
    pub fn new(puppet: usize, seed: u32) -> Self {
        // Neighbours do not breathe in step.
        let clock = (seed % 97) as f32 * 0.41;
        Self {
            puppet,
            moment: Moment { clock, seed, ..default() },
            grown: 1.0,
            tint: LinearRgba::WHITE,
            glows: Vec::new(),
            tread: 0,
            flash: 0.0,
            signs: Signs::default(),
            side: 1.0,
            back: false,
            aside: false,
            pose: Vec::new(),
        }
    }
}

/// Somebody in a room or a street who is no unit: drawn like one, without ring and bar.
#[derive(Component, Default)]
pub struct Passerby {
    pub size: f32,
    pub facing: Facing,
}

pub struct FiguresPlugin;

impl Plugin for FiguresPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FigureDrawPlugin).add_systems(Update, join_sheets).add_systems(
            Update,
            dust::kick_up.after(move_figures).run_if(zoom_lod::is_tactical),
        ).add_systems(
            PostUpdate,
            lay_out
                .after(CameraUpdateSystems)
                .after(TransformSystems::Propagate)
                .after(VisibilitySystems::VisibilityPropagate),
        );
    }
}

/// Side of a mark's picture, and the space around it on the sheet.
const MARK: u32 = 128;
const MARK_GAP: u32 = 16;

pub fn load(
    mut commands: Commands,
    server: Res<AssetServer>,
    marks: Res<MarkImages>,
    mut images: ResMut<Assets<Image>>,
    mut troupe: ResMut<Troupe>,
) {
    let bytes = include_bytes!("../../../../../assets/puppets/puppets.bin");
    let Cast { sheets, puppets } = read(bytes).unwrap_or_else(|| {
        error!("puppets.bin is of another form; make it anew with `puppets bake`");
        Cast::default()
    });
    // The marks in a row at the top, then the signs, and below them the armies
    // in two columns: no side may be longer than 2048, which every graphics card
    // takes.
    let column = sheets.iter().map(|s| s.size.x as u32).fold(1024, u32::max);
    let strip = UVec2::new(0, MARK + 2 * MARK_GAP);
    let mut down = [strip.y + MARK + MARK_GAP; 2];
    let mut armies: Vec<(UVec2, Option<Handle<Image>>)> = sheets
        .iter()
        .map(|s| {
            let n = usize::from(down[1] < down[0]);
            let here = UVec2::new(n as u32 * column, down[n]);
            down[n] += s.size.y as u32;
            (here, Some(server.load(format!("sprites/puppets/{}.png", s.name))))
        })
        .collect();
    armies.push((strip, Some(server.load("sprites/tricks/signs.png"))));
    let (wide, down) = (2 * column, down[0].max(down[1]));
    let size = UVec2::new(wide, down);
    let mut all = clear(size, LEVELS);
    let mut place = |n: u32, mark: &Handle<Image>| {
        let at = UVec2::new(MARK_GAP + n * (MARK + MARK_GAP), MARK_GAP);
        if let Some(mark) = images.get(mark) {
            copy_into(&mut all, mark, at);
        }
        Rect::from_corners(at.as_vec2(), (at + MARK).as_vec2())
    };
    let parts = |r: Rect| Rect { min: r.min / size.as_vec2(), max: r.max / size.as_vec2() };
    let dot = place(4, &marks.dot);
    let places = MarkPlaces {
        shadow: parts(place(0, &marks.shadow)),
        ring: parts(place(1, &marks.ring)),
        select: parts(place(2, &marks.select)),
        star: parts(place(3, &marks.star)),
        wave: parts(place(5, &marks.wave)),
        paw: parts(place(6, &marks.paw)),
        dot: parts(dot),
        signs: std::array::from_fn(|i| {
            let corner = strip + UVec2::new(i as u32 * (MARK + MARK_GAP) + MARK_GAP / 2, MARK_GAP / 2);
            parts(Rect::from_corners(corner.as_vec2(), (corner + MARK).as_vec2()))
        }),
        white: dot.center() / size.as_vec2(),
    };
    let by_name: HashMap<String, usize> = puppets.iter().enumerate().map(|(i, p)| (p.name.clone(), i)).collect();
    let to_the_left = puppets.iter().enumerate();
    let to_the_left = to_the_left.map(|(i, p)| by_name.get(&format!("{}{TO_THE_LEFT}", p.name)).copied().unwrap_or(i)).collect();
    let other = |end: &str| puppets.iter().map(|p| by_name.get(&format!("{}{end}", p.name)).copied()).collect();
    let (from_behind, aside) = (other(FROM_BEHIND), other(ASIDE));
    let puppets = Arc::new(puppets);
    troupe.puppets = puppets.clone();
    let sheet = images.add(all);
    commands.insert_resource(Figures { puppets, by_name, to_the_left, from_behind, aside, sheet, size: size.as_vec2(), armies, marks: places });
}

/// Put every army's picture on the large one when it has arrived.
fn join_sheets(
    mut events: MessageReader<AssetEvent<Image>>,
    figures: Option<ResMut<Figures>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut figures) = figures else {
        return;
    };
    for event in events.read() {
        let AssetEvent::LoadedWithDependencies { id } = event else {
            continue;
        };
        let army = figures.armies.iter().position(|(_, h)| h.as_ref().is_some_and(|h| h.id() == *id));
        let Some(mut part) = army.and_then(|_| images.remove(*id)) else {
            continue;
        };
        let (place, _) = figures.armies[army.unwrap_or(0)];
        figures.armies[army.unwrap_or(0)].1 = None;
        add_mips(&mut part, LEVELS);
        if let Some(all) = images.get_mut(&figures.sheet) {
            copy_into(all, &part, place);
        }
    }
}

/// Copy a picture with all its halved copies into a larger one.
fn copy_into(all: &mut Image, part: &Image, at: UVec2) {
    let (wide, from) = (all.width() as usize, part.size());
    let tall = all.height() as usize;
    let (Some(to), Some(data)) = (all.data.as_mut(), part.data.as_ref()) else {
        return;
    };
    let (mut skip_to, mut skip) = (0, 0);
    for level in 0..part.texture_descriptor.mip_level_count.min(LEVELS) {
        let (w, h) = ((from.x >> level) as usize, (from.y >> level) as usize);
        let (x, y) = ((at.x >> level) as usize, (at.y >> level) as usize);
        for row in 0..h {
            let a = skip + row * w * 4;
            let b = skip_to + ((y + row) * (wide >> level) + x) * 4;
            to[b..b + w * 4].copy_from_slice(&data[a..a + w * 4]);
        }
        skip += w * h * 4;
        skip_to += (wide >> level) * (tall >> level) * 4;
    }
}

type Unit<'a> = (
    (&'a mut Figure, &'a Facing, &'a TweenState, &'a Transform, &'a InheritedVisibility),
    (Entity, &'a Who, &'a Owner, Option<&'a Health>),
    (Option<Ref<'static, Selected>>, Has<LookedAfter>, Has<VoiceBuffed>, Has<Backdrop>, Has<Dead>),
);

/// Bend everybody who is in the window, and hand the corners to the graphics card.
fn lay_out(
    time: Res<Time>,
    figures: Option<Res<Figures>>,
    tier: Res<ZoomTier>,
    explore: Option<Res<ExploreState>>,
    (led, holds): (Res<Led>, Res<Holds>),
    mut troupe: ResMut<Troupe>,
    camera: Query<(&Transform, &Projection), With<Camera2d>>,
    mut units: Query<Unit, (With<UnitMesh>, Without<Camera2d>)>,
    mut others: Query<(&mut Figure, &Passerby, &Transform, &InheritedVisibility), Without<UnitMesh>>,
) {
    let troupe = &mut *troupe;
    troupe.corners.clear();
    troupe.pieces.clear();
    let Some(figures) = figures else {
        return;
    };
    // That of the game, and for one frame that of a picture for the end card (`moments::album`).
    let windows = camera.iter().filter_map(|(eye, lens)| {
        let Projection::Orthographic(lens) = lens else { return None };
        Some(Rect::from_center_half_size(
            eye.translation.truncate() + lens.area.center() * eye.scale.truncate(),
            lens.area.half_size() * eye.scale.truncate() + RIM,
        ))
    });
    let windows: Vec<Rect> = windows.collect();
    let sheet = figures.sheet.id();
    // In the dreams and the city people walk about; nobody takes sides.
    let peaceful = explore.is_some_and(|e| e.is_scene);
    let far = *tier == ZoomTier::Strategic;
    let few = units.iter().filter(|(_, _, (selected, ..))| selected.is_some()).count() <= FEW;
    let turn = time.delta_secs() * 2.0 / TURN_SECS;
    for (body, (unit, who, owner, health), (selected, looked_after, heard, only_seen, dead)) in units.iter_mut() {
        let (mut figure, facing, stance, at, seen) = body;
        let figure = &mut *figure;
        figure.face(*facing, &figures, turn);
        if selected.as_ref().is_some_and(|s| s.is_added()) {
            figure.flash = FLASH_SECS;
        }
        figure.flash = (figure.flash - time.delta_secs()).max(0.0);
        let in_a_window = windows.iter().any(|w| w.contains(at.translation.truncate()));
        if !seen.get() || !in_a_window || figure.grown <= 0.0 {
            figure.glows.clear();
            continue;
        }
        let p = &figures.puppets[figure.puppet];
        let scale = stance.size / p.side.max(1.0) * figure.grown;
        let base = at.translation;

        let person = who.is_person();
        let hurt = health.is_some_and(|h| h.current < h.max);
        let wanted = (hurt || looked_after || selected.is_some() && few) && !person && !far;
        let standing = Standing {
            side: side_of(owner),
            selected: selected.is_some(),
            heard,
            only_seen,
            leader: who.is_leader(),
            hand: led.hand_on(unit, &holds),
            peaceful: peaceful || person,
            dead,
            far,
            health: health.copied().filter(|_| wanted),
            flash: figure.flash,
            signs: &figure.signs,
            clock: figure.moment.clock,
        };
        let top = p.height * stance.size / p.side.max(1.0);
        marks::lay(troupe, sheet, &figures.marks, base, -stance.offset, (stance.size, top), &standing);

        figure.lay(&figures, troupe, scale, base);
    }
    for (mut figure, person, at, seen) in others.iter_mut() {
        figure.face(person.facing, &figures, turn);
        if seen.get() && figure.grown > 0.0 && windows.iter().any(|w| w.contains(at.translation.truncate())) {
            let scale = person.size / figures.puppets[figure.puppet].side.max(1.0);
            figure.lay(&figures, troupe, scale, at.translation);
        }
    }
}

impl Figure {
    /// Turn to a side, as far as the time allows.
    fn face(&mut self, facing: Facing, figures: &Figures, turn: f32) {
        let goal: f32 = if facing.left { -1.0 } else { 1.0 };
        let back = facing.back && figures.from_behind[self.puppet].is_some();
        if back == self.back {
            self.side += (goal - self.side).clamp(-turn, turn);
        } else if self.side.abs() > turn {
            self.side -= turn.copysign(self.side);
        } else {
            // Seen edge on: now the other picture.
            (self.back, self.side) = (back, 0.01 * goal);
        }
    }

    /// Its corners and those of its outlines, feet at `base`.
    fn lay(&mut self, figures: &Figures, troupe: &mut Troupe, scale: f32, base: Vec3) {
        let puppet = match self.back {
            true => figures.aside[self.puppet].filter(|_| self.aside).or(figures.from_behind[self.puppet]),
            false => None,
        };
        let puppet = puppet.unwrap_or(self.puppet);
        let puppet = if self.side < 0.0 { figures.to_the_left[puppet] } else { puppet };
        let p = &figures.puppets[puppet];
        let sheet = figures.sheet.id();
        pose(p, &self.moment, &mut self.pose);
        // Seen edge on for a moment while it turns, but never gone.
        let wide = scale * self.side.abs().max(0.25).copysign(self.side);
        let army = figures.armies[p.sheet as usize].0.as_vec2();
        let first = troupe.corners.len() as u32;
        let tint = self.tint.to_u8_array();
        for (place, c) in p.bent(&self.pose).zip(&p.corners) {
            let off = place - p.feet;
            let place = base + Vec3::new(off.x * wide, -off.y * scale, 0.0);
            troupe.corners.push(corner(place, (c.uv + army) / figures.size, tint, 0.0));
        }
        let shape = Shape::Puppet(puppet);
        troupe.pieces.push(Piece { depth: base.z, sheet, shape, first });
        for (color, depth, outline) in self.glows.drain(..) {
            let color = color.to_u8_array();
            let again = troupe.corners.len() as u32;
            for i in 0..p.corners.len() {
                let mut c = troupe.corners[first as usize + i];
                c[2] = (base.z + depth).to_bits();
                c[5] = u32::from_le_bytes(color);
                c[6] = (outline + 1.0).to_bits();
                troupe.corners.push(c);
            }
            troupe.pieces.push(Piece { depth: base.z + depth, sheet, shape, first: again });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::who::{ALL_KINDS, Feral};
    use cc_core::hero::ALL_HEROES;

    /// Who is not on a sheet cannot be seen on the map.
    #[test]
    fn everybody_has_joints() {
        let cast = read(include_bytes!("../../../../../assets/puppets/puppets.bin")).unwrap();
        let ferals = [Feral::Monkey, Feral::Bruiser, Feral::PackLeader].map(Who::Feral);
        let everybody = ALL_KINDS
            .into_iter()
            .map(Who::Kind)
            .chain(ALL_HEROES.into_iter().map(Who::Hero))
            .chain([Who::Mech])
            .chain(ferals);
        let missing: Vec<Who> = everybody
            .filter(|who| !cast.puppets.iter().any(|p| format!("sprites/{}", p.name) == who.art()))
            .collect();
        assert!(missing.is_empty(), "no joints, or not baked: {missing:?}");
    }

    /// Rex walked through the office as a still picture: his name ended with
    /// `_idle`, that of his puppet did not.
    #[test]
    fn people_in_the_rooms_have_joints() {
        let cast = read(include_bytes!("../../../../../assets/puppets/puppets.bin")).unwrap();
        let scenes = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign/scenes");
        let mut stiff = std::collections::BTreeSet::new();
        for file in std::fs::read_dir(scenes).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let scene: cc_core::explore::ExploreScene = ron::from_str(&text).unwrap();
            let people = scene.npcs.into_iter().filter_map(|n| n.sprite).filter(|p| !p.starts_with("sprites/city/"));
            for picture in people {
                let name = picture.strip_suffix(".png").and_then(puppet_name).unwrap_or_default().to_string();
                if !cast.puppets.iter().any(|p| p.name == name) {
                    stiff.insert(picture);
                }
            }
        }
        assert!(stiff.is_empty(), "these slide over the floor: {stiff:?}");
    }
}
