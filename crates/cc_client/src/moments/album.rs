//! Pictures of the best moments, taken while the battle runs by a second camera
//! that sees the map without panels. It is there for one frame per picture, and
//! only when something better happens than what the album has: everything else
//! costs nothing. The pictures stay on the graphics card until the end.

use bevy::asset::RenderAssetUsages;
use bevy::camera::{RenderTarget, ScalingMode};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};

use cc_sim::resources::SimClock;

use super::replay::{AFTER, Clip, Tape};
use super::watch::SECOND;

/// So many map pixels a picture shows, across and down (a tile is 64 wide, a cat 45).
pub const CLOSEST: f32 = 400.0;
pub const WIDEST: f32 = 680.0;
/// Its size in pixels. Rows of a multiple of 64 can be read back as they are.
pub const SIDE: u32 = 960;
/// Pictures kept, of fights that lie apart.
const KEPT: usize = 3;
/// A picture comes a moment after the loss that asked for it: then the pieces fly.
const A_MOMENT: f32 = 0.16;
/// And no sooner after the one before.
const REST: f32 = 0.6;
/// Losses so near in time belong to the picture that is there already.
const SAME_FIGHT: u64 = 9 * SECOND;

/// Something worth a picture.
#[derive(Clone, Debug)]
pub struct Scene {
    pub tick: u64,
    /// The middle of it on the map, in pixels.
    pub at: Vec2,
    /// How much of the map it takes, in pixels.
    pub across: f32,
    pub worth: f32,
    /// One of ours alone, against so many.
    pub alone: Option<(&'static str, usize)>,
}

pub struct Still {
    pub scene: Scene,
    pub image: Handle<Image>,
    /// The seconds around it; empty while they are still running.
    pub clip: Clip,
}

#[derive(Resource, Default)]
pub struct Album {
    pub stills: Vec<Still>,
    wish: Option<(f32, Scene)>,
    now: f32,
    last: f32,
    /// Used again in the next battle.
    blank: Vec<Handle<Image>>,
}

/// The second camera. It is gone before any system looks for the one of the game.
#[derive(Component)]
pub struct Eye;

impl Album {
    pub fn empty(&mut self) {
        self.blank.extend(self.stills.drain(..).map(|s| s.image));
        self.wish = None;
    }

    /// Whether a picture is asked for and not yet taken.
    pub fn waits(&self) -> bool {
        self.wish.is_some()
    }

    /// Which picture this one would replace; none when there is still room.
    fn place(&self, scene: &Scene) -> Result<Option<usize>, ()> {
        let same = self.stills.iter().position(|s| scene.tick - s.scene.tick < SAME_FIGHT);
        if let Some(same) = same {
            return if scene.worth > self.stills[same].scene.worth * 1.1 { Ok(Some(same)) } else { Err(()) };
        }
        if self.stills.len() < KEPT {
            return Ok(None);
        }
        let worst = (0..KEPT).min_by(|a, b| self.stills[*a].scene.worth.total_cmp(&self.stills[*b].scene.worth));
        worst.filter(|w| scene.worth > self.stills[*w].scene.worth).map(Some).ok_or(())
    }

    /// Take a picture of this, if it is better than what there is.
    pub fn wish(&mut self, scene: Scene) {
        if self.place(&scene).is_err() {
            return;
        }
        match &mut self.wish {
            Some((_, waiting)) if waiting.worth >= scene.worth => {}
            Some((_, waiting)) => *waiting = scene,
            None => self.wish = Some(((self.now + A_MOMENT).max(self.last + REST), scene)),
        }
    }
}

/// A picture to draw into and to read back.
pub fn blank(width: u32, height: u32) -> Image {
    let size = Extent3d { width, height, depth_or_array_layers: 1 };
    let mut image =
        Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.usage =
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
    image
}

pub fn take(
    mut commands: Commands,
    time: Res<Time>,
    mut album: ResMut<Album>,
    mut images: ResMut<Assets<Image>>,
    game: Query<(&Transform, &Msaa), (With<Camera2d>, Without<Eye>)>,
) {
    album.now += time.delta_secs();
    if album.wish.as_ref().is_none_or(|(when, _)| album.now < *when) {
        return;
    }
    let (Some((_, scene)), Ok((eye, msaa))) = (album.wish.take(), game.single()) else { return };
    let Ok(place) = album.place(&scene) else { return };
    album.last = album.now;
    let image = match place {
        Some(old) => album.stills.remove(old).image,
        None => album.blank.pop().unwrap_or_else(|| images.add(blank(SIDE, SIDE))),
    };
    commands.spawn(eye_on(&scene, 1.0, image.clone(), eye.translation.z, *msaa));
    album.stills.push(Still { scene, image, clip: Clip::default() });
}

/// The second camera, looking at a scene. `flat`: the height of its picture as a
/// part of the width.
pub fn eye_on(scene: &Scene, flat: f32, image: Handle<Image>, z: f32, smoothing: Msaa) -> impl Bundle {
    (
        Eye,
        Camera2d,
        Camera { order: -1, ..default() },
        RenderTarget::Image(image.into()),
        smoothing,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed { width: scene.across, height: scene.across * flat },
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_translation(scene.at.extend(z)),
    )
}

/// Keep the seconds around each picture, once they are over.
pub fn keep_clips(clock: Res<SimClock>, tape: Res<Tape>, mut album: ResMut<Album>) {
    for still in album.stills.iter_mut().filter(|s| s.clip.is_empty()) {
        if clock.tick >= still.scene.tick + AFTER {
            still.clip = tape.around(still.scene.tick);
        }
    }
}

pub fn put_the_eye_away(mut commands: Commands, eyes: Query<Entity, With<Eye>>) {
    for eye in &eyes {
        commands.entity(eye).despawn();
    }
}
