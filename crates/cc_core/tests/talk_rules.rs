//! What is said never gets in the way of play (`MissionDefinition::talk_in_the_way`).

use std::path::Path;

use cc_core::mission::MissionDefinition;

/// Regression: talks stopped the fight, moved the view and covered the ground,
/// for a quarter of the time a mission took.
#[test]
fn no_mission_talks_into_the_play() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign");
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(dir).expect("campaign dir").flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "ron") {
            let text = std::fs::read_to_string(&path).expect("readable");
            let mission: MissionDefinition = ron::from_str(&text).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            // One walks through a scene and talks to people there.
            let scene = path.parent().unwrap().join("scenes").join(path.file_name().unwrap()).exists();
            if !scene {
                wrong.extend(mission.talk_in_the_way().into_iter().map(|e| format!("{}: {e}", mission.id)));
            }
        }
    }
    assert!(wrong.is_empty(), "{} in all\n{}", wrong.len(), wrong.join("\n"));
}
