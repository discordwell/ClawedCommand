// Bevy ECS queries and systems naturally exceed these thresholds
#![allow(clippy::type_complexity)]
#![allow(clippy::too_many_arguments)]

/// Local player ID (TODO: make configurable for multiplayer).
pub const LOCAL_PLAYER: u8 = 0;

pub mod audio;
#[cfg(not(target_arch = "wasm32"))]
pub mod automation;
pub mod background;
#[cfg(target_arch = "wasm32")]
pub mod browser_ear;
#[cfg(feature = "native")]
pub mod commander;
pub mod content;
pub mod cutscene;
pub mod dream;
pub mod dream_strait;
pub mod explore;
pub mod input;
pub mod loading;
pub mod mission_loader;
pub mod contact_view;
pub mod front_view;
pub mod help_view;
pub mod stage_view;
pub mod mission_view;
pub mod moments;
pub mod probe;
pub mod renderer;
pub mod setup;
pub mod showcase;
pub mod skirmish;
pub mod tricks;
pub mod ui;
pub mod voice_demo;
pub mod voice_scenes;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub mod lever_view;
pub mod water_view;
pub mod who;
pub mod yard_view;
