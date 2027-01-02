//! The stage: scenes before the first order of a mission and after the last
//! one. Two black bars, no panels, faces at the foot. The lines go by
//! themselves, and one press ends all of it. In play nobody gets the stage
//! (`CampaignState::stage_is_free`); what is said there is one line in the bar
//! (`cc_sim::campaign::air`).

use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{Dead, Downed, HeroIdentity, Look, Owner, Position, UnitType};
use cc_core::coords::GridPos;
use cc_core::mission::{DialogueLine, FocusTarget};
use cc_sim::campaign::air::{Air, Chatter};
use cc_sim::campaign::state::{CampaignPhase, CampaignState, Talk};
use cc_sim::campaign::triggers::{DialogueEvent, Manner};
use cc_sim::resources::{CommandQueue, SimClock};

use super::dialogue::DialogueState;
use super::kit;
use super::voices::{self, Voice};
use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::who::Who;

/// What is played there, in order.
#[derive(Resource, Default)]
pub struct Stage {
    next: VecDeque<(Vec<DialogueLine>, Manner)>,
    /// So long the voices that all talk at once are still heard, in seconds.
    burst: f32,
    /// Who speaks in the scene that is on it.
    pub cast: Vec<String>,
    /// A scene is on it.
    up: bool,
    up_for: f32,
    /// How long the hand on the mouse has rested.
    rested: f32,
}

impl Stage {
    pub fn is_up(&self) -> bool {
        self.up
    }
}

/// A key this soon was still for the fight. So is a click by a hand that has not
/// stopped clicking: it counts once the hand has rested for so long.
const DEAF_SECS: f32 = 0.7;
const RESTED_SECS: f32 = 1.2;
/// So near one talks to each other, in tiles.
const BESIDE: i32 = 4;
/// How much of the window each bar takes.
pub const SHARE: f32 = 8.0;
/// Seconds until the bars stand.
const DRAWN_SECS: f32 = 0.35;

#[derive(Component)]
pub struct Bar;

#[derive(Component)]
pub struct SkipHint;

pub fn spawn_bars(mut commands: Commands) {
    for top in [true, false] {
        let mut node = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            height: Val::Percent(0.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexEnd,
            padding: UiRect::horizontal(Val::Px(24.0)),
            overflow: Overflow::clip(),
            ..default()
        };
        if top {
            node.top = Val::Px(0.0);
        } else {
            node.bottom = Val::Px(0.0);
        }
        let mut bar = commands.spawn((Bar, node, BackgroundColor(Color::BLACK), ZIndex(38)));
        if !top {
            bar.with_child((SkipHint, kit::label("", 17.0, kit::INK)));
        }
    }
}

/// Scenes wait for their turn. Lines of the last try are not played again, and
/// who wants no chatter finds all of them in the log.
pub fn hear_scenes(
    mut events: MessageReader<DialogueEvent>,
    chatter: Res<Chatter>,
    clock: Res<SimClock>,
    mut air: ResMut<Air>,
    mut stage: ResMut<Stage>,
) {
    for event in events.read().filter(|e| matches!(e.manner, Manner::Scene | Manner::Burst)) {
        let new: Vec<DialogueLine> = event.lines.iter().filter(|l| !air.told(&l.text)).cloned().collect();
        let played = *chatter != Chatter::None;
        for line in &new {
            air.note(line.clone(), clock.tick, played, false);
        }
        if played && !new.is_empty() {
            stage.next.push_back((new, event.manner));
        }
    }
}

pub fn play_scenes(
    mut commands: Commands,
    time: Res<Time>,
    campaign: Res<CampaignState>,
    mut stage: ResMut<Stage>,
    mut dialogue: ResMut<DialogueState>,
) {
    if campaign.phase != CampaignPhase::InMission {
        if stage.up || !stage.next.is_empty() {
            *stage = Stage::default();
        }
        return;
    }
    stage.up_for += time.delta_secs();
    stage.burst -= time.delta_secs();
    if stage.burst > 0.0 || stage.up && dialogue.active {
        return;
    }
    match stage.next.pop_front() {
        Some((lines, manner)) => {
            if !stage.up {
                (stage.up, stage.up_for) = (true, 0.0);
            }
            stage.cast = lines.iter().map(|l| l.speaker.clone()).collect();
            if manner == Manner::Burst {
                stage.burst = voices::spawn(&mut commands, &lines);
            } else {
                dialogue.push_lines(&lines);
            }
        }
        None => stage.up = false,
    }
}

/// At the end those who talk to each other stand together and not across the map: at
/// the place the trigger shows, else beside Kelpie.
pub fn step_up(
    stage: Res<Stage>,
    campaign: Res<CampaignState>,
    explore: Res<ExploreState>,
    people: Query<
        (Entity, &UnitType, Option<&HeroIdentity>, Option<&Look>, &Owner, &Position),
        (Without<Dead>, Without<Downed>),
    >,
    mut queue: ResMut<CommandQueue>,
    mut asked: Local<(u64, usize)>,
) {
    let now = (campaign.mission_generation, stage.next.len());
    if !stage.up || *asked == now || campaign.won_at.is_none() && !campaign.last_order {
        return;
    }
    *asked = now;
    let mine: Vec<_> = people
        .iter()
        .filter(|(.., owner, _)| owner.player_id == LOCAL_PLAYER)
        .map(|(who, unit, hero, look, _, at)| (who, Who::new(unit.kind, hero, look).name(), at.world.to_grid()))
        .filter(|(_, name, _)| stage.cast.iter().any(|c| name.ends_with(c.as_str())))
        .collect();
    let (middle, beside) = match &explore.camera_target {
        Some(FocusTarget::Pos(place)) => (*place, None),
        _ => match mine.iter().find(|(_, name, _)| *name == "Kelpie") {
            Some((kelpie, _, at)) => (*at, Some(*kelpie)),
            None => return,
        },
    };
    for (who, _, at) in mine.into_iter().filter(|(who, ..)| Some(*who) != beside) {
        if (at.x - middle.x).abs().max((at.y - middle.y).abs()) > BESIDE {
            let target = GridPos::new(middle.x + (at.x - middle.x).signum() * 2, middle.y);
            queue.push(GameCommand::Move { unit_ids: vec![EntityId::from_entity(who)], target });
        }
    }
}

