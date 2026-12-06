//! Audio sources for the voice pipeline. Each one pushes 16 kHz mono f32
//! samples into a lock-free ring buffer that the inference thread drains.
//!
//! - [`start_capture`]: the default microphone via `cpal`.
//! - [`start_file_feed`]: WAV files, for tests and `CC_VOICE_INPUT=file:...`.

use std::path::{Path, PathBuf};

use crate::endpoint::SAMPLE_RATE;

/// Read a WAV file (PCM 8/16/24/32-bit or 32-bit float, any channel count
/// and rate) as 16 kHz mono f32.
pub fn read_wav_16k_mono(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let fail = |msg: &str| format!("{}: {msg}", path.display());
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(fail("not a RIFF/WAVE file"));
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);

    let mut format: Option<(u16, usize, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32_at(pos + 4) as usize;
        let body = pos + 8;
        let end = (body + size).min(bytes.len());
        match id {
            b"fmt " if size >= 16 => {
                let mut tag = u16_at(body);
                if tag == 0xFFFE && size >= 26 {
                    tag = u16_at(body + 24); // WAVE_FORMAT_EXTENSIBLE sub-format
                }
                format = Some((
                    tag,
                    u16_at(body + 2) as usize,
                    u32_at(body + 4),
                    u16_at(body + 14),
                ));
            }
            b"data" => data = Some(&bytes[body..end]),
            _ => {}
        }
        pos = body + size + (size & 1);
    }
    let (tag, channels, rate, bits) = format.ok_or_else(|| fail("no fmt chunk"))?;
    let data = data.ok_or_else(|| fail("no data chunk"))?;
    if channels == 0 || rate == 0 {
        return Err(fail("bad fmt chunk"));
    }

    let samples: Vec<f32> = match (tag, bits) {
        (1, 8) => data.iter().map(|&b| (b as f32 - 128.0) / 128.0).collect(),
        (1, 16) => data
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
            .collect(),
        (1, 24) => data
            .chunks_exact(3)
            .map(|b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0)
            .collect(),
        (1, 32) => data
            .chunks_exact(4)
            .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0)
            .collect(),
        (3, 32) => data
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
        _ => return Err(fail(&format!("unsupported WAV format {tag} / {bits}-bit"))),
    };
    let mono: Vec<f32> = samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    Ok(resample(&mono, rate as usize, SAMPLE_RATE))
}

