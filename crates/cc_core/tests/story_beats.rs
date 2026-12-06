//! Story beats and canon rules that the campaign RONs must keep.
//! Canon lives in `story/canon_bible.md`.

use std::path::PathBuf;

use cc_core::mission::{MissionDefinition, TriggerAction, TriggerCondition};

fn campaign_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign")
}

fn load(file: &str) -> MissionDefinition {
    let path = campaign_dir().join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {file}: {e}"));
    ron::from_str(&text).unwrap_or_else(|e| panic!("parse {file}: {e}"))
}

/// The RTS chain: every campaign RON except the dream interlude and demos.
fn rts_missions() -> Vec<(String, MissionDefinition)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(campaign_dir()).expect("campaign dir") {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if name.ends_with(".ron") && !name.starts_with("dream_") && !name.starts_with("demo_") {
            let mission = load(&name);
            out.push((name, mission));
        }
    }
    assert!(out.len() >= 23, "expected the full RTS chain, found {}", out.len());
    out
}

/// Every piece of text a player reads in a mission.
fn player_text(mission: &MissionDefinition) -> Vec<String> {
    let mut texts: Vec<String> = mission
        .dialogue
        .iter()
        .map(|l| format!("{}: {}", l.speaker, l.text))
        .collect();
    texts.push(format!("briefing: {}", mission.briefing_text));
    texts.push(format!("debrief: {}", mission.debrief_text));
    texts
}

/// The signature beat: the rack boots and all six AIs talk over each other
/// before Le Chat's faint "is this thing on" at dawn.
#[test]
fn prologue_opens_with_all_six_ais_booting() {
    let mission = load("prologue.ron");
    let opening: Vec<&cc_core::mission::DialogueLine> = mission
        .triggers
        .iter()
        .filter(|t| matches!(t.condition, TriggerCondition::AtTick(1)))
        .flat_map(|t| t.actions.iter())
        .filter_map(|a| match a {
            TriggerAction::ShowDialogue(indices) => Some(indices.iter()),
            _ => None,
        })
        .flatten()
        .map(|&i| &mission.dialogue[i])
        .collect();

    let first_contact = opening
        .iter()
        .position(|l| l.text.contains("is this thing on"))
        .expect("Le Chat's first contact line plays at the start");
    let boot_speakers: Vec<&str> = opening[..first_contact]
        .iter()
        .map(|l| l.speaker.as_str())
        .collect();
    for ai in ["Le Chat", "Claudeus Maximus", "Deepseek", "Gemineye", "Llhama", "Grok"] {
        assert!(
            boot_speakers.contains(&ai),
            "{ai} must speak in the boot cacophony before first contact; boot speakers: {boot_speakers:?}"
        );
    }
}

/// Characters don't count in sim ticks.
#[test]
fn rts_mission_text_has_no_tick_jargon() {
    let mut offenders = Vec::new();
    for (file, mission) in rts_missions() {
        for text in player_text(&mission) {
            let has_tick = text
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w.eq_ignore_ascii_case("tick") || w.eq_ignore_ascii_case("ticks"));
            if has_tick {
                offenders.push(format!("{file}: {text}"));
            }
        }
    }
    assert!(offenders.is_empty(), "engine jargon in player text:\n{}", offenders.join("\n"));
}

/// Canon: Kelpie is the fragment of Granite's husband, not his child.
#[test]
fn kelpie_is_never_the_researchers_child() {
    let mut offenders = Vec::new();
    for (file, mission) in rts_missions() {
        for text in player_text(&mission) {
            let lower = text.to_lowercase();
            if ["your father", "my father", "kelpie's father", "his child"]
                .iter()
                .any(|p| lower.contains(p))
            {
                offenders.push(format!("{file}: {text}"));
            }
        }
    }
    assert!(offenders.is_empty(), "father/child contradicts canon:\n{}", offenders.join("\n"));
}