/// Any press ends it, and is for nothing else.
pub fn skip_scenes(
    mut commands: Commands,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    mut stage: ResMut<Stage>,
    mut dialogue: ResMut<DialogueState>,
    voices: Query<Entity, With<Voice>>,
) {
    stage.rested += time.delta_secs();
    let click = mouse.any_just_pressed([MouseButton::Left, MouseButton::Right]);
    let rested = stage.rested > RESTED_SECS;
    if click {
        stage.rested = 0.0;
    }
    if !stage.up {
        return;
    }
    let key = keys.any_just_pressed([KeyCode::Space, KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape]);
    keys.reset_all();
    mouse.reset_all();
    if (key || click && rested) && stage.up_for > DEAF_SECS {
        *stage = Stage::default();
        *dialogue = DialogueState::default();
        for voice in &voices {
            commands.entity(voice).despawn();
        }
    }
}

/// Tell the simulation whether somebody is speaking, and to wait for a scene
/// before the first order.
pub fn tell_the_simulation(
    dialogue: Res<DialogueState>,
    (stage, air): (Res<Stage>, Res<Air>),
    (campaign, clock): (Res<CampaignState>, Res<SimClock>),
    mut talk: ResMut<Talk>,
) {
    let up = stage.up || !stage.next.is_empty();
    talk.speaking = up || dialogue.active || air.tells();
    talk.holds = up && campaign.stage_holds(clock.tick);
}

/// Whether the panels make room for a scene.
#[derive(Resource, Default, PartialEq)]
pub struct InScene(pub bool);

pub fn draw_bars(
    time: Res<Time<Real>>,
    stage: Res<Stage>,
    explore: Option<Res<ExploreState>>,
    mut scene: ResMut<InScene>,
    mut bars: Query<&mut Node, With<Bar>>,
    mut hint: Query<&mut Text, With<SkipHint>>,
    mut drawn: Local<f32>,
    fit: Res<kit::Fit>,
) {
    let on = stage.up && !explore.is_some_and(|e| e.is_scene);
    scene.set_if_neq(InScene(on));
    let step = time.delta_secs() / DRAWN_SECS;
    let now = (*drawn + if on { step } else { -step }).clamp(0.0, 1.0);
    if now != *drawn {
        *drawn = now;
        for mut node in &mut bars {
            node.height = Val::Percent(SHARE * now);
        }
    }
    for mut text in &mut hint {
        kit::put(&mut text, if fit.fingers { "Tap: skip" } else { "Space: skip" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The stage with two scenes and voices between them.
    fn full_house() -> App {
        let mut app = App::new();
        let mut campaign = CampaignState::default();
        campaign.load_mission(default());
        campaign.phase = CampaignPhase::InMission;
        app.insert_resource(campaign)
            .init_resource::<Time>()
            .init_resource::<Time<Real>>()
            .init_resource::<SimClock>()
            .init_resource::<Air>()
            .init_resource::<Chatter>()
            .init_resource::<Talk>()
            .init_resource::<Stage>()
            .init_resource::<DialogueState>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<DialogueEvent>()
            .add_systems(Update, (skip_scenes, hear_scenes, play_scenes, tell_the_simulation).chain());
        for (text, manner) in [("one", Manner::Scene), ("two", Manner::Burst), ("three", Manner::Scene)] {
            let lines = vec![cc_sim::campaign::air::line("Grok", text)];
            app.world_mut().write_message(DialogueEvent { lines, manner });
        }
        app
    }

    fn pass(app: &mut App, tenths: u32) {
        for _ in 0..tenths {
            app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(100));
            app.world_mut().resource_mut::<Time<Real>>().advance_by(Duration::from_millis(100));
            app.world_mut().run_system_cached(crate::ui::dialogue::tests::read_on).unwrap();
            app.update();
        }
    }

    #[test]
    fn one_press_ends_all_of_it() {
        let mut app = full_house();
        pass(&mut app, 2);
        assert!(app.world().resource::<Talk>().holds, "the clock waits before the first order");
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
        pass(&mut app, 1);
        assert!(app.world().resource::<Stage>().is_up(), "that one was still for the map");
        pass(&mut app, 8);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
        pass(&mut app, 1);
        assert!(!app.world().resource::<Stage>().is_up());
        assert!(!app.world().resource::<Talk>().holds);
        assert_eq!(app.world().resource::<Air>().log.len(), 3, "who wants to read it finds it in the log");
    }

    /// Regression: whoever still clicked at the last enemy clicked the scene at the end away.
    #[test]
    fn a_hand_that_still_clicks_ends_nothing() {
        let mut app = full_house();
        let click = |app: &mut App| {
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
            pass(app, 1);
        };
        for _ in 0..4 {
            click(&mut app);
            pass(&mut app, 7);
        }
        assert!(app.world().resource::<Stage>().is_up());
        pass(&mut app, 13);
        click(&mut app);
        assert!(!app.world().resource::<Stage>().is_up(), "and after a rest one click does");
    }

    #[test]
    fn it_goes_by_itself() {
        let mut app = full_house();
        pass(&mut app, 200);
        assert!(!app.world().resource::<Stage>().is_up());
        assert!(!app.world().resource::<Talk>().speaking);
    }
}
