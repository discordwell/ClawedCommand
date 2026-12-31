//! The few pieces every screen is made of, and how screens fit their window.

use bevy::prelude::*;
use bevy::ui::UiScale;

pub const PANEL: Color = Color::srgba(0.035, 0.05, 0.08, 0.92);
pub const INK: Color = Color::srgb(0.93, 0.95, 0.97);
pub const FAINT: Color = Color::srgb(0.62, 0.68, 0.74);
pub const ACCENT: Color = Color::srgb(0.45, 0.85, 0.78);
pub const GOLD: Color = Color::srgb(1.0, 0.82, 0.3);
pub const RED: Color = Color::srgb(1.0, 0.42, 0.36);
pub const BUTTON: Color = Color::srgba(0.12, 0.16, 0.22, 0.95);
pub const BUTTON_HOVER: Color = Color::srgba(0.18, 0.30, 0.36, 0.98);
/// The one button a screen wants pressed.
pub const BUTTON_MAIN: Color = Color::srgb(0.13, 0.47, 0.42);
pub const BUTTON_MAIN_HOVER: Color = Color::srgb(0.18, 0.60, 0.53);

/// Windows narrower than this (in the units of the screens) hide what is
/// marked [`WideOnly`].
const WIDE: f32 = 720.0;

/// Left out where the window is too narrow for it, as on a phone.
#[derive(Component)]
pub struct WideOnly;

/// Whether the window is too narrow for what is [`WideOnly`].
#[derive(Resource, Default)]
pub struct Narrow(pub bool);

/// A button's two colours.
#[derive(Component, Clone, Copy)]
pub struct Shades {
    pub idle: Color,
    pub hover: Color,
}

pub const PLAIN: Shades = Shades { idle: BUTTON, hover: BUTTON_HOVER };
pub const MAIN: Shades = Shades { idle: BUTTON_MAIN, hover: BUTTON_MAIN_HOVER };

pub fn label(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextColor(color), TextFont { font_size: size, ..default() })
}

/// A whole-window screen that centres what it holds, however large that is.
pub fn screen(backdrop: Color, z: i32) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(12.0)),
            ..default()
        },
        BackgroundColor(backdrop),
        Visibility::Hidden,
        ZIndex(z),
    )
}

/// A strip as wide as the window that holds one box in its middle. Clicks
/// beside the box go to the map.
pub fn strip(z: i32) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            padding: UiRect::horizontal(Val::Px(12.0)),
            ..default()
        },
        ZIndex(z),
    )
}

/// The card in the middle of a [`screen`].
pub fn card(max_width: f32) -> impl Bundle {
    (
        Node {
            width: Val::Percent(100.0),
            max_width: Val::Px(max_width),
            max_height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(12.0),
            padding: UiRect::all(Val::Px(22.0)),
            border: UiRect::left(Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(ACCENT),
    )
}

pub fn button(marker: impl Component, text: &str, shades: Shades) -> impl Bundle {
    (
        marker,
        Button,
        shades,
        Node {
            padding: UiRect::axes(Val::Px(20.0), Val::Px(11.0)),
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(shades.idle),
        children![label(text, 16.0, INK)],
    )
}

pub fn shade_buttons(
    mut buttons: Query<(&Interaction, &Shades, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (interaction, shades, mut color) in buttons.iter_mut() {
        color.0 = if *interaction == Interaction::None { shades.idle } else { shades.hover };
    }
}

pub fn show(vis: &mut Visibility, on: bool) {
    let want = if on { Visibility::Inherited } else { Visibility::Hidden };
    if *vis != want {
        *vis = want;
    }
}

/// Set a text only when it differs: every change lays the text out anew.
pub fn put(text: &mut Text, new: &str) {
    if text.0 != new {
        text.0 = new.to_string();
    }
}

/// Whether the player points with a finger, as on a phone.
pub fn by_finger() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::web::by_finger();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// How large screens are drawn in a window. They are laid out for 1280x720. A
/// phone keeps nearly that size of letters, and the layouts fold instead.
pub fn scale_for(width: f32, height: f32) -> f32 {
    (width / 1280.0).min(height / 720.0).clamp(0.85, 2.0)
}

/// Fit the screens to the window whenever it changes.
pub fn fit_window(
    window: Single<&Window, Changed<Window>>,
    mut scale: ResMut<UiScale>,
    mut narrow: ResMut<Narrow>,
    mut wide_only: Query<&mut Node, With<WideOnly>>,
) {
    let fit = scale_for(window.width(), window.height());
    if (scale.0 - fit).abs() > 0.001 {
        scale.0 = fit;
    }
    narrow.0 = window.width() / fit < WIDE;
    let display = if narrow.0 { Display::None } else { Display::Flex };
    for mut node in wide_only.iter_mut() {
        if node.display != display {
            node.display = display;
        }
    }
}
