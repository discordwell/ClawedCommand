//! Who says a line, and the face beside it.
//!
//! `assets/portraits/portraits.ron` has the name of everybody who speaks, the file of their
//! face and the moods it has. The name on the line is all that counts: no line, scene or person
//! brings a picture along, so nobody shows somebody else's. A name that is not there gets its
//! initials (up to two) on a colored tile.

use std::collections::HashMap;
use std::sync::OnceLock;

use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use cc_core::explore::ExploreScene;
use cc_core::hero::hero_name;
use cc_core::mission::{Asker, DialogueLine, MissionDefinition, Mood, TriggerAction};
use cc_sim::campaign::state::CampaignState;
use serde::Deserialize;

use crate::explore::ExploreScenes;
use crate::ui::cinematic::face_of_act;
use crate::ui::{kit, voices};

const MANIFEST: &str = include_str!("../../../../assets/portraits/portraits.ron");

/// A row of the table.
#[derive(Deserialize)]
struct Face {
    face: String,
    /// The moods it has a picture of, besides [`Mood::Calm`].
    #[serde(default)]
    moods: Vec<Mood>,
}

fn manifest() -> &'static HashMap<String, Face> {
    static MANIFEST_MAP: OnceLock<HashMap<String, Face>> = OnceLock::new();
    MANIFEST_MAP
        .get_or_init(|| ron::from_str(MANIFEST).expect("assets/portraits/portraits.ron parses"))
}

/// The file of somebody's face in this mood, under `assets/`. Who has none of it looks as always.
pub fn file_of(name: &str, mood: Mood) -> Option<String> {
    let Face { face, moods } = manifest().get(name)?;
    let end = match mood {
        mood if !moods.contains(&mood) => "",
        Mood::Calm => "",
        Mood::Angry => "_angry",
        Mood::Uneasy => "_uneasy",
        Mood::Glad => "_glad",
    };
    Some(format!("portraits/{face}{end}.png"))
}

/// The faces in use. They stay loaded.
#[derive(Resource, Default)]
pub struct PortraitHandles {
    handles: HashMap<(String, Mood), Handle<Image>>,
}

/// Load the faces of a mission while it loads itself, in the order in which they speak, so that
/// nobody speaks before their picture is there.
pub fn fetch_cast(
    campaign: Res<CampaignState>,
    scenes: Option<Res<ExploreScenes>>,
    server: Res<AssetServer>,
    mut handles: ResMut<PortraitHandles>,
    mut fetched: Local<Option<u64>>,
) {
    if fetched.replace(campaign.mission_generation) == Some(campaign.mission_generation) {
        return;
    }
    // He answers orders, in a skirmish too.
    face("Le Chat", Mood::Calm, &mut handles, &server);
    let Some(mission) = &campaign.current_mission else { return };
    let scene = scenes.as_ref().and_then(|s| s.get(&mission.id));
    let mut fetch = |name: &str, mood| {
        face(name, mood, &mut handles, &server);
    };
    fetch(briefs(mission, scene.map(|s| &**s)), Mood::Calm);
    for line in &mission.dialogue {
        fetch(&line.speaker, line.look());
    }
    let asked = mission.triggers.iter().flat_map(|t| &t.actions);
    let acted = scene.iter().flat_map(|s| s.effects()).flat_map(|(_, effects)| effects);
    for action in asked.chain(acted) {
        action.visit(&mut |a| match a {
            TriggerAction::Dialogue(lines) => lines.iter().for_each(|l| fetch(&l.speaker, l.look())),
            TriggerAction::Choice { asks: Some(Asker { speaker, mood }), .. } => fetch(speaker, *mood),
            TriggerAction::SayAs { who, .. } => {
                let npc = scene.and_then(|s| s.npcs.iter().find(|n| n.id == *who));
                npc.iter().for_each(|n| fetch(&n.name, Mood::Calm));
            }
            _ => {}
        });
    }
}

/// Whose face is the large one on the briefing: in a scene one walks through who walks there
/// (Kell, not the act's hero), else who stands for the act.
pub fn briefs(mission: &MissionDefinition, scene: Option<&ExploreScene>) -> &'static str {
    scene.map_or(face_of_act(mission.act), |scene| hero_name(scene.hero))
}

