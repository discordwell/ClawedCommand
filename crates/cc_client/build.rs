//! The web build has no disk. So it carries the missions and maps (every `.ron`
//! under `assets/campaign`, `assets/data`, `assets/skirmish` and the list in
//! `assets/battles`, as a table of path and text) and the
//! list of pictures that exist, with a number made from what each holds, both
//! for `src/content.rs`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    // Asked for while it runs: a build script copied along with a target folder
    // was compiled for another checkout.
    let assets = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../assets");
    let web = std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32");
    let mut files = Vec::new();
    if web {
        for dir in ["campaign", "campaign/scenes", "data", "skirmish", "battles"] {
            println!("cargo:rerun-if-changed={}", assets.join(dir).display());
            files.extend(ron_files(&assets, dir));
        }
        files.sort();
    } else {
        println!("cargo:rerun-if-changed=build.rs");
    }

    let mut table = String::from("&[\n");
    for rel in &files {
        let path = assets.join(rel).canonicalize().expect("content file");
        writeln!(table, "    ({rel:?}, include_str!({path:?})),").unwrap();
    }
    table.push(']');
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("content_table.rs");
    std::fs::write(out, table).expect("write content table");

    let mut art = Vec::new();
    if web {
        for dir in ["sprites", "portraits", "audio", "battles"] {
            println!("cargo:rerun-if-changed={}", assets.join(dir).display());
            list_files(&assets, dir, &mut art);
        }
        art.sort();
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("asset_list.rs");
    std::fs::write(out, format!("&{art:?}")).expect("write asset list");
}

fn list_files(assets: &Path, dir: &str, found: &mut Vec<(String, u32)>) {
    for entry in std::fs::read_dir(assets.join(dir)).into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        let rel = format!("{dir}/{name}");
        if entry.path().is_dir() {
            list_files(assets, &rel, found);
        } else {
            let held = std::fs::read(entry.path()).expect("read asset");
            // FNV-1a, which needs no crate and is the same for ever.
            let version = held.iter().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193));
            found.push((rel, version));
        }
    }
}

fn ron_files(assets: &Path, dir: &str) -> Vec<String> {
    std::fs::read_dir(assets.join(dir))
        .expect("content directory")
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            name.ends_with(".ron").then(|| format!("{dir}/{name}"))
        })
        .collect()
}
