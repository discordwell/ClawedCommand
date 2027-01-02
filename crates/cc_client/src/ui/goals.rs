//! The goal line: what to do now, which click does it, and an arrow at the
//! place on the map.
//!
//! A mission says it step by step (`MissionDefinition::guide`). One that does
//! not gets its first open objective. A step that is done is ticked off for a
//! moment before the next one takes its place.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::{UiGlobalTransform, UiScale};

use cc_core::building_stats::building_stats;
use cc_core::components::{Backdrop, Dead, Downed, HeroIdentity, Owner, Position, UnitType, WaveMember};
use cc_core::coords::WorldPos;
use cc_core::hero::{HeroId, hero_data};
use cc_core::mission::{CmpOp, GuideMark, MissionDefinition, ObjectiveCondition, TriggerCondition};
use cc_core::mutator::is_dream_mission;
use cc_sim::campaign::contacts::Unproven;
use cc_sim::campaign::state::{CampaignPhase, CampaignState, StepEnd};
use cc_sim::campaign::wave_spawner::WaveTracker;
use cc_sim::campaign::junk::Load;
use cc_sim::campaign::yard::Base;
use cc_sim::resources::{MapResource, PlayerResources, SimClock};

use super::kit;
use super::unit_panel::PanelBody;
use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::who::Who;
use crate::renderer::ground::relief::on_ground;

/// How long a finished step stays, ticked off, and how long one that was lost.
const TICKED_SECS: f32 = 1.1;
const LOST_SECS: f32 = 3.0;
/// The name of the mission over the map when it begins.
const TITLE_SECS: f32 = 3.0;
/// Room the arrow keeps from the edges of the window, in window pixels.
const EDGE: f32 = 46.0;

/// The panel at the top of the screen.
#[derive(Component)]
pub struct GoalPanel;

/// The strip across the window that holds it.
#[derive(Component)]
pub struct GoalStrip;

/// The room at the top between what stands in the corners. The goal and the
/// talk under it share it.
#[derive(Resource)]
pub struct Head {
    /// Free of the corners, left and right.
    pub sides: (f32, f32),
    pub widest: f32,
    /// Where the next thing below the goal begins.
    pub below: f32,
}

impl Default for Head {
    fn default() -> Self {
        Self { sides: (12.0, 12.0), widest: 560.0, below: 0.0 }
    }
}

#[derive(Component)]
pub struct GoalText;

/// Which click or key does it, with a picture of the mouse.
#[derive(Component)]
pub struct GoalHint;

#[derive(Component)]
pub struct GoalHintRow;

#[derive(Component)]
pub struct HintMouse;

/// The arrow at the place to go.
#[derive(Component)]
pub struct GoalArrow;

#[derive(Component)]
pub struct MissionTitle;

/// Small pictures drawn here: an arrow and a mouse with one button lit.
#[derive(Resource)]
pub struct GoalPictures {
    left_button: Handle<Image>,
    right_button: Handle<Image>,
}

/// This near its tip a click is meant for the arrow.
const ARROW_REACH: f32 = 52.0;
/// And this near the middle of its picture a touch is.
const ARROW_TOUCH: f32 = 30.0;

/// What the goal line says right now.
#[derive(Resource, Default)]
pub struct GoalLine {
    /// The step on show, as it reads without its count.
    text: String,
    hint: String,
    /// Seconds a finished step still stays.
    ticked: f32,
    /// The step that ended last, and of which mission.
    ended: (u64, Option<usize>),
    /// What was lost with it.
    lost: Option<String>,
    /// The goal asks for a house to be built at the mark.
    pub site: bool,
    /// The arrow stands for a house of the player's own, to be opened.
    pub house: bool,
    /// Where the arrow points.
    pub mark: Option<WorldPos>,
    /// Who the line speaks of stands there: the fog lifts, or the arrow would
    /// point at the dark.
    pub lit: Option<WorldPos>,
    /// The spot of the window its tip stands on.
    pub tip: Option<Vec2>,
    /// The middle of its picture.
    picture: Option<Vec2>,
    /// The place is out of view: the arrow stands at the edge.
    pub off_screen: bool,
}

/// A next step that no mission gives: the skirmish names its own.
#[derive(Resource, Default, PartialEq)]
pub struct FreeGoal(pub Option<FreeStep>);

