//! Checks on the art files under `assets/` that the renderer loads.

use std::path::{Path, PathBuf};

use bevy::asset::RenderAssetUsages;
use bevy::color::Alpha;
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

/// Regression: walk and attack sheets drew figures across the 128 px frame lines that
/// `anim_assets` cuts on, so a walking Chonk showed the front of one cat glued to the back
/// of the next. Every frame must keep its two edge columns clear.
#[test]
fn unit_sheet_frames_each_hold_their_own_figure() {
    const FRAME: u32 = 128;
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
    assert!(sheets.len() >= 60, "found only {} sheets", sheets.len());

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
        if (image.width(), image.height()) != (4 * FRAME, FRAME) {
            bad.push(format!("{name}: {}x{}", image.width(), image.height()));
            continue;
        }
        let edge_columns = (0..4).flat_map(|f| [f * FRAME, f * FRAME + FRAME - 1]);
        let crossing: usize = edge_columns
            .flat_map(|x| (0..FRAME).map(move |y| (x, y)))
            .filter(|&(x, y)| image.get_color_at(x, y).unwrap().alpha() > 32.0 / 255.0)
            .count();
        if crossing > 0 {
            bad.push(format!("{name}: {crossing} opaque pixels on frame edges"));
        }
    }
    assert!(
        bad.is_empty(),
        "run tools/reslice_unit_sheets.py; sheets with figures across frame lines:\n{}",
        bad.join("\n")
    );
}
