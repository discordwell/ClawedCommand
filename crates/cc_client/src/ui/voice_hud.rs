//! Voice HUD: a small panel above the minimap. A dot and a line say whether
//! voice works and what it is doing; a second line says what it last heard
//! and what that became; a third explains voice-only missions.
//!
//! Also routes voice to the active scene ([`VoiceScene`]) and keeps the
//! push-to-talk key out of the way while the `/` prompt has the keyboard.

use bevy::prelude::*;

use cc_sim::campaign::state::CampaignState;
use cc_voice::events::NOT_CAUGHT;
use cc_voice::pipeline::VoiceKeysBlocked;
use cc_voice::scene::VoiceOnlyMission;
use cc_voice::status::{Activity, Availability, MicMode};
use cc_voice::{VoiceConfig, VoiceGrammars, VoiceScene, VoiceSet, VoiceStatus};

use crate::input::InputMode;

/// How long the "heard" line stays up, in seconds.
const HEARD_SECS: f32 = 6.0;

/// Panel width, and the characters of 13 px monospace status text that fit
/// on its one no-wrap line beside the dot (about 7.7 px each).
const PANEL_WIDTH_PX: f32 = 640.0;
pub const STATUS_LINE_MAX_CHARS: usize = 76;

pub struct VoiceHudPlugin;

impl Plugin for VoiceHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_voice_hud).add_systems(
            Update,
            (
                (route_voice_scene, block_voice_keys_while_typing).before(VoiceSet::Input),
                update_voice_hud.after(VoiceSet::Report),
            ),
        );
    }
}

/// Voice goes nowhere while the campaign menu or the pause menu is open;
/// otherwise to the scene the campaign is in. Any mission with an explore
/// scene file listens as an explore scene, dream or not.
fn route_voice_scene(
    campaign: Option<Res<CampaignState>>,
    pause: Option<Res<crate::ui::pause_menu::PauseMenuOpen>>,
    explore: Option<Res<crate::explore::ExploreScenes>>,
    watching: Option<Res<crate::watch::Watching>>,
    mut scene: ResMut<VoiceScene>,
) {
    // The title screen, world map and briefings are campaign phases, which
    // `from_campaign` maps to Off. Under the pause menu no order may queue, and
    // who watches a battle gives none.
    let paused = pause.is_some_and(|p| p.0) || watching.is_some();
    let next = match campaign {
        _ if paused => VoiceScene::Off,
        Some(c) => match VoiceScene::from_campaign(&c) {
            VoiceScene::Rts
                if explore.is_some_and(|e| crate::explore::is_explore_mission(&c, &e)) =>
            {
                VoiceScene::Explore
            }
            other => other,
        },
        None => VoiceScene::Rts,
    };
    if *scene != next {
        info!("Voice scene: {next:?}");
        *scene = next;
    }
}

fn block_voice_keys_while_typing(
    mode: Res<InputMode>,
    line: Option<Res<super::command_line::CommandLine>>,
    mut blocked: ResMut<VoiceKeysBlocked>,
) {
    let typing = *mode == InputMode::Prompt || line.is_some_and(|l| l.open);
    if blocked.0 != typing {
        blocked.0 = typing;
    }
}

/// The key's name as the player sees it on the keyboard.
pub fn key_label(key: KeyCode) -> String {
    match key {
        KeyCode::Backquote => "`".into(),
        KeyCode::Space => "Space".into(),
        other => {
            let name = format!("{other:?}");
            name.strip_prefix("Key")
                .or_else(|| name.strip_prefix("Digit"))
                .unwrap_or(&name)
                .to_string()
        }
    }
}

/// The mic dot's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicDot {
    Off,
    Idle,
    Listening,
    Thinking,
}

/// What the HUD shows, worked out from the voice status.
#[derive(Debug, Clone, PartialEq)]
pub struct HudView {
    pub dot: MicDot,
    pub status: String,
    /// The last thing heard, and whether it became a command.
    pub heard: Option<(String, bool)>,
    pub mission: Option<String>,
}

/// Compose the HUD text. `now` is `Time::elapsed_secs`.
pub fn hud_view(status: &VoiceStatus, mission: VoiceOnlyMission, key: &str, now: f32) -> HudView {
    let (dot, line) = match (&status.availability, status.activity) {
        (Availability::Unavailable(off), _) => (
            MicDot::Off,
            format!("Voice off: {}. {}", off.reason(), off.fix()),
        ),
        (Availability::Starting, _) => (MicDot::Idle, "Voice: loading...".into()),
        (Availability::Ready { .. }, Activity::Listening) => {
            (MicDot::Listening, "Listening...".into())
        }
        (Availability::Ready { .. }, Activity::Transcribing) => {
            (MicDot::Thinking, "Thinking...".into())
        }
        (Availability::Ready { .. }, Activity::Idle) => (
            MicDot::Idle,
            match status.mode {
                MicMode::PushToTalk => format!("Hold {key} to talk (Shift+{key}: open mic)"),
                MicMode::OpenMic => format!("Open mic (Shift+{key}: push-to-talk)"),
                MicMode::File => "Voice: playing test audio".into(),
            },
        ),
    };
    let heard = status
        .last
        .as_ref()
        .filter(|h| now - h.at < HEARD_SECS)
        .map(|h| match (&h.result, h.text.is_empty()) {
            (Ok(command), _) => (format!("heard: \"{}\" -> {command}", h.text), true),
            (Err(_), true) => (NOT_CAUGHT.to_string(), false),
            (Err(reason), false) => (format!("heard: \"{}\" -> {reason}", h.text), false),
        });
    let mission = match (mission.active, mission.fallback) {
        (true, true) => {
            Some("Voice-only mission, but voice is off: mouse and keyboard stay on.".into())
        }
        (true, false) => Some(format!(
            "Voice-only mission: hold {key} and give your orders."
        )),
        (false, _) => None,
    };
    HudView {
        dot,
        status: line,
        heard,
        mission,
    }
}

