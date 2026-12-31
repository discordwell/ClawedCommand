use std::collections::HashSet;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use cc_sim::campaign::state::{CampaignPhase, CampaignState, MissionResult, PersistentCampaignState};

use super::campaign_menu::AvailableMissions;

/// Serializable campaign save data.
#[derive(Serialize, Deserialize, Default)]
pub struct CampaignSaveData {
    pub version: u32,
    pub completed_missions: HashSet<String>,
    /// The mission CONTINUE starts: the one in progress, or the next one after
    /// a victory. `None` = open the world map.
    pub current_mission_id: Option<String>,
    pub persistent: PersistentCampaignState,
}

const SAVE_VERSION: u32 = 2;

/// Where the save lives: a file natively, the browser's local storage on the
/// web.
#[cfg(not(target_arch = "wasm32"))]
mod store {
    use std::path::PathBuf;

    /// `$CC_SAVE_DIR` if set (scenario isolation), else `~/.clawed_command`.
    fn save_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("CC_SAVE_DIR").filter(|d| !d.is_empty()) {
            return Some(PathBuf::from(dir));
        }
        std::env::var("HOME")
            .ok()
            .map(|home| PathBuf::from(home).join(".clawed_command"))
    }

    fn path_of(name: &str) -> Option<PathBuf> {
        save_dir().map(|dir| dir.join(format!("{name}.ron")))
    }

    pub fn exists(name: &str) -> bool {
        path_of(name).is_some_and(|p| p.exists())
    }

    pub fn read(name: &str) -> Result<String, String> {
        let path = path_of(name).ok_or("Could not determine save path")?;
        std::fs::read_to_string(&path).map_err(|e| format!("Failed to read save: {e}"))
    }

    /// Write then rename, so a crash mid-write never leaves half a save.
    pub fn write(name: &str, text: &str) -> Result<(), String> {
        let path = path_of(name).ok_or("Could not determine save path")?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create save dir: {e}"))?;
        }
        let tmp = path.with_extension("ron.tmp");
        std::fs::write(&tmp, text).map_err(|e| format!("Failed to write save: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("Failed to move save into place: {e}"))
    }
}

#[cfg(target_arch = "wasm32")]
mod store {
    fn key(name: &str) -> String {
        format!("cc_{name}")
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn exists(name: &str) -> bool {
        read(name).is_ok()
    }

    pub fn read(name: &str) -> Result<String, String> {
        storage()
            .and_then(|s| s.get_item(&key(name)).ok()?)
            .ok_or_else(|| "no save in this browser".into())
    }

    pub fn write(name: &str, text: &str) -> Result<(), String> {
        storage()
            .and_then(|s| s.set_item(&key(name), text).ok())
            .ok_or_else(|| "this browser keeps no saves".into())
    }
}

const SAVE: &str = "campaign_save";

/// Returns true if there is a save.
pub fn save_exists() -> bool {
    store::exists(SAVE)
}

/// A setting of this player on this machine, kept beside the save.
pub fn read_setting(name: &str) -> Option<String> {
    store::read(name).ok()
}

pub fn write_setting(name: &str, text: &str) -> Result<(), String> {
    store::write(name, text)
}

/// The mission CONTINUE should start for this campaign state.
pub fn resume_mission_id(state: &CampaignState) -> Option<String> {
    let current = state.current_mission.as_ref()?;
    if state.phase == CampaignPhase::Debriefing
        && state.last_mission_result == Some(MissionResult::Victory)
    {
        return state.route_after_end();
    }
    Some(current.id.clone())
}

/// Save campaign state to disk.
pub fn save_campaign(state: &CampaignState) -> Result<(), String> {
    let data = CampaignSaveData {
        version: SAVE_VERSION,
        completed_missions: state.completed_missions.clone(),
        current_mission_id: resume_mission_id(state),
        persistent: state.persistent.clone(),
    };
    let ron_str = ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default())
        .map_err(|e| format!("Failed to serialize save: {e}"))?;
    store::write(SAVE, &ron_str)?;
    info!("Campaign saved");
    Ok(())
}

/// Load campaign state from disk.
pub fn load_campaign() -> Result<CampaignSaveData, String> {
    let data: CampaignSaveData =
        ron::from_str(&store::read(SAVE)?).map_err(|e| format!("Failed to parse save: {e}"))?;
    Ok(data)
}

/// What the save system saw last frame.
#[derive(Resource, Default)]
pub struct SaveWatch {
    generation: u64,
    phase: Option<CampaignPhase>,
    revision: u64,
}

