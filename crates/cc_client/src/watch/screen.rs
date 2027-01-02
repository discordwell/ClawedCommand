//! Beside a battle that is watched: what Claude thinks, with the clock, its
//! lieutenants by name as they come and go, and under it the few buttons there
//! are. At the end how it came out.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::text::LineBreak;
use bevy::ui::{FocusPolicy, UiSystems, Val2};

use cc_sim::record::{Line, Record, Replay};
use cc_sim::resources::{GameState, SimClock};

use super::pace::Pace;
use super::{Follows, Watch, Watching, clock, over};
use crate::mission_loader::{MissionRequest, PendingMissionRequest};
use crate::orders_given::{Given, look_at_orders};
use crate::renderer::camera::View;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::minimap::MinimapNode;
use crate::renderer::selection::CLAUDE;
use crate::ui::kit::{self, Fit};
use crate::ui::lieutenants::deeds::{Deeds, Names};
use crate::ui::lieutenants::{BLINK_SECS, DOT};
use crate::ui::resource_bar::ResourceBarRoot;

/// What is on the screen while somebody watches. Every other panel is for
/// playing, and makes way.
#[derive(Component)]
struct Stays;

#[derive(Component)]
struct SidePanel;
/// What is left out of the panel when it is folded.
#[derive(Component)]
struct Folds;
#[derive(Component)]
struct Bar;
#[derive(Component)]
struct EndCard;
#[derive(Component)]
struct Lieutenants;
/// Blinks with each order of this one.
#[derive(Component)]
struct Dot(String);
/// What this one is doing.
#[derive(Component)]
struct Does(String);

