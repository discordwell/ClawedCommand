//! Endpointing: deciding where an utterance starts and ends.
//!
//! An energy gate ([`EnergyGate`]) marks each 32 ms chunk as speech or not
//! against an adaptive noise floor. [`Endpointer`] turns those marks into
//! utterances two ways:
//!
//! - **Push-to-talk**: the utterance is everything between key press and
//!   release (plus a short pre-roll and tail), trimmed to its speech. A press
//!   with no speech in it yields [`EndpointEvent::NoSpeech`].
//! - **Open mic**: [`VadStateMachine`] opens on speech, closes after a run of
//!   silence, and drops blips shorter than 300 ms.
//!
//! No model and no native library: this replaced Silero VAD on ONNX Runtime,
//! whose missing dylib crashed the game at launch.

use std::collections::VecDeque;

/// Samples per chunk (32 ms at 16 kHz).
pub const CHUNK_SAMPLES: usize = 512;
/// Sample rate of everything in the voice pipeline.
pub const SAMPLE_RATE: usize = 16_000;

const CHUNK_MS: u32 = (CHUNK_SAMPLES * 1000 / SAMPLE_RATE) as u32;

/// How the microphone is being listened to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Push-to-talk; `held` is the key state this chunk.
    PushToTalk { held: bool },
    /// Always listening; speech opens an utterance by itself.
    OpenMic,
}

/// What one chunk of audio did to the endpointer.
#[derive(Debug, Clone, PartialEq)]
pub enum EndpointEvent {
    /// An utterance began (key pressed, or speech heard on an open mic).
    Started,
    /// An utterance ended; 16 kHz mono samples, ready for Whisper.
    Utterance(Vec<f32>),
    /// A push-to-talk press ended with nothing said.
    NoSpeech,
}

// ── Energy gate ────────────────────────────────────────────────────────────

/// Speech must be this many dB above the noise floor.
const SPEECH_OVER_FLOOR_DB: f32 = 9.0;
/// And never quieter than this, however quiet the room.
const SPEECH_MIN_DB: f32 = -50.0;
/// Chunks of history for the noise floor (about 3 s).
const FLOOR_WINDOW: usize = 94;

/// Marks chunks as speech when they are loud against the recent noise floor.
///
/// The floor is the 10th-percentile chunk energy of the last ~3 s, so it
/// follows a fan or crowd noise up and down while speech, which has pauses,
/// stays above it.
#[derive(Debug, Clone, Default)]
pub struct EnergyGate {
    history: VecDeque<f32>,
}

impl EnergyGate {
    /// Energy of a chunk in dBFS.
    pub fn chunk_db(chunk: &[f32]) -> f32 {
        let mean_sq = chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len().max(1) as f32;
        10.0 * (mean_sq + 1e-12).log10()
    }

    /// The current noise floor in dBFS.
    pub fn floor_db(&self) -> f32 {
        if self.history.is_empty() {
            return SPEECH_MIN_DB - SPEECH_OVER_FLOOR_DB;
        }
        let mut sorted: Vec<f32> = self.history.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        sorted[sorted.len() / 10]
    }

    /// Classify one chunk and learn from it.
    pub fn is_speech(&mut self, chunk: &[f32]) -> bool {
        let db = Self::chunk_db(chunk);
        let speech = db >= SPEECH_MIN_DB && db >= self.floor_db() + SPEECH_OVER_FLOOR_DB;
        if self.history.len() == FLOOR_WINDOW {
            self.history.pop_front();
        }
        self.history.push_back(db);
        speech
    }
}

// ── Open-mic state machine ────────────────────────────────────────────────

#[derive(Debug, PartialEq, Eq)]
enum VadState {
    Idle,
    Speaking,
    Trailing,
}

/// Chunks of audio kept from before speech onset, so a soft first consonant
/// ("hold", "fall back") is not clipped (about 200 ms).
const PRE_ROLL_CHUNKS: usize = 6;
/// Silent chunks kept after the last speech chunk (about 160 ms).
const TAIL_KEEP_CHUNKS: usize = 5;

/// Open-mic speech detection: Idle -> Speaking -> Trailing -> (emit) -> Idle.
///
/// Feed it a speech probability per chunk (the energy gate gives 0 or 1).
pub struct VadStateMachine {
    state: VadState,
    accumulator: Vec<f32>,
    pre_speech: VecDeque<Vec<f32>>,
    silence_chunks: u32,
    /// Chunks at or over the onset threshold in the open utterance.
    speech_chunks: usize,
    onset_threshold: f32,
    offset_threshold: f32,
    silence_chunk_limit: u32,
    /// Utterances with fewer speech chunks are clicks and bumps (~160 ms).
    min_speech_chunks: usize,
    /// Longer utterances are cut and sent as they are.
    max_samples: usize,
}

