//! Checks on the art files under `assets/` that the renderer loads.

use std::path::{Path, PathBuf};

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

fn files_under(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

/// Walk a PNG's chunks. Returns an error unless every chunk fits in the file and the last
/// one is IEND.
fn png_structure(bytes: &[u8]) -> Result<(), String> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !bytes.starts_with(SIGNATURE) {
        return Err("no PNG signature".into());
    }
    let mut at = SIGNATURE.len();
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let kind = &bytes[at + 4..at + 8];
        let end = at + 8 + len + 4; // header, data, CRC
        if end > bytes.len() {
            return Err(format!(
                "{} chunk at byte {at} needs {end} bytes, file has {}",
                String::from_utf8_lossy(kind),
                bytes.len()
            ));
        }
        if kind == b"IEND" {
            return Ok(());
        }
        at = end;
    }
    Err(format!("ends after {} bytes without IEND", bytes.len()))
}

/// Regression: litter_box.png and cat_flap.png were committed cut short, so every launch
/// logged "unexpected end of file" and drew placeholder buildings.
#[test]
fn every_png_under_assets_is_complete() {
    let mut pngs = Vec::new();
    files_under(Path::new(ASSETS), "png", &mut pngs);
    assert!(pngs.len() > 100, "found only {} PNGs", pngs.len());
    let broken: Vec<String> = pngs
        .iter()
        .filter_map(|path| {
            let err = png_structure(&std::fs::read(path).unwrap()).err()?;
            Some(format!("{}: {err}", path.display()))
        })
        .collect();
    assert!(
        broken.is_empty(),
        "truncated or corrupt PNGs:\n{}",
        broken.join("\n")
    );
}

#[test]
fn png_structure_rejects_a_truncated_file() {
    let whole = std::fs::read(format!("{ASSETS}/sprites/units/chonk_idle.png")).unwrap();
    assert_eq!(png_structure(&whole), Ok(()));
    assert!(png_structure(&whole[..whole.len() / 2]).is_err());
}

// What a player sees wrong in a walk or attack frame. These mirror `frame_faults` in
// tools/reslice_unit_sheets.py, which gates the sheets it writes; keep the two in step.
const FRAME: usize = 128;
/// Pixels at least this opaque are art.
const SOLID: u8 = 96;
/// Pixels below this opacity are empty: what lies in front of an edge.
const CLEAR: u8 = 32;
/// Solid pixels behind an edge pixel, so outlines and thin poles don't count as edges.
const EDGE_DEPTH: usize = 3;
/// A straight top or bottom edge this long is a crop line through the body.
const CROP_EDGE: usize = 40;
/// A straight side edge this long is a slice through the art.
const SLICE_EDGE: usize = 18;
/// A piece smaller than this share of the frame's largest piece, with one straight side
/// over `SLIVER_SIDE` of its height (and at least `SLIVER_MIN` px), is a cut-off bit of a
/// neighbouring figure.
const SLIVER_AREA: f32 = 0.15;
const SLIVER_SIDE: f32 = 0.6;
const SLIVER_MIN: usize = 10;
/// A frame with less art than this share of the sheet's fullest frame shows no unit.
const MIN_UNIT: f32 = 0.3;

/// One 128x128 frame's alpha channel.
struct Frame(Vec<u8>);

impl Frame {
    fn alpha(&self, x: isize, y: isize) -> u8 {
        let n = FRAME as isize;
        if (0..n).contains(&x) && (0..n).contains(&y) {
            self.0[y as usize * FRAME + x as usize]
        } else {
            0
        }
    }
}