#[derive(Component, Clone, Copy, PartialEq)]
enum Words {
    Clock,
    /// The last thing it said, and the one before.
    Now,
    Before,
    /// What its last call did.
    Did,
    Fold,
    Pause,
    Title,
    Took,
    Last,
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Press {
    Fold,
    Pause,
    Pace(Pace),
    Follow,
    Leave,
    Another,
    LetClaude,
}

const PACES: [(Pace, &str); 4] =
    [(Pace::Auto, "Auto"), (Pace::Times(1.0), "1x"), (Pace::Times(2.0), "2x"), (Pace::Times(4.0), "4x")];

/// The panel's width beside the map, in the units of the screens.
const WIDE: f32 = 330.0;
const WIDE_LOW: f32 = 290.0;
/// Its height under the map on a phone held upright, with the buttons.
const HIGH: f32 = 236.0;
/// The buttons alone.
const BAR: f32 = 56.0;
/// So long what a call did stands there, and who came or left, in ticks.
const A_WHILE: u64 = 60;
/// So long one sees the last house fall before the card comes, in seconds.
const LAST_LOOK: f32 = 2.2;
/// Far out of every window.
const AWAY: Val2 = Val2::px(-20000.0, 0.0);

pub fn register(app: &mut App) {
    app.init_resource::<Reading>().add_systems(
        Update,
        (
            open.run_if(resource_added::<Watching>),
            (fit_panel, read, write, show_lieutenants, press, show_the_end).run_if(resource_exists::<Watching>),
        )
            .chain()
            .after(look_at_orders),
    )
    .add_systems(Update, close.run_if(resource_removed::<Watching>))
    .add_systems(PostUpdate, make_way.before(UiSystems::Layout));
}

/// The middle of what the panel leaves free, as seen from the middle of the
/// window, in pixels, y up.
pub fn free_middle(fit: &Fit, window: &Window, folded: bool) -> Vec2 {
    let scale = kit::scale_for(window.width(), window.height());
    let (aside, under) = match (folded, fit.narrow && !fit.low) {
        (true, _) => (0.0, BAR),
        (_, true) => (0.0, HIGH),
        _ => (if fit.low { WIDE_LOW } else { WIDE }, BAR),
    };
    Vec2::new(-aside, under) * scale / 2.0
}

fn button(press: Press) -> impl Bundle {
    (
        press,
        Button,
        kit::PLAIN,
        Node {
            padding: UiRect::axes(Val::Px(11.0), Val::Px(9.0)),
            min_width: Val::Px(40.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(kit::BUTTON),
    )
}

fn open(mut commands: Commands, replay: Res<Replay>, images: Res<MarkImages>, mut reading: ResMut<Reading>) {
    *reading = Reading::default();
    commands
        .spawn((
            Stays,
            SidePanel,
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(7.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(kit::PANEL),
            ZIndex(44),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() })
                .with_children(|head| {
                    head.spawn((
                        ImageNode { image: images.paw.clone(), color: CLAUDE, ..default() },
                        Node { width: Val::Px(20.0), height: Val::Px(20.0), flex_shrink: 0.0, ..default() },
                    ));
                    let one_line = TextLayout { linebreak: LineBreak::NoWrap, ..default() };
                    head.spawn((kit::label(replay.record.who.clone(), 14.0, kit::INK), one_line.clone()));
                    let clock = Node { flex_grow: 1.0, ..default() };
                    head.spawn((Words::Clock, kit::label("", 12.0, kit::FAINT), one_line, clock));
                    head.spawn((
                        Press::Fold,
                        Button,
                        kit::PLAIN,
                        Node {
                            width: Val::Px(30.0),
                            height: Val::Px(26.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(kit::BUTTON),
                        children![(Words::Fold, kit::label("-", 16.0, kit::INK))],
                    ));
                });
            let column = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(7.0), ..default() };
            panel.spawn((Folds, column)).with_children(|body| {
                body.spawn((Words::Now, kit::label("", 16.0, kit::INK)));
                body.spawn((Words::Did, kit::label("", 13.0, CLAUDE.mix(&Color::WHITE, 0.45))));
                body.spawn((Words::Before, kit::label("", 13.0, kit::FAINT)));
                let rows = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), ..default() };
                body.spawn((Lieutenants, rows));
            });
        });

    commands.spawn((Stays, kit::strip(45), Bar)).with_children(|strip| {
        strip.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
            row.spawn((button(Press::Pause), children![(Words::Pause, kit::label("Pause", 15.0, kit::INK))]));
            for (pace, name) in PACES {
                row.spawn((button(Press::Pace(pace)), children![kit::label(name, 15.0, kit::INK)]));
            }
            row.spawn((button(Press::Follow), children![kit::label("Follow", 15.0, kit::INK)]));
            row.spawn((button(Press::Leave), children![kit::label("Leave", 15.0, kit::INK)]));
        });
    });

    commands.spawn((Stays, EndCard, kit::screen(Color::srgba(0.0, 0.0, 0.0, 0.55), 131), FocusPolicy::Block)).with_children(|root| {
        root.spawn(kit::card(460.0)).with_children(|card| {
            card.spawn((Words::Title, kit::label("", 34.0, kit::GOLD)));
            card.spawn((Words::Took, kit::label("", 17.0, kit::INK)));
            card.spawn((Words::Last, kit::label("", 15.0, kit::FAINT)));
            let row = Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(10.0),
                row_gap: Val::Px(10.0),
                margin: UiRect::top(Val::Px(8.0)),
                ..default()
            };
            card.spawn(row).with_children(|row| {
                row.spawn(kit::button(Press::Another, "Watch another", kit::PLAIN));
                // Only a page has the line to copy.
                if cfg!(all(target_arch = "wasm32", feature = "wasm-agent")) {
                    row.spawn(kit::button(Press::LetClaude, "Let your Claude command", kit::MAIN));
                }
            });
        });
    });
}

fn close(mut commands: Commands, all: Query<Entity, With<Stays>>) {
    for entity in &all {
        commands.entity(entity).despawn();
    }
}

/// What is for playing goes out of the window, and comes back.
#[allow(clippy::type_complexity)]
fn make_way(
    watching: Option<Res<Watching>>,
    mut roots: Query<
        &mut UiTransform,
        (With<Node>, Without<ChildOf>, Without<Stays>, Without<MinimapNode>, Without<ResourceBarRoot>),
    >,
) {
    let away = watching.is_some();
    for mut place in &mut roots {
        if (place.translation == AWAY) != away {
            place.translation = if away { AWAY } else { Val2::ZERO };
        }
    }
}

