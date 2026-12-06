//! Commander state that lives in the game `World`: who the commander plays,
//! how time runs, what the presentation layer shows, and what the commander
//! asked the presentation layer to do.

use bevy::prelude::*;
use cc_core::coords::GridPos;
use serde::Serialize;

/// How game time runs for a commander session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TimeMode {
    /// The game runs on its own clock: fair against a human.
    #[default]
    Realtime,
    /// Commander's pause: the sim waits while the commander thinks and moves
    /// only on `time(advance)`.
    Paused,
}

/// The commander's seat in this world.
#[derive(Resource, Debug, Clone)]
pub struct CommanderSession {
    /// The player the commander plays (the local player in the client).
    pub player_id: u8,
    pub mode: TimeMode,
    /// Game speed multiplier in real-time mode (1.0 = normal).
    pub speed: f32,
    /// In paused mode, the tick the sim runs to before pausing again.
    pub run_until: Option<u64>,
}

impl Default for CommanderSession {
    fn default() -> Self {
        Self {
            player_id: 0,
            mode: TimeMode::Realtime,
            speed: 1.0,
            run_until: None,
        }
    }
}

impl CommanderSession {
    /// Whether the sim should be running now.
    pub fn sim_should_run(&self, tick: u64) -> bool {
        match self.mode {
            TimeMode::Realtime => true,
            TimeMode::Paused => self.run_until.is_some_and(|t| tick < t),
        }
    }

    /// How fast the sim runs while it runs, times 10 ticks a second. The
    /// commander's pause advances at 1x whatever the speed, so a frame loop
    /// does not run far past `run_until`; `speed` is for real time.
    pub fn sim_speed(&self) -> f32 {
        match self.mode {
            TimeMode::Realtime => self.speed.max(0.25),
            TimeMode::Paused => 1.0,
        }
    }
}

/// The open dialogue line.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DialogueView {
    pub speaker: String,
    pub text: String,
    /// Lines left after this one.
    pub lines_left: usize,
    /// Those lines, "Speaker: text" (returned when the commander skips them).
    #[serde(skip)]
    pub upcoming: Vec<String>,
}

/// An open choice.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ChoiceView {
    pub prompt: String,
    pub options: Vec<String>,
}

/// Something the hero can walk up to.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ExploreThing {
    pub id: String,
    /// "thing" or "npc".
    pub kind: &'static str,
    /// What pressing F does ("Read the memo"), or the NPC's name.
    pub label: String,
    pub x: i32,
    pub y: i32,
}

/// An explore scene as the player sees it.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct ExploreView {
    pub hero: Option<[i32; 2]>,
    /// The prompt the hero is standing at, if any.
    pub focus: Option<String>,
    pub things: Vec<ExploreThing>,
    /// Lines over heads right now ("Pete: ...").
    pub says: Vec<String>,
    pub hud: Option<String>,
    /// The scene is playing something and ignores input.
    pub busy: bool,
}

/// What the presentation layer shows that the sim does not hold. The client
/// refreshes it every frame; a headless sim leaves the default.
#[derive(Resource, Debug, Clone, Default)]
pub struct CommanderView {
    /// "title", "world_map", "briefing", "rts", "explore", "strait",
    /// "debrief"; empty means a bare sim (an RTS fight).
    pub scene: String,
    pub mission: Option<String>,
    pub briefing: Option<String>,
    pub dialogue: Option<DialogueView>,
    pub choice: Option<ChoiceView>,
    pub explore: Option<ExploreView>,
}

/// A story action the commander asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum StoryAction {
    /// Next dialogue line, or start the mission from its briefing, or go on
    /// from a debrief.
    Advance,
    /// Close the whole dialogue.
    Skip,
    Choose(usize),
    /// Start a mission by id.
    Start(String),
    /// Restart the current mission.
    Retry,
}

/// An explore action the commander asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum ExploreAction {
    /// Walk the hero to a tile.
    Walk(GridPos),
    /// Walk up to a thing or NPC and press F.
    Interact(String),
}

/// Requests for the presentation layer, consumed by the client each frame.
#[derive(Resource, Debug, Default)]
pub struct CommanderInbox {
    pub story: Vec<StoryAction>,
    pub explore: Vec<ExploreAction>,
}

/// Make sure every commander resource exists in `world`.
pub fn ensure_resources(world: &mut World) {
    if !world.contains_resource::<CommanderSession>() {
        world.insert_resource(CommanderSession::default());
    }
    if !world.contains_resource::<CommanderView>() {
        world.insert_resource(CommanderView::default());
    }
    if !world.contains_resource::<CommanderInbox>() {
        world.insert_resource(CommanderInbox::default());
    }
    if !world.contains_resource::<super::events::CommanderEvents>() {
        world.insert_resource(super::events::CommanderEvents::default());
    }
    if !world.contains_resource::<crate::script_registry::ScriptRegistry>() {
        world.insert_resource(crate::script_registry::ScriptRegistry::default());
    }
}