#[derive(Component)]
struct VoiceHudRoot;

/// Where the panel sits: above the minimap, except in the Strait, whose
/// key legend fills that corner; there it hangs under the Strait's status
/// lines. Returns `(top, bottom)`.
fn panel_anchor(scene: VoiceScene) -> (Val, Val) {
    match scene {
        VoiceScene::Strait => (Val::Px(96.0), Val::Auto),
        // 10 px margin + the 200 px minimap.
        _ => (Val::Auto, Val::Px(220.0)),
    }
}

#[derive(Component)]
struct VoiceHudDot;

#[derive(Component)]
enum VoiceHudLine {
    Status,
    Heard,
    Mission,
}

fn spawn_voice_hud(mut commands: Commands) {
    let line = |kind: VoiceHudLine, size: f32, color: Color| {
        (
            kind,
            Text::new(""),
            TextFont {
                font_size: size,
                ..default()
            },
            TextColor(color),
        )
    };
    commands
        .spawn((
            VoiceHudRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                // Above the minimap (10 px margin + 200 px tall).
                bottom: Val::Px(220.0),
                max_width: Val::Px(PANEL_WIDTH_PX),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            Visibility::Hidden,
            ZIndex(20),
        ))
        .with_children(|root| {
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    VoiceHudDot,
                    Node {
                        width: Val::Px(9.0),
                        height: Val::Px(9.0),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.5, 0.5, 0.5)),
                ));
                // One line: wrapped text in a row outgrows the panel.
                row.spawn((
                    line(VoiceHudLine::Status, 13.0, Color::srgb(0.85, 0.85, 0.85)),
                    TextLayout::new_with_no_wrap(),
                ));
            });
            root.spawn(line(VoiceHudLine::Heard, 14.0, Color::WHITE));
            root.spawn(line(
                VoiceHudLine::Mission,
                13.0,
                Color::srgb(1.0, 0.85, 0.4),
            ));
        });
}