fn fit_panel(
    fit: Res<Fit>,
    (watching, follows): (Res<Watching>, Res<Follows>),
    mut panel: Single<&mut Node, With<SidePanel>>,
    mut bar: Single<&mut Node, (With<Bar>, Without<SidePanel>)>,
    mut body: Single<&mut Node, (With<Folds>, Without<SidePanel>, Without<Bar>)>,
    mut buttons: Query<(&Press, &mut Node), (Without<SidePanel>, Without<Bar>, Without<Folds>)>,
) {
    if !fit.is_changed() && !watching.is_changed() && !follows.is_changed() {
        return;
    }
    let under = fit.narrow && !fit.low;
    let edge = Val::Px(if fit.small() { 6.0 } else { 10.0 });
    panel.right = edge;
    (panel.left, panel.width) = match under {
        true => (edge, Val::Auto),
        false => (Val::Auto, Val::Px(if fit.low { WIDE_LOW } else { WIDE })),
    };
    // Under the map it stands over the buttons, and beside it at the top.
    (panel.top, panel.bottom) = if under { (Val::Auto, Val::Px(BAR + 6.0)) } else { (edge, Val::Auto) };
    bar.bottom = edge;
    body.display = if watching.folded { Display::None } else { Display::Flex };
    for (press, mut node) in &mut buttons {
        match press {
            Press::Another | Press::LetClaude => {}
            Press::Fold => node.height = Val::Px(if fit.fingers { 36.0 } else { 26.0 }),
            // While it follows there is nothing to bring back.
            Press::Follow if follows.0 => node.display = Display::None,
            _ => {
                node.display = Display::Flex;
                node.padding = UiRect::axes(Val::Px(if fit.narrow { 8.0 } else { 11.0 }), Val::Px(9.0));
                node.min_height = Val::Px(fit.button(38.0));
            }
        }
    }
}

/// Everything it said, each with its tick.
fn said(record: &Record) -> impl DoubleEndedIterator<Item = (u64, &str)> {
    record.lines.iter().filter_map(|(tick, line)| match line {
        Line::Says(text) | Line::Plans(text) => Some((*tick, text.as_str())),
        _ => None,
    })
}

/// A line stands at least so long, in seconds, however fast the battle goes.
const READ: f32 = 3.0;
/// What it said within so many ticks is one thing in two lines.
const ONE_THING: u64 = 10;

/// The line one reads.
#[derive(Resource, Default)]
pub struct Reading {
    /// It is the so-manieth it said.
    line: usize,
    at: u64,
    since: f32,
}

impl Reading {
    /// How fast the battle may go, so that this line has its time before the
    /// next one comes.
    pub fn lets(&self, record: &Record, now: u64) -> f32 {
        let left = READ - self.since;
        let next = said(record).map(|(tick, _)| tick).find(|tick| *tick > now.max(self.at + ONE_THING));
        match next {
            Some(next) if left > 0.0 && self.line > 0 => ((next - now) as f32 / 10.0 / left).max(1.0),
            _ => f32::INFINITY,
        }
    }
}

pub fn read(time: Res<Time<Real>>, now: Res<SimClock>, replay: Res<Replay>, mut reading: ResMut<Reading>) {
    reading.since += time.delta_secs().min(0.1);
    let until_now = || said(&replay.record).take_while(|(tick, _)| *tick <= now.tick);
    let newest = until_now().count();
    let Some((tick, _)) = until_now().last().filter(|_| newest != reading.line) else { return };
    let same = reading.line > 0 && tick < reading.at + ONE_THING;
    if same || reading.line == 0 || reading.since >= READ {
        *reading = Reading { line: newest, at: tick, since: if same { reading.since } else { 0.0 } };
    }
}

fn did(record: &Record, now: u64) -> Option<&str> {
    record.lines.iter().rev().find_map(|(tick, line)| match line {
        Line::Does(text) if *tick <= now && now < tick + A_WHILE => Some(text.as_str()),
        _ => None,
    })
}

