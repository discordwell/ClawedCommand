use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{Selected, UnitType};

use super::orders::{Desk, OrderCard};
use super::{DoubleClickState, InputMode};

pub fn handle_keyboard(
    keyboard: Res<ButtonInput<KeyCode>>,
    selected_units: Query<Entity, (With<UnitType>, With<Selected>)>,
    card: Res<OrderCard>,
    mut desk: Desk,
    mut dbl_click: ResMut<DoubleClickState>,
    restrictions: Option<Res<cc_sim::campaign::mutator_state::ControlRestrictions>>,
    #[cfg(any(feature = "native", feature = "wasm-agent"))] construct_state: Res<
        cc_agent::construct_mode::ConstructModeState,
    >,
) {
    // Gate: skip all keyboard commands (except camera, handled separately) if restricted
    if restrictions
        .as_ref()
        .is_some_and(|r| !r.mouse_keyboard_enabled)
    {
        return;
    }

    // Prompt mode: block all game hotkeys (text input handled by prompt_overlay UI)
    if *desk.mode == InputMode::Prompt {
        // Only Escape exits prompt mode (handled by prompt_overlay system)
        return;
    }

    // `/` key — open AI prompt overlay (only from Normal mode, blocked during construct mode)
    if keyboard.just_pressed(KeyCode::Slash) && *desk.mode == InputMode::Normal {
        #[cfg(any(feature = "native", feature = "wasm-agent"))]
        if construct_state.active {
            return; // Don't open prompt while construct mode panel is open
        }
        *desk.mode = InputMode::Prompt;
        return;
    }

    // The orders on offer, by the keys their buttons show. The build menu has
    // the keyboard to itself while it is open.
    let shift = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let order = card
        .0
        .iter()
        .find(|o| keyboard.just_pressed(o.key) && o.shift == shift)
        .or_else(|| card.0.iter().find(|o| keyboard.just_pressed(o.key) && !o.shift));
    let in_build_menu = *desk.mode == InputMode::BuildMenu;
    if let Some(order) = order {
        desk.carry_out(order);
        return;
    }
    if in_build_menu {
        return;
    }

    // M: the next click is a move. A right click does the same; this is for
    // those who have no right button.
    if keyboard.just_pressed(KeyCode::KeyM) && !selected_units.is_empty() {
        *desk.mode = InputMode::Move;
    }

    // Escape — Cancel special modes or deselect all
    if keyboard.just_pressed(KeyCode::Escape) {
        dbl_click.last_click_kind = None;
        if *desk.mode != InputMode::Normal {
            *desk.mode = InputMode::Normal;
        } else {
            desk.queue.push(GameCommand::Deselect);
        }
    }

    // Control groups: Shift+0-9 or Ctrl+0-9 assign, 0-9 recall. A browser keeps
    // Ctrl+1 to 8 for its tabs, so Shift is the one the panel names.
    let assign = keyboard.any_pressed([
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
    ]);

    let group_keys = [
        (KeyCode::Digit0, 0u8),
        (KeyCode::Digit1, 1),
        (KeyCode::Digit2, 2),
        (KeyCode::Digit3, 3),
        (KeyCode::Digit4, 4),
        (KeyCode::Digit5, 5),
        (KeyCode::Digit6, 6),
        (KeyCode::Digit7, 7),
        (KeyCode::Digit8, 8),
        (KeyCode::Digit9, 9),
    ];

    for (key, group) in group_keys {
        if keyboard.just_pressed(key) {
            if assign {
                // Assign selected units to control group
                let unit_ids: Vec<EntityId> = selected_units
                    .iter()
                    .map(|e| EntityId(e.to_bits()))
                    .collect();
                if !unit_ids.is_empty() {
                    desk.queue.push(GameCommand::SetControlGroup { group, unit_ids });
                }
            } else {
                // Recall control group
                desk.queue.push(GameCommand::RecallControlGroup { group });
            }
        }
    }
}