/// Longest straight edge of `inside` facing left or right, measured down a column: each
/// edge pixel is inside, has `depth` inside pixels behind it and an empty pixel in front.
/// With `rows` the frame is read transposed, giving top and bottom edges instead.
fn longest_edge(
    inside: &dyn Fn(isize, isize) -> bool,
    empty: &dyn Fn(isize, isize) -> bool,
    depth: usize,
    rows: bool,
) -> usize {
    let at = |u: isize, v: isize| if rows { (v, u) } else { (u, v) };
    let mut best = 0;
    for facing in [1isize, -1] {
        for u in 0..FRAME as isize {
            let mut run = 0;
            for v in 0..FRAME as isize {
                let (x, y) = at(u, v);
                let (fx, fy) = at(u + facing, v);
                let edge = empty(fx, fy)
                    && (0..depth as isize).all(|k| {
                        let (bx, by) = at(u - facing * k, v);
                        inside(bx, by)
                    });
                run = if edge && inside(x, y) { run + 1 } else { 0 };
                best = best.max(run);
            }
        }
    }
    best
}

/// 8-connected pieces of solid art, as lists of pixel indices.
fn pieces(frame: &Frame) -> Vec<Vec<usize>> {
    let mut seen = vec![false; FRAME * FRAME];
    let mut out = Vec::new();
    for start in 0..FRAME * FRAME {
        if seen[start] || frame.0[start] < SOLID {
            continue;
        }
        seen[start] = true;
        let mut piece = vec![start];
        let mut next = 0;
        while next < piece.len() {
            let (x, y) = (
                (piece[next] % FRAME) as isize,
                (piece[next] / FRAME) as isize,
            );
            next += 1;
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                let (nx, ny) = (x + dx, y + dy);
                if frame.alpha(nx, ny) >= SOLID && !seen[ny as usize * FRAME + nx as usize] {
                    seen[ny as usize * FRAME + nx as usize] = true;
                    piece.push(ny as usize * FRAME + nx as usize);
                }
            }
        }
        out.push(piece);
    }
    out
}

fn is_sliver(frame: &Frame, piece: &[usize]) -> bool {
    let mut mask = vec![false; FRAME * FRAME];
    piece.iter().for_each(|&i| mask[i] = true);
    let rows = piece.iter().map(|&i| i / FRAME);
    let height = rows.clone().max().unwrap() + 1 - rows.min().unwrap();
    let inside =
        |x: isize, y: isize| frame.alpha(x, y) > 0 && mask[y as usize * FRAME + x as usize];
    let empty = |x: isize, y: isize| frame.alpha(x, y) < CLEAR;
    let side = longest_edge(&inside, &empty, 1, false);
    side >= SLIVER_MIN.max((SLIVER_SIDE * height as f32).ceil() as usize)
}

fn frame_faults(frames: &[Frame]) -> Vec<String> {
    let areas: Vec<usize> = frames
        .iter()
        .map(|f| f.0.iter().filter(|&&a| a >= SOLID).count())
        .collect();
    let fullest = *areas.iter().max().unwrap();
    let mut faults = Vec::new();
    for (i, frame) in frames.iter().enumerate() {
        let solid = |x, y| frame.alpha(x, y) >= SOLID;
        let empty = |x, y| frame.alpha(x, y) < CLEAR;
        let last = FRAME as isize - 1;
        if (0..FRAME as isize).any(|y| frame.alpha(0, y) >= CLEAR || frame.alpha(last, y) >= CLEAR)
        {
            faults.push(format!("frame {i}: art on the frame edge"));
        }
        let flat = longest_edge(&solid, &empty, EDGE_DEPTH, true);
        if flat >= CROP_EDGE {
            faults.push(format!(
                "frame {i}: cropped ({flat} px straight top or bottom)"
            ));
        }
        let side = longest_edge(&solid, &empty, EDGE_DEPTH, false);
        if side >= SLICE_EDGE {
            faults.push(format!("frame {i}: sliced ({side} px straight side)"));
        }
        let pieces = pieces(frame);
        let largest = pieces.iter().map(Vec::len).max().unwrap_or(0);
        if pieces
            .iter()
            .any(|p| (p.len() as f32) < SLIVER_AREA * largest as f32 && is_sliver(frame, p))
        {
            faults.push(format!("frame {i}: sliver of another figure"));
        }
        if (areas[i] as f32) < MIN_UNIT * fullest as f32 {
            faults.push(format!(
                "frame {i}: no unit ({} px of art vs {fullest})",
                areas[i]
            ));
        }
    }
    faults
}