fn write(
    replay: Res<Replay>,
    now: Res<SimClock>,
    (watching, fit, reading): (Res<Watching>, Res<Fit>, Res<Reading>),
    mut texts: Query<(&Words, &mut Text, Option<&mut Node>)>,
    mut speeds: Query<(&Press, &mut kit::Shades, &mut BackgroundColor)>,
) {
    let record = &replay.record;
    let read = said(record).take(reading.line).skip(reading.line.saturating_sub(2));
    let read: Vec<String> = read.map(|(tick, text)| format!("{}  {text}", clock(tick))).collect();
    let mut lines = read.into_iter().rev();
    let last = lines.next().unwrap_or_default();
    // Under the map of a phone there is room for the one or for a third lieutenant.
    let crowded = fit.small() && lieutenants(record, now.tick).len() > 2;
    let before = lines.next().filter(|_| !crowded).unwrap_or_default();
    for (words, mut text, node) in &mut texts {
        let new = match words {
            Words::Clock => format!("{} / {}", clock(now.tick.min(record.end.tick)), clock(record.end.tick)),
            Words::Now => last.clone(),
            Words::Before => before.clone(),
            Words::Did => did(record, now.tick).unwrap_or("").to_string(),
            Words::Fold => if watching.folded { "+" } else { "-" }.into(),
            Words::Pause => if watching.paused { "Play" } else { "Pause" }.into(),
            Words::Title | Words::Took | Words::Last => continue,
        };
        // An empty line takes no room.
        if let Some(mut node) = node {
            let display = if new.is_empty() { Display::None } else { Display::Flex };
            if node.display != display {
                node.display = display;
            }
        }
        kit::put(&mut text, &new);
    }
    if watching.is_changed() {
        for (press, mut shades, mut color) in &mut speeds {
            if let Press::Pace(pace) = press {
                *shades = if *pace == watching.pace { kit::MAIN } else { kit::PLAIN };
                color.0 = shades.idle;
            }
        }
    }
}

/// How a lieutenant stands: it is there, it has just come or got another text,
/// or it has just gone.
#[derive(Clone, Copy, PartialEq)]
enum Standing {
    There,
    New,
    Gone,
}

fn lieutenants(record: &Record, now: u64) -> Vec<(String, Standing)> {
    let mut all: Vec<(String, Standing)> = Vec::new();
    for (tick, line) in record.lines.iter().take_while(|(tick, _)| *tick <= now) {
        let fresh = now < tick + A_WHILE;
        let (name, standing) = match line {
            Line::Installs { name, .. } => (name, if fresh { Standing::New } else { Standing::There }),
            Line::Removes { name } => (name, Standing::Gone),
            _ => continue,
        };
        let known = all.iter().position(|(n, _)| n == name);
        match known {
            Some(at) if standing == Standing::Gone && !fresh => drop(all.remove(at)),
            Some(at) => all[at].1 = standing,
            None if standing != Standing::Gone => all.push((name.clone(), standing)),
            None => {}
        }
    }
    all
}

/// What they are doing, from the orders they give.
#[derive(Default)]
struct Works(HashMap<Arc<str>, (Deeds, f32)>);

fn show_lieutenants(
    mut commands: Commands,
    time: Res<Time<Real>>,
    replay: Res<Replay>,
    now: Res<SimClock>,
    names: Names,
    mut given: MessageReader<Given>,
    rows: Single<(Entity, Ref<Lieutenants>)>,
    mut dots: Query<(&Dot, &mut BackgroundColor)>,
    mut does: Query<(&Does, &mut Text)>,
    (mut shown, mut works): (Local<Vec<(String, Standing)>>, Local<Works>),
) {
    for (_, since) in works.0.values_mut() {
        *since += time.delta_secs();
    }
    for Given { order, .. } in given.read() {
        let Some(name) = &order.by else { continue };
        let (deeds, since) = works.0.entry(name.clone()).or_default();
        deeds.note(&order.command, &names, now.tick);
        *since = 0.0;
    }
    for (Dot(name), mut color) in &mut dots {
        let new = match works.0.get(name.as_str()) {
            Some((_, since)) if *since < BLINK_SECS => CLAUDE.mix(&Color::WHITE, 0.75 * (1.0 - since / BLINK_SECS)),
            _ => CLAUDE.with_alpha(0.75),
        };
        color.set_if_neq(BackgroundColor(new));
    }
    for (Does(name), mut text) in &mut does {
        let words = works.0.get_mut(name.as_str()).and_then(|(deeds, _)| deeds.words(now.tick));
        kit::put(&mut text, &kit::cut(words.unwrap_or("waits"), 36));
    }

    let all = lieutenants(&replay.record, now.tick);
    let (rows, is_new) = (rows.0, rows.1.is_added());
    if is_new {
        works.0.clear();
    }
    if all == *shown && !is_new {
        return;
    }
    commands.entity(rows).despawn_children().with_children(|rows| {
        for (name, standing) in &all {
            let gone = *standing == Standing::Gone;
            let dot = Node {
                width: Val::Px(DOT),
                height: Val::Px(DOT),
                flex_shrink: 0.0,
                border_radius: BorderRadius::MAX,
                ..default()
            };
            let row = Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() };
            rows.spawn(row).with_children(|row| {
                if gone {
                    row.spawn((dot, BackgroundColor(kit::BUTTON_HOVER)));
                } else {
                    row.spawn((Dot(name.clone()), dot, BackgroundColor(CLAUDE)));
                }
                let ink = if *standing == Standing::New { Color::WHITE } else if gone { kit::FAINT } else { kit::INK };
                row.spawn(kit::label(kit::cut(name, 16), 13.0, ink));
                match standing {
                    Standing::New => drop(row.spawn(kit::label("new orders", 11.0, CLAUDE.mix(&Color::WHITE, 0.45)))),
                    Standing::Gone => drop(row.spawn(kit::label("dismissed", 11.0, kit::FAINT))),
                    Standing::There => drop(row.spawn((Does(name.clone()), kit::label("", 11.0, kit::FAINT)))),
                }
            });
        }
    });
    *shown = all;
}

