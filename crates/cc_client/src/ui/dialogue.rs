//! The talk: one box, one line at a time.
//!
//! In a mission the lines go on by themselves at reading speed and the fight
//! goes on under them; a click on the box or Space goes faster. A `Scene`
//! holds the fight until its lines are over. Scenes one walks through wait for
//! the reader at every line.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use cc_core::components::{Downed, HeroIdentity};
use cc_core::hero::hero_name;
use cc_core::mission::{DialogueLine, VoiceStyle};
use cc_core::mutator::is_dream_mission;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, Talk};
use cc_sim::campaign::triggers::{DialogueEvent, Manner};

use super::kit;
use crate::explore::ExploreState;
use crate::input::InputMode;

/// Lazy-loaded portrait image handles, keyed by portrait asset key.
#[derive(Resource, Default)]
pub struct PortraitHandles {
    pub handles: HashMap<String, Handle<Image>>,
}

/// The lines waiting and the one on show.
#[derive(Resource, Default)]
pub struct DialogueState {
    pub queue: Vec<DialogueLine>,
    /// For each line of the queue: does the fight hold for it?
    holds: Vec<bool>,
    /// And where the talk it belongs to ends: the index after its last line.
    ends: Vec<usize>,
    pub current_index: usize,
    pub chars_revealed: usize,
    pub char_timer: f32,
    pub active: bool,
    /// How long the line on show has been fully there, in seconds.
    read_for: f32,
    /// How long it has waited for its speaker to get up. Nothing shows then.
    waits: f32,
    /// First unique speaker detected in queue → left portrait.
    pub left_speaker: Option<String>,
    /// Second unique speaker detected in queue → right portrait.
    pub right_speaker: Option<String>,
    /// Portrait key for left speaker.
    pub left_portrait: Option<String>,
    /// Portrait key for right speaker.
    pub right_portrait: Option<String>,
}

/// The lines the player has seen in this mission. A retry skips them.
#[derive(Resource, Default)]
pub struct HeardLines {
    pub seen: HashSet<String>,
    /// This is a retry: leave out what was seen.
    pub skip: bool,
}

const LETTERS_A_SECOND: f32 = 60.0;
/// So long a talk waits for somebody who lies on the ground, in seconds.
const WAIT_SECS: f32 = 10.0;
/// The size of what is said.
const LINE: kit::Letters = kit::Letters(16.0, 15.0);

/// How long a line stays once it is all there: the time a person needs to read
/// it, less the time it took to appear. Many lines waiting make it shorter, or
/// the talk would fall behind the fight.
fn reading_time(letters: usize, waiting: usize) -> f32 {
    let haste = match waiting {
        0..=2 => 1.0,
        3..=5 => 0.75,
        _ => 0.55,
    };
    (0.9 + letters as f32 * 0.042) * haste
}

/// Scan dialogue lines to assign speakers to left/right positions.
/// First unique speaker → left, second unique speaker → right.
pub fn detect_speakers(
    lines: &[DialogueLine],
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let mut left_speaker: Option<String> = None;
    let mut right_speaker: Option<String> = None;
    let mut left_portrait: Option<String> = None;
    let mut right_portrait: Option<String> = None;

    for line in lines {
        if left_speaker.is_none() {
            left_speaker = Some(line.speaker.clone());
            if !line.portrait.is_empty() {
                left_portrait = Some(line.portrait.clone());
            }
        } else if left_speaker.as_deref() != Some(&line.speaker) && right_speaker.is_none() {
            right_speaker = Some(line.speaker.clone());
            if !line.portrait.is_empty() {
                right_portrait = Some(line.portrait.clone());
            }
            break;
        }
    }

    (left_speaker, right_speaker, left_portrait, right_portrait)
}

impl DialogueState {
    /// Show lines now, or append them to the open conversation.
    pub fn push_lines(&mut self, lines: &[DialogueLine]) {
        self.push(lines, false);
    }

