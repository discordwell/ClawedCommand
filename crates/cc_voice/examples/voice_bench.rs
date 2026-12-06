//! Voice accuracy and latency bench.
//!
//! Plays each clip through the same endpointer (open mic) and Whisper code the
//! game uses, parses every utterance as a catGPT player's command, and checks
//! the commands against `bench/commands.tsv`.
//!
//! ```sh
//! scripts/voice_clips.sh /tmp/clips
//! cargo run -p cc_voice --example voice_bench -- /tmp/clips assets/voice/ggml-base.en.bin
//! cargo run -p cc_voice --example voice_bench -- /tmp/clips assets/voice/ggml-tiny.en.bin --no-prompt
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use cc_core::components::Faction;
use cc_voice::audio::file_stream;
use cc_voice::endpoint::{CHUNK_SAMPLES, EndpointEvent, Endpointer, Gate};
use cc_voice::intent::parse_voice_text;
use cc_voice::scene::rts_prompt;
use cc_voice::transcriber::WhisperTranscriber;

const MANIFEST: &str = include_str!("../bench/commands.tsv");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(clip_dir), Some(model)) = (args.first(), args.get(1)) else {
        eprintln!(
            "usage: voice_bench <clip_dir> <model.bin> [--no-prompt] [--beam N] [--prompt TEXT]"
        );
        std::process::exit(2);
    };
    let no_prompt = args.iter().any(|a| a == "--no-prompt");
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let beam: Option<i32> = flag("--beam").and_then(|b| b.parse().ok());
    let expected: BTreeMap<&str, (&str, &str)> = MANIFEST
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let mut cols = l.split('\t');
            Some((cols.next()?, (cols.next()?, cols.next()?)))
        })
        .collect();

    let load = Instant::now();
    let mut whisper = WhisperTranscriber::new(&PathBuf::from(model)).expect("load model");
    let load_ms = load.elapsed().as_millis();
    whisper.set_beam_size(beam);
    let prompt = match (no_prompt, flag("--prompt")) {
        (true, _) => String::new(),
        (false, Some(text)) => text,
        (false, None) => rts_prompt(Faction::CatGpt),
    };
    // The first run compiles GPU kernels; keep it out of the latency numbers.
    let _ = whisper.transcribe(&vec![0.0; 16_000], &prompt);

    let mut clips: Vec<PathBuf> = std::fs::read_dir(clip_dir)
        .expect("clip dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .collect();
    clips.sort();

    let mut correct = 0;
    let mut by_condition: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut latencies = Vec::new();
    println!("clip\tok\tms\theard\tbecame\texpected");
    for clip in &clips {
        let name = clip.file_stem().unwrap().to_string_lossy().into_owned();
        let id = name.split('_').next().unwrap_or_default();
        let condition = name.rsplit('_').next().unwrap_or_default().to_string();
        let Some((_, want)) = expected.get(id) else {
            continue;
        };

        let stream = file_stream(std::slice::from_ref(clip)).expect("read clip");
        let mut endpointer = Endpointer::new(500);
        let mut utterances = Vec::new();
        for chunk in stream
            .chunks_exact(CHUNK_SAMPLES)
            .chain(std::iter::repeat_n(&[0.0f32; CHUNK_SAMPLES][..], 32))
        {
            if let Some(EndpointEvent::Utterance(audio)) = endpointer.feed(chunk, Gate::OpenMic) {
                utterances.push(audio);
            }
        }

        let mut heard = Vec::new();
        let mut became = Vec::new();
        let mut ms_total = 0;
        for audio in &utterances {
            let start = Instant::now();
            let text = whisper.transcribe(audio, &prompt).unwrap_or_default();
            let ms = start.elapsed().as_millis() as u32;
            latencies.push(ms);
            ms_total += ms;
            if let Some(cmd) = parse_voice_text(&text).describe() {
                became.push(cmd);
            }
            heard.push(text);
        }
        let ok = became.len() == 1 && became[0] == *want;
        correct += u32::from(ok);
        let entry = by_condition.entry(condition).or_default();
        entry.0 += u32::from(ok);
        entry.1 += 1;
        println!(
            "{name}\t{}\t{ms_total}\t{}\t{}\t{want}",
            if ok { "yes" } else { "NO" },
            heard.join(" | "),
            if became.is_empty() {
                "(nothing)".into()
            } else {
                became.join(" | ")
            },
        );
    }

    latencies.sort_unstable();
    let pct = |p: usize| {
        latencies
            .get(latencies.len() * p / 100)
            .copied()
            .unwrap_or(0)
    };
    println!();
    println!(
        "model {model} gpu={} load={load_ms}ms beam={beam:?} prompt={prompt:?}",
        whisper.uses_gpu()
    );
    println!("correct {correct}/{}", clips.len());
    for (condition, (ok, n)) in &by_condition {
        println!("  {condition}: {ok}/{n}");
    }
    println!(
        "transcribe ms: median {} p90 {} max {} (n={})",
        pct(50),
        pct(90),
        latencies.last().copied().unwrap_or(0),
        latencies.len()
    );
}
