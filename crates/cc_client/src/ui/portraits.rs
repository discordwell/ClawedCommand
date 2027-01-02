//! Dialogue portraits: turns a `DialogueLine::portrait` key into an image.
//!
//! `assets/portraits/portraits.ron` maps each key to a file in `assets/portraits/`. A key with
//! no entry is a character without art yet; it gets the initials of its name (up to two) on a
//! colored tile, so a speaker is never an empty grey box and two speakers with the same first
//! letter do not read alike.

use std::collections::HashMap;
use std::sync::OnceLock;

use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use cc_core::mission::DialogueLine;

use crate::ui::dialogue::PortraitHandles;
use crate::ui::{kit, voices};

const MANIFEST: &str = include_str!("../../../../assets/portraits/portraits.ron");

fn manifest() -> &'static HashMap<String, String> {
    static MANIFEST_MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MANIFEST_MAP
        .get_or_init(|| ron::from_str(MANIFEST).expect("assets/portraits/portraits.ron parses"))
}

/// What a portrait key shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Portrait {
    /// A file in `assets/portraits/`, or a path under `assets/`.
    File(&'static str),
    /// No art: these initials (one or two letters) on a tile of this sRGB color.
    Initial { letters: String, color: [u8; 3] },
}

/// Resolve a dialogue portrait key such as `portrait_kelpie`.
pub fn resolve(key: &str) -> Portrait {
    if let Some(file) = manifest().get(key) {
        return Portrait::File(file.as_str());
    }
    let name = key.strip_prefix("portrait_").unwrap_or(key);
    Portrait::Initial {
        letters: initials(name),
        color: tile_color(name),
    }
}

/// The portrait key of somebody by name, for lines that name no portrait: "King Ringtail" ->
/// `portrait_king_ringtail`. Machines and passers-by have no face.
pub fn key_of_speaker(speaker: &str) -> Option<String> {
    let nobody = speaker.is_empty() || speaker.contains(".EXE") || speaker == "Server Rack";
    // "A cat", "Six screens at once": nobody in particular.
    if nobody || speaker.starts_with("A ") || speaker.contains("screens") {
        return None;
    }
    let slug = speaker.to_lowercase().replace([' ', '-'], "_").replace(['.', '\''], "");
    Some(format!("portrait_{slug}"))
}

/// The portrait key of who says this line, if they have a face.
pub fn key_of(line: &DialogueLine) -> Option<String> {
    if line.portrait.is_empty() { key_of_speaker(&line.speaker) } else { Some(line.portrait.clone()) }
}

/// Where the lines of a card stand.
pub fn talk_column() -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(7.0), display: Display::None, ..default() }
}

/// Put these lines there, or nothing.
pub fn show_talk(
    column: &mut EntityCommands,
    lines: &[DialogueLine],
    handles: &mut PortraitHandles,
    server: &AssetServer,
) {
    let display = if lines.is_empty() { Display::None } else { Display::Flex };
    column.insert(Node { display, ..talk_column() });
    column.despawn_children().with_children(|column| {
        for line in lines {
            spawn_line(column, line, kit::INK, handles, server);
        }
    });
}

/// One line with the face of who says it.
pub fn spawn_line(
    column: &mut ChildSpawnerCommands,
    line: &DialogueLine,
    ink: Color,
    handles: &mut PortraitHandles,
    server: &AssetServer,
) {
    column.spawn(Node { column_gap: Val::Px(10.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
        let place = Node { width: Val::Px(34.0), height: Val::Px(34.0), flex_shrink: 0.0, ..default() };
        match key_of(line) {
            Some(key) => row.spawn((ImageNode::new(portrait_image(&key, handles, server)), place)),
            None => row.spawn(place),
        };
        row.spawn((
            kit::label(format!("{}  ", line.speaker), 15.0, voices::color_of(&line.speaker)),
            Node { flex_shrink: 1.0, ..default() },
        ))
        .with_child((TextSpan::new(line.text.clone()), TextColor(ink), TextFont { font_size: 15.0, ..default() }));
    });
}

/// The first letter of up to two words of a key name: `le_chat` -> "LC", `lorraine` -> "L".
/// A trailing `human` is a variant tag (`felix_human` is Felix before), not a word of the name.
fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split('_').filter(|w| !w.is_empty()).collect();
    let words = match words.as_slice() {
        [rest @ .., "human"] if !rest.is_empty() => rest,
        all => all,
    };
    let letters: String = words
        .iter()
        .filter_map(|w| w.chars().find(char::is_ascii_alphabetic))
        .take(2)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if letters.is_empty() { "?".to_string() } else { letters }
}

