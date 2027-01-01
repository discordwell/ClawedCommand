//! Scenario files: which game to launch and the ordered steps that play it.
//!
//! ```ron
//! Scenario(
//!     args: ["--demo", "dream", "office"],
//!     fixed_dt: Some(0.0166667),
//!     timeout_secs: 300,
//!     steps: [
//!         WaitUntil(LoadingDone, 600),
//!         Click(UiText("BEGIN MISSION")),
//!         WaitUntil(Phase(InMission), 5),
//!         Key(KeyF),
//!         Shot("after_f"),
//!     ],
//! )
//! ```

use std::collections::HashSet;
use std::fmt;
use std::path::Path;

use bevy::prelude::*;
use bevy::reflect::{DynamicEnum, DynamicVariant, TypeInfo, Typed, VariantInfo};
use cc_core::hero::HeroId;
use serde::Deserialize;
use serde::de::{self, Deserializer, Visitor};

use super::conditions::Condition;

fn default_fixed_dt() -> Option<f32> {
    Some(1.0 / 60.0)
}

fn default_timeout_secs() -> f32 {
    300.0
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// Client arguments used in place of the process's own, e.g. `["--demo", "canyon", "1"]`.
    #[serde(default)]
    pub args: Vec<String>,
    /// Game seconds added per frame (`TimeUpdateStrategy::ManualDuration`), so runs do not
    /// depend on frame rate. `None` runs on real time. Defaults to 1/60.
    #[serde(default = "default_fixed_dt")]
    pub fixed_dt: Option<f32>,
    /// Wall-clock budget for the whole run, startup included.
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: f32,
    /// WAV files (paths from the workspace root) played into the voice pipeline in place of the
    /// microphone, in order, as `CC_VOICE_INPUT=file:...` would. Voice runs on wall time, so a
    /// scenario that uses them sets `fixed_dt: None`.
    #[serde(default)]
    pub voice_files: Vec<String>,
    /// Seconds between "voice ready" and the first voice file (`CC_VOICE_INPUT_DELAY`).
    #[serde(default)]
    pub voice_delay_secs: f32,
    pub steps: Vec<Step>,
}

/// One scenario step. Durations are game seconds unless noted.
#[derive(Debug, Clone, Deserialize)]
pub enum Step {
    /// Wait until the condition holds; fail if it does not within the game seconds given.
    WaitUntil(Condition, f32),
    /// Let this many frames pass.
    WaitFrames(u32),
    /// Let this many game seconds pass.
    Wait(f32),
    /// Press a key for one frame, release it the next.
    Key(KeyName),
    /// Hold a key down for this many frames.
    HoldKey(KeyName, u32),
    /// Press and release a key until the condition holds, at most this many presses
    /// (`PressUntil(Space, Not(DialogueActive), 40)` reads through a dialogue).
    PressUntil(KeyName, Condition, u32),
    /// Type characters, one key press and release per character.
    TypeText(String),
    /// Hover the target, then press and release the left button.
    Click(Target),
    /// Walk the explore hero to tile (x, y) the way a player does: click the farthest tile of
    /// the shortest path that is on screen, wait until the hero gets there or stops, and click
    /// again, until the hero stands within 1.5 tiles. Fails after 180 game seconds.
    WalkTo(i32, i32),
    /// Play an explore scene as somebody who only follows the arrow of the goal line: click what
    /// it points at, and click the talk away, until the condition holds (game seconds at most).
    FollowGoal(Condition, f32),
    /// Hover the target, then press and release the right button.
    RightClick(Target),
    /// Hand the Strait to the hint-ladder policy that knows the first `level` hints (0 = the
    /// naive player, 5 = every hint). It plays every Strait attempt from here on, with the
    /// player's own gestures, while later steps wait and check.
    StraitPolicy(usize),
    /// Deliver a transcribed voice command (`cc_voice::events::VoiceCommandEvent`).
    Voice(String),
    /// Save the next rendered frame as `<out>/<name>.png`.
    Shot(String),
    /// Fail unless the condition holds now.
    Assert(Condition),
    /// Print a line to stderr and the report.
    Log(String),
    /// Let this many frames pass and report how long the game's own systems took per frame
    /// (drawing excluded) and how many entities there are.
    Timing(u32),
}

/// Where a click lands.
#[derive(Debug, Clone, Deserialize)]
pub enum Target {
    /// The center of a map tile, through the game camera.
    Grid(i32, i32),
    /// The button (or text node) whose visible text contains this string.
    UiText(String),
    /// A window position in logical pixels from the top-left corner.
    Screen(f32, f32),
    /// The local player's hero with this id.
    Hero(HeroId),
    /// The picture of a thing or a person in an explore scene, by its id in the scene file.
    Thing(String),
    /// The point on the minimap for this map tile (left click there pans the camera).
    Minimap(i32, i32),
}

/// A `KeyCode` written by its variant name, as in `Key(KeyF)` or `HoldKey(ArrowUp, 30)`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct KeyName(pub KeyCode);

impl fmt::Debug for KeyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

/// Looks up a unit `KeyCode` variant by name through reflection, so key names stay in sync with
/// Bevy without enabling its `serialize` feature (which would rebuild every Bevy crate).
pub fn key_code_from_name(name: &str) -> Option<KeyCode> {
    // Derived `FromReflect` panics on an unknown variant name, so check the name first.
    let TypeInfo::Enum(info) = KeyCode::type_info() else {
        return None;
    };
    if !matches!(info.variant(name), Some(VariantInfo::Unit(_))) {
        return None;
    }
    KeyCode::from_reflect(&DynamicEnum::new(name, DynamicVariant::Unit))
}