/// Linear-interpolation resampling; a box filter first when downsampling.
fn resample(input: &[f32], from: usize, to: usize) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let smoothed: Vec<f32> = if from > to {
        let width = from.div_ceil(to);
        let mut acc = 0.0;
        let mut out = Vec::with_capacity(input.len());
        for (i, &s) in input.iter().enumerate() {
            acc += s;
            if i >= width {
                acc -= input[i - width];
            }
            out.push(acc / width.min(i + 1) as f32);
        }
        out
    } else {
        input.to_vec()
    };
    let out_len = smoothed.len() * to / from;
    (0..out_len)
        .map(|i| {
            let x = i as f64 * from as f64 / to as f64;
            let j = x.floor() as usize;
            let frac = (x - j as f64) as f32;
            let a = smoothed[j.min(smoothed.len() - 1)];
            let b = smoothed[(j + 1).min(smoothed.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

/// Silence fed before the first file and between files, so each file is its
/// own utterance on an open mic (0.8 s).
pub const FILE_GAP_SAMPLES: usize = SAMPLE_RATE * 8 / 10;

/// The sample stream a list of WAV files makes: gap, file, gap, file, gap.
pub fn file_stream(paths: &[PathBuf]) -> Result<Vec<f32>, String> {
    let mut stream = vec![0.0; FILE_GAP_SAMPLES];
    for path in paths {
        stream.extend(read_wav_16k_mono(path)?);
        stream.extend(std::iter::repeat_n(0.0, FILE_GAP_SAMPLES));
    }
    Ok(stream)
}

#[cfg(feature = "voice")]
pub use live::*;

#[cfg(feature = "voice")]
mod live {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use ringbuf::HeapRb;
    use ringbuf::traits::{Observer, Producer, Split};

    use crate::endpoint::SAMPLE_RATE;

    /// Ring buffer capacity: 4 s, so a slow transcription loses no audio.
    const RING_BUFFER_CAPACITY: usize = SAMPLE_RATE * 4;

    /// Where the inference thread reads samples, and whether more will come.
    pub struct AudioFeed {
        pub consumer: ringbuf::HeapCons<f32>,
        /// Set when a finite source (files) has pushed its last sample.
        pub finished: Arc<AtomicBool>,
        /// Set by the consumer once it is ready to listen. File input waits
        /// for it, so its delay counts from "voice ready", not from launch.
        pub start: Arc<AtomicBool>,
        /// What the HUD calls this source: "microphone", "file a.wav".
        pub label: String,
    }

    /// Capture the default input device, downmixed and resampled to 16 kHz.
    ///
    /// The `cpal::Stream` is `!Send`, so it is leaked: it lives as long as
    /// the process, and the callback runs on cpal's own audio thread.
    pub fn start_capture() -> Result<AudioFeed, String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or("no microphone found")?;
        let name = device.name().unwrap_or_else(|_| "microphone".into());
        let default_config = device
            .default_input_config()
            .map_err(|e| format!("microphone unusable: {e}"))?;
        let native_rate = default_config.sample_rate().0;
        let channels = default_config.channels() as usize;
        log::info!("Voice input: {name} at {native_rate} Hz, {channels} ch -> 16 kHz mono");

        let config = cpal::StreamConfig {
            channels: channels as u16,
            sample_rate: cpal::SampleRate(native_rate),
            buffer_size: cpal::BufferSize::Default,
        };
        let (mut producer, consumer) = HeapRb::<f32>::new(RING_BUFFER_CAPACITY).split();

        // Average consecutive native samples down to 16 kHz: a box low-pass
        // filter before decimation, instead of aliasing.
        let ratio = native_rate as f64 / SAMPLE_RATE as f64;
        let mut accum = 0.0f32;
        let mut accum_count = 0u32;
        let mut frac_pos = 0.0f64;
        let stream = device
            .build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    for frame in data.chunks_exact(channels) {
                        accum += frame.iter().sum::<f32>() / channels as f32;
                        accum_count += 1;
                        frac_pos += 1.0;
                        if frac_pos >= ratio {
                            let _ = producer.try_push(accum / accum_count as f32);
                            accum = 0.0;
                            accum_count = 0;
                            frac_pos -= ratio;
                        }
                    }
                },
                |err| log::error!("Voice capture error: {err}"),
                None,
            )
            .map_err(|e| format!("microphone unusable: {e}"))?;
        stream
            .play()
            .map_err(|e| format!("microphone unusable: {e}"))?;
        Box::leak(Box::new(stream));

        Ok(AudioFeed {
            consumer,
            finished: Arc::new(AtomicBool::new(false)),
            start: Arc::new(AtomicBool::new(true)),
            label: name,
        })
    }

    /// Feed WAV files through the ring buffer as if a microphone heard them,
    /// after `delay_secs` of silence.
    ///
    /// `realtime`: pace samples at 16 kHz (the game client); otherwise push
    /// as fast as the consumer drains them (tests).
    pub fn start_file_feed(
        paths: &[PathBuf],
        realtime: bool,
        delay_secs: f32,
    ) -> Result<AudioFeed, String> {
        let lead_in = (delay_secs.max(0.0) * SAMPLE_RATE as f32) as usize;
        let stream: Vec<f32> = std::iter::repeat_n(0.0, lead_in)
            .chain(super::file_stream(paths)?)
            .collect();
        let (mut producer, consumer) = HeapRb::<f32>::new(RING_BUFFER_CAPACITY).split();
        let finished = Arc::new(AtomicBool::new(false));
        let done = finished.clone();
        let start_flag = Arc::new(AtomicBool::new(false));
        let go = start_flag.clone();
        let label = paths
            .iter()
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(", ");
        std::thread::Builder::new()
            .name("voice-file-feed".into())
            .spawn(move || {
                while !go.load(Ordering::Acquire) {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                let block = SAMPLE_RATE / 50; // 20 ms
                let start = std::time::Instant::now();
                let mut sent = 0usize;
                while sent < stream.len() {
                    if realtime {
                        let due = start.elapsed().as_secs_f64() * SAMPLE_RATE as f64;
                        if (sent as f64) > due {
                            std::thread::sleep(std::time::Duration::from_millis(5));
                            continue;
                        }
                    }
                    let end = (sent + block).min(stream.len());
                    if producer.vacant_len() < end - sent {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                        continue;
                    }
                    producer.push_slice(&stream[sent..end]);
                    sent = end;
                }
                done.store(true, Ordering::Release);
            })
            .map_err(|e| format!("file feed thread: {e}"))?;
        Ok(AudioFeed {
            consumer,
            finished,
            start: start_flag,
            label: format!("file {label}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_wav(path: &Path, rate: u32, channels: u16, samples: &[i16]) {
        let data_len = (samples.len() * 2) as u32;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&channels.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
        b.extend_from_slice(&(channels * 2).to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            b.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn reads_and_resamples_stereo_48k_to_16k_mono() {
        let dir = std::env::temp_dir().join(format!("cc_voice_wav_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("stereo.wav");
        // 0.5 s of stereo 48 kHz: left +0.5, right -0.25 -> mono +0.125
        let frames = 24_000;
        let samples: Vec<i16> = (0..frames).flat_map(|_| [16384i16, -8192]).collect();
        write_wav(&path, 48_000, 2, &samples);
        let mono = read_wav_16k_mono(&path).unwrap();
        assert_eq!(mono.len(), 8_000);
        assert!((mono[4_000] - 0.125).abs() < 1e-3, "got {}", mono[4_000]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_non_wav() {
        let dir = std::env::temp_dir().join(format!("cc_voice_bad_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.wav");
        std::fs::write(&path, b"not a wav file at all").unwrap();
        assert!(read_wav_16k_mono(&path).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn file_stream_pads_each_file_with_silence() {
        let dir = std::env::temp_dir().join(format!("cc_voice_stream_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.wav");
        write_wav(&path, 16_000, 1, &[1000; 1600]);
        let stream = file_stream(&[path.clone(), path]).unwrap();
        assert_eq!(stream.len(), 3 * FILE_GAP_SAMPLES + 2 * 1600);
        std::fs::remove_dir_all(&dir).ok();
    }
}