impl VadStateMachine {
    pub fn new(onset_threshold: f32, offset_threshold: f32, silence_duration_ms: u32) -> Self {
        Self {
            state: VadState::Idle,
            accumulator: Vec::with_capacity(SAMPLE_RATE * 3),
            pre_speech: VecDeque::with_capacity(PRE_ROLL_CHUNKS),
            silence_chunks: 0,
            speech_chunks: 0,
            onset_threshold,
            offset_threshold,
            silence_chunk_limit: silence_duration_ms.div_ceil(CHUNK_MS),
            min_speech_chunks: 5,
            max_samples: SAMPLE_RATE * 6,
        }
    }

    /// True while an utterance is open.
    pub fn is_open(&self) -> bool {
        self.state != VadState::Idle
    }

    /// Feed one chunk. Returns the utterance when one completes.
    pub fn feed(&mut self, prob: f32, chunk: &[f32]) -> Option<Vec<f32>> {
        match self.state {
            VadState::Idle => {
                if prob >= self.onset_threshold {
                    self.accumulator.clear();
                    for pre in self.pre_speech.drain(..) {
                        self.accumulator.extend_from_slice(&pre);
                    }
                    self.accumulator.extend_from_slice(chunk);
                    self.speech_chunks = 1;
                    self.state = VadState::Speaking;
                } else {
                    if self.pre_speech.len() == PRE_ROLL_CHUNKS {
                        self.pre_speech.pop_front();
                    }
                    self.pre_speech.push_back(chunk.to_vec());
                }
                None
            }
            VadState::Speaking | VadState::Trailing => {
                self.accumulator.extend_from_slice(chunk);
                if self.accumulator.len() >= self.max_samples {
                    log::info!("Voice: max utterance length reached");
                    return self.emit();
                }
                if prob >= self.onset_threshold {
                    self.silence_chunks = 0;
                    self.speech_chunks += 1;
                    self.state = VadState::Speaking;
                    return None;
                }
                if self.state == VadState::Speaking && prob >= self.offset_threshold {
                    return None;
                }
                self.state = VadState::Trailing;
                self.silence_chunks += 1;
                if self.silence_chunks < self.silence_chunk_limit {
                    return None;
                }
                let trim = self.silence_chunks.saturating_sub(TAIL_KEEP_CHUNKS as u32) as usize
                    * CHUNK_SAMPLES;
                let keep = self.accumulator.len().saturating_sub(trim);
                self.accumulator.truncate(keep);
                self.emit()
            }
        }
    }

    fn emit(&mut self) -> Option<Vec<f32>> {
        let audio = std::mem::take(&mut self.accumulator);
        let enough = self.speech_chunks >= self.min_speech_chunks;
        self.reset();
        enough.then_some(audio)
    }

    /// Drop any open utterance.
    pub fn reset(&mut self) {
        self.accumulator.clear();
        self.pre_speech.clear();
        self.silence_chunks = 0;
        self.speech_chunks = 0;
        self.state = VadState::Idle;
    }
}

// ── Endpointer ────────────────────────────────────────────────────────────

/// Chunks recorded after a push-to-talk key comes up: people let go a beat
/// early (about 250 ms).
const PTT_TAIL_CHUNKS: usize = 8;
/// Longest push-to-talk utterance sent to Whisper (10 s).
const PTT_MAX_CHUNKS: usize = SAMPLE_RATE * 10 / CHUNK_SAMPLES;
/// Speech chunks needed for a push-to-talk utterance to count (about 130 ms).
const PTT_MIN_SPEECH_CHUNKS: usize = 4;
/// Margin kept around the speech when trimming a push-to-talk utterance.
const PTT_MARGIN_CHUNKS: usize = 6;

struct PttCapture {
    chunks: Vec<(Vec<f32>, bool)>,
    /// Chunks still to record after release; `None` while the key is held.
    tail_left: Option<usize>,
}

/// Turns 512-sample chunks into utterances. See the module docs.
pub struct Endpointer {
    gate: EnergyGate,
    open_mic: VadStateMachine,
    recent: VecDeque<(Vec<f32>, bool)>,
    ptt: Option<PttCapture>,
}

impl Endpointer {
    /// `silence_duration_ms`: how long a pause ends an open-mic utterance.
    pub fn new(silence_duration_ms: u32) -> Self {
        Self {
            gate: EnergyGate::default(),
            open_mic: VadStateMachine::new(0.5, 0.3, silence_duration_ms),
            recent: VecDeque::with_capacity(PRE_ROLL_CHUNKS),
            ptt: None,
        }
    }

