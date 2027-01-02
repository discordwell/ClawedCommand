//! Questions in play: a small card at the edge with a button for each answer,
//! while the fight goes on. It takes no key. A line that grows shorter under the
//! first answer says when that one is taken.

use bevy::prelude::*;

use cc_core::mission::Asker;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, Question};
use cc_sim::resources::SimClock;

use super::goals::Head;
use super::portraits::{self, PortraitHandles};
use super::kit;
use super::stage::InScene;
use crate::audio::{PlaySound, Sound};

/// The column of cards.
#[derive(Component)]
pub struct QuestionColumn;

#[derive(Component)]
pub struct AnswerButton {
    question: String,
    option: usize,
}

/// How much of its time is left.
#[derive(Component)]
pub struct TimeLeft(String);

const WIDTH: f32 = 324.0;
/// The face of who asks.
const FACE: f32 = 52.0;

pub fn spawn_column(mut commands: Commands) {
    commands.spawn((
        QuestionColumn,
        Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        },
        ZIndex(44),
    ));
}

/// Draw the cards anew when other questions are open.
pub fn show_questions(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    clock: Res<SimClock>,
    (fit, head, scene): (Res<kit::Fit>, Res<Head>, Res<InScene>),
    mut column: Single<(Entity, &mut Node), With<QuestionColumn>>,
    mut left: Query<(&TimeLeft, &mut Node), Without<QuestionColumn>>,
    mut shown: Local<Vec<String>>,
    mut sounds: MessageWriter<PlaySound>,
    (mut faces, server): (ResMut<PortraitHandles>, Res<AssetServer>),
) {
    let up = campaign.phase == CampaignPhase::InMission && !scene.0;
    let open: Vec<&Question> = campaign.questions.iter().filter(|_| up).collect();
    let (column, place) = &mut *column;
    // Beside the goal, or under it where the window is narrow.
    let (top, narrow) = if fit.narrow && !fit.low { (head.below, true) } else { (if fit.fingers { 62.0 } else { 12.0 }, false) };
    let side = if narrow { Val::Px(12.0) } else { Val::Auto };
    if (place.top, place.left) != (Val::Px(top), side) {
        (place.top, place.left, place.right) = (Val::Px(top), side, Val::Px(12.0));
    }
    let now: Vec<String> = open.iter().map(|q| format!("{}@{}", q.id, q.since)).collect();
    if *shown != now {
        if now.iter().any(|q| !shown.contains(q)) {
            sounds.write(PlaySound::new(Sound::Objective));
        }
        *shown = now;
        commands.entity(*column).despawn_children().with_children(|column| {
            for question in &open {
                spawn_card(column, question, narrow, &mut faces, &server);
            }
        });
        return;
    }
    for (of, mut node) in &mut left {
        let Some(question) = open.iter().find(|q| q.id == of.0) else { continue };
        let Some(until) = question.until else { continue };
        let share = until.saturating_sub(clock.tick) as f32 / (until - question.since).max(1) as f32;
        let width = Val::Percent((share * 100.0).round());
        if node.width != width {
            node.width = width;
        }
    }
}

fn spawn_card(
    column: &mut ChildSpawnerCommands,
    question: &Question,
    narrow: bool,
    faces: &mut PortraitHandles,
    server: &AssetServer,
) {
    column
        .spawn((
            // A click between the buttons is no order either.
            Interaction::default(),
            Node {
                width: if narrow { Val::Percent(100.0) } else { Val::Px(WIDTH) },
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::left(Val::Px(3.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(kit::PANEL),
            BorderColor::all(kit::GOLD),
        ))
        .with_children(|card| {
            let ask = |prompt: &mut ChildSpawnerCommands| {
                prompt.spawn((kit::label(&question.prompt, 14.0, kit::INK), Node { flex_shrink: 1.0, ..default() }));
            };
            match &question.asks {
                Some(Asker { speaker, mood }) => {
                    let row = Node { column_gap: Val::Px(10.0), align_items: AlignItems::Center, ..default() };
                    card.spawn(row).with_children(|row| {
                        let place = Node { width: Val::Px(FACE), height: Val::Px(FACE), flex_shrink: 0.0, ..default() };
                        row.spawn((ImageNode::new(portraits::face(speaker, *mood, faces, server)), place, portraits::PLACE));
                        ask(row);
                    });
                }
                None => ask(card),
            }
            for (i, option) in question.options.iter().enumerate() {
                card.spawn((
                    AnswerButton { question: question.id.clone(), option: i },
                    Button,
                    kit::PLAIN,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(kit::BUTTON),
                ))
                .with_children(|button| {
                    button.spawn(kit::label(&option.label, 14.0, kit::INK));
                    if i == 0 && question.until.is_some() {
                        button.spawn((
                            TimeLeft(question.id.clone()),
                            Node { height: Val::Px(2.0), width: Val::Percent(100.0), ..default() },
                            BackgroundColor(kit::GOLD),
                        ));
                    }
                });
            }
        });
}

pub fn take_answers(
    buttons: Query<(&AnswerButton, &Interaction), Changed<Interaction>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut campaign: ResMut<CampaignState>,
) {
    for (button, _) in buttons.iter().filter(|(_, i)| **i == Interaction::Pressed) {
        campaign.answer(&button.question, button.option);
        // The release that follows is no click on the map.
        mouse.reset(MouseButton::Left);
    }
}
