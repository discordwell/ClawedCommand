//! The game's UI font.
//!
//! Bevy's built-in default font is a 95-glyph ASCII subset of Fira Mono, so the em dashes,
//! arrows and curly quotes in story text rendered as missing-glyph boxes. The full
//! Fira Mono Medium (SIL Open Font License, see `assets/fonts/FiraMono-LICENSE.txt`) has the
//! same metrics as that subset, so every existing layout keeps its size.

use bevy::asset::AssetId;
use bevy::prelude::*;

/// Fira Mono Medium, embedded so it is ready before the first frame on native and web alike.
pub const UI_FONT_DATA: &[u8] = include_bytes!("../../../../assets/fonts/FiraMono-Medium.ttf");

/// Make the full Fira Mono the font behind `TextFont::default()`, which every text node in
/// the game uses. Call after `DefaultPlugins` (whose `TextPlugin` installs the subset).
pub fn install_default_font(app: &mut App) {
    let font = Font::try_from_bytes(UI_FONT_DATA.to_vec()).expect("bundled UI font parses");
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(AssetId::default(), font)
        .expect("default font id is valid");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Punctuation that story and UI text commonly uses beyond ASCII.
    const COMMON_PUNCTUATION: &str = "\u{2014}\u{2013}\u{2026}\u{2018}\u{2019}\u{201C}\u{201D}\u{2022}\u{00D7}\u{00B0}\u{2192}\u{2190}\u{00E9}";

    /// Every character in the campaign mission files (dialogue, briefings, objectives).
    fn campaign_text_chars() -> Vec<char> {
        let dir = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/campaign"
        ));
        let mut chars: Vec<char> = std::fs::read_dir(dir)
            .expect("assets/campaign exists")
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                (path.extension()? == "ron").then(|| std::fs::read_to_string(path).unwrap())
            })
            .flat_map(|text| text.chars().collect::<Vec<_>>())
            .chain(COMMON_PUNCTUATION.chars())
            .filter(|c| !c.is_control())
            .collect();
        chars.sort_unstable();
        chars.dedup();
        chars
    }

    fn default_font_after_install() -> Font {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Font>();
        // What `TextPlugin` does: the ASCII subset under the default id.
        let subset = Font::try_from_bytes(bevy::text::DEFAULT_FONT_DATA.to_vec()).unwrap();
        app.world_mut()
            .resource_mut::<Assets<Font>>()
            .insert(AssetId::default(), subset)
            .unwrap();

        install_default_font(&mut app);

        app.world()
            .resource::<Assets<Font>>()
            .get(AssetId::<Font>::default())
            .unwrap()
            .clone()
    }

    /// Regression: the em dash in "The Strait — First Watch" and in briefings drew as a box.
    #[test]
    fn default_font_has_a_glyph_for_every_campaign_character() {
        let font = default_font_after_install();
        let face = ttf_parser::Face::parse(&font.data, 0).unwrap();
        let missing: String = campaign_text_chars()
            .into_iter()
            .filter(|&c| c != ' ' && face.glyph_index(c).is_none())
            .collect();
        assert!(
            missing.is_empty(),
            "default font has no glyph for: {missing:?}"
        );
    }
}
