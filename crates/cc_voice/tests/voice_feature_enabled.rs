//! Compile-time check that the `voice` feature brings in Whisper.

/// Only compiles with the `voice` feature. If this test disappears from the
/// test count, the feature wiring is broken.
#[cfg(feature = "voice")]
#[test]
fn voice_feature_enables_whisper() {
    use whisper_rs::WhisperContextParameters;
    let params = WhisperContextParameters::default();
    // On macOS the build enables Metal, so the GPU is the default.
    assert_eq!(params.use_gpu, cfg!(target_os = "macos"));
}
