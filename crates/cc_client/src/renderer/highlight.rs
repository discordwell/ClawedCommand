//! Shapes of units in one colour: an outline behind the unit under the
//! pointer, one in the colour of its side behind a unit in a crowd, a white
//! flash over one that is hit, a red blink on one that is to be attacked. The shape is the unit's own picture, grown a little and
//! filled; it is made the first time a picture needs it.

use std::collections::{HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::transform::TransformSystems;

use crate::input::pick::Hovered;
use crate::renderer::crowd::Elbow;
use crate::renderer::figures::Figure;
use crate::renderer::hits::UnitHit;
use crate::renderer::mips::{LEVELS, add_mips};
use crate::renderer::selection::{Side, side_color, side_of};
use crate::renderer::zoom_lod;
use crate::setup::{BuildingMesh, UnitMesh};
use cc_core::components::{Dead, Owner};

/// How far a shape reaches beyond its picture, in picture pixels.
const GROW: i32 = 4;

#[derive(Resource, Default)]
pub struct Shapes(HashMap<AssetId<Image>, Handle<Image>>);

impl Shapes {
    /// The filled shape of a picture. `None` while the picture is loading.
    fn of(&mut self, picture: &Handle<Image>, images: &mut Assets<Image>) -> Option<Handle<Image>> {
        if let Some(shape) = self.0.get(&picture.id()) {
            return Some(shape.clone());
        }
        let shape = images.add(filled_shape(images.get(picture)?)?);
        self.0.insert(picture.id(), shape.clone());
        Some(shape)
    }
}

/// White wherever the picture, grown by [`GROW`], is; each frame by itself.
fn filled_shape(picture: &Image) -> Option<Image> {
    let (w, h) = (picture.width() as i32, picture.height() as i32);
    let data = picture.data.as_ref()?;
    if data.len() < (w * h * 4) as usize {
        return None;
    }
    let around: Vec<(i32, i32)> = (0..16)
        .map(|i| {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            let r = GROW as f32;
            ((a.cos() * r).round() as i32, (a.sin() * r).round() as i32)
        })
        .chain([(0, 0)])
        .collect();
    let mut out = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let frame = x / h;
            let alpha = around
                .iter()
                .map(|&(dx, dy)| (x + dx, y + dy))
                .filter(|&(sx, sy)| sx >= 0 && sx < w && sy >= 0 && sy < h && sx / h == frame)
                .map(|(sx, sy)| data[((sy * w + sx) * 4 + 3) as usize])
                .max()
                .unwrap_or(0);
            out[((y * w + x) * 4 + 3) as usize] = alpha;
        }
    }
    let mut descriptor = picture.texture_descriptor.clone();
    descriptor.mip_level_count = 1;
    let mut image = Image::new(
        descriptor.size,
        descriptor.dimension,
        out,
        descriptor.format,
        RenderAssetUsages::RENDER_WORLD,
    );
    add_mips(&mut image, LEVELS);
    Some(image)
}

