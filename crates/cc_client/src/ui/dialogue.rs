//! The box at the foot of the window with both faces, one line at a time.
//!
//! It is there where nobody plays meanwhile: on the stage before and after a
//! mission, where the lines go on by themselves ([`super::stage`]), and in
//! scenes one walks through, where they wait for the reader. In play what is
//! said stands in the bar ([`super::air_line`]).

use bevy::prelude::*;

use cc_core::mission::{DialogueLine, Mood, VoiceStyle};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::kit;
use super::portraits::{self, PortraitHandles};
use super::stage::Stage;
use crate::explore::ExploreState;
use crate::input::InputMode;

/// The lines waiting and the one on show.
#[derive(Resource, Default)]
pub struct DialogueState {
    pub queue: Vec<DialogueLine>,
    pub current_index: usize,
    pub chars_revealed: usize,
    pub char_timer: f32,
    pub active: bool,
    /// How long the line on show has been fully there, in seconds.
    read_for: f32,
    /// To the left of the text: whoever speaks first.
    left: Option<Seat>,
    /// And to the right: whoever answers.
    right: Option<Seat>,
}

/// Somebody beside the text. Who listens keeps the face they made when they last spoke.
#[derive(Clone, Debug, PartialEq)]
struct Seat {
    name: String,
    mood: Mood,
}

const LETTERS_A_SECOND: f32 = 60.0;
/// The size of what is said.
const LINE: kit::Letters = kit::Letters(16.0, 15.0);

/// How long a line stays once it is all there: the time a person needs to read
/// it, less the time it took to appear.
fn reading_time(letters: usize) -> f32 {
    0.9 + letters as f32 * 0.042
}

/// How long a line stays in the box that goes on by itself, from its first letter.
pub fn time_of(line: &DialogueLine) -> f32 {
    let letters = line.text.chars().count();
    letters as f32 / LETTERS_A_SECOND + reading_time(letters)
}

impl DialogueState {
    /// Show lines now, or append them to the open conversation.
    pub fn push_lines(&mut self, lines: &[DialogueLine]) {
        if lines.is_empty() {
            return;
        }
        let mut lines = lines.to_vec();
        if kit::by_finger() {
            for line in &mut lines {
                line.text = crate::dream_strait::keys_to_buttons(&line.text);
            }
        }
        if self.active {
            self.queue.extend(lines);
        } else {
            let seat = |l: &DialogueLine| Seat { name: l.speaker.clone(), mood: Mood::Calm };
            let left = lines.first().map(seat);
            let right = lines.iter().find(|l| l.speaker != lines[0].speaker).map(seat);
            *self = Self { queue: lines, active: true, left, right, ..default() };
        }
        self.seat_current_speaker();
    }

    pub fn line(&self) -> Option<&DialogueLine> {
        self.queue.get(self.current_index).filter(|_| self.active)
    }

    /// Which of the lines is on show.
    pub fn number(&self) -> Option<usize> {
        self.line().map(|_| self.current_index)
    }

    /// Go to the next line, or close the box after the last one.
    pub fn next_line(&mut self) {
        let next = self.current_index + 1;
        if next >= self.queue.len() {
            self.active = false;
            return;
        }
        self.current_index = next;
        self.chars_revealed = 0;
        self.char_timer = 0.0;
        self.read_for = 0.0;
        self.seat_current_speaker();
    }

    /// The reader wants to go on: show all of the line, or the next one.
    pub fn go_on(&mut self) {
        match self.line().map(|l| l.text.chars().count()) {
            Some(letters) if self.chars_revealed < letters => self.chars_revealed = letters,
            Some(_) => self.next_line(),
            None => {}
        }
    }

    /// Let time pass. `by_itself`: a line that has been read makes room.
    pub fn pass_time(&mut self, seconds: f32, by_itself: bool) {
        let Some(letters) = self.line().map(|l| l.text.chars().count()) else {
            self.active = false;
            return;
        };
        if self.chars_revealed < letters {
            self.char_timer += seconds;
            let shown = (self.char_timer * LETTERS_A_SECOND) as usize;
            self.char_timer -= shown as f32 / LETTERS_A_SECOND;
            self.chars_revealed = (self.chars_revealed + shown).min(letters);
            return;
        }
        self.read_for += seconds;
        if by_itself && self.read_for >= reading_time(letters) {
            self.next_line();
        }
    }

