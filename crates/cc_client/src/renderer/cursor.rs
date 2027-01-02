//! The pointer says what a click would do.

use bevy::prelude::*;
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};

use crate::input::InputMode;
use crate::input::pick::Hovered;
use crate::renderer::selection::Side;
use cc_core::components::{Selected, UnitType};

pub struct CursorPlugin;

impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, set_cursor);
    }
}

fn set_cursor(
    mut commands: Commands,
    window: Single<(Entity, Option<&CursorIcon>), With<PrimaryWindow>>,
    hovered: Res<Hovered>,
    mode: Res<InputMode>,
    buttons: Query<&Interaction, With<Button>>,
    selected: Query<(), (With<Selected>, With<UnitType>)>,
    explore: Option<Res<crate::explore::ExploreState>>,
) {
    let on_button = buttons.iter().any(|i| *i != Interaction::None)
        || explore.is_some_and(|e| e.pointed.is_some());
    let icon = match (*mode, hovered.0.map(|t| t.side)) {
        _ if on_button => SystemCursorIcon::Pointer,
        (InputMode::AttackMove | InputMode::Move | InputMode::Aim { .. }, _) => SystemCursorIcon::Crosshair,
        (InputMode::Normal, Some(Side::Enemy)) if !selected.is_empty() => {
            SystemCursorIcon::Crosshair
        }
        (InputMode::Normal, Some(_)) => SystemCursorIcon::Pointer,
        _ => SystemCursorIcon::Default,
    };
    let (window, current) = *window;
    let want = CursorIcon::System(icon);
    if current != Some(&want) {
        commands.entity(window).insert(want);
    }
}