fn update_voice_hud(
    time: Res<Time>,
    status: Res<VoiceStatus>,
    scene: Res<VoiceScene>,
    grammars: Res<VoiceGrammars>,
    mission: Res<VoiceOnlyMission>,
    config: Res<VoiceConfig>,
    (fit, explore): (Option<Res<crate::ui::kit::Fit>>, Option<Res<crate::explore::ExploreState>>),
    mut root: Query<(&mut Visibility, &mut Node), (With<VoiceHudRoot>, Without<VoiceHudLine>)>,
    mut dot: Query<&mut BackgroundColor, With<VoiceHudDot>>,
    mut lines: Query<(&VoiceHudLine, &mut Text, &mut TextColor, &mut Node)>,
) {
    // Scenes that registered a grammar. In an RTS mission the command line
    // says all this (`command_line`).
    let listening_scene = match *scene {
        VoiceScene::Off | VoiceScene::Rts => false,
        // There is no key to hold, and no button here.
        _ if fit.as_ref().is_some_and(|f| f.fingers) => false,
        // Two people talk, and there is nothing to tell them.
        _ if explore.is_some_and(|e| e.together.is_some()) => false,
        other => grammars.get(other).is_some(),
    };
    if let Ok((mut visibility, mut node)) = root.single_mut() {
        let want = if listening_scene {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
        let (top, bottom) = panel_anchor(*scene);
        if node.top != top || node.bottom != bottom {
            node.top = top;
            node.bottom = bottom;
        }
    }
    if !listening_scene {
        return;
    }

    let view = hud_view(
        &status,
        *mission,
        &key_label(config.push_to_talk_key),
        time.elapsed_secs(),
    );
    if let Ok(mut color) = dot.single_mut() {
        color.0 = match view.dot {
            MicDot::Off => Color::srgb(0.85, 0.3, 0.25),
            MicDot::Idle => Color::srgb(0.55, 0.55, 0.55),
            MicDot::Listening => Color::srgb(0.3, 0.9, 0.4),
            MicDot::Thinking => Color::srgb(1.0, 0.75, 0.25),
        };
    }
    for (kind, mut text, mut color, mut node) in &mut lines {
        let (content, tint) = match kind {
            VoiceHudLine::Status => (Some(view.status.clone()), None),
            VoiceHudLine::Heard => match &view.heard {
                Some((line, true)) => (Some(line.clone()), Some(Color::srgb(0.75, 1.0, 0.75))),
                Some((line, false)) => (Some(line.clone()), Some(Color::srgb(1.0, 0.7, 0.6))),
                None => (None, None),
            },
            VoiceHudLine::Mission => (view.mission.clone(), None),
        };
        let display = if content.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let content = content.unwrap_or_default();
        if text.0 != content {
            text.0 = content;
        }
        if let Some(tint) = tint
            && color.0 != tint
        {
            color.0 = tint;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_voice::status::{Heard, VoiceOff};

    fn ready() -> VoiceStatus {
        VoiceStatus {
            availability: Availability::Ready {
                model: "ggml-base.en.bin".into(),
                gpu: true,
            },
            ..VoiceStatus::default()
        }
    }

    #[test]
    fn missing_model_says_how_to_fix_it() {
        let status = VoiceStatus {
            availability: Availability::Unavailable(VoiceOff::NoModel),
            ..VoiceStatus::default()
        };
        let view = hud_view(&status, VoiceOnlyMission::default(), "`", 0.0);
        assert_eq!(view.dot, MicDot::Off);
        assert_eq!(
            view.status,
            "Voice off: no speech model. Run scripts/fetch_voice_model.sh"
        );
    }

    /// A model that will not load once put its full path and Whisper's error
    /// on this line, which ran off the screen and hid the fix.
    #[test]
    fn every_voice_off_line_fits_the_panel() {
        for off in VoiceOff::ALL {
            let status = VoiceStatus {
                availability: Availability::Unavailable(off),
                ..VoiceStatus::default()
            };
            let line = hud_view(&status, VoiceOnlyMission::default(), "`", 0.0).status;
            assert!(
                line.chars().count() <= STATUS_LINE_MAX_CHARS,
                "{off:?}: {line:?} is wider than the panel"
            );
            assert!(!line.contains(".."), "{off:?}: {line:?}");
        }
        let status = VoiceStatus {
            availability: Availability::Unavailable(VoiceOff::ModelWontLoad),
            ..VoiceStatus::default()
        };
        assert_eq!(
            hud_view(&status, VoiceOnlyMission::default(), "`", 0.0).status,
            "Voice off: speech model won't load. Run scripts/fetch_voice_model.sh"
        );
    }

    #[test]
    fn idle_tells_the_player_which_key_to_hold() {
        let view = hud_view(&ready(), VoiceOnlyMission::default(), "`", 0.0);
        assert_eq!(view.dot, MicDot::Idle);
        assert_eq!(view.status, "Hold ` to talk (Shift+`: open mic)");
        assert_eq!(view.heard, None);
    }

    #[test]
    fn heard_line_shows_text_and_command_then_fades() {
        let mut status = ready();
        status.last = Some(Heard {
            text: "hissers attack".into(),
            result: Ok("Hissers: attack".into()),
            at: 10.0,
        });
        let view = hud_view(&status, VoiceOnlyMission::default(), "`", 12.0);
        assert_eq!(
            view.heard,
            Some(("heard: \"hissers attack\" -> Hissers: attack".into(), true))
        );
        assert_eq!(
            hud_view(&status, VoiceOnlyMission::default(), "`", 20.0).heard,
            None
        );
    }

    #[test]
    fn nothing_heard_reads_didnt_catch_that() {
        let mut status = ready();
        status.last = Some(Heard {
            text: String::new(),
            result: Err(NOT_CAUGHT.into()),
            at: 1.0,
        });
        let view = hud_view(&status, VoiceOnlyMission::default(), "`", 1.5);
        assert_eq!(view.heard, Some(("didn't catch that".into(), false)));
    }

    #[test]
    fn listening_and_thinking_light_the_dot() {
        let mut status = ready();
        status.activity = Activity::Listening;
        assert_eq!(
            hud_view(&status, VoiceOnlyMission::default(), "`", 0.0).dot,
            MicDot::Listening
        );
        status.activity = Activity::Transcribing;
        assert_eq!(
            hud_view(&status, VoiceOnlyMission::default(), "`", 0.0).dot,
            MicDot::Thinking
        );
    }

    #[test]
    fn voice_only_mission_lines() {
        let on = VoiceOnlyMission {
            active: true,
            fallback: false,
        };
        assert_eq!(
            hud_view(&ready(), on, "`", 0.0).mission.as_deref(),
            Some("Voice-only mission: hold ` and give your orders.")
        );
        let off = VoiceOnlyMission {
            active: true,
            fallback: true,
        };
        assert_eq!(
            hud_view(&ready(), off, "`", 0.0).mission.as_deref(),
            Some("Voice-only mission, but voice is off: mouse and keyboard stay on.")
        );
    }

    #[test]
    fn key_labels_read_like_the_keyboard() {
        assert_eq!(key_label(KeyCode::Backquote), "`");
        assert_eq!(key_label(KeyCode::KeyT), "T");
    }
}