/// Regression: walk and attack sheets showed half units. Figures straddled the 128 px
/// frame lines `anim_assets` cuts on, many were cropped through the body or sliced down a
/// side by the pipeline that made them, frames held slivers of the next figure, and one
/// frame held only a projectile. Every frame of every sheet must show one whole unit.
#[test]
fn unit_sheet_frames_each_show_one_whole_unit() {
    let mut sheets = Vec::new();
    files_under(
        Path::new(&format!("{ASSETS}/sprites/units")),
        "png",
        &mut sheets,
    );
    sheets.retain(|p| {
        let name = p.file_stem().unwrap().to_string_lossy();
        name.ends_with("_walk") || name.ends_with("_attack")
    });
    sheets.sort();
    assert!(sheets.len() >= 16, "found only {} sheets", sheets.len());

    let mut bad = Vec::new();
    for path in &sheets {
        let image = Image::from_buffer(
            &std::fs::read(path).unwrap(),
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .unwrap();
        let name = path.file_name().unwrap().to_string_lossy();
        let (w, h) = (image.width() as usize, image.height() as usize);
        if (w, h) != (4 * FRAME, FRAME) {
            bad.push(format!("{name}: {w}x{h}"));
            continue;
        }
        let rgba = image.data.as_ref().unwrap();
        assert_eq!(rgba.len(), w * h * 4, "{name}: expected RGBA8 pixels");
        let frames: Vec<Frame> = (0..4)
            .map(|f| {
                Frame(
                    (0..FRAME * FRAME)
                        .map(|i| rgba[((i / FRAME) * w + f * FRAME + i % FRAME) * 4 + 3])
                        .collect(),
                )
            })
            .collect();
        bad.extend(
            frame_faults(&frames)
                .into_iter()
                .map(|f| format!("{name}: {f}")),
        );
    }
    assert!(
        bad.is_empty(),
        "run tools/reslice_unit_sheets.py; frames that don't show one whole unit:\n{}",
        bad.join("\n")
    );
}

/// The checks catch each kind of broken frame on its own.
#[test]
fn frame_faults_name_each_kind_of_broken_frame() {
    // Hard-edged ellipses stand in for drawn figures: their outlines curve, so only the
    // cuts made below leave straight edges.
    let blob = |cx: f32, cy: f32, rx: f32, ry: f32| {
        Frame(
            (0..FRAME * FRAME)
                .map(|i| {
                    let (x, y) = ((i % FRAME) as f32, (i / FRAME) as f32);
                    let d = ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2);
                    if d <= 1.0 { 255 } else { 0 }
                })
                .collect(),
        )
    };
    let whole = || blob(64.0, 64.0, 40.0, 30.0);
    let faults = |frames: Vec<Frame>| frame_faults(&frames).join("; ");
    assert_eq!(faults(vec![whole(), whole(), whole(), whole()]), "");

    let mut cropped = whole();
    cropped.0[80 * FRAME..].fill(0); // cut across the bottom
    assert!(faults(vec![cropped, whole(), whole(), whole()]).contains("frame 0: cropped"));

    let mut sliced = whole();
    for row in sliced.0.chunks_mut(FRAME) {
        row[80..].fill(0); // cut down the right side
    }
    assert!(faults(vec![whole(), sliced, whole(), whole()]).contains("frame 1: sliced"));

    let mut sliver = whole();
    for y in 10..24 {
        sliver.0[y * FRAME + 115..y * FRAME + 120].fill(255); // a strip cut on both sides
        sliver.0[y * FRAME + 120 - (y % 3)..y * FRAME + 120].fill(0); // ragged right side
    }
    assert!(faults(vec![whole(), whole(), sliver, whole()]).contains("frame 2: sliver"));

    let tiny = blob(64.0, 64.0, 12.0, 10.0);
    assert!(faults(vec![whole(), whole(), whole(), tiny]).contains("frame 3: no unit"));

    let mut on_edge = whole();
    on_edge.0[64 * FRAME] = 255;
    assert!(
        faults(vec![on_edge, whole(), whole(), whole()]).contains("frame 0: art on the frame edge")
    );
}

