pub mod keyboard;
pub mod mouse;

use bevy::prelude::*;
use cc_core::components::{BuildingKind, CursorGridPos, UnitKind};

/// Current input mode — changes how left-click behaves.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Normal,
    AttackMove,
    /// M-click explicit move mode.
    Move,
    /// Waiting for a sub-key to select a building type.
    BuildMenu,
    BuildPlacement {
        kind: BuildingKind,
    },
    /// AI prompt overlay is open — all game input blocked.
    Prompt,
}

/// State for drag-box selection.
#[derive(Resource, Default, Debug, Clone)]
pub struct DragSelectState {
    /// Screen-space start position of the drag (set on left-click down).
    pub start: Option<Vec2>,
    /// Whether the drag has exceeded the threshold (5px).
    pub active: bool,
}

/// State for double-click detection.
#[derive(Resource, Default)]
pub struct DoubleClickState {
    /// Time of the last click-select (seconds since startup).
    pub last_click_time: f64,
    /// UnitKind of the last click-selected unit, if any.
    pub last_click_kind: Option<UnitKind>,
}

/// Resource tracking the ghost placement preview state.
#[derive(Resource, Default)]
pub struct PlacementPreview {
    pub grid_pos: Option<cc_core::coords::GridPos>,
    pub valid: bool,
}

/// An open choice prompt takes the keyboard and mouse: its digits must not
/// recall control groups, and a click on an option must not reach the world.
fn no_choice_open(explore: Option<Res<crate::explore::ExploreState>>) -> bool {
    explore.is_none_or(|e| e.choice.is_none())
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputMode>()
            .init_resource::<DragSelectState>()
            .init_resource::<PlacementPreview>()
            .init_resource::<DoubleClickState>()
            .init_resource::<CursorGridPos>()
            .add_systems(
                Update,
                (
                    mouse::update_cursor_grid_pos,
                    (mouse::handle_mouse_input, keyboard::handle_keyboard)
                        .run_if(no_choice_open),
                )
                    .chain()
                    .after(crate::renderer::minimap::minimap_click)
                    .after(crate::ui::pause_menu::update_pause_menu)
                    .run_if(crate::ui::pause_menu::pause_menu_closed),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::commands::GameCommand;
    use cc_sim::resources::CommandQueue;

    use crate::explore::{ChoicePrompt, ExploreState};

    /// The input plugin with digit 1 pressed. No window or camera exist, so
    /// only the keyboard handler runs.
    fn press_one(choice_open: bool) -> Vec<GameCommand> {
        let mut app = App::new();
        app.add_plugins(InputPlugin);
        app.init_resource::<CommandQueue>()
            .init_resource::<Time>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<crate::renderer::minimap::MinimapClickConsumed>()
            .init_resource::<cc_sim::campaign::state::CampaignState>()
            .insert_resource(cc_sim::resources::MapResource {
                map: cc_core::map::GameMap::new(8, 8),
            });
        #[cfg(any(feature = "native", feature = "wasm-agent"))]
        app.init_resource::<cc_agent::construct_mode::ConstructModeState>();
        let mut explore = ExploreState::default();
        if choice_open {
            explore.choice = Some(ChoicePrompt {
                prompt: "Which?".into(),
                options: vec!["One".into(), "Two".into()],
                selected: 0,
            });
        }
        app.insert_resource(explore);
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Digit1);
        app.insert_resource(keys);
        app.update();
        std::mem::take(&mut app.world_mut().resource_mut::<CommandQueue>().commands)
            .into_iter()
            .map(|q| q.command)
            .collect()
    }

    #[test]
    fn an_open_choice_keeps_its_keys_from_the_rts_controls() {
        assert!(
            press_one(false)
                .iter()
                .any(|c| matches!(c, GameCommand::RecallControlGroup { group: 1 })),
            "with no choice open, 1 recalls control group 1"
        );
        let picked = press_one(true);
        assert!(picked.is_empty(), "picking option 1 sent RTS commands: {picked:?}");
    }
}
