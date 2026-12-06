//! Whisper speech-to-text (whisper.cpp through whisper-rs).
//!
//! One context and one decoder state live for the whole session; each
//! utterance reuses the state instead of allocating ~180 MB of buffers. On
//! macOS the model runs on Metal.

use std::path::Path;

#[cfg(feature = "voice")]
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

use crate::endpoint::SAMPLE_RATE;

/// Whisper warns on, and guesses badly at, clips under a second; shorter
/// utterances are padded with silence to this length.
const MIN_SAMPLES: usize = SAMPLE_RATE * 11 / 10;

/// Segments Whisper itself rates as likely non-speech are dropped (the
/// "thank you for watching" hallucinations).
const NO_SPEECH_DROP: f32 = 0.6;

/// A loaded Whisper model, ready to transcribe short commands.
pub struct WhisperTranscriber {
    #[cfg(feature = "voice")]
    _ctx: WhisperContext,
    #[cfg(feature = "voice")]
    state: WhisperState,
    gpu: bool,
    /// Beam width; `None` decodes greedily.
    beam_size: Option<i32>,
}

impl WhisperTranscriber {
    /// Load a ggml Whisper model (`ggml-base.en.bin`, ...). Uses the GPU
    /// (Metal) when the build has it.
    #[cfg(feature = "voice")]
    pub fn new(model_path: &Path) -> Result<Self, String> {
        let path = model_path
            .to_str()
            .ok_or_else(|| format!("model path is not UTF-8: {}", model_path.display()))?;
        let params = WhisperContextParameters::default();
        let gpu = params.use_gpu;
        let ctx = WhisperContext::new_with_params(path, params)
            .map_err(|e| format!("could not load {}: {e}", model_path.display()))?;
        let state = ctx
            .create_state()
            .map_err(|e| format!("could not start Whisper: {e}"))?;
        Ok(Self {
            _ctx: ctx,
            state,
            gpu,
            beam_size: None,
        })
    }

    /// Decode with beam search of this width (`None`: greedy).
    pub fn set_beam_size(&mut self, beam_size: Option<i32>) {
        self.beam_size = beam_size;
    }

    #[cfg(not(feature = "voice"))]
    pub fn new(_model_path: &Path) -> Result<Self, String> {
        Err("built without the voice feature".into())
    }

    /// True if the model runs on the GPU.
    pub fn uses_gpu(&self) -> bool {
        self.gpu
    }

    /// Transcribe 16 kHz mono audio. `prompt` biases Whisper toward the
    /// scene's vocabulary (unit names, verbs). Returns trimmed text, possibly
    /// empty.
    #[cfg(feature = "voice")]
    pub fn transcribe(&mut self, audio: &[f32], prompt: &str) -> Result<String, String> {
        let strategy = match self.beam_size {
            Some(beam_size) => SamplingStrategy::BeamSearch {
                beam_size,
                patience: -1.0,
            },
            None => SamplingStrategy::Greedy { best_of: 1 },
        };
        let mut params = FullParams::new(strategy);
        params.set_language(Some("en"));
        params.set_n_threads(4);
        params.set_single_segment(true);
        params.set_no_timestamps(true);
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_suppress_nst(true);
        params.set_temperature_inc(0.0);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        if !prompt.is_empty() {
            params.set_initial_prompt(prompt);
        }

        let padded;
        let audio = if audio.len() < MIN_SAMPLES {
            padded = audio
                .iter()
                .copied()
                .chain(std::iter::repeat_n(0.0, MIN_SAMPLES - audio.len()))
                .collect::<Vec<f32>>();
            &padded[..]
        } else {
            audio
        };

        self.state
            .full(params, audio)
            .map_err(|e| format!("Whisper failed: {e}"))?;

        let mut text = String::new();
        for i in 0..self.state.full_n_segments() {
            let Some(segment) = self.state.get_segment(i) else {
                continue;
            };
            if segment.no_speech_probability() > NO_SPEECH_DROP {
                log::debug!(
                    "Voice: dropping non-speech segment {:?}",
                    segment.to_str_lossy()
                );
                continue;
            }
            if let Ok(segment_text) = segment.to_str_lossy() {
                text.push_str(&segment_text);
            }
        }
        Ok(text.trim().to_string())
    }

    #[cfg(not(feature = "voice"))]
    pub fn transcribe(&mut self, _audio: &[f32], _prompt: &str) -> Result<String, String> {
        Ok(String::new())
    }
}