    /// Seat whoever speaks the line on show. A third one takes the seat of who did not
    /// speak the line before, so the bright face is always that of the person talking.
    pub fn seat_current_speaker(&mut self) {
        let Some(line) = self.queue.get(self.current_index) else {
            return;
        };
        let now = Seat { name: line.speaker.clone(), mood: line.look() };
        let sits = |seat: &Option<Seat>, name: &str| seat.as_ref().is_some_and(|s| s.name == name);
        let before = self.current_index.checked_sub(1).and_then(|i| self.queue.get(i));
        let left = sits(&self.left, &now.name)
            || !sits(&self.right, &now.name) && before.is_some_and(|l| sits(&self.right, &l.speaker));
        *(if left { &mut self.left } else { &mut self.right }) = Some(now);
    }
}

/// Whether the talk waits for the reader: in the scenes one walks through.
fn read_by_hand(explore: Option<&ExploreState>) -> bool {
    explore.is_some_and(|e| e.is_scene)
}

/// Marker for the dialogue box root. It takes the pointer: a click on it goes on.
#[derive(Component)]
pub struct DialogueRoot;

/// The strip across the window that holds the box at its height.
#[derive(Component)]
pub struct DialogueStrip;

/// Marker for the dialogue speaker name.
#[derive(Component)]
pub struct DialogueSpeaker;

/// Marker for the part of the line that has appeared.
#[derive(Component)]
pub struct DialogueText;

/// The rest of the line: there, but not to be seen yet, so that words do not
/// jump to the next row while the line appears.
#[derive(Component)]
pub struct DialogueRest;

/// Marker for the advance prompt text.
#[derive(Component)]
pub struct DialoguePrompt;

/// A portrait beside the text.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum DialoguePortrait {
    Left,
    Right,
}

pub fn spawn_dialogue(mut commands: Commands) {
    let portrait = |side| {
        (
            side,
            ImageNode::default(),
            Node { flex_shrink: 0.0, display: Display::None, ..default() },
            BackgroundColor(Color::srgba(0.2, 0.2, 0.3, 0.5)),
        )
    };
    // Above the explore fade (40), so a line can be spoken over black; below title
    // cards (60) and choice prompts (55).
    commands.spawn((DialogueStrip, kit::strip(50))).with_children(|strip| {
        strip
        .spawn((
            DialogueRoot,
            Interaction::default(),
            Node {
                width: Val::Percent(100.0),
                align_items: AlignItems::FlexStart,
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.86)),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn(portrait(DialoguePortrait::Left));
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    row_gap: Val::Px(3.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn((DialogueSpeaker, kit::Letters(14.0, 12.0), kit::label("", 14.0, kit::INK)));
                    col.spawn((DialogueText, LINE, kit::label("", LINE.0, kit::INK))).with_child((
                        DialogueRest,
                        LINE,
                        TextSpan::new(""),
                        TextColor(Color::NONE),
                        TextFont { font_size: LINE.0, ..default() },
                    ));
                    col.spawn((
                        DialoguePrompt,
                        kit::label("", 11.0, kit::FAINT),
                        Node { align_self: AlignSelf::FlexEnd, ..default() },
                    ));
                });
            parent.spawn(portrait(DialoguePortrait::Right));
        });
    });
}

