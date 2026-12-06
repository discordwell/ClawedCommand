//! Per-scene glue: the Whisper prompt for the active scene, and the
//! voice-only mission fallback.

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::components::{Building, Faction, Owner, UnitKind};
use cc_core::mutator::MissionMutator;
use cc_sim::ai::fsm::faction_map;
use cc_sim::campaign::mutator_state::ControlRestrictions;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use crate::grammar::{VoiceGrammars, VoiceScene};
use crate::intent::{UNIT_NAMES, infer_faction_from_hq, unit_name_matches, unit_word};
use crate::pipeline::VoicePipeline;
use crate::status::VoiceStatus;

/// The units a faction can train, worker first.
pub fn faction_roster(faction: Faction) -> Vec<UnitKind> {
    let fmap = faction_map(faction);
    let mut roster = vec![fmap.worker];
    for building in [fmap.hq, fmap.barracks, fmap.tech, fmap.research] {
        for kind in building_stats(building).can_produce {
            if !roster.contains(kind) {
                roster.push(*kind);
            }
        }
    }
    roster
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// Verbs and phrases the RTS parser knows, for the Whisper prompt.
const RTS_ORDERS: &str = "attack, retreat, fall back, pull back, hold, stop, charge, move, \
     scout, patrol, siege, gather, build, train, research, select, set group, zoomies";

/// Whisper prompt for an RTS mission: the vocabulary as lists (the faction's
/// unit names, the orders, directions, group numbers). On the 48-clip TTS
/// set it took tiny.en from 27 to 41 correct commands (VOICE.md).
pub fn rts_prompt(faction: Faction) -> String {
    let names: Vec<String> = faction_roster(faction)
        .iter()
        .filter(|k| UNIT_NAMES.iter().any(|(_, n)| unit_name_matches(*n, **k)))
        .map(|k| capitalize(unit_word(*k)))
        .collect();
    format!(
        "Units: {}. Orders: {RTS_ORDERS}. Build a {}. North, south, east, west. Group one, two, three.",
        names.join(", "),
        faction_map(faction).barracks.display_name().to_lowercase(),
    )
}

/// Whisper prompt for a grammar scene: its words, as a list.
pub fn grammar_prompt(words: &[String]) -> String {
    if words.is_empty() {
        return String::new();
    }
    let mut prompt = words.join(", ");
    prompt.push('.');
    prompt
}

/// Keep the pipeline's Whisper prompt on the active scene's vocabulary.
pub fn sync_voice_prompt(
    scene: Res<VoiceScene>,
    grammars: Res<VoiceGrammars>,
    pipeline: Option<Res<VoicePipeline>>,
    buildings: Query<(&Owner, &Building)>,
    mut last: Local<Option<String>>,
) {
    let Some(pipeline) = pipeline else { return };
    let prompt = match *scene {
        VoiceScene::Off => String::new(),
        VoiceScene::Rts => {
            let faction = buildings
                .iter()
                .find(|(owner, b)| owner.player_id == 0 && b.kind.is_hq())
                .map_or(Faction::CatGpt, |(_, b)| infer_faction_from_hq(b.kind));
            rts_prompt(faction)
        }
        other => grammars
            .get(other)
            .map_or(String::new(), |g| grammar_prompt(&g.vocabulary())),
    };
    if last.as_ref() != Some(&prompt) {
        log::debug!("Voice prompt for {:?}: {prompt}", *scene);
        if let Ok(mut slot) = pipeline.control.prompt.lock() {
            slot.clone_from(&prompt);
        }
        *last = Some(prompt);
    }
}

/// A running mission that wants voice-only control (act3_m12).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct VoiceOnlyMission {
    /// The mission has `VoiceOnlyControl`.
    pub active: bool,
    /// Voice is unavailable, so mouse and keyboard were turned back on.
    pub fallback: bool,
}

/// In a voice-only mission with voice unavailable, give mouse and keyboard
/// back so the player is never left with no control at all.
pub fn voice_only_fallback(
    campaign: Option<Res<CampaignState>>,
    status: Res<VoiceStatus>,
    restrictions: Option<ResMut<ControlRestrictions>>,
    mut mission: ResMut<VoiceOnlyMission>,
) {
    let active = campaign.is_some_and(|c| {
        c.phase == CampaignPhase::InMission
            && c.current_mission.as_ref().is_some_and(|m| {
                m.mutators
                    .iter()
                    .any(|mt| matches!(mt, MissionMutator::VoiceOnlyControl { .. }))
            })
    });
    let fallback = active && status.is_unavailable();
    if fallback
        && let Some(mut restrictions) = restrictions
        && !restrictions.mouse_keyboard_enabled
    {
        log::warn!("Voice-only mission without voice: mouse and keyboard stay on");
        restrictions.mouse_keyboard_enabled = true;
    }
    let next = VoiceOnlyMission { active, fallback };
    if *mission != next {
        *mission = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catgpt_prompt_names_its_units_and_barracks() {
        let prompt = rts_prompt(Faction::CatGpt);
        for word in [
            "Pawdler",
            "Hisser",
            "Chonk",
            "Catnapper",
            "cat tree",
            "fall back",
            "Group one",
        ] {
            assert!(prompt.contains(word), "{word} missing from {prompt}");
        }
    }

    #[test]
    fn every_faction_roster_starts_with_its_worker() {
        for faction in [
            Faction::CatGpt,
            Faction::TheClawed,
            Faction::SeekersOfTheDeep,
            Faction::TheMurder,
            Faction::Llama,
            Faction::Croak,
        ] {
            let roster = faction_roster(faction);
            assert!(roster[0].is_worker(), "{faction:?}: {roster:?}");
            assert!(roster.len() > 3, "{faction:?}: {roster:?}");
        }
    }

    #[test]
    fn grammar_prompt_lists_words() {
        assert_eq!(
            grammar_prompt(&["scan".into(), "deploy".into()]),
            "scan, deploy."
        );
        assert_eq!(grammar_prompt(&[]), "");
    }
}
