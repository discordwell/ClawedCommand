//! Voice settings, their environment overrides, and where the model lives.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

/// Model file used when nothing else is configured. base.en: see VOICE.md for
/// the tiny.en / base.en measurements behind the choice.
pub const DEFAULT_MODEL_FILE: &str = "ggml-base.en.bin";

/// Where audio comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum VoiceInput {
    /// The default microphone.
    Microphone,
    /// WAV files played into the pipeline as if heard by a microphone.
    /// `realtime` paces them at 16 kHz; tests turn it off.
    Files {
        paths: Vec<PathBuf>,
        realtime: bool,
        /// Silence before the first file, in seconds after the model loads.
        delay_secs: f32,
    },
}

/// Voice settings. Insert before adding [`crate::VoicePlugin`] to override;
/// otherwise the plugin uses [`VoiceConfig::from_env`].
#[derive(Resource, Debug, Clone)]
pub struct VoiceConfig {
    /// Model file name under `<asset root>/voice/`.
    pub model_file: String,
    /// A model path that overrides `model_file` (`CC_VOICE_MODEL=/path`).
    pub model_path: Option<PathBuf>,
    pub input: VoiceInput,
    /// Hold to talk. Backquote: bound to nothing else in the game, top-left
    /// under the hand that rests on WASD and 1-4, and the classic console and
    /// push-to-talk key.
    pub push_to_talk_key: KeyCode,
    /// Shift + `push_to_talk_key` toggles open mic.
    pub start_in_open_mic: bool,
    /// A pause this long ends an open-mic utterance.
    pub silence_duration_ms: u32,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            model_file: DEFAULT_MODEL_FILE.into(),
            model_path: None,
            input: VoiceInput::Microphone,
            push_to_talk_key: KeyCode::Backquote,
            start_in_open_mic: false,
            silence_duration_ms: 500,
        }
    }
}

impl VoiceConfig {
    /// Defaults plus environment overrides:
    ///
    /// - `CC_VOICE_MODEL`: a model name (`tiny.en`, `base.en`) or a path to a
    ///   ggml `.bin` file.
    /// - `CC_VOICE_INPUT=file:a.wav,b.wav`: play WAV files instead of the mic.
    /// - `CC_VOICE_INPUT_DELAY=<seconds>`: silence between "voice ready" and
    ///   the first file.
    /// - `CC_VOICE_OPEN_MIC=1`: start in open-mic mode.
    pub fn from_env() -> Self {
        Self::from_vars(|key| std::env::var(key).ok())
    }

    /// [`VoiceConfig::from_env`] over any variable source.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        let mut config = Self::default();
        if let Some(model) = var("CC_VOICE_MODEL").filter(|m| !m.is_empty()) {
            if model.ends_with(".bin") || model.contains('/') {
                config.model_path = Some(PathBuf::from(model));
            } else {
                config.model_file = format!("ggml-{model}.bin");
            }
        }
        if let Some(files) =
            var("CC_VOICE_INPUT").and_then(|v| v.strip_prefix("file:").map(str::to_string))
        {
            config.input = VoiceInput::Files {
                paths: files
                    .split(',')
                    .filter(|p| !p.is_empty())
                    .map(PathBuf::from)
                    .collect(),
                realtime: true,
                delay_secs: var("CC_VOICE_INPUT_DELAY")
                    .and_then(|d| d.parse().ok())
                    .unwrap_or(0.0),
            };
        }
        config.start_in_open_mic = var("CC_VOICE_OPEN_MIC").is_some_and(|v| v == "1");
        config
    }

    /// The model file to load, or `None` if there is none on disk.
    ///
    /// An explicit path is used as given. Otherwise `model_file` under
    /// `<asset root>/voice/`, and failing that any other ggml model there
    /// (base.en first, then tiny.en), so a checkout that fetched a different
    /// model still has voice.
    pub fn find_model(&self, asset_root: &Path) -> Option<PathBuf> {
        if let Some(path) = &self.model_path {
            return path.is_file().then(|| path.clone());
        }
        let dir = asset_root.join("voice");
        let wanted = dir.join(&self.model_file);
        if wanted.is_file() {
            return Some(wanted);
        }
        let mut others: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("ggml-") && n.ends_with(".bin"))
                    && p.is_file()
            })
            .collect();
        others.sort_by_key(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            (
                !name.contains("base.en"),
                !name.contains("tiny.en"),
                name.to_string(),
            )
        });
        others.into_iter().next()
    }
}

/// The directory Bevy loads assets from, so the model is found the same way
/// sprites are, whatever the working directory.
#[derive(Resource, Debug, Clone)]
pub struct VoiceAssetRoot(pub PathBuf);

impl VoiceAssetRoot {
    /// Bevy's base path (`BEVY_ASSET_ROOT`, `CARGO_MANIFEST_DIR` or the
    /// executable's folder) joined with the `AssetPlugin` file path.
    pub fn from_app(app: &App) -> Self {
        let file_path = app
            .get_added_plugins::<AssetPlugin>()
            .first()
            .map_or_else(|| "assets".to_string(), |p| p.file_path.clone());
        #[cfg(not(target_arch = "wasm32"))]
        let base = bevy::asset::io::file::FileAssetReader::get_base_path();
        #[cfg(target_arch = "wasm32")]
        let base = PathBuf::new();
        Self(base.join(file_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn defaults_are_push_to_talk_on_the_mic() {
        let c = VoiceConfig::from_vars(vars(&[]));
        assert_eq!(c.input, VoiceInput::Microphone);
        assert_eq!(c.push_to_talk_key, KeyCode::Backquote);
        assert!(!c.start_in_open_mic);
        assert_eq!(c.model_file, DEFAULT_MODEL_FILE);
    }

    #[test]
    fn env_selects_model_files_and_delay() {
        let c = VoiceConfig::from_vars(vars(&[
            ("CC_VOICE_MODEL", "tiny.en"),
            ("CC_VOICE_INPUT", "file:/a/x.wav,/b/y.wav"),
            ("CC_VOICE_INPUT_DELAY", "4.5"),
        ]));
        assert_eq!(c.model_file, "ggml-tiny.en.bin");
        assert_eq!(
            c.input,
            VoiceInput::Files {
                paths: vec!["/a/x.wav".into(), "/b/y.wav".into()],
                realtime: true,
                delay_secs: 4.5,
            }
        );
        let c = VoiceConfig::from_vars(vars(&[("CC_VOICE_MODEL", "/m/ggml-small.bin")]));
        assert_eq!(c.model_path, Some(PathBuf::from("/m/ggml-small.bin")));
    }

    #[test]
    fn find_model_falls_back_to_any_fetched_model() {
        let root = std::env::temp_dir().join(format!("cc_voice_root_{}", std::process::id()));
        let dir = root.join("voice");
        std::fs::create_dir_all(&dir).unwrap();
        let config = VoiceConfig::default();
        assert_eq!(config.find_model(&root), None, "empty folder: no model");

        std::fs::write(dir.join("ggml-tiny.en.bin"), b"x").unwrap();
        assert_eq!(config.find_model(&root), Some(dir.join("ggml-tiny.en.bin")));

        std::fs::write(dir.join(DEFAULT_MODEL_FILE), b"x").unwrap();
        assert_eq!(config.find_model(&root), Some(dir.join(DEFAULT_MODEL_FILE)));
        std::fs::remove_dir_all(&root).ok();
    }
}