/// Let the talk go on: by time on the stage and while two walk together, and in
/// a scene one walks through by a click anywhere or Space.
pub fn update_dialogue(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Option<Res<InputMode>>,
    explore: Option<Res<ExploreState>>,
    mut state: ResMut<DialogueState>,
    clicked: Query<&Interaction, (With<DialogueRoot>, Changed<Interaction>)>,
    others: Query<&Interaction, Without<DialogueRoot>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
) {
    if !state.active {
        return;
    }
    let by_hand = read_by_hand(explore.as_deref());
    let typing = mode.is_some_and(|m| *m == InputMode::Prompt);
    let free = by_hand && !typing && explore.as_ref().is_some_and(|e| e.choice.is_none());
    let mut mouse = mouse.filter(|_| free && others.iter().all(|i| *i == Interaction::None));
    let anywhere = mouse.as_ref().is_some_and(|m| m.just_pressed(MouseButton::Left));
    let go_on = clicked.iter().any(|i| *i == Interaction::Pressed)
        || anywhere
        || !typing && keys.just_pressed(KeyCode::Space);
    if by_hand && go_on {
        state.go_on();
    }
    // The click that ends the talk sends nobody anywhere.
    if anywhere && let Some(mouse) = mouse.as_mut() {
        mouse.clear_just_pressed(MouseButton::Left);
    }
    // Who talks while they walk does not wait for the reader, but for the way.
    let by_itself = match explore.as_ref().and_then(|e| e.together.as_ref()) {
        Some(walk) => walk.stroll.may_go_on(),
        None => !by_hand,
    };
    state.pass_time(time.delta_secs(), by_itself);
}