/// Image handle for a portrait key: loads the file, or draws the initial tile, on first use.
pub fn portrait_image(
    key: &str,
    handles: &mut PortraitHandles,
    server: &AssetServer,
) -> Handle<Image> {
    handles
        .handles
        .entry(key.to_string())
        .or_insert_with(|| match resolve(key) {
            Portrait::File(file) if file.contains('/') => server.load(file),
            Portrait::File(file) => server.load(format!("portraits/{file}")),
            Portrait::Initial { letters, color } => server.add(initial_tile(&letters, color)),
        })
        .clone()
}

/// Muted tile colors, dark enough for the cream letter to read on.
const TILE_COLORS: [[u8; 3]; 7] = [
    [46, 110, 120], // teal
    [150, 96, 40],  // amber
    [104, 64, 128], // plum
    [60, 84, 140],  // slate blue
    [72, 112, 64],  // moss
    [140, 62, 52],  // rust
    [88, 96, 108],  // steel
];

/// A stable color per name (FNV-1a, so it does not change between builds).
fn tile_color(name: &str) -> [u8; 3] {
    let hash = name.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    TILE_COLORS[hash as usize % TILE_COLORS.len()]
}

/// Tile edge in pixels; the dialogue box draws portraits at 96x96.
const TILE: usize = 96;
/// Size of one font pixel on the tile: one letter, or each of two.
const CELL: usize = 8;
const CELL_PAIR: usize = 6;
const BORDER: usize = 3;
const LETTER_RGB: [u8; 3] = [240, 232, 210];

/// 5x7 pixel letters, one string of 7 rows per glyph.
#[rustfmt::skip]
fn glyph(letter: char) -> [&'static str; 7] {
    match letter {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".###."],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
        'J' => ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        'N' => ["#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'Q' => [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#."],
        'X' => ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        'Z' => ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
        _ => [".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."],
    }
}

fn shade(rgb: [u8; 3], factor: f32) -> [u8; 3] {
    rgb.map(|c| (f32::from(c) * factor).round().clamp(0.0, 255.0) as u8)
}

