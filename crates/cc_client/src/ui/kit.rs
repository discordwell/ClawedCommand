//! The few pieces every screen is made of, and how screens fit their window.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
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
/// Windows lower than this have no room for the large panels.
const HIGH: f32 = 520.0;
/// What a finger hits without looking, in the units of the smallest screens:
/// 40 pixels of the page.
pub const FINGER: f32 = 48.0;

/// Left out where the window is too narrow for it, as on a phone.
#[derive(Component)]
pub struct WideOnly;

/// May be higher than the window. The wheel or a finger moves what it holds.
#[derive(Component)]
pub struct Scrolls;

/// A row that may be wider than its place. A finger moves it sideways.
#[derive(Component)]
pub struct Row;

/// The name of a key beside what it does. Left out for who has no keys.
#[derive(Component)]
pub struct KeyName;

/// Said only to who plays with fingers.
#[derive(Component)]
pub struct FingersOnly;

/// The size of a text in a usual window and in a small one.
#[derive(Component, Clone, Copy)]
pub struct Letters(pub f32, pub f32);

/// What the screens have to fit.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Fit {
    /// Too narrow for what is [`WideOnly`], as a phone held upright.
    pub narrow: bool,
    /// Too low for the large panels, as a phone held sideways.
    pub low: bool,
    /// The player points with a finger and has no keys.
    pub fingers: bool,
}

/// The part of the window that no panel covers.
#[derive(Clone, Copy, Debug)]
pub struct Free {
    /// Its middle as seen from the middle of the window, in pixels, y up.
    pub middle: Vec2,
    pub size: Vec2,
}

/// What stands over and under the map on a phone held upright, in the units of
/// the screens: goal and talk; small map, units and orders.
const OVER_MAP: f32 = 120.0;
const UNDER_MAP: f32 = 348.0;
/// The same in a large window: goal, and the unit panel over the line of orders.
const OVER_WIDE_MAP: f32 = 64.0;
const UNDER_WIDE_MAP: f32 = 156.0;

impl Fit {
    pub fn of(window: &Window) -> Self {
        let size = scale_for(window.width(), window.height());
        Self {
            narrow: window.width() / size < WIDE,
            low: window.height() / size < HIGH,
            fingers: by_finger(),
        }
    }

    /// Where the map is to be seen: between the goal and the units' panel. What
    /// one looks at goes into the middle of that, and not under the panel. Only
    /// a phone held sideways has them beside the map.
    pub fn free(self, window: &Window) -> Free {
        let size = Vec2::new(window.width(), window.height());
        if self.low {
            return Free { middle: Vec2::ZERO, size };
        }
        let scale = scale_for(size.x, size.y);
        let (over, under) = if self.narrow { (OVER_MAP, UNDER_MAP) } else { (OVER_WIDE_MAP, UNDER_WIDE_MAP) };
        let (over, under) = (over * scale, under * scale);
        let high = (size.y - over - under).max(size.y * 0.3);
        Free { middle: Vec2::Y * (under - over) / 2.0, size: Vec2::new(size.x, high) }
    }

    pub fn small(self) -> bool {
        self.narrow || self.low
    }

    /// The least height of a button whose usual height is `usual`.
    pub fn button(self, usual: f32) -> f32 {
        if self.fingers { usual.max(FINGER) } else { usual }
    }
}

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
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(ACCENT),
        Scrolls,
    )
}

/// The part of a card that moves, for a card whose foot stays where it is.
pub fn scroll_body() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(12.0),
            min_height: Val::Px(0.0),
            flex_shrink: 1.0,
            overflow: Overflow::scroll_y(),
            ..default()
        },
        Scrolls,
    )
}

pub fn scroll(
    mut wheel: MessageReader<MouseWheel>,
    window: Single<&Window>,
    scale: Res<UiScale>,
    mut screens: Query<(&mut ScrollPosition, &ComputedNode, &InheritedVisibility), With<Scrolls>>,
    mut rows: Query<(&mut ScrollPosition, &ComputedNode), (With<Row>, Without<Scrolls>)>,
) {
    let Vec2 { x: aside, y: by } = wheel
        .read()
        .map(|e| match e.unit {
            MouseScrollUnit::Line => Vec2::new(e.x, e.y) * 40.0,
            MouseScrollUnit::Pixel => Vec2::new(e.x, e.y) / (window.scale_factor() * scale.0),
        })
        .sum();
    for (mut at, node) in &mut rows {
        let to = (at.x - aside).clamp(0.0, wider(node) * node.inverse_scale_factor());
        if at.x != to {
            at.x = to;
        }
    }
    for (mut at, node, seen) in &mut screens {
        let hidden = (node.content_size().y - node.size().y).max(0.0) * node.inverse_scale_factor();
        // The next screen begins at its top.
        let to = if seen.get() { (at.y - by).clamp(0.0, hidden) } else { 0.0 };
        if at.y != to {
            at.y = to;
        }
    }
}

/// By so much a row is wider than its place, in real pixels.
pub fn wider(row: &ComputedNode) -> f32 {
    (row.content_size().x - row.size().x).max(0.0)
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

/// As much of a text as fits into one line of so many letters. Those of the
/// game's font are all [`LETTER`] wide.
pub fn cut(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.into();
    }
    let kept: String = text.chars().take(room.saturating_sub(1)).collect();
    format!("{}\u{2026}", kept.trim_end())
}