    /// The same, holding the fight for them if `hold`.
    pub fn push(&mut self, lines: &[DialogueLine], hold: bool) {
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
            *self = Self { queue: lines, active: true, ..default() };
            let (ls, rs, lp, rp) = detect_speakers(&self.queue);
            self.left_speaker = ls;
            self.right_speaker = rs;
            self.left_portrait = lp;
            self.right_portrait = rp;
        }
        self.holds.resize(self.queue.len(), hold);
        self.ends.resize(self.queue.len(), self.queue.len());
        self.seat_current_speaker();
    }

    pub fn line(&self) -> Option<&DialogueLine> {
        self.queue.get(self.current_index).filter(|_| self.active)
    }

    /// Does the fight hold for the line on show, or for one that waits?
    pub fn holds(&self) -> bool {
        self.active && self.holds.iter().skip(self.current_index).any(|h| *h)
    }

    /// The one who speaks lies on the ground. The talk waits for them to get
    /// up, and after a while its moment is over. A scene waits for nobody: it
    /// holds the fight, and nobody would ever get up.
    pub fn wait(&mut self, seconds: f32) {
        self.waits += seconds;
        if self.waits < WAIT_SECS && !self.holds() {
            return;
        }
        let end = self.ends.get(self.current_index).copied().unwrap_or(self.queue.len());
        self.current_index = end.max(self.current_index + 1) - 1;
        self.next_line();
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
        self.waits = 0.0;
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
        let waiting = self.queue.len() - self.current_index - 1;
        if by_itself && self.read_for >= reading_time(letters, waiting) {
            self.next_line();
        }
    }

    /// Put the current line's speaker in a portrait slot. A third speaker
    /// takes the slot of whoever did not speak the previous line, so the
    /// highlighted portrait always belongs to the person talking.
    pub fn seat_current_speaker(&mut self) {
        let Some(line) = self.queue.get(self.current_index) else {
            return;
        };
        let speaker = line.speaker.clone();
        let portrait = (!line.portrait.is_empty()).then(|| line.portrait.clone());
        if self.left_speaker.as_deref() == Some(&speaker) {
            if portrait.is_some() {
                self.left_portrait = portrait;
            }
            return;
        }
        if self.right_speaker.as_deref() == Some(&speaker) {
            if portrait.is_some() {
                self.right_portrait = portrait;
            }
            return;
        }
        let previous = self
            .current_index
            .checked_sub(1)
            .and_then(|i| self.queue.get(i))
            .map(|l| l.speaker.clone());
        let take_left = self.left_speaker.is_none()
            || (self.right_speaker.is_some() && previous.as_deref() == self.right_speaker.as_deref());
        if take_left {
            self.left_speaker = Some(speaker);
            self.left_portrait = portrait;
        } else {
            self.right_speaker = Some(speaker);
            self.right_portrait = portrait;
        }
    }
}

/// Read incoming DialogueEvents and queue them for display.
pub fn dialogue_event_reader(
    mut events: MessageReader<DialogueEvent>,
    heard: Res<HeardLines>,
    mut state: ResMut<DialogueState>,
) {
    for event in events.read().filter(|e| e.manner != Manner::Burst) {
        let new = event.lines.iter().filter(|l| !(heard.skip && heard.seen.contains(&l.text)));
        state.push(&new.cloned().collect::<Vec<_>>(), event.manner == Manner::Scene);
    }
}

/// Whether the talk waits for the reader: in the scenes one walks through.
fn read_by_hand(explore: Option<&ExploreState>) -> bool {
    explore.is_some_and(|e| e.is_scene)
}