/// Draw the box.
pub fn draw_dialogue(
    state: Res<DialogueState>,
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    asset_server: Res<AssetServer>,
    mut faces: ResMut<PortraitHandles>,
    (fit, stage): (Res<kit::Fit>, Option<Res<Stage>>),
    mut strip: Query<&mut Node, (With<DialogueStrip>, Without<DialogueRoot>)>,
    mut root: Query<(&mut Visibility, &mut Node), With<DialogueRoot>>,
    mut speaker_q: Query<(&mut Text, &mut TextColor), With<DialogueSpeaker>>,
    mut text_q: Query<&mut Text, (With<DialogueText>, Without<DialogueSpeaker>)>,
    mut rest_q: Query<&mut TextSpan, With<DialogueRest>>,
    mut prompt_q: Query<
        (&mut Text, &mut Node),
        (
            With<DialoguePrompt>,
            Without<DialogueSpeaker>,
            Without<DialogueText>,
            Without<DialogueRoot>,
            Without<DialogueStrip>,
        ),
    >,
    mut portrait_q: Query<
        (&DialoguePortrait, &mut ImageNode, &mut Node, &mut BackgroundColor),
        (Without<DialogueRoot>, Without<DialogueStrip>, Without<DialoguePrompt>),
    >,
) {
    let Ok((mut vis, mut node)) = root.single_mut() else {
        return;
    };
    let playing = matches!(campaign.phase, CampaignPhase::InMission | CampaignPhase::Inactive);
    let line = state.line().filter(|_| playing);
    kit::show(&mut vis, line.is_some());
    let Some(line) = line else {
        return;
    };
    let by_hand = read_by_hand(explore.as_deref());
    let small = fit.small();
    // On the stage it stands over the lower of the two bars.
    let bottom = match stage.is_some_and(|s| s.is_up()) {
        true => Val::Percent(super::stage::SHARE + 2.0),
        false => Val::Px(if small { 8.0 } else { 20.0 }),
    };
    let gap = Val::Px(if small { 8.0 } else { 12.0 });
    if node.column_gap != gap {
        node.max_width = Val::Px(800.0);
        node.column_gap = gap;
        node.padding = UiRect::all(gap);
    }
    if let Ok(mut strip) = strip.single_mut()
        && strip.bottom != bottom
    {
        strip.bottom = bottom;
    }

    let shown = |text: &str| match line.voice_style {
        VoiceStyle::Shout => text.to_uppercase(),
        _ => text.to_string(),
    };
    let letters: Vec<char> = line.text.chars().collect();
    let (now, later) = letters.split_at(state.chars_revealed.min(letters.len()));
    if let Ok((mut text, mut color)) = speaker_q.single_mut() {
        kit::put(&mut text, &line.speaker);
        color.0 = match line.voice_style {
            VoiceStyle::Normal => kit::INK,
            VoiceStyle::AiVoice => Color::srgb(0.4, 1.0, 0.4),
            VoiceStyle::Whisper => Color::srgb(0.7, 0.7, 0.8),
            VoiceStyle::Shout => kit::RED,
        };
    }
    if let Ok(mut text) = text_q.single_mut() {
        kit::put(&mut text, &shown(&now.iter().collect::<String>()));
    }
    if let Ok(mut rest) = rest_q.single_mut() {
        let hidden = shown(&later.iter().collect::<String>());
        if rest.0 != hidden {
            rest.0 = hidden;
        }
    }
    if let Ok((mut prompt, mut node)) = prompt_q.single_mut() {
        let display = if by_hand { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let last = state.current_index + 1 >= state.queue.len();
        let way = if fit.fingers { "Tap" } else { "Click or Space" };
        let walks = explore.is_some_and(|e| e.together.is_some());
        let text = match (by_hand && later.is_empty(), last) {
            _ if walks && fit.fingers => "Tap: next".to_string(),
            _ if walks => "Space: next   Esc: skip".to_string(),
            (true, true) => format!("{way}: close"),
            (true, false) => format!("{way}: next"),
            _ => String::new(),
        };
        kit::put(&mut prompt, &text);
    }

    for (side, mut image, mut node, mut back) in portrait_q.iter_mut() {
        let seat = match side {
            DialoguePortrait::Left => &state.left,
            DialoguePortrait::Right => &state.right,
        };
        let display = if seat.is_some() { Display::Flex } else { Display::None };
        let size = Val::Px(if small { 72.0 } else { 96.0 });
        if node.display != display || node.width != size {
            node.display = display;
            node.width = size;
            node.height = size;
        }
        if let Some(Seat { name, mood }) = seat {
            let alpha = if *name == line.speaker { 1.0 } else { 0.4 };
            let picture = portraits::face(name, *mood, &mut faces, &asset_server);
            if image.image != picture {
                image.image = picture;
            }
            // They are drawn looking to the right: two who talk look at each other.
            image.flip_x = *side == DialoguePortrait::Right;
            image.color = Color::srgba(1.0, 1.0, 1.0, alpha);
            back.0 = Color::srgba(0.2, 0.2, 0.3, 0.5 * alpha);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Lines that are read where nobody walks.
    pub(crate) fn read_on(time: Res<Time>, mut state: ResMut<DialogueState>) {
        if state.active {
            state.pass_time(time.delta_secs(), true);
        }
    }

    fn make_line(speaker: &str) -> DialogueLine {
        DialogueLine { speaker: speaker.into(), text: "Test".into(), ..default() }
    }

    #[test]
    fn a_third_speaker_takes_the_slot_of_the_listener() {
        // Regression: a third speaker's lines used to highlight the second
        // speaker's portrait (a sergeant shown for Kell's line).
        let mut state = DialogueState::default();
        state.push_lines(&["Kell", "Sgt", "Kell", "Pete", "Kell"].map(make_line));
        let mut seats = Vec::new();
        while let Some(line) = state.line() {
            let seated = (state.left.clone().unwrap().name, state.right.clone().unwrap().name);
            assert!(line.speaker == seated.0 || line.speaker == seated.1);
            seats.push(seated.1);
            state.next_line();
        }
        // Kell keeps his slot; Pete replaced the sergeant.
        assert_eq!(seats, ["Sgt", "Sgt", "Sgt", "Pete", "Pete"]);
    }

    /// Regression: only the space bar moved the talk on, so by mouse alone the
    /// first lines stood on the screen for the whole mission.
    #[test]
    fn talk_in_a_mission_goes_on_by_itself() {
        let mut state = DialogueState::default();
        state.push_lines(&["A", "B"].map(make_line));
        for _ in 0..100 {
            state.pass_time(0.1, false);
        }
        assert!(state.active, "a scene one walks through waits for the reader");
        for _ in 0..100 {
            state.pass_time(0.1, true);
        }
        assert!(!state.active);
    }
}