/// The moments worth saving, given what changed since last frame.
pub fn save_due(
    watch: &SaveWatch,
    generation: u64,
    phase: CampaignPhase,
    revision: u64,
) -> bool {
    let started = generation != watch.generation;
    let ended = phase == CampaignPhase::Debriefing && watch.phase != Some(phase);
    let persistent_changed = revision != watch.revision;
    started || ended || persistent_changed
}

/// System: save on mission start, on mission end (victory or failure), and
/// whenever a persistent flag or counter changes. Only campaign missions save;
/// demos and skirmishes do not.
pub fn auto_save_campaign(
    mut campaign: ResMut<CampaignState>,
    available: Res<AvailableMissions>,
    clock: Res<cc_sim::resources::SimClock>,
    mut watch: ResMut<SaveWatch>,
) {
    let generation = campaign.mission_generation;
    let phase = campaign.phase;
    let revision = campaign.persistent.revision;
    if watch.phase != Some(phase) {
        info!(
            "Campaign phase {:?} -> {:?} at tick {}",
            watch.phase, phase, clock.tick
        );
    }
    let due = save_due(&watch, generation, phase, revision);
    let ended = phase == CampaignPhase::Debriefing && watch.phase != Some(phase);
    *watch = SaveWatch {
        generation,
        phase: Some(phase),
        revision,
    };
    if !due {
        return;
    }
    let Some(id) = campaign.current_mission.as_ref().map(|m| m.id.clone()) else {
        return;
    };
    if !available.missions.iter().any(|m| m.id == id) {
        return;
    }
    if ended {
        // Book completion/failure before saving, even if the mission ended by
        // setting the result directly.
        campaign.record_mission_end();
        watch.revision = campaign.persistent.revision;
    }
    if let Err(e) = save_campaign(&campaign) {
        warn!("Auto-save failed: {e}");
    }
}

/// Startup system: load save if it exists and populate CampaignState.
pub fn load_campaign_save(mut campaign: ResMut<CampaignState>, mut watch: ResMut<SaveWatch>) {
    if !save_exists() {
        return;
    }
    match load_campaign() {
        Ok(data) => {
            campaign.completed_missions = data.completed_missions;
            campaign.persistent = data.persistent;
            watch.revision = campaign.persistent.revision;
            info!(
                "Campaign save loaded ({} missions completed)",
                campaign.completed_missions.len()
            );
        }
        Err(e) => {
            warn!("Failed to load campaign save: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_data_round_trip() {
        let mut data = CampaignSaveData {
            version: SAVE_VERSION,
            ..Default::default()
        };
        data.completed_missions.insert("prologue".into());
        data.current_mission_id = Some("act1_m1".into());
        data.persistent.murder_alliance = true;
        data.persistent.add_to_counter("dream_strait.failures", 2);

        let ron_str = ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()).unwrap();
        let parsed: CampaignSaveData = ron::from_str(&ron_str).unwrap();

        assert_eq!(parsed.version, SAVE_VERSION);
        assert!(parsed.completed_missions.contains("prologue"));
        assert_eq!(parsed.current_mission_id.as_deref(), Some("act1_m1"));
        assert!(parsed.persistent.murder_alliance);
        assert_eq!(parsed.persistent.counter("dream_strait.failures"), 2);
    }

    #[test]
    fn version_one_saves_still_load() {
        let v1 = r#"(version: 1, completed_missions: ["prologue"], current_mission_id: None,
            persistent: (act3_choice: None, gemineye_fabrication_rate: 0, patches_status: Free,
            murder_alliance: false, flicker_subplot_progress: 0, ponderer_fragment_found: false,
            ending_d_eligible: false, flags: ["helped_rex"]))"#;
        let parsed: CampaignSaveData = ron::from_str(v1).unwrap();
        assert!(parsed.persistent.has_flag("helped_rex"));
    }

    #[test]
    fn saves_on_start_end_and_persistent_change_only() {
        let watch = SaveWatch {
            generation: 3,
            phase: Some(CampaignPhase::InMission),
            revision: 7,
        };
        assert!(!save_due(&watch, 3, CampaignPhase::InMission, 7));
        assert!(save_due(&watch, 4, CampaignPhase::Briefing, 7), "mission start");
        assert!(save_due(&watch, 3, CampaignPhase::Debriefing, 7), "mission end");
        assert!(save_due(&watch, 3, CampaignPhase::InMission, 8), "flag or counter");
    }
}