/// A Claude commands: which key to press is for nobody then, and its own plan
/// stands under the goal (`plan_line.rs`).
#[derive(Resource, Default, PartialEq)]
pub struct Commanded(pub bool);

#[derive(Clone, PartialEq)]
pub struct FreeStep {
    pub text: String,
    pub hint: String,
    pub mark: Option<WorldPos>,
}

impl GoalLine {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn hint(&self) -> &str {
        &self.hint
    }

    /// The place it points at, when a finger is on the picture of the arrow.
    pub fn on_arrow(&self, finger: Vec2) -> Option<WorldPos> {
        let picture = self.picture?;
        self.mark.filter(|_| picture.distance(finger) < ARROW_TOUCH)
    }

    /// The far place, when the pointer is on the arrow that points out of view.
    pub fn beyond(&self, pointer: Vec2) -> Option<WorldPos> {
        let on_it = self.off_screen && self.tip?.distance(pointer) < ARROW_REACH;
        self.mark.filter(|_| on_it)
    }
}

pub fn spawn_goals(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let pictures = GoalPictures {
        left_button: images.add(mouse_picture(false)),
        right_button: images.add(mouse_picture(true)),
    };
    let arrow = images.add(arrow_picture());
    commands
        .spawn((GoalStrip, kit::strip(45)))
        .with_child((
            GoalPanel,
            Node {
                margin: UiRect::top(Val::Px(10.0)),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                border: UiRect::bottom(Val::Px(3.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(kit::PANEL),
            BorderColor::all(kit::GOLD),
            Visibility::Hidden,
            children![
                (
                    GoalText,
                    kit::Letters(20.0, 16.0),
                    kit::label("", 20.0, kit::INK),
                    TextLayout::new_with_justify(Justify::Center),
                ),
                (
                    GoalHintRow,
                    Node {
                        column_gap: Val::Px(8.0),
                        align_items: AlignItems::Center,
                        max_width: Val::Percent(100.0),
                        ..default()
                    },
                    children![
                        (
                            HintMouse,
                            ImageNode::new(pictures.left_button.clone()),
                            Node {
                                width: Val::Px(15.0),
                                height: Val::Px(20.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ),
                        (GoalHint, kit::Letters(15.0, 13.0), kit::label("", 15.0, kit::GOLD)),
                    ],
                ),
            ],
        ));
    commands.spawn((
        GoalArrow,
        ImageNode::new(arrow),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(44.0),
            height: Val::Px(44.0),
            ..default()
        },
        UiTransform::default(),
        Visibility::Hidden,
        ZIndex(44),
    ));
    commands.spawn((
        MissionTitle,
        kit::Letters(34.0, 26.0),
        kit::label("", 34.0, kit::INK),
        TextLayout::new_with_justify(Justify::Center),
        TextShadow::default(),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            right: Val::Px(12.0),
            ..default()
        },
        Visibility::Hidden,
        ZIndex(43),
    ));
    commands.insert_resource(pictures);
}

/// What the world shows of a goal: counts and places.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Field<'w, 's> {
    clock: Res<'w, SimClock>,
    waves: Res<'w, WaveTracker>,
    units: Query<
        'w,
        's,
        (
            &'static Position,
            &'static Owner,
            Option<&'static WaveMember>,
            Has<cc_core::components::Selected>,
        ),
        (With<UnitType>, Without<Dead>, Without<Backdrop>),
    >,
    fallen: Query<'w, 's, (&'static HeroIdentity, &'static Position), (With<Downed>, Without<Dead>)>,
    base: Base<'w, 's>,
    standing: Query<
        'w,
        's,
        (&'static UnitType, &'static Owner),
        (Without<Dead>, Without<Downed>, Without<Backdrop>, Without<Load>),
    >,
}

impl Field<'_, '_> {
    /// The living hostile unit nearest to the player's own that `wanted` picks.
    fn nearest_foe(&self, wanted: impl Fn(Option<&WaveMember>) -> bool) -> Option<WorldPos> {
        let mine: Vec<WorldPos> = self
            .units
            .iter()
            .filter(|(_, o, ..)| o.player_id == LOCAL_PLAYER)
            .map(|(p, ..)| p.world)
            .collect();
        self.units
            .iter()
            .filter(|(_, o, wave, _)| o.player_id != LOCAL_PLAYER && wanted(*wave))
            .map(|(p, ..)| p.world)
            .min_by_key(|p| mine.iter().map(|m| m.distance_squared(*p)).min())
    }

    /// The player's workers, where no fighter of theirs stands.
    fn who_can_help(&self) -> Option<&'static str> {
        let mut worker = None;
        for kind in self.standing.iter().filter(|(_, o)| o.player_id == LOCAL_PLAYER).map(|(u, _)| u.kind) {
            if !kind.is_worker() {
                return None;
            }
            worker = Some(Who::Kind(kind).name());
        }
        worker
    }

    fn place(&self, mark: &GuideMark) -> Option<WorldPos> {
        match mark {
            GuideMark::Pos(tile) => Some(WorldPos::from_grid(*tile)),
            GuideMark::Wave(id) => {
                let of_it = |w: Option<&WaveMember>| w.is_some_and(|w| &w.wave_id == id);
                // It may be somebody of the player's, to look after.
                let friend = || self.units.iter().find(|(_, o, w, _)| o.player_id == LOCAL_PLAYER && of_it(*w));
                self.nearest_foe(of_it).or_else(|| friend().map(|(p, ..)| p.world))
            }
            GuideMark::House(kind) => self.base.house(*kind),
            GuideMark::Nowhere => None,
        }
    }

    /// How far along a condition is, as a player counts it: "3 left", "0:12".
    fn count(&self, condition: &TriggerCondition, campaign: &CampaignState) -> Option<String> {
        match condition {
            TriggerCondition::WaveEliminated(id) => {
                let (total, alive) = self.waves.waves.get(id)?;
                (*total > 1).then(|| format!("{alive} left"))
            }
            TriggerCondition::EnemyKillCount(n) => {
                (*n > 1).then(|| format!("{}/{n}", campaign.enemy_kill_count.min(*n)))
            }
            TriggerCondition::AfterTrigger { id, ticks } => {
                let left = (campaign.fired_at.get(id)? + ticks).saturating_sub(self.clock.tick);
                Some(minutes(left))
            }
            // It goes off by itself a while after something else did.
            TriggerCondition::TriggerFired(id) => {
                let mission = campaign.current_mission.as_ref()?;
                let when = &mission.triggers.iter().find(|t| t.id == *id)?.condition;
                matches!(when, TriggerCondition::AfterTrigger { .. }).then(|| self.count(when, campaign))?
            }
            // Of all who are there, also when fewer will do.
            TriggerCondition::Selected(n) => {
                let mine = || self.units.iter().filter(|(_, o, ..)| o.player_id == LOCAL_PLAYER);
                let picked = mine().filter(|(.., picked)| *picked).count();
                Some(format!("{picked}/{}", mine().count().max(*n as usize)))
            }
            TriggerCondition::UnitsAt { player, position, radius, at_least } if *at_least > 1 => {
                let there = self.units.iter().filter(|(p, o, ..)| {
                    let at = p.world.to_grid();
                    o.player_id == *player
                        && (at.x - position.x).abs() <= *radius
                        && (at.y - position.y).abs() <= *radius
                });
                Some(format!("{}/{at_least}", there.count().min(*at_least as usize)))
            }
            TriggerCondition::Built { kind, near, radius, at_least, begun } if *at_least > 1 => {
                let n = self.base.built(*kind, *near, *radius, *begun);
                Some(format!("{}/{at_least}", n.min(*at_least)))
            }
            TriggerCondition::Has { kinds, at_least } if *at_least > 1 => {
                Some(format!("{}/{at_least}", self.base.has(kinds).min(*at_least)))
            }
            TriggerCondition::Counter { name, op: CmpOp::Ge, value } if *value > 1 => {
                let now = campaign.counters.get(name).copied().unwrap_or(0).min(*value);
                // What is counted up to a hundred is a share of the whole.
                Some(if *value == 100 { format!("{now}%") } else { format!("{now}/{value}") })
            }
            TriggerCondition::Working(n) if *n > 1 => {
                Some(format!("{}/{n}", self.base.working().min(*n)))
            }
            // Several waves are one number: how many of all of them are left.
            TriggerCondition::All(cs)
                if cs.iter().all(|c| matches!(c, TriggerCondition::WaveEliminated(_))) =>
            {
                let waves = cs.iter().filter_map(|c| match c {
                    TriggerCondition::WaveEliminated(id) => Some(id),
                    _ => None,
                });
                // Those who are still to come as well: "5 left" must not become 13.
                let coming = |id: &String| {
                    let waves = campaign.current_mission.iter().flat_map(|m| &m.enemy_waves);
                    waves.filter(|w| w.wave_id == *id).map(|w| w.units.len() as u32).sum::<u32>()
                };
                let left: u32 =
                    waves.map(|id| self.waves.waves.get(id).map_or_else(|| coming(id), |w| w.1)).sum();
                (left > 0).then(|| format!("{left} left"))
            }
            TriggerCondition::All(cs) => cs.iter().find_map(|c| self.count(c, campaign)),
            // The first way is the one the step speaks of.
            TriggerCondition::Any(cs) => self.count(cs.first()?, campaign),
            _ => None,
        }
    }
}

/// Whom one is to click is not in sight: the arrow stands for them.
fn by_the_arrow(hint: String) -> String {
    const CLICK: &str = "Right-click ";
    let Some(whom) = hint.strip_prefix(CLICK).filter(|_| !hint.contains("arrow")) else { return hint };
    let rest = whom.find([':', ',']).map_or("", |at| &whom[at..]);
    format!("{CLICK}the arrow{rest}")
}

fn minutes(ticks: u64) -> String {
    let secs = ticks.div_ceil(10);
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// What to say when the mission gives no steps: its first open objective.
fn open_objective(
    mission: &MissionDefinition,
    campaign: &CampaignState,
    field: &Field,
) -> Option<(String, Option<WorldPos>)> {
    let open = mission.objectives.iter().find(|o| {
        o.primary
            && !matches!(o.condition, ObjectiveCondition::HeroDied(_))
            && !campaign.objective_status.iter().any(|s| s.id == o.id && s.completed)
    })?;
    let mut text = open.description.clone();
    let mark = match &open.condition {
        ObjectiveCondition::HeroReachesPos { position, .. } => {
            Some(WorldPos::from_grid(*position))
        }
        ObjectiveCondition::EliminateWave(id) => {
            field.nearest_foe(|w| w.is_some_and(|w| &w.wave_id == id))
        }
        ObjectiveCondition::EliminateAll | ObjectiveCondition::KillCount(_) => {
            field.nearest_foe(|_| true)
        }
        ObjectiveCondition::Survive(until) => {
            text = format!("{text}  {}", minutes(until.saturating_sub(field.clock.tick)));
            None
        }
        ObjectiveCondition::HeroDied(_) | ObjectiveCondition::Manual => None,
    };
    Some((text, mark))
}

/// Keep the goal free of what a small window has in its upper corners: what the
/// player owns or the small map on the left, the menu button on the right.
pub fn place_goal(
    fit: Res<kit::Fit>,
    window: Single<&Window>,
    scale: Res<UiScale>,
    purse: Query<(&ComputedNode, &InheritedVisibility), With<super::resource_bar::ResourceBarRoot>>,
    mut head: ResMut<Head>,
    mut strip: Query<&mut Node, (With<GoalStrip>, Without<GoalPanel>)>,
    mut panel: Query<(&mut Node, &ComputedNode), With<GoalPanel>>,
) {
    let Ok((mut node, laid_out)) = panel.single_mut() else {
        return;
    };
    let size = |node: &ComputedNode| node.size() * node.inverse_scale_factor();
    let owned = purse.iter().next().filter(|(_, seen)| seen.get()).map_or(Vec2::ZERO, |(n, _)| size(n));
    let menu = if fit.fingers { kit::FINGER + 16.0 } else { 12.0 };
    let (sides, widest, top, gap) = if fit.low {
        let map = crate::renderer::minimap::drawn_size(*fit).x + 2.0 * crate::renderer::minimap::PADDING;
        let left = owned.x.max(map) + 16.0;
        let widest = 400.0;
        // In the middle of the window if that leaves enough, else beside the corner.
        let right = left.min(window.width() / scale.0 - left - widest).max(menu);
        ((left, right), widest, 6.0, 6.0)
    } else if fit.narrow {
        ((12.0, menu), 560.0, if owned.y > 0.0 { owned.y + 14.0 } else { 6.0 }, 6.0)
    } else {
        ((12.0, 12.0), 560.0, 10.0, 8.0)
    };
    *head = Head { sides, widest, below: top + size(laid_out).y + gap };
    let margin = UiRect::top(Val::Px(top));
    if node.margin != margin || node.max_width != Val::Px(widest) {
        node.margin = margin;
        node.max_width = Val::Px(widest);
        let small = fit.small();
        node.padding = if small { UiRect::axes(Val::Px(10.0), Val::Px(5.0)) } else { UiRect::axes(Val::Px(16.0), Val::Px(9.0)) };
        node.row_gap = Val::Px(if small { 1.0 } else { 4.0 });
    }
    let (left, right) = (Val::Px(sides.0), Val::Px(sides.1));
    for mut strip in &mut strip {
        if (strip.padding.left, strip.padding.right) != (left, right) {
            (strip.padding.left, strip.padding.right) = (left, right);
        }
    }
}

/// Say what to do now.
pub fn update_goals(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    (free, scene, fit, commanded): (Res<FreeGoal>, Res<super::stage::InScene>, Res<kit::Fit>, Res<Commanded>),
    unproven: Query<(), With<Unproven>>,
    pictures: Res<GoalPictures>,
    field: Field,
    mut goal: ResMut<GoalLine>,
    mut panel: Query<(&mut Visibility, &mut BorderColor), With<GoalPanel>>,
    mut text_q: Query<(&mut Text, &mut TextColor), With<GoalText>>,
    mut hint_q: Query<&mut Text, (With<GoalHint>, Without<GoalText>)>,
    mut hint_row: Query<&mut Node, (With<GoalHintRow>, Without<HintMouse>)>,
    mut mouse: Query<(&mut ImageNode, &mut Node), With<HintMouse>>,
) {
    let Ok((mut vis, mut border)) = panel.single_mut() else {
        return;
    };
    let mission = campaign
        .current_mission
        .as_ref()
        .filter(|m| campaign.phase == CampaignPhase::InMission && !is_dream_mission(&m.mutators))
        .filter(|_| !explore.as_ref().is_some_and(|e| e.is_scene));
    // A scene one walks through names its own next step, like a skirmish.
    let free = explore.as_ref().and_then(|e| e.goal.clone()).or_else(|| free.0.clone());
    if mission.is_none() && free.is_none() {
        kit::show(&mut vis, false);
        *goal = GoalLine::default();
        return;
    }

    goal.ticked -= time.delta_secs();
    let now = (campaign.mission_generation, campaign.guide_end.as_ref().map(|(step, _)| *step));
    if goal.ended != now {
        let new_mission = goal.ended.0 != now.0;
        goal.ended = now;
        goal.lost = None;
        goal.ticked = match campaign.guide_end.as_ref().map(|(_, how)| how) {
            _ if new_mission => 0.0,
            Some(StepEnd::Done) => TICKED_SECS,
            Some(StepEnd::Lost(what)) => {
                goal.lost = Some(what.clone());
                LOST_SECS
            }
            // Something came between: what to do about that stands there at once.
            _ => 0.0,
        };
    }

    let step = mission
        .and_then(|m| m.guide.get(campaign.guide_step))
        .filter(|_| campaign.guide_shown)
        .map(|s| s.as_shown(campaign.guide_hint));
    let step = step.as_ref();
    // Always in the same order, or the line flickers between two of them.
    let mut fallen: Vec<_> = field.fallen.iter().collect();
    fallen.sort_by_key(|(hero, _)| (hero.hero_id != HeroId::Kelpie, hero_data(hero.hero_id).name));
    let mut count = None;
    let mut house = false;
    let (text, hint, mark) = if let Some(step) = free.filter(|_| mission.is_none()) {
        (step.text, step.hint, step.mark)
    } else if campaign.won_at.is_some() {
        ("Mission complete".to_string(), String::new(), None)
    } else if goal.ticked > 0.0 {
        (goal.lost.clone().unwrap_or(goal.text.clone()), String::new(), None)
    } else if let Some((first, at)) = fallen.first() {
        let name = hero_data(first.hero_id).name;
        // Who is left when no fighter stands any more: a worker can help as well.
        let hint = match field.who_can_help() {
            Some(worker) => format!("A {worker} can help: press V, right-click the arrow"),
            None => format!("Stand by {name}, and no enemy near"),
        };
        let down = match &fallen[..] {
            [_, (other, _)] => format!("{name} and {} are down", hero_data(other.hero_id).name),
            [_, _, _, ..] => format!("{name} and {} others are down", fallen.len() - 1),
            _ => format!("{name} is down"),
        };
        (down, hint, Some(at.world))
    } else if let Some(step) = step {
        count = field.count(&step.done, &campaign);
        let mark = step.marks().into_iter().find_map(|m| Some((field.place(&m)?, m)));
        house = matches!(mark, Some((_, GuideMark::House(_))));
        (step.text.clone(), step.hint.clone(), mark.map(|(at, _)| at))
    } else if let Some(mission) = mission.filter(|m| m.guide.is_empty()) {
        let (text, mark) = open_objective(mission, &campaign, &field).unwrap_or_default();
        (text, String::new(), mark)
    } else {
        Default::default()
    };
    // What to do next waits until the scene is over.
    let scene = scene.0;
    kit::show(&mut vis, !text.is_empty() && !scene);
    goal.mark = mark.filter(|_| !scene);
    goal.house = house;
    goal.site = step.is_some_and(|s| {
        let mut asks = false;
        s.done.visit(&mut |c| asks |= matches!(c, TriggerCondition::Built { .. }));
        asks
    });
    // Where some of them are made up, not knowing is the point.
    let speaks_of = step.and_then(|s| s.mark()).is_some_and(|m| matches!(m, GuideMark::Wave(_)));
    goal.lit = goal.mark.filter(|_| speaks_of && unproven.is_empty());
    if fallen.is_empty() {
        goal.text = text.clone();
        goal.hint = hint.clone();
    }

    let lost = goal.ticked > 0.0 && goal.lost.is_some();
    let done = mission.is_some() && !lost && (campaign.won_at.is_some() || goal.ticked > 0.0);
    border.set_all(if lost { kit::RED } else if done { kit::ACCENT } else if !fallen.is_empty() { kit::RED } else { kit::GOLD });
    if let Ok((mut line, mut color)) = text_q.single_mut() {
        // "Done: Mission complete" says it twice.
        let ticked = done && goal.ticked > 0.0 && campaign.won_at.is_none();
        let full = match (ticked, count) {
            (true, _) => format!("Done: {text}"),
            (false, Some(count)) => format!("{text}  {count}"),
            (false, None) => text,
        };
        let full = if fit.fingers { kit::finger_words(&full) } else { full };
        kit::put(&mut line, &full);
        color.0 = if lost { kit::RED } else if done { kit::ACCENT } else { kit::INK };
    }
    let hint = match () {
        _ if commanded.0 => String::new(),
        _ if speaks_of && goal.off_screen => by_the_arrow(hint),
        _ => hint,
    };
    if let Ok(mut line) = hint_q.single_mut() {
        kit::put(&mut line, &if fit.fingers { kit::finger_words(&hint) } else { hint.clone() });
    }
    if let Ok(mut row) = hint_row.single_mut() {
        let display = if hint.is_empty() { Display::None } else { Display::Flex };
        if row.display != display {
            row.display = display;
        }
    }
    if let Ok((mut image, mut node)) = mouse.single_mut() {
        let click = hint.to_lowercase();
        let right = click.starts_with("right-click");
        let shown =
            !fit.fingers && (right || click.starts_with("click") || click.starts_with("drag"));
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let picture = if right { &pictures.right_button } else { &pictures.left_button };
        if image.image != *picture {
            image.image = picture.clone();
        }
    }
}

/// Hold the arrow over its place, or at the edge of the window on the way
/// there.
pub fn point_the_arrow(
    time: Res<Time<Real>>,
    mut goal: ResMut<GoalLine>,
    map: Res<MapResource>,
    (scale, fit): (Res<UiScale>, Res<kit::Fit>),
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    panel: Query<&ComputedNode, With<GoalPanel>>,
    unit_panel: Query<(&ComputedNode, &UiGlobalTransform), With<PanelBody>>,
    talk: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<super::dialogue::DialogueRoot>>,
    explore: Option<Res<ExploreState>>,
    mut arrow: Query<(&mut Node, &mut UiTransform, &mut Visibility), With<GoalArrow>>,
) {
    let Ok((mut node, mut turn, mut vis)) = arrow.single_mut() else {
        return;
    };
    let (camera, eye) = *camera;
    let at = goal.mark.and_then(|mark| {
        camera.world_to_viewport(eye, on_ground(&map.map, mark).extend(0.0)).ok()
    });
    kit::show(&mut vis, at.is_some());
    goal.tip = at;
    let Some(at) = at else {
        goal.picture = None;
        goal.off_screen = false;
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let head = panel.iter().next().map_or(0.0, |p| p.size().y * p.inverse_scale_factor() + 16.0);
    // And under what is being said.
    let said = talk.iter().next().filter(|(.., seen)| seen.get()).map_or(0.0, |(node, at, _)| {
        (at.translation.y + node.size().y / 2.0) / window.scale_factor()
    });
    let least = Vec2::new(EDGE, EDGE + said.max(head * scale.0));
    // Over the panel of the selected units: a click on that is no order.
    let floor = unit_panel.iter().next().filter(|(node, _)| node.size().y > 0.0).map_or(
        size.y - if fit.low { 60.0 } else { 90.0 },
        |(node, at)| (at.translation.y - node.size().y / 2.0) / window.scale_factor(),
    );
    // And clear of the small map, where that stands over the panel.
    let free = fit.free(&window);
    let floor = if fit.narrow { floor.min(size.y / 2.0 - free.middle.y + free.size.y / 2.0 + EDGE / 2.0) } else { floor };
    let most = Vec2::new(size.x - EDGE, floor - EDGE).max(least);
    let on_screen = at.cmpge(least).all() && at.cmple(most).all();
    let bob = (time.elapsed_secs() * 5.0).sin() * 5.0;
    // Out of view: where the straight way there leaves the window.
    let (center, half) = ((least + most) / 2.0, (most - least) / 2.0);
    let way = at - center;
    let share = (half / way.abs().max(Vec2::splat(0.01))).min_element();
    let edge = center + way * share;
    goal.off_screen = !on_screen;
    if !on_screen {
        goal.tip = Some(edge);
    }
    // In a scene it points at a thing or a person, and not at the ground.
    let above = if explore.is_some_and(|e| e.is_scene) { 68.0 } else { 40.0 };
    let (tip, rotation) = if on_screen {
        (at - Vec2::new(0.0, above * scale.0 - bob), Rot2::IDENTITY)
    } else {
        let way = way.normalize_or(Vec2::Y);
        // The picture points down.
        (edge + way * bob, Rot2::radians(way.y.atan2(way.x) - std::f32::consts::FRAC_PI_2))
    };
    goal.picture = Some(tip);
    let corner = tip / scale.0 - Vec2::splat(22.0);
    node.left = Val::Px(corner.x);
    node.top = Val::Px(corner.y);
    turn.rotation = rotation;
}

/// Food and supply mean nothing in a mission where nothing can be bought.
pub fn hide_idle_resource_bar(
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    purses: Res<PlayerResources>,
    mut bar: Query<&mut Visibility, With<super::resource_bar::ResourceBarRoot>>,
) {
    if explore.is_some_and(|e| e.is_scene) {
        return;
    }
    let shop = campaign.current_mission.as_ref().is_none_or(|m| {
        m.player_setup.buildings.iter().any(|b| {
            b.player_id == LOCAL_PLAYER && !building_stats(b.kind).can_produce.is_empty()
        })
    });
    let purse = purses.players.get(LOCAL_PLAYER as usize);
    let owns = campaign.current_mission.is_none()
        || purse.is_some_and(|p| p.food + p.gpu_cores + p.nfts > 0);
    for mut vis in bar.iter_mut() {
        kit::show(&mut vis, shop && owns);
    }
}

/// The mission's name over the map while it begins. A scene one walks through
/// begins with its own cards and talk.
pub fn show_title(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    goal: Res<GoalLine>,
    mut left: Local<f32>,
    mut told: Local<u64>,
    fit: Res<kit::Fit>,
    mut title: Query<(&mut Text, &mut TextColor, &mut TextShadow, &mut Visibility, &mut Node), With<MissionTitle>>,
) {
    let Ok((mut text, mut color, mut shadow, mut vis, mut node)) = title.single_mut() else {
        return;
    };
    // Held upright the small map stands lower down.
    let top = Val::Percent(if fit.narrow && !fit.low { 47.0 } else { 66.0 });
    if node.top != top {
        node.top = top;
    }
    let scene = explore.is_some_and(|e| e.is_scene);
    let playing = campaign.phase == CampaignPhase::InMission && !goal.text.is_empty() && !scene;
    if playing && *told != campaign.mission_generation {
        *told = campaign.mission_generation;
        *left = TITLE_SECS;
        if let Some(mission) = &campaign.current_mission {
            kit::put(&mut text, &mission.name.to_uppercase());
        }
    }
    *left -= time.delta_secs();
    kit::show(&mut vis, playing && *left > 0.0);
    if *left > 0.0 {
        let alpha = (*left / 0.8).min(1.0);
        color.0 = kit::INK.with_alpha(alpha);
        shadow.color = Color::BLACK.with_alpha(alpha * 0.8);
    }
}

// ---------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------

/// Paint a picture by asking for the colour at every point, four times a
/// pixel for smooth edges. Points run from 0 to 1.
fn paint(width: u32, height: u32, at: impl Fn(Vec2) -> [f32; 4]) -> Image {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0.0; 4];
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let p = Vec2::new(
                    (x as f32 + dx) / width as f32,
                    (y as f32 + dy) / height as f32,
                );
                let [r, g, b, a] = at(p);
                sum = [sum[0] + r * a, sum[1] + g * a, sum[2] + b * a, sum[3] + a];
            }
            let alpha = sum[3].max(0.001);
            data.extend(sum[..3].iter().map(|c| (c / alpha * 255.0) as u8));
            data.push((sum[3] / 4.0 * 255.0) as u8);
        }
    }
    let size = Extent3d { width, height, depth_or_array_layers: 1 };
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

