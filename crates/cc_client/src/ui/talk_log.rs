//! The log: all that was said in this mission, and what was left out because
//! somebody was fighting. A page of the pause menu; J or the button in the bar
//! opens it at once, and on the card at the end too.

use bevy::prelude::*;

use cc_sim::campaign::air::Air;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{GameState, SimClock};

use super::dialogue::DialogueState;
use super::portraits::PortraitHandles;
use super::pause_menu::{PauseMenuOpen, close_pause_menu, is_playing, open_pause_menu};
use super::stage::Stage;
use super::{chatter, kit, portraits};
use crate::explore::ExploreState;

/// The pause menu shows this page.
#[derive(Resource, Default)]
pub struct LogPage(pub bool);

#[derive(Component)]
pub struct LogRoot;

/// The card, which holds more than fits.
#[derive(Component)]
pub struct LogCard;

/// Where the lines stand.
#[derive(Component)]
pub struct LogLines;

/// Opens the log: in the bar and in the pause menu.
#[derive(Component)]
pub struct LogButton;

#[derive(Component)]
pub struct CloseButton;

/// Says that the game waits.
#[derive(Component)]
pub struct PausedLabel;

/// So many pictures after it opened the last line is where it belongs.
const SETTLES: u8 = 4;

pub fn spawn_log(mut commands: Commands) {
    commands.spawn((LogRoot, kit::screen(Color::srgba(0.0, 0.0, 0.0, 0.6), 141), bevy::ui::FocusPolicy::Block)).with_children(|root| {
        root.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            width: Val::Percent(100.0),
            max_width: Val::Px(680.0),
            max_height: Val::Percent(100.0),
            ..default()
        })
        .with_children(|page| {
            page.spawn((PausedLabel, kit::label("PAUSED", 15.0, kit::FAINT)));
            page.spawn((LogCard, kit::card(680.0))).insert(Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(0.0),
                flex_shrink: 1.0,
                padding: UiRect::all(Val::Px(16.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_child((
                LogLines,
                Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(7.0), ..default() },
            ));
            page.spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    flex_wrap: FlexWrap::Wrap,
                    flex_shrink: 0.0,
                    column_gap: Val::Px(12.0),
                    row_gap: Val::Px(8.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(kit::PANEL),
            ))
            .with_children(|foot| {
                chatter::spawn_row(foot);
                foot.spawn(kit::button(CloseButton, "BACK", kit::MAIN));
            });
        });
    });
}

/// What people say where one walks about stands in the log too: in the box, as far as one has
/// come, and over heads. The lines of the stage are there from its beginning.
pub fn keep_talk(
    dialogue: Res<DialogueState>,
    explore: Res<ExploreState>,
    stage: Res<Stage>,
    clock: Res<SimClock>,
    mut air: ResMut<Air>,
) {
    if let Some(line) = dialogue.line().filter(|_| !stage.is_up()) {
        air.keep(line, clock.tick);
    }
    for said in explore.says.iter().filter(|s| s.shown()) {
        air.keep(&said.line(), clock.tick);
    }
}

/// J opens and closes it, and so do its buttons.
pub fn open_log(
    keys: Res<ButtonInput<KeyCode>>,
    campaign: Res<CampaignState>,
    stage: Res<Stage>,
    buttons: Query<&Interaction, (With<LogButton>, Changed<Interaction>)>,
    close: Query<&Interaction, (With<CloseButton>, Changed<Interaction>)>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut page: ResMut<LogPage>,
    mut open: ResMut<PauseMenuOpen>,
    mut game: ResMut<GameState>,
) {
    let key = keys.just_pressed(KeyCode::KeyJ);
    let pressed = |i: &Interaction| *i == Interaction::Pressed;
    if campaign.phase == CampaignPhase::Debriefing {
        // Nothing to hold there.
        let back = keys.any_just_pressed([KeyCode::KeyJ, KeyCode::Escape]) || close.iter().any(pressed);
        page.0 = if page.0 { !back } else { key || buttons.iter().any(pressed) };
        return;
    }
    let up = open.0 && page.0;
    if up && (key || close.iter().any(pressed)) {
        mouse.reset(MouseButton::Left);
        close_pause_menu(&mut open, &mut game);
    } else if !up && is_playing(&campaign) && !stage.is_up() && (key || buttons.iter().any(pressed)) {
        mouse.reset(MouseButton::Left);
        open_pause_menu(&mut open, &mut game);
        page.0 = true;
    }
    if !open.0 && page.0 {
        page.0 = false;
    }
}

pub fn show_log(
    mut commands: Commands,
    (open, campaign): (Res<PauseMenuOpen>, Res<CampaignState>),
    page: Res<LogPage>,
    air: Res<Air>,
    server: Res<AssetServer>,
    mut faces: ResMut<PortraitHandles>,
    mut root: Single<&mut Visibility, With<LogRoot>>,
    mut paused: Query<&mut Visibility, (With<PausedLabel>, Without<LogRoot>)>,
    lines: Single<Entity, With<LogLines>>,
    mut scroll: Single<&mut ScrollPosition, With<LogCard>>,
    mut since: Local<Option<u8>>,
) {
    let ended = campaign.phase == CampaignPhase::Debriefing;
    let up = page.0 && (open.0 || ended);
    for mut vis in &mut paused {
        kit::show(&mut vis, !ended);
    }
    kit::show(&mut root, up);
    if !up {
        *since = None;
        return;
    }
    if since.is_none() {
        commands.entity(*lines).despawn_children().with_children(|list| {
            if air.log.is_empty() {
                list.spawn(kit::label("Nobody has said anything yet.", 15.0, kit::FAINT));
            }
            for said in &air.log {
                let ink = if said.heard { kit::INK } else { kit::FAINT };
                portraits::spawn_line(list, &said.line, ink, &mut faces, &server);
            }
        });
    }
    // The newest is at the foot, and that is where one looks.
    let pictures = since.get_or_insert(0);
    if *pictures < SETTLES {
        *pictures += 1;
        scroll.y = 1e6;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::SayBubble;
    use cc_sim::campaign::air;

    /// Regression: in Kell's office, where all is said in the box and over heads, the log said
    /// that nobody had said anything yet.
    #[test]
    fn talk_where_one_walks_about_stands_in_the_log() {
        let mut app = App::new();
        app.init_resource::<DialogueState>()
            .init_resource::<Stage>()
            .init_resource::<SimClock>()
            .init_resource::<Air>()
            .init_resource::<ExploreState>()
            .add_systems(Update, keep_talk);
        app.world_mut().resource_mut::<ExploreState>().says.push(SayBubble {
            who: None,
            speaker: "Mess Sgt. Tran".into(),
            text: "Chicken.".into(),
            delay: 0.0,
            left: 3.0,
        });
        // The same talk twice, as when one clicks on somebody again.
        for _ in 0..2 {
            let lines = [air::line("Pvt. Kim", "Sir!"), air::line("Cmdr. Kell Fisher", "Then don't.")];
            app.world_mut().resource_mut::<DialogueState>().push_lines(&lines);
            app.update();
            let log = &app.world().resource::<Air>().log;
            assert!(log.iter().any(|said| said.line.text == "Sir!"));
            app.world_mut().resource_mut::<DialogueState>().next_line();
            app.update();
            app.world_mut().resource_mut::<DialogueState>().next_line();
        }
        let log: Vec<_> = app.world().resource::<Air>().log.iter().map(|said| said.line.text.as_str()).collect();
        assert_eq!(log, ["Sir!", "Chicken.", "Then don't."]);
    }
}