fn press(
    mut watching: ResMut<Watching>,
    mut watch: ResMut<Watch>,
    (mut view, mut follows): (ResMut<View>, ResMut<Follows>),
    mut requests: ResMut<PendingMissionRequest>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&Press, &Interaction), Changed<Interaction>>,
) {
    let clicked = buttons.iter().find(|(_, touch)| **touch == Interaction::Pressed).map(|(press, _)| *press);
    let typed = [
        (KeyCode::Space, Press::Pause),
        (KeyCode::KeyA, Press::Pace(Pace::Auto)),
        (KeyCode::Digit1, Press::Pace(Pace::Times(1.0))),
        (KeyCode::Digit2, Press::Pace(Pace::Times(2.0))),
        (KeyCode::Digit4, Press::Pace(Pace::Times(4.0))),
        (KeyCode::Escape, Press::Leave),
    ];
    let typed = typed.into_iter().find(|(key, _)| keys.just_pressed(*key)).map(|(_, press)| press);
    match clicked.or(typed) {
        None => {}
        Some(Press::Fold) => watching.folded = !watching.folded,
        Some(Press::Pause) => watching.paused = !watching.paused,
        Some(Press::Pace(pace)) => (watching.pace, watching.paused) = (pace, false),
        Some(Press::Follow) => {
            *follows = Follows(true);
            *view = View::default();
        }
        Some(Press::Leave) => requests.set(MissionRequest::QuitToTitle),
        Some(Press::Another) => {
            watch.list = true;
            requests.set(MissionRequest::QuitToTitle);
        }
        Some(Press::LetClaude) => {
            requests.set(MissionRequest::QuitToTitle);
            #[cfg(all(target_arch = "wasm32", feature = "wasm-agent"))]
            crate::commander::tab::open_dialog();
        }
    }
}

fn show_the_end(
    time: Res<Time<Real>>,
    game: Res<GameState>,
    replay: Res<Replay>,
    mut looked: Local<f32>,
    mut card: Single<&mut Visibility, With<EndCard>>,
    mut others: Query<&mut Visibility, (Or<(With<Bar>, With<SidePanel>)>, Without<EndCard>)>,
    mut texts: Query<(&Words, &mut Text, &mut TextColor)>,
) {
    let Some(won) = over(&game) else {
        *looked = 0.0;
        return;
    };
    *looked += time.delta_secs().min(0.1);
    if *looked < LAST_LOOK || **card != Visibility::Hidden {
        return;
    }
    kit::show(&mut card, true);
    for mut other in &mut others {
        kit::show(&mut other, false);
    }
    let end = replay.record.end.tick;
    for (words, mut text, mut color) in &mut texts {
        match words {
            Words::Title => {
                kit::put(&mut text, if won { "CLAUDE WON" } else { "CLAUDE LOST" });
                color.0 = if won { kit::GOLD } else { kit::RED };
            }
            Words::Took => kit::put(&mut text, &format!("in {}", clock(end))),
            // What it said about it.
            Words::Last => {
                let last = said(&replay.record).next_back().filter(|(tick, _)| *tick >= end);
                kit::put(&mut text, last.map_or("", |(_, text)| text));
            }
            _ => {}
        }
    }
}
