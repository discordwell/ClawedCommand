use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use cc_core::components::{Building, Owner, Producer, Selected};
use cc_core::coords::{TILE_HALF_HEIGHT, TILE_HALF_WIDTH};
use cc_sim::resources::MapResource;

use crate::LOCAL_PLAYER;
use crate::input::InputMode;

const PAN_SPEED: f32 = 900.0;
const ZOOM_SPEED: f32 = 0.1;
const KEY_ZOOM_SPEED: f32 = 1.0;
const NOTCH_PIXELS: f32 = 100.0;
const EDGE_SCROLL_MARGIN: f32 = 20.0;
const EDGE_SCROLL_SPEED: f32 = 800.0;
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 3.5;
/// A cat farther away than this is smaller than what a finger can pick.
const MAX_ZOOM_FINGERS: f32 = 2.0;

/// Whose the view is. It comes along with who is picked until the player moves
/// it by hand; then it stays where he put it.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub enum View {
    #[default]
    ComesAlong,
    /// Moved by hand so many seconds ago. `away`: from who is picked, and they
    /// have not come into it since.
    Held { secs: f32, away: bool },
}

impl View {
    /// So long it stays where the player put it, though who is picked walks out
    /// of it. Away from them it stays for good.
    const KEPT_SECS: f32 = 8.0;

    /// The player moves it, or looks at a place he has chosen.
    pub fn hold(&mut self) {
        *self = View::Held { secs: 0.0, away: false };
    }

    /// He touches the map he holds: he still looks at it.
    pub fn touch(&mut self) {
        if let View::Held { secs, .. } = self {
            *secs = 0.0;
        }
    }

    /// Since the last picture.
    pub fn just_moved(&self) -> bool {
        matches!(self, View::Held { secs: 0.0, .. })
    }

    /// Another picture. Whether it may come along with who is picked now.
    pub fn free(&mut self, secs: f32, picked_in_view: bool) -> bool {
        let View::Held { secs: held, away } = self else { return true };
        if *held == 0.0 || picked_in_view {
            *away = !picked_in_view;
        }
        *held += secs;
        if *held < Self::KEPT_SECS || *away {
            return false;
        }
        *self = View::ComesAlong;
        true
    }
}

