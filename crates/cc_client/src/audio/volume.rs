//! How loud, and the controls for it: two rows of five steps in the pause menu
//! and on the title screen, and N for silence.

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use crate::input::InputMode;
use crate::ui::campaign_save;
use crate::ui::kit::{FINGER, Fit};

const STEPS: u8 = 5;
const STORED_AS: &str = "volume";

const LIT: Color = Color::srgb(0.45, 0.85, 0.78);
const DARK: Color = Color::srgba(0.30, 0.36, 0.42, 0.9);
const TEXT: Color = Color::srgb(0.75, 0.80, 0.85);

/// The player's choice, kept between visits.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Volume {
    sound: u8,
    music: u8,
    muted: bool,
    /// When the music was last set, so that it can be heard in a paused game.
    set_at: f32,
}

impl Default for Volume {
    fn default() -> Self {
        Self { sound: 4, music: 3, muted: false, set_at: f32::MIN }
    }
}

/// The files are made equally loud; these two set music well under the effects.
impl Volume {
    pub fn sound_gain(&self) -> f32 {
        self.gain(self.sound) * 1.4
    }

    pub fn music_gain(&self) -> f32 {
        self.gain(self.music) * 0.6
    }

    fn gain(&self, step: u8) -> f32 {
        // Ears hear steps of a power as even.
        if self.muted { 0.0 } else { (step as f32 / STEPS as f32).powf(1.7) }
    }

    pub(super) fn just_changed(&self, now: f32) -> bool {
        now - self.set_at < 3.0
    }

    fn step_of(&self, row: Row) -> u8 {
        match (self.muted, row) {
            (true, _) => 0,
            (_, Row::Sound) => self.sound,
            (_, Row::Music) => self.music,
        }
    }

    fn to_text(self) -> String {
        format!("{} {} {}", self.sound, self.music, u8::from(self.muted))
    }

    fn from_text(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace().map(|p| p.parse::<u8>().ok());
        let mut step = || parts.next()?.filter(|n| *n <= STEPS);
        let (sound, music) = (step()?, step()?);
        Some(Self { sound, music, muted: step()? != 0, ..Self::default() })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Sound,
    Music,
}

/// One bar of a row.
#[derive(Component)]
struct Step(Row, u8);

#[derive(Component)]
struct MuteButton;

#[derive(Component)]
struct MuteLabel;

/// The controls on the title screen, which the title screen need not know of.
#[derive(Component)]
struct TitleVolume;

pub(super) fn register(app: &mut App) {
    let kept = campaign_save::read_setting(STORED_AS).and_then(|t| Volume::from_text(&t));
    app.insert_resource(kept.unwrap_or_default())
        .add_systems(Startup, spawn_on_title)
        .add_systems(Update, (press, mute_key, show, show_on_title).chain())
        .add_systems(Update, widen_steps.run_if(resource_exists_and_changed::<Fit>));
}

/// The rows, as children of any column.
pub fn spawn_controls(parent: &mut ChildSpawnerCommands) {
    for (row, label) in [(Row::Sound, "SOUND"), (Row::Music, "MUSIC")] {
        parent
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|line| {
                line.spawn((
                    Text::new(label),
                    TextColor(TEXT),
                    TextFont { font_size: 14.0, ..default() },
                    Node { width: Val::Px(64.0), ..default() },
                ));
                for step in 1..=STEPS {
                    // The button is the full height and wider than its bar, so it is easy to hit.
                    line.spawn((
                        Step(row, step),
                        Button,
                        Node {
                            width: Val::Px(26.0),
                            height: Val::Px(26.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::FlexEnd,
                            ..default()
                        },
                    ))
                    .with_child((
                        Node {
                            width: Val::Px(18.0),
                            height: Val::Px(6.0 + 4.0 * step as f32),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(DARK),
                    ));
                }
            });
    }
    parent
        .spawn((
            MuteButton,
            Button,
            Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), ..default() },
        ))
        .with_child((
            MuteLabel,
            Text::new(""),
            TextColor(TEXT),
            TextFont { font_size: 13.0, ..default() },
        ));
}

fn spawn_on_title(mut commands: Commands) {
    commands
        .spawn((
            TitleVolume,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                bottom: Val::Px(20.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                align_items: AlignItems::FlexEnd,
                ..default()
            },
            Visibility::Hidden,
            ZIndex(151),
        ))
        .with_children(spawn_controls);
}

/// As large as a fingertip, each with its bar in its lower middle.
fn widen_steps(fit: Res<Fit>, mut steps: Query<&mut Node, With<Step>>) {
    let (wide, under) = if fit.fingers { (FINGER, 12.0) } else { (26.0, 0.0) };
    for mut node in &mut steps {
        (node.width, node.height) = (Val::Px(wide), Val::Px(wide));
        node.padding.bottom = Val::Px(under);
    }
}

fn show_on_title(campaign: Res<CampaignState>, mut roots: Query<&mut Visibility, With<TitleVolume>>) {
    let wanted = if campaign.phase == CampaignPhase::MainMenu {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut roots {
        visibility.set_if_neq(wanted);
    }
}

fn press(
    time: Res<Time<Real>>,
    mut volume: ResMut<Volume>,
    steps: Query<(&Step, &Interaction), Changed<Interaction>>,
    mute: Query<&Interaction, (Changed<Interaction>, With<MuteButton>)>,
) {
    let mut next = *volume;
    for (Step(row, step), interaction) in &steps {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // The lowest step, pressed again, is off.
        let to = if *step == 1 && next.step_of(*row) == 1 { 0 } else { *step };
        match row {
            Row::Sound => next.sound = to,
            Row::Music => {
                next.music = to;
                next.set_at = time.elapsed_secs();
            }
        }
        next.muted = false;
    }
    if mute.iter().any(|i| *i == Interaction::Pressed) {
        next.muted = !next.muted;
    }
    set(&mut volume, next);
}

/// N, unless letters are being written.
fn mute_key(keys: Res<ButtonInput<KeyCode>>, mode: Res<InputMode>, mut volume: ResMut<Volume>) {
    if keys.just_pressed(KeyCode::KeyN) && *mode != InputMode::Prompt {
        let muted = !volume.muted;
        let next = Volume { muted, ..*volume };
        set(&mut volume, next);
    }
}

fn set(volume: &mut ResMut<Volume>, next: Volume) {
    if **volume == next {
        return;
    }
    **volume = next;
    if let Err(e) = campaign_save::write_setting(STORED_AS, &next.to_text()) {
        warn!("volume not kept: {e}");
    }
}

fn show(
    volume: Res<Volume>,
    steps: Query<(&Step, &Children)>,
    mut bars: Query<&mut BackgroundColor>,
    mut labels: Query<&mut Text, With<MuteLabel>>,
) {
    if !volume.is_changed() {
        return;
    }
    for (Step(row, step), children) in &steps {
        for child in children {
            if let Ok(mut bar) = bars.get_mut(*child) {
                bar.0 = if *step <= volume.step_of(*row) { LIT } else { DARK };
            }
        }
    }
    for mut label in &mut labels {
        let does = if volume.muted { "UNMUTE" } else { "MUTE" };
        label.0 = if crate::ui::kit::by_finger() { does.to_string() } else { format!("{does}  N") };
    }
}
