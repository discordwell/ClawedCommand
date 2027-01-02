//! The box at the foot of the window with both faces, one line at a time.
//!
//! It is there where nobody plays meanwhile: on the stage before and after a
//! mission, where the lines go on by themselves ([`super::stage`]), and in
//! scenes one walks through, where they wait for the reader. In play what is
//! said stands in the bar ([`super::air_line`]).

use std::collections::HashMap;

use bevy::prelude::*;

use cc_core::mission::{DialogueLine, Mood, VoiceStyle};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::kit;
use super::portraits::{self, PortraitHandles};
use super::stage::Stage;
use super::voices;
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
    /// Everybody who talks.
    cast: Vec<Seat>,
    /// Who of them is to be seen to the left of the text, and who to the right.
    left: Option<usize>,
    right: Option<usize>,
    /// Where they sat in the talks before this one.
    sat: HashMap<String, DialoguePortrait>,
}

/// Somebody beside the text. They keep their side for the whole talk, and who listens the face
/// they made when they last spoke.
#[derive(Clone, Debug)]
struct Seat {
    name: String,
    mood: Mood,
    side: DialoguePortrait,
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
            *self = Self { queue: lines, active: true, sat: std::mem::take(&mut self.sat), ..default() };
        }
        self.seat_all();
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

    /// Give a side to everybody who has none yet. Of all ways the one in which the fewest speak
    /// from the side of who spoke just before them, since there one face takes the place of the
    /// other; then the one in which most sit where they sat in the talk before; then the one
    /// with the first speaker to the left.
    fn seat_all(&mut self) {
        let seated = self.cast.len();
        for line in &self.queue {
            if !self.cast.iter().any(|s| s.name == line.speaker) {
                self.cast.push(Seat { name: line.speaker.clone(), mood: Mood::Calm, side: DialoguePortrait::Left });
            }
        }
        let who: Vec<usize> =
            self.queue.iter().filter_map(|l| self.cast.iter().position(|s| s.name == l.speaker)).collect();
        // Each bit is one who may sit on either side. More than ten never talk at once.
        let free = (self.cast.len() - seated).min(10);
        let side = |way: u32, i: usize| match i {
            _ if i < seated => self.cast[i].side,
            _ if i < seated + free && way >> (i - seated) & 1 == 1 => DialoguePortrait::Right,
            _ => DialoguePortrait::Left,
        };
        let cost = |way: &u32| {
            let swaps = who.windows(2).filter(|w| w[0] != w[1] && side(*way, w[0]) == side(*way, w[1])).count();
            let moves = (0..self.cast.len()).filter(|i| self.sat.get(&self.cast[*i].name).is_some_and(|s| *s != side(*way, *i)));
            (swaps, moves.count(), way & 1)
        };
        let best = (0..1u32 << free).min_by_key(cost).unwrap_or(0);
        let sides: Vec<_> = (0..self.cast.len()).map(|i| side(best, i)).collect();
        for (seat, side) in self.cast.iter_mut().zip(sides) {
            seat.side = side;
            self.sat.insert(seat.name.clone(), side);
        }
        let first_at = |side| self.cast.iter().position(|s| s.side == side);
        self.left = self.left.or_else(|| first_at(DialoguePortrait::Left));
        self.right = self.right.or_else(|| first_at(DialoguePortrait::Right));
    }

    /// Whoever speaks the line on show is to be seen on their side.
    pub fn seat_current_speaker(&mut self) {
        let Some(line) = self.queue.get(self.current_index) else { return };
        let Some(i) = self.cast.iter().position(|s| s.name == line.speaker) else { return };
        self.cast[i].mood = line.look();
        match self.cast[i].side {
            DialoguePortrait::Left => self.left = Some(i),
            DialoguePortrait::Right => self.right = Some(i),
        }
    }

    fn seat(&self, side: DialoguePortrait) -> Option<&Seat> {
        let i = match side {
            DialoguePortrait::Left => self.left,
            DialoguePortrait::Right => self.right,
        };
        i.and_then(|i| self.cast.get(i))
    }

    /// The side from which the line on show is spoken.
    fn speaks_from(&self) -> DialoguePortrait {
        let speaker = self.line().map(|l| &l.speaker);
        self.cast.iter().find(|s| Some(&s.name) == speaker).map_or(DialoguePortrait::Left, |s| s.side)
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
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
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
                    col.spawn((DialogueSpeaker, kit::Letters(14.0, 12.0), kit::label("", 14.0, kit::INK), Node::default()));
                    col.spawn((DialogueText, LINE, kit::label("", LINE.0, kit::INK), Node::default())).with_child((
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
    mut words_q: Query<&mut Node, (Or<(With<DialogueSpeaker>, With<DialogueText>)>, Without<DialogueRoot>, Without<DialogueStrip>, Without<DialoguePrompt>, Without<DialoguePortrait>)>,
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
        color.0 = voices::color_of(&line.speaker);
    }
    // Name and words stand beside the face that speaks.
    let beside = match state.speaks_from() {
        DialoguePortrait::Left => AlignSelf::FlexStart,
        DialoguePortrait::Right => AlignSelf::FlexEnd,
    };
    for mut words in words_q.iter_mut() {
        if words.align_self != beside {
            words.align_self = beside;
        }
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
        let seat = state.seat(*side);
        let display = if seat.is_some() { Display::Flex } else { Display::None };
        let size = Val::Px(if small { 72.0 } else { 96.0 });
        if node.display != display || node.width != size {
            node.display = display;
            node.width = size;
            node.height = size;
        }
        if let Some(Seat { name, mood, .. }) = seat {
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

    /// Who sits on the left and who on the right at each line.
    fn seats(state: &mut DialogueState, speakers: &[&str]) -> Vec<(String, String)> {
        state.push_lines(&speakers.iter().map(|s| make_line(s)).collect::<Vec<_>>());
        let mut seats = Vec::new();
        while let Some(line) = state.line() {
            let name = |side| state.seat(side).unwrap().name.clone();
            assert_eq!(name(state.speaks_from()), line.speaker, "the bright face is not who talks");
            seats.push((name(DialoguePortrait::Left), name(DialoguePortrait::Right)));
            state.next_line();
        }
        seats
    }

    #[test]
    fn a_third_speaker_takes_the_slot_of_the_listener() {
        // Regression: a third speaker's lines used to highlight the second
        // speaker's portrait (a sergeant shown for Kell's line).
        let right: Vec<_> = seats(&mut default(), &["Kell", "Sgt", "Kell", "Pete", "Kell"]).into_iter().map(|s| s.1).collect();
        // Kell keeps his slot; Pete replaced the sergeant.
        assert_eq!(right, ["Sgt", "Sgt", "Sgt", "Pete", "Pete"]);
    }

    /// Regression: with three or four in a talk, or in one after the other as in Felix's office,
    /// somebody was on the left, then on the right, then on the left again.
    #[test]
    fn nobody_changes_sides_in_a_talk() {
        let talks: [&[&str]; 3] = [
            &["Felix", "Lorraine", "Felix", "Lorraine"],
            &["Model", "Felix", "Lorraine", "Felix", "Internal-chat-7", "Lorraine", "Internal-chat-7", "Lorraine", "Felix", "Lorraine"],
            &["Le Chat", "Lorraine", "Felix", "Lorraine"],
        ];
        let mut state = DialogueState::default();
        let seats: Vec<_> = talks.iter().flat_map(|talk| seats(&mut state, talk)).collect();
        for who in talks.concat() {
            let left = seats.iter().any(|s| s.0 == who);
            let right = seats.iter().any(|s| s.1 == who);
            assert!(left != right, "{who} sits on both sides: {seats:?}");
        }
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