    /// Feed one chunk under the current gate.
    pub fn feed(&mut self, chunk: &[f32], gate: Gate) -> Option<EndpointEvent> {
        let speech = self.gate.is_speech(chunk);
        match gate {
            Gate::OpenMic => {
                self.ptt = None;
                let was_open = self.open_mic.is_open();
                let prob = if speech { 1.0 } else { 0.0 };
                if let Some(audio) = self.open_mic.feed(prob, chunk) {
                    return Some(EndpointEvent::Utterance(audio));
                }
                (!was_open && self.open_mic.is_open()).then_some(EndpointEvent::Started)
            }
            Gate::PushToTalk { held } => {
                self.open_mic.reset();
                self.feed_ptt(chunk, speech, held)
            }
        }
    }

    fn feed_ptt(&mut self, chunk: &[f32], speech: bool, held: bool) -> Option<EndpointEvent> {
        let Some(capture) = &mut self.ptt else {
            if held {
                let mut chunks: Vec<(Vec<f32>, bool)> = self.recent.drain(..).collect();
                chunks.push((chunk.to_vec(), speech));
                self.ptt = Some(PttCapture {
                    chunks,
                    tail_left: None,
                });
                return Some(EndpointEvent::Started);
            }
            if self.recent.len() == PRE_ROLL_CHUNKS {
                self.recent.pop_front();
            }
            self.recent.push_back((chunk.to_vec(), speech));
            return None;
        };

        capture.chunks.push((chunk.to_vec(), speech));
        if held && capture.tail_left.is_none() && capture.chunks.len() < PTT_MAX_CHUNKS {
            return None;
        }
        // Released (or a second press during the tail): count down the tail.
        let left = capture.tail_left.get_or_insert(PTT_TAIL_CHUNKS);
        *left = left.saturating_sub(1);
        if *left > 0 && capture.chunks.len() < PTT_MAX_CHUNKS {
            return None;
        }
        let capture = self.ptt.take()?;
        Some(finish_ptt(capture.chunks))
    }
}