/// Seen for the moment in which a face is still on its way: a place for it, and not a hole.
pub const PLACE: BackgroundColor = BackgroundColor(Color::srgba(0.2, 0.2, 0.3, 0.5));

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
        row.spawn((ImageNode::new(face(&line.speaker, line.look(), handles, server)), place, PLACE));
        row.spawn((
            kit::label(format!("{}  ", line.speaker), 15.0, voices::color_of(&line.speaker)),
            Node { flex_shrink: 1.0, ..default() },
        ))
        .with_child((TextSpan::new(line.text.clone()), TextColor(ink), TextFont { font_size: 15.0, ..default() }));
    });
}

/// The first letter of up to two words of a name: "Vera Lake" -> "VL".
fn initials(name: &str) -> String {
    let letters: String = name
        .split([' ', '-', '_'])
        .filter_map(|w| w.chars().find(char::is_ascii_alphabetic))
        .take(2)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if letters.is_empty() { "?".to_string() } else { letters }
}

/// The face of somebody who has one for sure, as they usually look.
pub fn load(name: &str, server: &AssetServer) -> Handle<Image> {
    file_of(name, Mood::Calm).map(|file| server.load(file)).unwrap_or_default()
}

/// Somebody's face, loaded or drawn when it is first asked for.
pub fn face(name: &str, mood: Mood, handles: &mut PortraitHandles, server: &AssetServer) -> Handle<Image> {
    handles
        .handles
        .entry((name.to_string(), mood))
        .or_insert_with(|| match file_of(name, mood) {
            Some(file) => server.load(file),
            None => server.add(initial_tile(&initials(name), tile_color(name))),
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
    use std::collections::{BTreeMap, BTreeSet};

    /// Everybody who says a line in a mission, in a scene or in one of the films.
    fn speakers() -> BTreeSet<String> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let mut sources = vec![include_str!("../cutscene.rs").to_string()];
        for dir in ["assets/campaign", "assets/campaign/scenes"] {
            for entry in std::fs::read_dir(format!("{root}/{dir}")).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|e| e == "ron") {
                    sources.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let said = |text: &str| -> Vec<String> {
            text.split("speaker: \"").skip(1).map(|t| t.split('"').next().unwrap().to_string()).collect()
        };
        let mut names: BTreeSet<String> = sources.iter().flat_map(|text| said(text)).collect();
        // Over a head stands the name of who it belongs to.
        for entry in std::fs::read_dir(format!("{root}/assets/campaign/scenes")).unwrap() {
            let scene: ExploreScene = ron::from_str(&std::fs::read_to_string(entry.unwrap().path()).unwrap()).unwrap();
            for action in scene.effects().into_iter().flat_map(|(_, effects)| effects) {
                action.visit(&mut |a| {
                    if let TriggerAction::SayAs { who, .. } = a {
                        names.extend(scene.npcs.iter().find(|n| n.id == *who).map(|n| n.name.clone()));
                    }
                });
            }
        }
        names
    }

    /// Regression: each line brought its picture along, written by hand, and in the first watch
    /// Park, Ortiz and Vance had been given Rex's, since they had none. Now the name gives the
    /// face: everybody who speaks has one, and two names with one face are one person.
    #[test]
    fn everybody_who_speaks_has_a_face_of_their_own() {
        let speakers = speakers();
        assert!(speakers.len() > 60, "found only {speakers:?}");
        let without: Vec<_> = speakers.iter().filter(|name| file_of(name, Mood::Calm).is_none()).collect();
        assert!(without.is_empty(), "nobody has drawn {without:?}");

        let mut wearers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (name, Face { face, .. }) in manifest() {
            wearers.entry(face).or_default().insert(name);
        }
        let shared: Vec<_> = wearers.into_values().filter(|names| names.len() > 1).collect();
        let one_person = [
            BTreeSet::from(["Felix Nine", "Commander Felix Nine"]),
            BTreeSet::from(["Thimble", "Marshal Thimble"]),
        ];
        assert!(shared.iter().all(|names| one_person.contains(names)), "one face for {shared:?}");
    }

    #[test]
    fn every_face_in_the_table_has_its_file() {
        for name in manifest().keys() {
            for mood in [Mood::Calm, Mood::Angry, Mood::Uneasy, Mood::Glad] {
                let file = file_of(name, mood).unwrap();
                let path = format!("{}/../../assets/{file}", env!("CARGO_MANIFEST_DIR"));
                assert!(std::path::Path::new(&path).exists(), "{name} -> missing {file}");
            }
        }
    }
}
