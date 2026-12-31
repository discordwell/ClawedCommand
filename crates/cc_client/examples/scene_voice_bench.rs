//! Voice accuracy bench for the explore-scene and Strait grammars.
//!
//! Plays each clip through the game's endpointer (open mic) and Whisper,
//! prompted with the scene's vocabulary as the game prompts it, matches the
//! words with the scene's grammar, and checks the intent and slots against
//! `crates/cc_voice/bench/scene_commands.tsv`.
//!
//! ```sh
//! scripts/voice_scene_clips.sh /tmp/scene_clips
//! cargo run -p cc_client --example scene_voice_bench -- /tmp/scene_clips assets/voice/ggml-base.en.bin
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use cc_client::voice_scenes::{Listening, explore_grammar, strait_grammar};
use cc_core::explore::ExploreScene;
use cc_voice::audio::file_stream;
use cc_voice::endpoint::{CHUNK_SAMPLES, EndpointEvent, Endpointer, Gate};
use cc_voice::grammar::SceneGrammar;
use cc_voice::scene::grammar_prompt;
use cc_voice::transcriber::WhisperTranscriber;

const MANIFEST: &str = include_str!("../../cc_voice/bench/scene_commands.tsv");

fn grammar_for(scene: &str, office: &ExploreScene) -> SceneGrammar {
    match scene {
        "office" => explore_grammar(office, &Listening::Walk),
        "dialogue" => explore_grammar(office, &Listening::Dialogue),
        "choice" => explore_grammar(
            office,
            &Listening::Choice(vec![
                "The ones who earned it.".into(),
                "The ones with a sister in Daly City.".into(),
            ]),
        ),
        "strait" => strait_grammar(),
        other => panic!("unknown scene {other}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(clip_dir), Some(model)) = (args.first(), args.get(1)) else {
        eprintln!("usage: scene_voice_bench <clip_dir> <model.bin>");
        std::process::exit(2);
    };
    let office_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/campaign/scenes/dream_office.ron");
    let office: ExploreScene =
        ron::from_str(&std::fs::read_to_string(office_path).expect("office scene")).expect("parse");
    let expected: BTreeMap<&str, (&str, &str)> = MANIFEST
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let mut cols = l.split('\t');
            let id = cols.next()?;
            let scene = cols.next()?;
            let _phrase = cols.next()?;
            Some((id, (scene, cols.next()?)))
        })
        .collect();

    let mut whisper = WhisperTranscriber::new(&PathBuf::from(model)).expect("load model");
    let _ = whisper.transcribe(&vec![0.0; 16_000], "");

    let mut clips: Vec<PathBuf> = std::fs::read_dir(clip_dir)
        .expect("clip dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .collect();
    clips.sort();

    let mut correct = 0;
    let mut total = 0;
    let mut by_scene: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut by_condition: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    println!("clip\tok\theard\tbecame\texpected");
    for clip in &clips {
        let name = clip.file_stem().unwrap().to_string_lossy().into_owned();
        let id = name.split('_').next().unwrap_or_default();
        let condition = name.rsplit('_').next().unwrap_or_default().to_string();
        let Some((scene, want)) = expected.get(id) else {
            continue;
        };
        let grammar = grammar_for(scene, &office);
        let prompt = grammar_prompt(&grammar.vocabulary());

        let stream = file_stream(std::slice::from_ref(clip)).expect("read clip");
        let mut endpointer = Endpointer::new(500);
        let mut heard = Vec::new();
        for chunk in stream
            .chunks_exact(CHUNK_SAMPLES)
            .chain(std::iter::repeat_n(&[0.0f32; CHUNK_SAMPLES][..], 32))
        {
            if let Some(EndpointEvent::Utterance(audio)) = endpointer.feed(chunk, Gate::OpenMic) {
                heard.push(whisper.transcribe(&audio, &prompt).unwrap_or_default());
            }
        }
        let text = heard.join(" ");
        let became = grammar.match_text(&text).map(|m| {
            std::iter::once(m.intent)
                .chain(m.slots.into_iter().map(|(k, v)| format!("{k}={v}")))
                .collect::<Vec<_>>()
                .join(" ")
        });
        let ok = became.as_deref().unwrap_or("(nothing)") == *want;
        total += 1;
        correct += u32::from(ok);
        for (map, key) in [(&mut by_scene, scene.to_string()), (&mut by_condition, condition)] {
            let e = map.entry(key).or_default();
            e.0 += u32::from(ok);
            e.1 += 1;
        }
        let hint = if ok { String::new() } else { grammar.suggest(&text).map_or(String::new(), |s| format!(" (try {s:?})")) };
        println!(
            "{name}\t{}\t{text}\t{}{hint}\t{want}",
            if ok { "yes" } else { "NO" },
            became.as_deref().unwrap_or("(nothing)"),
        );
    }
    println!();
    println!("model {model} gpu={}", whisper.uses_gpu());
    println!("correct {correct}/{total}");
    for (scene, (ok, n)) in &by_scene {
        println!("  {scene}: {ok}/{n}");
    }
    for (condition, (ok, n)) in &by_condition {
        println!("  {condition}: {ok}/{n}");
    }
}