/// How wide a letter is, in parts of its height.
pub const LETTER: f32 = 0.6;

/// Whether the player points with a finger, as on a phone.
pub fn by_finger() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::web::by_finger();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// What a hint for mouse and keys says to who plays by finger, where a tap
/// picks one's own and sends them anywhere else.
pub fn finger_words(hint: &str) -> String {
    let mut said = hint.to_string();
    for (keys, finger) in [
        // Longer ones first: each takes its part out of the sentence.
        (" (or press Enter)", ""),
        ("Press V for everybody, then G, and", "Tap Everybody, then Attack-move, and"),
        ("Press V for all fighters", "Tap Everybody"),
        ("Press V", "Tap Everybody"),
        ("press V", "tap Everybody"),
        ("Press Everybody", "Tap Everybody"),
        ("Press B, then R, then", "Tap Build, pick it, then"),
        ("Press B, then T, then", "Tap Build, pick it, then"),
        ("Press B, then T, click", "Tap Build, pick it, tap"),
        ("Press B, then T, and", "Tap Build, pick it, and"),
        ("Press B, then L, and", "Tap Build, pick it, and"),
        ("press Q, W, E or R", "then who you want"),
        ("press Q or W", "then who you want"),
        ("press Q or R", "then who you want"),
        ("press Q", "then the first button"),
        (", right-click", ", then tap"),
        ("Right-click", "Tap"),
        ("right-click", "tap"),
        ("Double-click", "Tap twice on"),
        ("double-click", "tap twice on"),
        ("Click", "Tap"),
        ("click", "tap"),
    ] {
        said = said.replace(keys, finger);
    }
    // Any other house by its letter: "press B, then R".
    for (keys, finger) in [("Press B, then ", "Tap Build, pick it"), ("press B, then ", "tap Build, pick it")] {
        while let Some(at) = said.find(keys)
            && said[at + keys.len()..].starts_with(|c: char| c.is_ascii_uppercase())
        {
            said.replace_range(at..at + keys.len() + 1, finger);
        }
    }
    match said.strip_prefix("V, ") {
        Some(rest) => format!("Tap Everybody, {rest}"),
        None => said,
    }
}

/// Whether the player has ever moved the map with two fingers.
pub fn two_fingers_used() -> bool {
    #[cfg(target_arch = "wasm32")]
    return crate::web::gripped();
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
    mut fit: ResMut<Fit>,
    mut wide_only: Query<&mut Node, With<WideOnly>>,
    mut keys: Query<&mut Node, (With<KeyName>, Without<WideOnly>)>,
    mut fingers: Query<&mut Node, (With<FingersOnly>, Without<WideOnly>, Without<KeyName>)>,
    mut letters: Query<(&Letters, &mut TextFont)>,
) {
    let size = scale_for(window.width(), window.height());
    if (scale.0 - size).abs() > 0.001 {
        scale.0 = size;
    }
    let now = Fit::of(&window);
    if *fit == now {
        return;
    }
    *fit = now;
    for mut node in &mut wide_only {
        node.display = if now.narrow { Display::None } else { Display::Flex };
    }
    for mut node in &mut keys {
        node.display = if now.narrow || now.fingers { Display::None } else { Display::Flex };
    }
    for mut node in &mut fingers {
        node.display = if now.fingers { Display::Flex } else { Display::None };
    }
    for (Letters(usual, small), mut font) in &mut letters {
        font.font_size = if now.small() { *small } else { *usual };
    }
}

/// What is made later, as for a scene: no key names for fingers, and buttons
/// high enough for them.
pub fn fit_new(
    fit: Res<Fit>,
    mut keys: Query<&mut Node, (Added<KeyName>, Without<Button>)>,
    mut buttons: Query<(&mut Node, Ref<Button>)>,
) {
    if !fit.fingers {
        return;
    }
    for mut node in &mut keys {
        node.display = Display::None;
    }
    for (mut node, button) in &mut buttons {
        let free = node.height == Val::Auto && node.min_height == Val::Auto;
        if (fit.is_changed() || button.is_added()) && free {
            node.min_height = Val::Px(FINGER);
            if node.flex_direction == FlexDirection::Row && node.align_items == AlignItems::Default {
                node.align_items = AlignItems::Center;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_ends_in_dots() {
        assert_eq!(cut("Towers first", 12), "Towers first");
        assert_eq!(cut("Towers first, then the pond", 14), "Towers first,\u{2026}");
        assert_eq!(cut("Towers first, then the pond", 8), "Towers\u{2026}");
    }

    /// Every hint of the missions, for who has no keys and no mouse.
    #[test]
    fn hints_for_fingers_name_no_keys() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign");
        let mut hints = 0;
        for file in std::fs::read_dir(dir).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_none_or(|kind| kind != "ron") {
                continue;
            }
            let text = std::fs::read_to_string(file).unwrap();
            for hint in text.split("hint: \"").skip(1).map(|after| after.split('"').next().unwrap()) {
                let said = finger_words(hint);
                let low = said.to_lowercase();
                assert!(!low.contains("press ") && !low.contains("click"), "{hint} -> {said}");
                hints += 1;
            }
        }
        assert!(hints > 100, "read the missions");
        assert_eq!(
            finger_words("Press V, right-click the arrow, do not stop"),
            "Tap Everybody, then tap the arrow, do not stop"
        );
    }
}