/// Whether the talk stands at the foot, with both faces: in those scenes, and
/// in the Strait, whose board and figures take the top.
fn stands_below(campaign: &CampaignState, explore: Option<&ExploreState>) -> bool {
    read_by_hand(explore)
        || campaign.current_mission.as_ref().is_some_and(|m| is_dream_mission(&m.mutators))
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

/// Whether whoever has this name lies on the ground.
fn lies(fallen: &Query<&HeroIdentity, With<Downed>>, name: &str) -> bool {
    fallen.iter().any(|hero| hero_name(hero.hero_id) == name)
}

/// Let the talk go on: by time, by a click on the box, by Space. In a scene one
/// walks through a click anywhere will do.
pub fn update_dialogue(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Option<Res<InputMode>>,
    explore: Option<Res<ExploreState>>,
    mut state: ResMut<DialogueState>,
    mut heard: ResMut<HeardLines>,
    clicked: Query<&Interaction, (With<DialogueRoot>, Changed<Interaction>)>,
    others: Query<&Interaction, Without<DialogueRoot>>,
    fallen: Query<&HeroIdentity, With<Downed>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
) {
    if !state.active {
        return;
    }
    if state.line().is_some_and(|l| lies(&fallen, &l.speaker)) {
        state.wait(time.delta_secs());
        return;
    }
    state.waits = 0.0;
    let typing = mode.is_some_and(|m| *m == InputMode::Prompt);
    let scene = explore.as_ref().is_some_and(|e| e.is_scene && e.choice.is_none());
    let mut mouse = mouse.filter(|_| scene && !typing && others.iter().all(|i| *i == Interaction::None));
    let anywhere = mouse.as_ref().is_some_and(|m| m.just_pressed(MouseButton::Left));
    let go_on = clicked.iter().any(|i| *i == Interaction::Pressed)
        || anywhere
        || !typing && keys.just_pressed(KeyCode::Space);
    if go_on {
        state.go_on();
    }
    // The click that ends the talk sends nobody anywhere.
    if anywhere && let Some(mouse) = mouse.as_mut() {
        mouse.clear_just_pressed(MouseButton::Left);
    }
    state.pass_time(time.delta_secs(), !read_by_hand(explore.as_deref()));
    if let Some(line) = state.line()
        && !heard.seen.contains(&line.text)
    {
        heard.seen.insert(line.text.clone());
    }
}

/// Tell the simulation whether somebody is speaking and whether to hold the
/// fight, for a scene or for a question.
pub fn tell_the_simulation(
    state: Res<DialogueState>,
    explore: Option<Res<ExploreState>>,
    mut talk: ResMut<Talk>,
) {
    talk.speaking = state.active;
    talk.holds = state.holds() || explore.is_some_and(|e| !e.is_scene && e.choice.is_some());
}

/// Draw the box. In a mission it stands under the goal line, small, with the
/// speaker alone; in a scene one walks through at the bottom, with both faces.
pub fn draw_dialogue(
    state: Res<DialogueState>,
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    asset_server: Res<AssetServer>,
    mut portraits: ResMut<PortraitHandles>,
    (fit, head): (Res<kit::Fit>, Res<super::goals::Head>),
    fallen: Query<&HeroIdentity, With<Downed>>,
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
    let line = state.line().filter(|l| playing && !lies(&fallen, &l.speaker));
    kit::show(&mut vis, line.is_some());
    let Some(line) = line else {
        return;
    };
    // On a phone the orders of the Strait have the foot of the window.
    let small = fit.small();
    let foot = stands_below(&campaign, explore.as_deref());
    let strait = foot && small && !read_by_hand(explore.as_deref());
    let below = foot && !strait;

    let (top, bottom, width, sides) = if strait {
        (Val::Px(if fit.low { 82.0 } else { 118.0 }), Val::Auto, 560.0, (8.0, 8.0))
    } else if below {
        (Val::Auto, Val::Px(if small { 8.0 } else { 20.0 }), 800.0, (12.0, 12.0))
    } else {
        // Beside the goal stands the menu button, and nothing beside the talk of a narrow
        // window, but under a goal of one line it reaches down to it.
        let under_menu = head.below >= kit::FINGER + 10.0;
        let sides = if fit.narrow && !fit.low && under_menu { (12.0, 12.0) } else { head.sides };
        (Val::Px(head.below), Val::Auto, head.widest, sides)
    };
    let gap = Val::Px(if small { 8.0 } else { 12.0 });
    if node.max_width != Val::Px(width) || node.column_gap != gap {
        node.max_width = Val::Px(width);
        node.column_gap = gap;
        node.padding = UiRect::all(gap);
    }
    let (left, right) = (Val::Px(sides.0), Val::Px(sides.1));
    if let Ok(mut strip) = strip.single_mut()
        && (strip.top != top || strip.bottom != bottom || strip.padding.left != left || strip.padding.right != right)
    {
        (strip.top, strip.bottom) = (top, bottom);
        (strip.padding.left, strip.padding.right) = (left, right);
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
        let display = if below { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let last = state.current_index + 1 >= state.queue.len();
        let way = if fit.fingers { "Tap" } else { "Click or Space" };
        let text = match (below && later.is_empty(), last) {
            (true, true) => format!("{way}: close"),
            (true, false) => format!("{way}: next"),
            _ => String::new(),
        };
        kit::put(&mut prompt, &text);
    }

    let speaks_left = state.left_speaker.as_deref() == Some(&line.speaker);
    for (side, mut image, mut node, mut back) in portrait_q.iter_mut() {
        let (key, speaks) = match side {
            DialoguePortrait::Left => (&state.left_portrait, speaks_left),
            DialoguePortrait::Right => (&state.right_portrait, !speaks_left),
        };
        // In a mission the speaker's face is on the left, whoever it is.
        let (key, speaks) = match (below, side) {
            (true, _) => (key, speaks),
            (false, DialoguePortrait::Left) if !speaks_left => (&state.right_portrait, true),
            (false, DialoguePortrait::Left) => (key, true),
            (false, DialoguePortrait::Right) => (&None, false),
        };
        let display = if key.is_some() { Display::Flex } else { Display::None };
        let size = Val::Px(match (below, small) {
            (true, false) => 96.0,
            (true, true) => 72.0,
            (false, false) => 60.0,
            (false, true) => 44.0,
        });
        if node.display != display || node.width != size {
            node.display = display;
            node.width = size;
            node.height = size;
        }
        if let Some(key) = key {
            let alpha = if speaks { 1.0 } else { 0.4 };
            let handle = super::portraits::portrait_image(key, &mut portraits, &asset_server);
            if image.image != handle {
                image.image = handle;
            }
            image.color = Color::srgba(1.0, 1.0, 1.0, alpha);
            back.0 = Color::srgba(0.2, 0.2, 0.3, 0.5 * alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_line(speaker: &str, portrait: &str) -> DialogueLine {
        DialogueLine {
            speaker: speaker.into(),
            text: "Test".into(),
            voice_style: VoiceStyle::Normal,
            portrait: portrait.into(),
        }
    }

    #[test]
    fn detect_speakers_two_speakers() {
        let lines = vec![
            make_line("Alice", "portrait_alice"),
            make_line("Bob", "portrait_bob"),
            make_line("Alice", "portrait_alice"),
        ];
        let (ls, rs, lp, rp) = detect_speakers(&lines);
        assert_eq!(ls.as_deref(), Some("Alice"));
        assert_eq!(rs.as_deref(), Some("Bob"));
        assert_eq!(lp.as_deref(), Some("portrait_alice"));
        assert_eq!(rp.as_deref(), Some("portrait_bob"));
    }

    #[test]
    fn detect_speakers_one_speaker() {
        let lines = vec![
            make_line("Alice", "portrait_alice"),
            make_line("Alice", "portrait_alice"),
        ];
        let (ls, rs, _, _) = detect_speakers(&lines);
        assert_eq!(ls.as_deref(), Some("Alice"));
        assert!(rs.is_none());
    }

    #[test]
    fn a_third_speaker_takes_the_slot_of_the_listener() {
        // Regression: a third speaker's lines used to highlight the second
        // speaker's portrait (a sergeant shown for Kell's line).
        let mut state = DialogueState::default();
        state.push_lines(&[
            make_line("Kell", "portrait_kell"),
            make_line("Sgt", "portrait_sgt"),
            make_line("Kell", "portrait_kell"),
            make_line("Pete", "portrait_pete"),
            make_line("Kell", "portrait_kell"),
        ]);
        let mut speaking = Vec::new();
        loop {
            let line = &state.queue[state.current_index];
            let (slot_speaker, slot_portrait) = if state.left_speaker.as_deref() == Some(&line.speaker) {
                (state.left_speaker.clone(), state.left_portrait.clone())
            } else {
                (state.right_speaker.clone(), state.right_portrait.clone())
            };
            assert_eq!(slot_speaker.as_deref(), Some(line.speaker.as_str()));
            assert_eq!(slot_portrait.as_deref(), Some(line.portrait.as_str()));
            speaking.push(line.speaker.clone());
            if state.current_index + 1 >= state.queue.len() {
                break;
            }
            state.current_index += 1;
            state.seat_current_speaker();
        }
        assert_eq!(speaking.len(), 5);
        // Kell keeps his slot; Pete replaced the sergeant.
        assert_eq!(state.left_speaker.as_deref(), Some("Kell"));
        assert_eq!(state.right_speaker.as_deref(), Some("Pete"));
    }

    /// Nobody talks lying on the ground: the talk waits, and is dropped as a
    /// whole when they do not get up. What came after it is still said.
    #[test]
    fn a_talk_waits_for_who_lies_there_and_then_is_over() {
        let mut state = DialogueState::default();
        state.push(&[make_line("Kelpie", ""), make_line("Ironjaw", "")], false);
        state.push(&[make_line("Le Chat", "")], false);
        state.wait(WAIT_SECS - 1.0);
        assert_eq!(state.line().unwrap().speaker, "Kelpie");
        state.wait(2.0);
        assert_eq!(state.line().unwrap().speaker, "Le Chat");
        // A scene holds the fight, so nobody would ever get up in it.
        state.push(&[make_line("Kelpie", "")], true);
        state.next_line();
        state.wait(0.1);
        assert!(!state.active);
    }

    /// Regression: only the space bar moved the talk on, so by mouse alone the
    /// first lines stood on the screen for the whole mission.
    #[test]
    fn talk_in_a_mission_goes_on_by_itself() {
        let mut state = DialogueState::default();
        state.push(&[make_line("A", ""), make_line("B", "")], true);
        for _ in 0..100 {
            state.pass_time(0.1, false);
        }
        assert!(state.active, "a scene one walks through waits for the reader");
        for _ in 0..100 {
            state.pass_time(0.1, true);
        }
        assert!(!state.active);
        assert!(!state.holds());
    }
}