pub fn camera_system(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut scroll_events: MessageReader<MouseWheel>,
    window: Single<&Window>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
    input_mode: Res<InputMode>,
    selected_producers: Query<&Owner, (With<Building>, With<Producer>, With<Selected>)>,
    map: Option<Res<MapResource>>,
    board: Option<Res<cc_sim::strait_sim::StraitState>>,
    fit: Option<Res<crate::ui::kit::Fit>>,
    buttons: Query<&Interaction>,
    mut whose: ResMut<View>,
) {
    // Block camera pan/zoom during prompt overlay
    if *input_mode == InputMode::Prompt {
        // Drain scroll events so they don't accumulate
        for _ in scroll_events.read() {}
        return;
    }

    let (ref mut transform, ref mut projection) = *camera;
    let Projection::Orthographic(ref mut ortho) = **projection else {
        return;
    };
    // One slow picture is no reason to fly across the map.
    let dt = time.delta_secs().min(0.1);

    // W doubles as the train-slot-1 hotkey while a local producer building is
    // selected (input/keyboard.rs), and S doubles as the ServerRack sub-key
    // while the build menu is open — don't also pan the camera on those keys.
    let suppress_w = selected_producers
        .iter()
        .any(|owner| owner.player_id == LOCAL_PLAYER);
    let suppress_s = *input_mode == InputMode::BuildMenu;
    let mut pan = keyboard_pan_vector(&keyboard, suppress_w, suppress_s);

    if pan != Vec2::ZERO {
        pan = pan.normalize() * PAN_SPEED * dt;
    }

    // Edge scrolling. On a phone the buttons are at the edge, and who rests on a
    // button reads it.
    let fingers = fit.as_ref().is_some_and(|f| f.fingers);
    // The board of the Strait has no cats on it, and is wide.
    let farthest = if fingers && board.is_none() { MAX_ZOOM_FINGERS } else { MAX_ZOOM };
    let scrolls = !fingers && buttons.iter().all(|i| *i == Interaction::None);
    if let Some(cursor) = window.cursor_position().filter(|_| scrolls) {
        let w = window.width();
        let h = window.height();
        let mut edge_pan = Vec2::ZERO;

        if cursor.x < EDGE_SCROLL_MARGIN {
            edge_pan.x -= 1.0;
        }
        if cursor.x > w - EDGE_SCROLL_MARGIN {
            edge_pan.x += 1.0;
        }
        if cursor.y < EDGE_SCROLL_MARGIN {
            edge_pan.y += 1.0;
        }
        if cursor.y > h - EDGE_SCROLL_MARGIN {
            edge_pan.y -= 1.0;
        }

        if edge_pan != Vec2::ZERO {
            pan += edge_pan.normalize() * EDGE_SCROLL_SPEED * dt;
        }
    }

    let before = (transform.translation, ortho.scale);
    // Scale pan speed by zoom level so it feels consistent
    transform.translation.x += pan.x * ortho.scale;
    transform.translation.y += pan.y * ortho.scale;

    // Keyboard zoom: =/+ zooms in, -/_ zooms out (center-screen)
    if keyboard.pressed(KeyCode::Equal) {
        ortho.scale -= KEY_ZOOM_SPEED * dt;
        ortho.scale = ortho.scale.clamp(MIN_ZOOM, farthest);
    }
    if keyboard.pressed(KeyCode::Minus) {
        ortho.scale += KEY_ZOOM_SPEED * dt;
        ortho.scale = ortho.scale.clamp(MIN_ZOOM, farthest);
    }

    let mut scale = ortho.scale;
    // The world point under `at` stays where it is.
    let mut zoom = |eye: &mut Vec3, to: f32, at: Option<Vec2>| {
        let before = ortho.scale;
        ortho.scale = to.clamp(MIN_ZOOM, farthest);
        if let Some(at) = at {
            let from_middle = Vec2::new(at.x - window.width() / 2.0, window.height() / 2.0 - at.y);
            *eye += (from_middle * (before - ortho.scale)).extend(0.0);
        }
        ortho.scale
    };
    // Zoom toward cursor (scroll wheel)
    for event in scroll_events.read() {
        let notches = match event.unit {
            MouseScrollUnit::Line => event.y,
            // A browser counts in pixels, a hundred or so for a notch.
            MouseScrollUnit::Pixel => event.y / (NOTCH_PIXELS * window.scale_factor()),
        };
        scale = zoom(&mut transform.translation, scale - notches * ZOOM_SPEED, window.cursor_position());
    }
    // Two fingers hold the map itself.
    #[cfg(target_arch = "wasm32")]
    for grip in crate::web::grips() {
        transform.translation += Vec3::new(-grip.by.x, grip.by.y, 0.0) * scale;
        scale = zoom(&mut transform.translation, scale / grip.spread, Some(grip.at));
    }

    if before != (transform.translation, ortho.scale) {
        whose.hold();
    }

    let eye = transform.translation.truncate();
    let held = match (board, map) {
        // The Strait is played on a board of its own, far from the map.
        (Some(_), _) => crate::dream_strait::keep_on_board(eye),
        // What the panels leave free looks at the map, so the lowest house can
        // be drawn up from under them.
        (None, Some(map)) => {
            let off = fit.map_or(Vec2::ZERO, |fit| fit.free(&window).middle * scale);
            keep_on_map(eye + off, map.map.width, map.map.height) - off
        }
        (None, None) => eye,
    };
    transform.translation.x = held.x;
    transform.translation.y = held.y;
}

/// The view's middle stays so many tiles from the edge, or most of it is black.
const INSIDE: f32 = 3.0;

/// The nearest point to `eye` that lies well over the map.
fn keep_on_map(eye: Vec2, width: u32, height: u32) -> Vec2 {
    let inside = |at: f32, tiles: u32| {
        let last = tiles as f32 - 1.0;
        let edge = INSIDE.min(last / 2.0);
        at.clamp(edge, last - edge)
    };
    let (across, down) = (eye.x / TILE_HALF_WIDTH, -eye.y / TILE_HALF_HEIGHT);
    let x = inside((down + across) / 2.0, width);
    let y = inside((down - across) / 2.0, height);
    Vec2::new((x - y) * TILE_HALF_WIDTH, -(x + y) * TILE_HALF_HEIGHT)
}

