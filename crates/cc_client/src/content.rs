//! The text files the game reads while it runs (missions, explore scenes,
//! hints). Paths are relative to `assets/`. A native build reads them from
//! disk, so an edited mission needs no rebuild; the web build carries them
//! inside the program (`build.rs`).

/// The text of `assets/<path>`.
pub fn read(path: &str) -> Result<String, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = assets_dir().join(path);
        std::fs::read_to_string(&file).map_err(|e| format!("failed to read {}: {e}", file.display()))
    }
    #[cfg(target_arch = "wasm32")]
    {
        TABLE
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, text)| (*text).to_string())
            .ok_or_else(|| format!("no content file '{path}'"))
    }
}

/// The names, without `.ron`, of the files directly in `assets/<dir>`, sorted.
pub fn ron_names(dir: &str) -> Vec<String> {
    #[cfg(not(target_arch = "wasm32"))]
    let mut names: Vec<String> = std::fs::read_dir(assets_dir().join(dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".ron")?.to_string()))
        .collect();
    #[cfg(target_arch = "wasm32")]
    let mut names: Vec<String> = TABLE
        .iter()
        .filter_map(|(p, _)| {
            let name = p.strip_prefix(dir)?.strip_prefix('/')?.strip_suffix(".ron")?;
            (!name.contains('/')).then(|| name.to_string())
        })
        .collect();
    names.sort();
    names
}

/// Whether `assets/<path>` exists. The game falls back to drawn placeholders
/// for pictures that do not.
pub fn asset_exists(path: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        assets_dir().join(path).exists()
    }
    #[cfg(target_arch = "wasm32")]
    {
        ASSETS.binary_search_by_key(&path, |(p, _)| p).is_ok()
    }
}

/// A number made from what `assets/<path>` holds, for its address on the web.
#[cfg(target_arch = "wasm32")]
pub fn version(path: &std::path::Path) -> Option<u32> {
    let at = ASSETS.binary_search_by_key(&path.to_str()?, |(p, _)| p).ok()?;
    Some(ASSETS[at].1)
}

/// The names of the sound effects, without `.mp3`; the music is fetched when it
/// is wanted.
#[cfg(target_arch = "wasm32")]
pub fn sound_effects() -> impl Iterator<Item = &'static str> {
    ASSETS
        .iter()
        .filter_map(|(p, _)| p.strip_prefix("audio/")?.strip_suffix(".mp3"))
        .filter(|name| !name.starts_with("music_"))
}

/// Every picture and sound the build knows of, sorted, and its version.
#[cfg(target_arch = "wasm32")]
static ASSETS: &[(&str, u32)] = include!(concat!(env!("OUT_DIR"), "/asset_list.rs"));

#[cfg(target_arch = "wasm32")]
static TABLE: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/content_table.rs"));

#[cfg(not(target_arch = "wasm32"))]
fn assets_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}