/// A shape laid on a unit or building.
#[derive(Component)]
pub struct Glow {
    on: Entity,
    kind: GlowKind,
    age: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GlowKind {
    /// White over a unit that was hit.
    Flash,
    /// Red over the target of a new order, twice.
    Blink,
    /// Around the unit under the pointer, for as long as it is there.
    Hover,
    /// Around a unit whose ring others stand on, in the colour of its side.
    Crowd,
}

const FLASH_SECS: f32 = 0.09;
/// From one flash to the next. Under a hail of blows a unit must stay in sight.
const FLASH_REST: f32 = 0.45;
const BLINK_SECS: f32 = 0.42;

impl GlowKind {
    /// Colour and depth against the unit at an age, or `None` when over.
    fn look(self, age: f32, hovered: Option<Side>, crowd: Option<(Side, f32)>) -> Option<(Color, f32)> {
        match self {
            GlowKind::Flash => (age < FLASH_REST).then(|| {
                let left = (1.0 - age / FLASH_SECS).max(0.0);
                (Color::srgba(1.0, 1.0, 1.0, 0.7 * left), 0.001)
            }),
            GlowKind::Blink => (age < BLINK_SECS).then(|| {
                let on = (age / BLINK_SECS * std::f32::consts::TAU * 2.0).cos() * 0.5 + 0.5;
                (side_color(Side::Enemy).with_alpha(0.75 * on), 0.001)
            }),
            GlowKind::Hover => {
                hovered.map(|side| (side_color(side).mix(&Color::WHITE, 0.45), -0.001))
            }
            GlowKind::Crowd => crowd
                .filter(|(_, tight)| *tight > 0.04)
                .map(|(side, tight)| (side_color(side).with_alpha(0.85 * tight), -0.0015)),
        }
    }
}

/// Blink a unit or building red: it is what the new order is about.
pub fn blink(commands: &mut Commands, on: Entity) {
    commands.spawn(glow(on, GlowKind::Blink));
}

fn glow(on: Entity, kind: GlowKind) -> impl Bundle {
    (
        Glow { on, kind, age: 0.0 },
        Sprite::default(),
        Anchor::default(),
        Transform::default(),
        Visibility::Hidden,
    )
}

pub struct HighlightPlugin;

impl Plugin for HighlightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shapes>()
            .init_resource::<Hovered>()
            .add_systems(
                Update,
                (
                    flash_when_hit.run_if(zoom_lod::is_tactical),
                    outline_hovered.run_if(resource_changed::<Hovered>),
                    outline_crowded.run_if(zoom_lod::is_tactical),
                ),
            )
            .add_systems(
                PostUpdate,
                lay_glows
                    .before(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

fn flash_when_hit(mut commands: Commands, mut hits: MessageReader<UnitHit>, glows: Query<&Glow>) {
    for hit in hits.read() {
        let flashing = glows
            .iter()
            .any(|g| g.on == hit.unit && g.kind == GlowKind::Flash);
        if !flashing {
            commands.spawn(glow(hit.unit, GlowKind::Flash));
        }
    }
}

fn outline_hovered(mut commands: Commands, hovered: Res<Hovered>, glows: Query<(Entity, &Glow)>) {
    for (entity, glow) in glows.iter() {
        if glow.kind == GlowKind::Hover {
            commands.entity(entity).despawn();
        }
    }
    if let Some(target) = hovered.0 {
        commands.spawn(glow(target.entity, GlowKind::Hover));
    }
}

/// Give those in a crowd their outline. It ends by itself when they have room.
fn outline_crowded(
    mut commands: Commands,
    units: Query<(Entity, &Elbow), Without<Dead>>,
    glows: Query<&Glow>,
) {
    let have: HashSet<Entity> = glows
        .iter()
        .filter(|g| g.kind == GlowKind::Crowd)
        .map(|g| g.on)
        .collect();
    for (unit, elbow) in units.iter() {
        if elbow.tight > 0.1 && !have.contains(&unit) {
            commands.spawn(glow(unit, GlowKind::Crowd));
        }
    }
}

/// Fit every glow to what its unit looks like in this frame.
fn lay_glows(
    mut commands: Commands,
    time: Res<Time>,
    hovered: Res<Hovered>,
    mut shapes: ResMut<Shapes>,
    mut images: ResMut<Assets<Image>>,
    figures: Query<
        (
            (&Sprite, &Anchor, &Transform, &InheritedVisibility),
            Option<(&Owner, &Elbow)>,
            Has<Dead>,
        ),
        (Or<(With<UnitMesh>, With<BuildingMesh>)>, Without<Glow>),
    >,
    mut puppets: Query<(&mut Figure, Option<(&Owner, &Elbow)>, Has<Dead>)>,
    mut glows: Query<(
        Entity,
        &mut Glow,
        &mut Sprite,
        &mut Anchor,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    for (entity, mut glow, mut sprite, mut anchor, mut transform, mut visibility) in
        glows.iter_mut()
    {
        let side = hovered.0.filter(|t| t.entity == glow.on).map(|t| t.side);
        if let Ok((mut puppet, stand, dead)) = puppets.get_mut(glow.on) {
            // A puppet draws its own shape, bent as it is.
            let crowd = stand.filter(|_| !dead).map(|(owner, elbow)| (side_of(owner), elbow.tight));
            let look = glow.kind.look(glow.age, side, crowd);
            glow.age += time.delta_secs();
            let Some((color, depth)) = look else {
                commands.entity(entity).despawn();
                continue;
            };
            let outline = if depth < 0.0 { GROW as f32 } else { 0.0 };
            puppet.glows.push((color.to_linear(), depth, outline));
            continue;
        }
        let figure = figures.get(glow.on).ok();
        let crowd = figure.and_then(|(_, stand, dead)| {
            let (owner, elbow) = stand.filter(|_| !dead)?;
            Some((side_of(owner), elbow.tight))
        });
        let look = glow.kind.look(glow.age, side, crowd);
        glow.age += time.delta_secs();
        let (Some((color, depth)), Some(((figure, foot, at, seen), ..))) = (look, figure) else {
            commands.entity(entity).despawn();
            continue;
        };
        let Some(shape) = shapes.of(&figure.image, &mut images).filter(|_| seen.get()) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        *sprite = Sprite {
            image: shape,
            color,
            ..figure.clone()
        };
        *anchor = *foot;
        *transform = *at;
        transform.translation.z += depth;
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    /// Two frames of 16 pixels, one solid pixel at the right edge of the first.
    #[test]
    fn a_shape_grows_but_not_into_the_next_frame() {
        let (w, h) = (32u32, 16u32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        data[((8 * w + 15) * 4 + 3) as usize] = 255;
        let picture = Image::new(
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let shape = filled_shape(&picture).unwrap();
        let alpha = |x: u32, y: u32| shape.data.as_ref().unwrap()[((y * w + x) * 4 + 3) as usize];
        assert_eq!(alpha(15, 8), 255);
        assert_eq!(alpha(11, 8), 255);
        assert_eq!(alpha(16, 8), 0, "the next frame stays empty");
        assert_eq!(alpha(9, 8), 0);
    }
}