/// Unnormalized WASD/arrow pan direction. `suppress_w`/`suppress_s` drop the
/// W/S letter keys when another binding claims them (W trains slot 1 while a
/// producer is selected; S picks ServerRack in the build menu); the arrow
/// keys always pan.
fn keyboard_pan_vector(
    keyboard: &ButtonInput<KeyCode>,
    suppress_w: bool,
    suppress_s: bool,
) -> Vec2 {
    let mut pan = Vec2::ZERO;

    if (keyboard.pressed(KeyCode::KeyW) && !suppress_w) || keyboard.pressed(KeyCode::ArrowUp) {
        pan.y += 1.0;
    }
    if (keyboard.pressed(KeyCode::KeyS) && !suppress_s) || keyboard.pressed(KeyCode::ArrowDown) {
        pan.y -= 1.0;
    }
    if keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft) {
        pan.x -= 1.0;
    }
    if keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight) {
        pan.x += 1.0;
    }

    pan
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: a browser gives the wheel in pixels, and one notch of it went
    /// from the nearest view to the farthest.
    #[test]
    fn a_notch_of_the_wheel_is_one_step_in_a_browser_too() {
        for (unit, notch) in [(MouseScrollUnit::Line, 1.0), (MouseScrollUnit::Pixel, 100.0)] {
            let mut app = App::new();
            app.init_resource::<Time>()
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<InputMode>()
                .init_resource::<View>()
                .add_message::<MouseWheel>()
                .add_systems(Update, camera_system);
            app.world_mut().spawn(Window::default());
            let eye = (Camera2d, Transform::default(), Projection::Orthographic(OrthographicProjection::default_2d()));
            let camera = app.world_mut().spawn(eye).id();
            app.world_mut().write_message(MouseWheel { unit, x: 0.0, y: -notch, window: Entity::PLACEHOLDER });
            app.update();
            let Some(Projection::Orthographic(view)) = app.world().get::<Projection>(camera) else { panic!() };
            assert!((view.scale - (1.0 + ZOOM_SPEED)).abs() < 0.001, "{unit:?}: {}", view.scale);
        }
    }

    fn keyboard_with(keys: &[KeyCode]) -> ButtonInput<KeyCode> {
        let mut kb = ButtonInput::default();
        for &key in keys {
            kb.press(key);
        }
        kb
    }

    #[test]
    fn wasd_pans_when_nothing_suppressed() {
        let kb = keyboard_with(&[KeyCode::KeyW, KeyCode::KeyD]);
        assert_eq!(
            keyboard_pan_vector(&kb, false, false),
            Vec2::new(1.0, 1.0)
        );
    }

    #[test]
    fn w_pan_suppressed_while_producer_selected() {
        // TDL HIGH fix: pressing W to train slot 1 must not also pan the camera
        let kb = keyboard_with(&[KeyCode::KeyW]);
        assert_eq!(keyboard_pan_vector(&kb, true, false), Vec2::ZERO);
    }

    #[test]
    fn arrow_up_still_pans_while_w_suppressed() {
        let kb = keyboard_with(&[KeyCode::ArrowUp]);
        assert_eq!(
            keyboard_pan_vector(&kb, true, false),
            Vec2::new(0.0, 1.0)
        );
    }

    #[test]
    fn s_pan_suppressed_in_build_menu() {
        // Pressing S to pick ServerRack in the build menu must not pan down
        let kb = keyboard_with(&[KeyCode::KeyS]);
        assert_eq!(keyboard_pan_vector(&kb, false, true), Vec2::ZERO);
    }

    #[test]
    fn other_pan_keys_unaffected_by_suppression() {
        let kb = keyboard_with(&[KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD]);
        // Only W suppressed: A/S/D still pan
        assert_eq!(
            keyboard_pan_vector(&kb, true, false),
            Vec2::new(0.0, -1.0)
        );
    }
}
