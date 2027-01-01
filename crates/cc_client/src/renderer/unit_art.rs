//! The pictures a unit wears and how they stand on the ground.
//!
//! Every unit gets a [`UnitArt`]: an idle picture and, where they exist, a
//! walk and an attack sheet of four frames. The pictures come from several
//! hands and fill their frames differently, so each one is measured once when
//! it loads ([`ArtMeasures`]): where the feet are and how much figure there
//! is. Units are then drawn by the size of the figure, feet on the ground.

use std::collections::HashMap;

use bevy::prelude::*;

use cc_core::hero::ALL_HEROES;

use crate::renderer::unit_gen::{ALL_KINDS, UnitSprites};
use crate::who::{Feral, Who};

pub const FRAME: u32 = 128;
const FRAMES: u32 = 4;

/// A picture of four frames side by side, and their grid.
pub type Sheet = (Handle<Image>, Handle<TextureAtlasLayout>);

#[derive(Component, Clone, Debug)]
pub struct UnitArt {
    pub who: Who,
    pub idle: Handle<Image>,
    pub walk: Option<Sheet>,
    pub attack: Option<Sheet>,
}

#[derive(Resource, Default)]
pub struct UnitArtLibrary {
    art: HashMap<Who, UnitArt>,
}

impl UnitArtLibrary {
    pub fn get(&self, who: Who) -> Option<&UnitArt> {
        self.art.get(&who)
    }
}

/// Load the pictures of every kind, hero and look.
pub fn load_unit_art(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut tracker: ResMut<crate::loading::LoadingTracker>,
    sprites: Res<UnitSprites>,
) {
    let grid = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(FRAME),
        FRAMES,
        1,
        None,
        None,
    ));
    let ferals = [Feral::Monkey, Feral::Bruiser, Feral::PackLeader].map(Who::Feral);
    let everybody = ALL_KINDS
        .into_iter()
        .map(Who::Kind)
        .chain(ALL_HEROES.into_iter().map(Who::Hero))
        .chain([Who::Mech])
        .chain(ferals);
    let mut library = UnitArtLibrary::default();
    for who in everybody {
        let base = who.art();
        let sheet = |action: &str| {
            let path = format!("{base}_{action}.png");
            crate::content::asset_exists(&path).then(|| (server.load(path), grid.clone()))
        };
        let idle_path = format!("{base}_idle.png");
        let idle = match who {
            Who::Kind(kind) => sprites.get(kind),
            _ if crate::content::asset_exists(&idle_path) => server.load(idle_path),
            _ => continue,
        };
        tracker.track(&idle);
        library.art.insert(
            who,
            UnitArt {
                who,
                idle,
                walk: sheet("walk"),
                attack: sheet("attack"),
            },
        );
    }
    commands.insert_resource(library);
}

/// What one picture holds, in frame pixels. Averages over its frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtMeasure {
    /// Middle of the feet, from the middle of the frame, up is positive.
    pub feet: Vec2,
    /// Top of the figure above the feet.
    pub height: f32,
    /// Side of a square with the figure's area.
    pub side: f32,
    /// A few of its own colours, for the bits it breaks into.
    pub colors: [Color; 6],
}

impl Default for ArtMeasure {
    fn default() -> Self {
        Self {
            feet: Vec2::new(0.0, -44.0),
            height: 90.0,
            side: 70.0,
            colors: [Color::srgb(0.5, 0.45, 0.4); 6],
        }
    }
}

#[derive(Resource, Default)]
pub struct ArtMeasures(HashMap<AssetId<Image>, ArtMeasure>);

impl ArtMeasures {
    /// The measure of a picture; a plausible one until it has loaded.
    pub fn get(&self, image: &Handle<Image>) -> ArtMeasure {
        self.0.get(&image.id()).copied().unwrap_or_default()
    }

    pub fn insert(&mut self, id: AssetId<Image>, measure: ArtMeasure) {
        self.0.insert(id, measure);
    }
}

/// Measure an RGBA picture of one or more square frames side by side.
pub fn measure(data: &[u8], width: usize, height: usize) -> Option<ArtMeasure> {
    const SOLID: u8 = 110;
    if data.len() < width * height * 4 {
        return None;
    }
    let frames = (width / height.max(1)).max(1);
    let solid = |x: usize, y: usize| data[(y * width + x) * 4 + 3] >= SOLID;
    let mut area = 0;
    let mut rows = vec![0usize; height];
    for (y, row) in rows.iter_mut().enumerate() {
        *row = (0..width).filter(|&x| solid(x, y)).count();
        area += *row;
    }
    // A row with a stray pixel or two is no foot and no head.
    let enough = 3 * frames;
    let top = rows.iter().position(|&n| n >= enough)?;
    let bottom = rows.iter().rposition(|&n| n >= enough)?;
    // The feet: the middle of what stands in the lowest fifth.
    let (mut sum, mut count) = (0usize, 0usize);
    for y in bottom - (bottom - top) / 5..=bottom {
        for x in (0..width).filter(|&x| solid(x, y)) {
            sum += x % height;
            count += 1;
        }
    }
    let half = height as f32 / 2.0;
    let mut colors = ArtMeasure::default().colors;
    let picks = colors.len();
    for (i, color) in colors.iter_mut().enumerate() {
        // Along a slanted line through the first frame.
        let y = top + (bottom - top) * (2 * i + 1) / (2 * picks);
        let inked: Vec<usize> = (0..height).filter(|&x| solid(x, y)).collect();
        if let Some(&x) = inked.get(inked.len() * (i + 2) / (picks + 3)) {
            let p = (y * width + x) * 4;
            *color = Color::srgb_u8(data[p], data[p + 1], data[p + 2]);
        }
    }
    Some(ArtMeasure {
        feet: Vec2::new(sum as f32 / count.max(1) as f32 - half, half - bottom as f32),
        height: (bottom - top) as f32,
        side: (area as f32 / frames as f32).sqrt(),
        colors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of `n` by `n` with a solid box.
    fn boxed(n: usize, x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> Vec<u8> {
        let mut data = vec![0u8; n * n * 4];
        for yy in y {
            for xx in x.clone() {
                data[(yy * n + xx) * 4..][..4].copy_from_slice(&[200, 10, 10, 255]);
            }
        }
        data
    }

    #[test]
    fn the_feet_are_where_the_figure_ends() {
        let m = measure(&boxed(128, 20..60, 30..110), 128, 128).unwrap();
        assert_eq!(m.feet.y, 64.0 - 109.0);
        assert!((m.feet.x - (39.5 - 64.0)).abs() < 1.0, "{m:?}");
        assert!((m.side - (40.0f32 * 80.0).sqrt()).abs() < 0.1);
    }

    #[test]
    fn an_empty_picture_has_no_measure() {
        assert_eq!(measure(&vec![0; 128 * 128 * 4], 128, 128), None);
    }
}
