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

/// Pixels at least this opaque are art.
const SOLID: u8 = 96;

/// What a prop image is made of, over its art pixels (alpha >= 96).
struct PropInk {
    /// Share of the art's own box that is art: a small thing is no empty picture.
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
    let (mut low, mut high) = (bevy::math::UVec2::MAX, bevy::math::UVec2::ZERO);
    for (i, px) in rgba.chunks_exact(4).enumerate() {
        if px[3] < SOLID {
            continue;
        }
        let at = bevy::math::UVec2::new(i as u32 % image.width(), i as u32 / image.width());
        (low, high) = (low.min(at), high.max(at + 1));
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
        art: if solid == 0 { 0.0 } else { solid as f32 / (high - low).element_product() as f32 },
        ink: share(ink),
        white: share(white),
        saturation: if solid == 0 { 0.0 } else { saturation / solid as f32 },
    }
}

/// Regression: half the dream base's prop sprites drew a blur, a pencil sketch on a white
/// square, or nothing (helicopter.png, washing_machine.png, scif_door.png, microwave.png...),
/// and the base showed grey squares where its rooms should be. A finished prop has art on at
/// least a tenth of its own box, an inked outline, and colour rather than grey lines on white.
#[test]
fn every_dream_prop_sprite_is_finished_art() {
    let mut pngs = Vec::new();
    files_under(&Path::new(ASSETS).join("sprites/dream"), "png", &mut pngs);
    let props: Vec<&PathBuf> = pngs
        .iter()
        .filter(|p| {
            let name = p.file_stem().unwrap().to_string_lossy();
            // Light on the floor is no thing, and these three are flat or nearly white by nature.
            let light = name.starts_with("sun_") || name.ends_with("_light") || name.ends_with("_prints");
            let known = ["yellow_wall", "cake_gone", "desk_occupied_sheet"].contains(&&*name);
            !name.starts_with("wall_") && !light && !known
        })
        .collect();
    assert!(props.len() >= 10, "found only {} props", props.len());
    let unfinished: Vec<String> = props
        .iter()
        .filter_map(|p| {
            let m = prop_ink(p);
            m.fault().map(|why| {
                format!(
                    "{}: {why} (art {:.2} of its box; of the art: ink {:.3}, white {:.3}, saturation {:.3})",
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