/// Trim a push-to-talk recording to its speech, with a margin.
fn finish_ptt(chunks: Vec<(Vec<f32>, bool)>) -> EndpointEvent {
    let speech: Vec<usize> = chunks
        .iter()
        .enumerate()
        .filter(|(_, (_, s))| *s)
        .map(|(i, _)| i)
        .collect();
    if speech.len() < PTT_MIN_SPEECH_CHUNKS {
        return EndpointEvent::NoSpeech;
    }
    let first = speech[0].saturating_sub(PTT_MARGIN_CHUNKS);
    let last = (speech[speech.len() - 1] + PTT_MARGIN_CHUNKS).min(chunks.len() - 1);
    EndpointEvent::Utterance(
        chunks[first..=last]
            .iter()
            .flat_map(|(c, _)| c.iter().copied())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chunk of a 440 Hz tone at `db` dBFS RMS.
    fn tone(db: f32) -> Vec<f32> {
        let amp = 10f32.powf(db / 20.0) * std::f32::consts::SQRT_2;
        (0..CHUNK_SAMPLES)
            .map(|i| amp * (i as f32 * 440.0 * std::f32::consts::TAU / SAMPLE_RATE as f32).sin())
            .collect()
    }

    /// A chunk of white-ish noise at roughly `db` dBFS RMS.
    fn noise(db: f32, seed: &mut u32) -> Vec<f32> {
        let amp = 10f32.powf(db / 20.0) * 3f32.sqrt();
        (0..CHUNK_SAMPLES)
            .map(|_| {
                *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                amp * ((*seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0)
            })
            .collect()
    }

    fn silence() -> Vec<f32> {
        vec![0.0; CHUNK_SAMPLES]
    }

    #[test]
    fn gate_hears_speech_over_silence_not_silence() {
        let mut gate = EnergyGate::default();
        for _ in 0..20 {
            assert!(!gate.is_speech(&silence()));
        }
        assert!(gate.is_speech(&tone(-20.0)));
        assert!(!gate.is_speech(&tone(-70.0)), "too quiet to be speech");
    }

    #[test]
    fn gate_follows_a_steady_noise_floor() {
        let mut gate = EnergyGate::default();
        let mut seed = 7;
        let mut false_alarms = 0;
        for i in 0..60 {
            if gate.is_speech(&noise(-32.0, &mut seed)) && i >= 3 {
                false_alarms += 1;
            }
        }
        assert_eq!(false_alarms, 0, "steady noise is not speech");
        assert!(gate.is_speech(&tone(-15.0)), "speech 17 dB over the noise");
        assert!(
            !gate.is_speech(&tone(-30.0)),
            "2 dB over the noise is not speech"
        );
    }

    #[test]
    fn open_mic_emits_one_utterance_per_phrase() {
        let mut ep = Endpointer::new(500);
        let mut events = Vec::new();
        let mut feed = |chunk: Vec<f32>, ep: &mut Endpointer| {
            if let Some(e) = ep.feed(&chunk, Gate::OpenMic) {
                events.push(e);
            }
        };
        for _ in 0..20 {
            feed(silence(), &mut ep);
        }
        for _ in 0..25 {
            feed(tone(-20.0), &mut ep);
        }
        for _ in 0..30 {
            feed(silence(), &mut ep);
        }
        assert!(matches!(events[0], EndpointEvent::Started));
        let EndpointEvent::Utterance(audio) = &events[1] else {
            panic!("expected an utterance, got {events:?}");
        };
        // 25 speech chunks + up to 6 pre-roll + 5 tail chunks.
        assert!(audio.len() >= 25 * CHUNK_SAMPLES && audio.len() <= 36 * CHUNK_SAMPLES);
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn open_mic_drops_blips() {
        let mut ep = Endpointer::new(500);
        let mut utterances = 0;
        for chunk in std::iter::repeat_n(silence(), 20)
            .chain(std::iter::repeat_n(tone(-20.0), 3))
            .chain(std::iter::repeat_n(silence(), 30))
        {
            if let Some(EndpointEvent::Utterance(_)) = ep.feed(&chunk, Gate::OpenMic) {
                utterances += 1;
            }
        }
        assert_eq!(utterances, 0, "a 100 ms click is not a command");
    }

    #[test]
    fn push_to_talk_sends_the_press_trimmed_to_speech() {
        let mut ep = Endpointer::new(500);
        let mut events = Vec::new();
        let script = std::iter::repeat_n((silence(), false), 20)
            .chain(std::iter::repeat_n((silence(), true), 30))
            .chain(std::iter::repeat_n((tone(-20.0), true), 20))
            .chain(std::iter::repeat_n((silence(), true), 30))
            .chain(std::iter::repeat_n((silence(), false), 20));
        for (chunk, held) in script {
            if let Some(e) = ep.feed(&chunk, Gate::PushToTalk { held }) {
                events.push(e);
            }
        }
        assert_eq!(events[0], EndpointEvent::Started);
        let EndpointEvent::Utterance(audio) = &events[1] else {
            panic!("expected an utterance, got {events:?}");
        };
        assert_eq!(audio.len(), (20 + 2 * PTT_MARGIN_CHUNKS) * CHUNK_SAMPLES);
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn push_to_talk_with_nothing_said_reports_no_speech() {
        let mut ep = Endpointer::new(500);
        let mut events = Vec::new();
        let script = std::iter::repeat_n(false, 10)
            .chain(std::iter::repeat_n(true, 30))
            .chain(std::iter::repeat_n(false, 20));
        for held in script {
            if let Some(e) = ep.feed(&silence(), Gate::PushToTalk { held }) {
                events.push(e);
            }
        }
        assert_eq!(
            events,
            vec![EndpointEvent::Started, EndpointEvent::NoSpeech]
        );
    }

    #[test]
    fn push_to_talk_keeps_speech_said_just_before_the_press() {
        let mut ep = Endpointer::new(500);
        let mut last = None;
        let script = std::iter::repeat_n((silence(), false), 10)
            .chain(std::iter::repeat_n((tone(-20.0), false), 4))
            .chain(std::iter::repeat_n((tone(-20.0), true), 10))
            .chain(std::iter::repeat_n((silence(), false), 20));
        for (chunk, held) in script {
            if let Some(e) = ep.feed(&chunk, Gate::PushToTalk { held }) {
                last = Some(e);
            }
        }
        let Some(EndpointEvent::Utterance(audio)) = last else {
            panic!("expected an utterance");
        };
        let speech_samples = audio
            .chunks(CHUNK_SAMPLES)
            .filter(|c| EnergyGate::chunk_db(c) > -30.0)
            .count();
        assert_eq!(speech_samples, 14, "pre-roll keeps the 4 early chunks");
    }

    #[test]
    fn state_machine_silence_limit_matches_duration() {
        let sm = VadStateMachine::new(0.5, 0.3, 500);
        assert_eq!(sm.silence_chunk_limit, 16);
    }
}
