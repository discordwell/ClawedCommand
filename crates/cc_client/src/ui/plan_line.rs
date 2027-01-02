//! What the Claude that commands is up to, in its own words: one line under the
//! goal, with its sign. No click notices it, the next one takes its place, and
//! it goes by itself. Le Chat and the others speak at the foot of the window.

use bevy::prelude::*;
use bevy::text::LineBreak;
use bevy::ui::UiScale;

use cc_agent::commander::session::{CommanderLink, Plan};
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::GameState;
use cc_voice::VoiceScene;

use super::goals::Head;
use super::{kit, lieutenants};
use super::stage::Stage;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::selection::CLAUDE;

#[derive(Component)]
pub struct PlanStrip;

#[derive(Component)]
pub struct PlanPlate;

#[derive(Component)]
pub struct PlanSign;

#[derive(Component)]
pub struct PlanText;

/// How long a line stands, and how much longer for each letter; the last part of
/// it goes pale.
const SECS: f32 = 5.0;
const SECS_PER_LETTER: f32 = 0.06;
const PALES: f32 = 0.6;
/// So pale the last one stays, until the next: one always sees what it is about.
const STAYS: f32 = 0.5;
const WIDEST: f32 = 720.0;
const SIGN: f32 = 20.0;
const GAP: f32 = 8.0;
const SIDES: f32 = 10.0;

pub fn spawn_plan_line(mut commands: Commands, images: Res<MarkImages>) {
    commands.spawn((PlanStrip, kit::strip(42), Visibility::Hidden)).with_child((
        PlanPlate,
        Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(GAP),
            padding: UiRect::axes(Val::Px(SIDES), Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(kit::PANEL),
        children![
            (
                PlanSign,
                ImageNode { image: images.paw.clone(), color: CLAUDE, ..default() },
                Node { width: Val::Px(SIGN), height: Val::Px(SIGN), flex_shrink: 0.0, ..default() },
            ),
            (
                PlanText,
                kit::Letters(15.0, 13.0),
                kit::label("", 15.0, kit::INK),
                TextLayout { linebreak: LineBreak::NoWrap, ..default() },
            ),
        ],
    ));
}

/// The page's own sign that a Claude is here or awaited stands at the right edge
/// (site/play/claude.js).
pub fn sign_is_up(link: &CommanderLink) -> bool {
    link.serving && cfg!(target_arch = "wasm32")
}

/// So wide it is on a phone, where it stands beside the line.
const PAGE_SIGN: f32 = 110.0;

/// On the board of the Strait it stands below the numbers, in pixels.
const UNDER_THE_BOARD: f32 = 138.0;

/// The line on show, and for how long it has been.
#[derive(Default)]
pub struct Shown {
    number: u64,
    age: f32,
}

pub fn draw_plan_line(
    time: Res<Time>,
    (plan, link): (Option<Res<Plan>>, Res<CommanderLink>),
    (bar, stage, campaign, game): (Res<VoiceScene>, Res<Stage>, Res<CampaignState>, Res<GameState>),
    (fit, head, window, scale): (Res<kit::Fit>, Res<Head>, Single<&Window>, Res<UiScale>),
    strip: Single<(&mut Visibility, &mut Node), With<PlanStrip>>,
    mut plate: Single<&mut BackgroundColor, With<PlanPlate>>,
    mut sign: Single<&mut ImageNode, With<PlanSign>>,
    text: Single<(&mut Text, &mut TextColor), With<PlanText>>,
    mut shown: Local<Shown>,
) {
    let (mut vis, mut place) = strip.into_inner();
    // In a scene and in the pause it waits, and so it does when the player is
    // asked something in the same place.
    let board = *bar == VoiceScene::Strait;
    let plays = (board || *bar == VoiceScene::Rts) && *game == GameState::Playing && !stage.is_up();
    let free = plays && campaign.questions.is_empty();
    let Some(plan) = plan.filter(|p| free && p.number > 0) else {
        kit::show(&mut vis, false);
        return;
    };
    if plan.number != shown.number {
        *shown = Shown { number: plan.number, age: 0.0 };
    }
    let left = SECS + SECS_PER_LETTER * plan.text.chars().count() as f32 - shown.age;
    let stays = if link.here { STAYS } else { 0.0 };
    kit::show(&mut vis, left > 0.0 || stays > 0.0);
    if left <= 0.0 && stays == 0.0 {
        return;
    }
    shown.age += time.delta_secs();
    let beside = fit.narrow && fit.fingers && sign_is_up(&link);
    let (left_side, right_side) = (head.sides.0, if beside { PAGE_SIGN } else { head.sides.1 });
    let top = if board { UNDER_THE_BOARD } else { head.below };
    let at = UiRect { top: Val::Px(top), left: Val::Px(left_side), right: Val::Px(right_side), ..default() };
    if place.padding != at {
        place.padding = at;
    }
    let (mut text, mut ink) = text.into_inner();
    let letters = if fit.small() { 13.0 } else { 15.0 };
    // The lieutenants stand at the right edge, and the line in the middle.
    let sides = if fit.narrow { left_side + right_side } else { 2.0 * (lieutenants::WIDTH + 24.0) };
    let wide = (window.width() / scale.0 - sides).min(WIDEST);
    let room = (wide - 2.0 * SIDES - SIGN - GAP) / (letters * kit::LETTER);
    kit::put(&mut text, &kit::cut(&plan.text, room as usize));
    let there = (left / PALES).clamp(stays, 1.0);
    ink.set_if_neq(TextColor(kit::INK.with_alpha(there)));
    plate.set_if_neq(BackgroundColor(kit::PANEL.with_alpha(kit::PANEL.alpha() * there)));
    if sign.color.alpha() != there {
        sign.color = CLAUDE.with_alpha(there);
    }
}