impl<'de> Deserialize<'de> for KeyName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyVisitor;
        impl Visitor<'_> for KeyVisitor {
            type Value = KeyName;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a KeyCode variant name such as KeyF, Space or ArrowUp")
            }
            fn visit_str<E: de::Error>(self, name: &str) -> Result<KeyName, E> {
                key_code_from_name(name)
                    .map(KeyName)
                    .ok_or_else(|| E::custom(format!("unknown key `{name}`")))
            }
        }
        deserializer.deserialize_identifier(KeyVisitor)
    }
}

impl Scenario {
    pub fn load(path: &Path) -> Result<Scenario, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Scenario::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Scenario, String> {
        let scenario: Scenario = ron::from_str(text).map_err(|e| e.to_string())?;
        scenario.validate()?;
        Ok(scenario)
    }

    fn validate(&self) -> Result<(), String> {
        if self.steps.is_empty() {
            return Err("scenario has no steps".into());
        }
        if self.fixed_dt.is_some_and(|dt| !(dt > 0.0 && dt <= 1.0)) {
            return Err("fixed_dt must be in (0, 1] seconds".into());
        }
        if !(self.timeout_secs > 0.0) {
            return Err("timeout_secs must be positive".into());
        }
        let mut shots = HashSet::new();
        for (i, step) in self.steps.iter().enumerate() {
            if let Step::Shot(name) = step {
                let safe = !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
                if !safe {
                    return Err(format!(
                        "step {i}: shot name `{name}` must be non-empty and use only letters, digits, _ and -"
                    ));
                }
                if name.starts_with("FAIL_") {
                    return Err(format!("step {i}: shot names starting FAIL_ are reserved"));
                }
                if !shots.insert(name.as_str()) {
                    return Err(format!("step {i}: duplicate shot name `{name}`"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_sim::campaign::state::CampaignPhase;

    #[test]
    fn parses_every_step_and_target_kind() {
        let s = Scenario::parse(
            r#"Scenario(
                args: ["--demo", "dream", "office"],
                fixed_dt: Some(0.02),
                timeout_secs: 90,
                steps: [
                    WaitUntil(All([LoadingDone, Phase(Briefing)]), 30),
                    WaitFrames(3),
                    Wait(0.5),
                    Key(KeyF),
                    HoldKey(ArrowUp, 20),
                    PressUntil(Space, Not(DialogueActive), 40),
                    TypeText("all attack"),
                    Click(UiText("BEGIN MISSION")),
                    Click(Grid(47, 30)),
                    RightClick(Screen(10.5, 20)),
                    Click(Hero(KellFisher)),
                    Click(Minimap(5, 6)),
                    WalkTo(57, 28),
                    Voice("all hold"),
                    Shot("before"),
                    Assert(Not(DialogueActive)),
                    Log("done"),
                ],
            )"#,
        )
        .unwrap();
        assert_eq!(s.args, ["--demo", "dream", "office"]);
        assert_eq!(s.fixed_dt, Some(0.02));
        assert_eq!(s.timeout_secs, 90.0);
        assert_eq!(s.steps.len(), 17);
        assert!(matches!(
            &s.steps[0],
            Step::WaitUntil(Condition::All(c), t)
                if *t == 30.0 && matches!(c[1], Condition::Phase(CampaignPhase::Briefing))
        ));
        assert!(matches!(s.steps[3], Step::Key(KeyName(KeyCode::KeyF))));
        assert!(matches!(s.steps[4], Step::HoldKey(KeyName(KeyCode::ArrowUp), 20)));
        assert!(matches!(
            &s.steps[5],
            Step::PressUntil(KeyName(KeyCode::Space), Condition::Not(_), 40)
        ));
        assert!(matches!(&s.steps[7], Step::Click(Target::UiText(t)) if t == "BEGIN MISSION"));
        assert!(matches!(s.steps[10], Step::Click(Target::Hero(HeroId::KellFisher))));
    }

    #[test]
    fn defaults_apply_when_fields_are_omitted() {
        let s = Scenario::parse("(steps: [Log(\"hi\")])").unwrap();
        assert!(s.args.is_empty());
        assert_eq!(s.fixed_dt, Some(1.0 / 60.0));
        assert_eq!(s.timeout_secs, 300.0);
        let real_time = Scenario::parse("(fixed_dt: None, steps: [Log(\"hi\")])").unwrap();
        assert_eq!(real_time.fixed_dt, None);
    }

    #[test]
    fn key_names_resolve_through_reflection() {
        assert_eq!(key_code_from_name("KeyF"), Some(KeyCode::KeyF));
        assert_eq!(key_code_from_name("Space"), Some(KeyCode::Space));
        assert_eq!(key_code_from_name("F12"), Some(KeyCode::F12));
        assert_eq!(key_code_from_name("Kayf"), None);
        // A data-carrying variant cannot be named as a unit key.
        assert_eq!(key_code_from_name("Unidentified"), None);
    }

    #[test]
    fn rejects_bad_scenarios_with_a_reason() {
        let err = |text: &str| Scenario::parse(text).unwrap_err();
        assert!(err("(steps: [Key(Kayf)])").contains("unknown key `Kayf`"));
        assert!(err("(steps: [])").contains("no steps"));
        assert!(err("(steps: [Shot(\"a\"), Shot(\"a\")])").contains("duplicate shot name"));
        assert!(err("(steps: [Shot(\"../x\")])").contains("shot name"));
        assert!(err("(steps: [Shot(\"FAIL_3\")])").contains("reserved"));
        assert!(err("(stepz: [Log(\"x\")])").contains("stepz"));
        assert!(err("(steps: [Assert(Phase(Bogus))])").contains("Bogus"));
        assert!(err("(fixed_dt: Some(0), steps: [Log(\"x\")])").contains("fixed_dt"));
    }
}