const CLEAR: [f32; 4] = [0.0; 4];
const DARK: [f32; 4] = [0.05, 0.06, 0.09, 1.0];
const YELLOW: [f32; 4] = [1.0, 0.82, 0.3, 1.0];

/// An arrow pointing down, yellow with a dark rim.
fn arrow_picture() -> Image {
    let inside = |p: Vec2, grow: f32| {
        let shaft = (p.x - 0.5).abs() < 0.13 + grow && p.y > 0.12 - grow && p.y < 0.5;
        let head = p.y > 0.42 - grow
            && (p.x - 0.5).abs() < (0.9 + grow * 1.4 - p.y) * 0.72
            && p.y < 0.92 + grow;
        shaft || head
    };
    paint(88, 88, move |p| match (inside(p, 0.0), inside(p, 0.055)) {
        (true, _) => YELLOW,
        (false, true) => DARK,
        _ => CLEAR,
    })
}

/// A computer mouse with its left or right button lit.
fn mouse_picture(right: bool) -> Image {
    paint(45, 60, move |p| {
        // A rounded box: distance to its edge in units of the width.
        let q = (Vec2::new(p.x - 0.5, (p.y - 0.5) * 4.0 / 3.0)).abs() - Vec2::new(0.08, 0.24);
        let edge = q.max(Vec2::ZERO).length() - 0.36;
        if edge > 0.0 {
            return CLEAR;
        }
        let buttons = p.y < 0.45;
        let line = (p.y - 0.45).abs() < 0.02 || buttons && (p.x - 0.5).abs() < 0.03;
        if edge > -0.06 || line {
            [0.75, 0.80, 0.85, 1.0]
        } else if buttons && (p.x > 0.5) == right {
            YELLOW
        } else {
            [0.13, 0.16, 0.21, 1.0]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: "Beat the fourteen. Tap them", and no mouse far and wide. A
    /// player waited most of a minute before he followed the arrow.
    #[test]
    fn who_is_out_of_sight_is_reached_by_the_arrow() {
        let said = |hint: &str| by_the_arrow(hint.to_string());
        assert_eq!(said("Right-click them: Hissers spit from afar"), "Right-click the arrow: Hissers spit from afar");
        assert_eq!(said("Right-click a mouse, or stand in their way"), "Right-click the arrow, or stand in their way");
        assert_eq!(said("Right-click the arrow once the patrol walks away"), "Right-click the arrow once the patrol walks away");
        assert_eq!(said("Press V for everybody, then G, and click them"), "Press V for everybody, then G, and click them");
    }
}