/// What a prop image is made of, over its art pixels (alpha >= 96).
struct PropInk {
    /// Share of the frame that is art.
    art: f32,
    /// Share of the art that is dark ink (luminance < 50): the inked outline every finished
    /// prop sprite has.
    ink: f32,
    /// Share of the art that is near-white (luminance > 200).
    white: f32,
    /// Mean HSV saturation of the art.
    saturation: f32,
}

impl PropInk {
    /// Why this does not look like a finished prop, if it does not.
    fn fault(&self) -> Option<&'static str> {
        if self.art < 0.1 {
            Some("almost empty")
        } else if self.ink < 0.1 {
            Some("no inked outline (a blur)")
        } else if self.white > 0.2 && self.saturation < 0.1 {
            Some("grey lines on a white card (a pencil sketch)")
        } else {
            None
        }
    }
}

fn prop_ink(path: &Path) -> PropInk {
    let image = Image::from_buffer(
        &std::fs::read(path).unwrap(),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .unwrap();
    let rgba = image.data.as_ref().unwrap();
    let (mut solid, mut ink, mut white, mut saturation) = (0usize, 0usize, 0usize, 0f32);
    for px in rgba.chunks_exact(4) {
        if px[3] < SOLID {
            continue;
        }
        solid += 1;
        let lum = 0.3 * px[0] as f32 + 0.59 * px[1] as f32 + 0.11 * px[2] as f32;
        if lum < 50.0 {
            ink += 1;
        } else if lum > 200.0 {
            white += 1;
        }
        let (hi, lo) = (px[0].max(px[1]).max(px[2]), px[0].min(px[1]).min(px[2]));
        if hi > 0 {
            saturation += (hi - lo) as f32 / hi as f32;
        }
    }
    let share = |n: usize| if solid == 0 { 0.0 } else { n as f32 / solid as f32 };
    PropInk {
        art: solid as f32 / (rgba.len() / 4) as f32,
        ink: share(ink),
        white: share(white),
        saturation: if solid == 0 { 0.0 } else { saturation / solid as f32 },
    }
}

/// Regression: half the dream base's prop sprites drew a blur, a pencil sketch on a white
/// square, or nothing (helicopter.png, washing_machine.png, scif_door.png, microwave.png...),
/// and the base showed grey squares where its rooms should be. A finished prop has art on at
/// least a tenth of the frame, an inked outline, and colour rather than grey lines on white.
#[test]
fn every_dream_prop_sprite_is_finished_art() {
    let mut pngs = Vec::new();
    files_under(&Path::new(ASSETS).join("sprites/dream"), "png", &mut pngs);
    let props: Vec<&PathBuf> = pngs
        .iter()
        .filter(|p| {
            let name = p.file_stem().unwrap().to_string_lossy();
            !name.starts_with("wall_") && name != "desk_occupied_sheet"
        })
        .collect();
    assert!(props.len() >= 10, "found only {} props", props.len());
    let unfinished: Vec<String> = props
        .iter()
        .filter_map(|p| {
            let m = prop_ink(p);
            m.fault().map(|why| {
                format!(
                    "{}: {why} (art {:.2} of the frame; of the art: ink {:.3}, white {:.3}, saturation {:.3})",
                    p.display(),
                    m.art,
                    m.ink,
                    m.white,
                    m.saturation
                )
            })
        })
        .collect();
    assert!(unfinished.is_empty(), "blurred, sketched or empty prop sprites:\n{}", unfinished.join("\n"));
}