/// Draw `letters` (one or two) in 5x7 pixel type, centred, on a bordered tile of `color`.
fn initial_tile(letters: &str, color: [u8; 3]) -> Image {
    let glyphs: Vec<[&str; 7]> = letters.chars().take(2).map(glyph).collect();
    let cell = if glyphs.len() > 1 { CELL_PAIR } else { CELL };
    // Each glyph is 5 cells wide with one cell between glyphs.
    let cols = glyphs.len() * 6 - 1;
    let inked = |x: usize, y: usize| -> bool {
        let (left, top) = ((TILE - cols * cell) / 2, (TILE - 7 * cell) / 2);
        if x < left || y < top {
            return false;
        }
        let (col, row) = ((x - left) / cell, (y - top) / cell);
        let (g, gc) = (col / 6, col % 6);
        row < 7 && g < glyphs.len() && gc < 5 && glyphs[g][row].as_bytes()[gc] == b'#'
    };
    let border = shade(color, 1.4);
    let shadow = shade(color, 0.45);

    let mut data = Vec::with_capacity(TILE * TILE * 4);
    for y in 0..TILE {
        for x in 0..TILE {
            let edge = x < BORDER || y < BORDER || x >= TILE - BORDER || y >= TILE - BORDER;
            let rgb = if edge {
                border
            } else if inked(x, y) {
                LETTER_RGB
            } else if x >= 3 && y >= 3 && inked(x - 3, y - 3) {
                shadow
            } else {
                // Slightly lighter toward the top.
                shade(color, 1.15 - 0.3 * y as f32 / TILE as f32)
            };
            data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }

    let mut image = Image::new(
        Extent3d {
            width: TILE as u32,
            height: TILE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTRAIT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/portraits");

    /// Every portrait key the campaign missions and built-in cutscenes use.
    fn referenced_keys() -> Vec<String> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let mut sources: Vec<String> = std::fs::read_dir(format!("{root}/assets/campaign"))
            .unwrap()
            .filter_map(|e| {
                let path = e.ok()?.path();
                (path.extension()? == "ron").then(|| std::fs::read_to_string(path).unwrap())
            })
            .collect();
        sources.push(include_str!("../cutscene.rs").to_string());

        let mut keys: Vec<String> = sources
            .iter()
            .flat_map(|text| text.split('"'))
            .filter(|token| token.starts_with("portrait_") && !token.contains(' '))
            .map(str::to_string)
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    fn file_exists(file: &str) -> bool {
        let dir = std::path::Path::new(PORTRAIT_DIR);
        if file.contains('/') { dir.join("..").join(file).exists() } else { dir.join(file).exists() }
    }

    /// Regression: keys like `portrait_kelpie` loaded `portraits/portrait_kelpie.png`, which
    /// does not exist, so 16 of 18 speakers showed an empty grey box.
    #[test]
    fn every_referenced_key_shows_existing_art() {
        let keys = referenced_keys();
        // Most lines name no key: the speaker's name gives it.
        assert!(keys.len() >= 12, "found only {keys:?}");
        for key in &keys {
            match resolve(key) {
                Portrait::File(file) => assert!(
                    file_exists(file),
                    "{key} maps to missing assets/portraits/{file}"
                ),
                Portrait::Initial { .. } => panic!("{key} has no portrait in portraits.ron"),
            }
        }
    }

    #[test]
    fn a_line_without_a_portrait_shows_its_speaker() {
        let shown = |who: &str| key_of_speaker(who).map(|key| resolve(&key));
        assert_eq!(shown("King Ringtail"), Some(Portrait::File("hero_king_ringtail.png")));
        assert_eq!(shown("Le Chat"), shown("le chat"));
        assert_eq!(shown("CLAUDE.EXE"), None);
    }

    #[test]
    fn every_manifest_file_exists() {
        for (key, file) in manifest() {
            assert!(
                file_exists(file),
                "{key} -> missing {file}"
            );
        }
    }

    #[test]
    fn keys_map_to_the_character_art() {
        assert_eq!(
            resolve("portrait_kelpie"),
            Portrait::File("hero_kelpie.png")
        );
        assert_eq!(
            resolve("portrait_the_eternal"),
            Portrait::File("hero_the_eternal.png")
        );
        assert_eq!(
            resolve("portrait_le_chat"),
            Portrait::File("ai_le_chat.png")
        );
    }

    #[test]
    fn missing_art_gets_the_speakers_initials() {
        let letters_of = |key: &str| match resolve(key) {
            Portrait::Initial { letters, .. } => letters,
            Portrait::File(f) => panic!("{key} has art {f}"),
        };
        assert_eq!(letters_of("portrait_vera_lake"), "VL");
        assert_eq!(letters_of("portrait_somebody_human"), "S", "human is a variant tag");
    }

    /// Regression: Le Chat (before it had art) and Lorraine both showed an "L" tile, so the
    /// two speakers of the You Are a Cat vet scenes read alike.
    #[test]
    fn speakers_who_share_a_first_letter_get_different_tiles() {
        // The tile colors differ anyway; the letterforms must too.
        let ink = |key: &str| -> Vec<bool> {
            let Portrait::Initial { letters, color } = resolve(key) else {
                panic!("{key} has art");
            };
            let data = initial_tile(&letters, color).data.unwrap();
            data.chunks(4).map(|p| p[..3] == LETTER_RGB).collect()
        };
        let (a, b) = (ink("portrait_two_words"), ink("portrait_twain"));
        let differing = a.iter().zip(&b).filter(|(p, q)| p != q).count();
        assert!(differing > 400, "only {differing} letter pixels differ");
    }

    #[test]
    fn initial_tile_draws_the_letter_over_the_tile() {
        let color = [46, 110, 120];
        let image = initial_tile("L", color);
        let data = image.data.as_ref().unwrap();
        assert_eq!(data.len(), TILE * TILE * 4);
        let pixel = |x: usize, y: usize| -> [u8; 3] {
            let i = (y * TILE + x) * 4;
            [data[i], data[i + 1], data[i + 2]]
        };
        let (left, top) = ((TILE - 5 * CELL) / 2, (TILE - 7 * CELL) / 2);
        // L's stem is the left column; its foot is the bottom row.
        assert_eq!(pixel(left + 1, top + 1), LETTER_RGB);
        assert_eq!(pixel(left + 4 * CELL + 1, top + 6 * CELL + 1), LETTER_RGB);
        // Right of the stem, above the foot, is tile.
        assert_ne!(pixel(left + 3 * CELL, top + 2 * CELL), LETTER_RGB);
        assert_eq!(pixel(0, 0), shade(color, 1.4));
    }
}
