//! The lieutenants: Lua scripts that fight for the player while a Claude thinks,
//! or that the player wrote. Each has a name, what it is doing now ([`deeds`]), a
//! dot that blinks with every order and is red when its text fails, and a
//! switch. A press opens its text; that is the page's work
//! (`site/play/script.js`), which has better fields for writing than we do.
//! Nobody sees any of this before there is a lieutenant or a Claude.

pub mod deeds;
pub mod own;

use std::collections::HashMap;

use bevy::prelude::*;

use cc_agent::commander::events::CommanderEvents;
use cc_agent::commander::session::CommanderLink;
use cc_agent::events::ScriptRegistration;
use cc_agent::script_registry::ScriptRegistry;
use cc_sim::resources::SimClock;
use cc_voice::VoiceScene;

use super::goals::Head;
use super::kit;
use super::plan_line::sign_is_up;
use super::questions::QuestionColumn;
use super::stage::Stage;
use own::OwnLieutenants;

use crate::LOCAL_PLAYER;
use crate::orders_given::Given;
use crate::renderer::camera::View;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::selection::CLAUDE;
use crate::watch::Follows;
use deeds::{Deeds, Names};

/// What the panel knows of each, by name.
#[derive(Resource, Default)]
pub struct Works(HashMap<String, Work>);

#[derive(Default)]
struct Work {
    deeds: Deeds,
    /// Seconds since its last order.
    since: f32,
    fault: Option<Fault>,
}

struct Fault {
    why: String,
    tick: u64,
    /// Which text failed.
    text: String,
}

/// Whether the panel is folded. A phone begins folded, its map is small.
#[derive(Resource, Default)]
pub struct Folded(Option<bool>);

/// Whom a Claude or the player has installed for this battle sees no more than
/// they do. The scripts that come with the game see everything, and are none.
fn is_lieutenant(script: &ScriptRegistration) -> bool {
    script.player_id == LOCAL_PLAYER && script.honest_fog
}

// ------------------------------------------------------------------ what they do

pub fn watch_them_work(
    time: Res<Time>,
    clock: Res<SimClock>,
    registry: Res<ScriptRegistry>,
    events: Option<Res<CommanderEvents>>,
    names: Names,
    mut given: MessageReader<Given>,
    mut works: ResMut<Works>,
    mut read_to: Local<u64>,
) {
    let tick = clock.tick;
    for work in works.0.values_mut() {
        work.since += time.delta_secs();
    }
    for Given { order, .. } in given.read() {
        let Some(name) = &order.by else { continue };
        if !works.0.contains_key(&**name) {
            works.0.insert(name.to_string(), Work::default());
        }
        let Some(work) = works.0.get_mut(&**name) else { continue };
        work.deeds.note(&order.command, &names, tick);
        work.since = 0.0;
        // It ran to its end.
        work.fault = None;
    }
    if let Some(events) = events.filter(|e| e.cursor() != *read_to) {
        let (news, _) = events.since(*read_to, usize::MAX);
        *read_to = events.cursor();
        for failed in news.iter().filter(|e| e.kind == "script_error") {
            let (Some(name), Some(why)) = (failed.data["script"].as_str(), failed.data["error"].as_str()) else {
                continue;
            };
            let Some(script) = registry.find_for(LOCAL_PLAYER, name) else { continue };
            let fault = Fault { why: cc_agent::commander::what_is_wrong(why), tick, text: script.source.clone() };
            works.0.entry(name.into()).or_default().fault = Some(fault);
        }
    }
    works.0.retain(|name, work| {
        let Some(script) = registry.find_for(LOCAL_PLAYER, name) else { return false };
        // Who runs every few ticks and says nothing has found its way again.
        let quiet = script.listens_for("on_tick").then_some(FAULT_STANDS.max(3 * script.tick_interval as u64));
        let over = |f: &Fault| f.text != script.source || tick < f.tick || quiet.is_some_and(|q| tick > f.tick + q);
        if work.fault.as_ref().is_some_and(over) {
            work.fault = None;
        }
        true
    });
}

// ------------------------------------------------------------------ the panel

#[derive(Component)]
pub struct Panel;

#[derive(Component)]
pub struct Rows;

/// What is left out while it is folded on a phone.
#[derive(Component)]
pub struct Title;

#[derive(Component)]
pub struct Count;

/// Only there while there is something to bring back.
#[derive(Component)]
pub struct FollowButton;

#[derive(Component, Clone, PartialEq, Debug)]
pub enum LieutenantButton {
    /// The view goes along with the battle again.
    Follow,
    Fold,
    New,
    Read(String),
    Switch(String),
}

#[derive(Component)]
pub struct Dot(String);

#[derive(Component)]
pub struct Does(String);

/// The track of a switch.
#[derive(Component)]
pub struct Track(String);

pub const WIDTH: f32 = 268.0;
pub const DOT: f32 = 9.0;
pub const BLINK_SECS: f32 = 0.45;
/// How many letters of a name fit into a row, and under it of what somebody does.
/// What is wrong may take two rows.
const NAME_LETTERS: usize = 20;
const LETTERS: usize = 26;
/// A fault is seen for so long at least, in ticks.
const FAULT_STANDS: u64 = 50;

fn plate(node: Node) -> impl Bundle {
    (node, BackgroundColor(kit::PANEL))
}

pub fn spawn_panel(mut commands: Commands, images: Res<MarkImages>) {
    commands
        .spawn((
            Panel,
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(4.0),
                display: Display::None,
                ..default()
            },
            // Over the arrow at the edge, which may point at the same place.
            ZIndex(45),
        ))
        .with_children(|panel| {
            let button = |does: LieutenantButton, display: Display| {
                (
                    does,
                    Button,
                    kit::PLAIN,
                    Node {
                        column_gap: Val::Px(8.0),
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        display,
                        ..default()
                    },
                    BackgroundColor(kit::BUTTON),
                )
            };
            panel.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
                row.spawn((FollowButton, button(LieutenantButton::Follow, Display::None)))
                    .with_child(kit::label("Follow", 14.0, kit::INK));
                row.spawn(button(LieutenantButton::Fold, Display::Flex)).with_children(|head| {
                    head.spawn((
                        ImageNode { image: images.paw.clone(), color: CLAUDE, ..default() },
                        Node { width: Val::Px(18.0), height: Val::Px(18.0), ..default() },
                    ));
                    head.spawn((Title, Node::default(), kit::label("Lieutenants", 14.0, kit::INK)));
                    head.spawn((Count, kit::label("", 14.0, kit::FAINT)));
                });
            });
            panel.spawn((
                Rows,
                kit::Scrolls,
                plate(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    overflow: Overflow::scroll_y(),
                    ..default()
                }),
            ));
        });
}

fn spawn_row(rows: &mut ChildSpawnerCommands, name: &str) {
    rows.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
        row.spawn((
            LieutenantButton::Read(name.into()),
            Button,
            kit::Shades { idle: Color::NONE, hover: kit::BUTTON_HOVER },
            Node {
                flex_grow: 1.0,
                column_gap: Val::Px(8.0),
                padding: UiRect::axes(Val::Px(6.0), Val::Px(5.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|read| {
            read.spawn((
                Dot(name.into()),
                Node {
                    width: Val::Px(DOT),
                    height: Val::Px(DOT),
                    margin: UiRect::top(Val::Px(4.0)),
                    flex_shrink: 0.0,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(CLAUDE),
            ));
            read.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(1.0), ..default() })
                .with_children(|words| {
                    words.spawn(kit::label(kit::cut(name, NAME_LETTERS), 14.0, kit::INK));
                    words.spawn((Does(name.into()), kit::label("", 11.0, kit::FAINT)));
                });
        });
        row.spawn((
            LieutenantButton::Switch(name.into()),
            Button,
            Node {
                width: Val::Px(48.0),
                height: Val::Px(38.0),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_child((
            Track(name.into()),
            Node {
                width: Val::Px(34.0),
                height: Val::Px(18.0),
                padding: UiRect::all(Val::Px(3.0)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(kit::BUTTON),
            children![(
                Node { width: Val::Px(12.0), height: Val::Px(12.0), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(kit::INK),
            )],
        ));
    });
}

/// Where the panel stands, and who is on it.
pub fn lay_out_panel(
    mut commands: Commands,
    registry: Res<ScriptRegistry>,
    link: Res<CommanderLink>,
    (bar, stage): (Res<VoiceScene>, Res<Stage>),
    (fit, head, folded): (Res<kit::Fit>, Res<Head>, Res<Folded>),
    questions: Query<&ComputedNode, With<QuestionColumn>>,
    mut panel: Single<&mut Node, With<Panel>>,
    mut title: Single<&mut Node, (With<Title>, Without<Panel>)>,
    (follows, mut follow): (Res<Follows>, Single<&mut Node, (With<FollowButton>, Without<Panel>, Without<Title>)>),
    mut count: Single<&mut Text, With<Count>>,
    rows: Single<(Entity, &mut Node), (With<Rows>, Without<Panel>, Without<Title>, Without<FollowButton>)>,
    mut shown: Local<Option<Vec<String>>>,
) {
    let names: Vec<&str> = registry.scripts.iter().filter(|s| is_lieutenant(s)).map(|s| s.name.as_str()).collect();
    let playing = *bar == VoiceScene::Rts && !stage.is_up();
    let wanted = playing && (link.here || !names.is_empty());
    show(&mut panel, wanted);
    if !wanted {
        return;
    }
    let folded = folded.0.unwrap_or(fit.small());
    let (rows, mut rows_node) = rows.into_inner();
    show(&mut rows_node, !folded);
    show(&mut title, !folded || !fit.small());
    show(&mut follow, link.here && !follows.0);
    kit::put(&mut count, &if names.is_empty() { String::new() } else { names.len().to_string() });

    // In the same corner stand the page's sign that Claude is here (site/play/claude.js) and the
    // questions; on a phone the goal and the plan stand over them.
    let (sign_at, sign_high) = if !fit.fingers { (6.0, 28.0) } else { (if fit.narrow { 100.0 } else { 62.0 }, 44.0) };
    let sign = if sign_is_up(&link) { sign_at + sign_high + 6.0 } else { 0.0 };
    let asks = questions.iter().next().map_or(0.0, |node| node.size().y * node.inverse_scale_factor());
    let free = match *fit {
        f if f.narrow && !f.low => head.below + 32.0,
        f if f.fingers => 62.0,
        _ => 12.0,
    };
    let top = free.max(sign) + if asks > 0.0 { asks + 8.0 } else { 0.0 };
    let wide = if fit.narrow && !folded { Val::Px(300.0) } else if folded { Val::Auto } else { Val::Px(WIDTH) };
    if (panel.top, panel.right, rows_node.width) != (Val::Px(top), Val::Px(12.0), wide) {
        (panel.top, panel.right, rows_node.width) = (Val::Px(top), Val::Px(12.0), wide);
        rows_node.max_height = Val::Px(if fit.low { 190.0 } else { 300.0 });
    }
    if shown.as_ref().is_none_or(|shown| *shown != names) {
        *shown = Some(names.iter().map(|name| name.to_string()).collect());
        commands.entity(rows).despawn_children().with_children(|rows| {
            for name in &names {
                spawn_row(rows, name);
            }
            rows.spawn(kit::button(LieutenantButton::New, "New", kit::PLAIN));
        });
    }
}

fn show(node: &mut Node, on: bool) {
    let want = if on { Display::Flex } else { Display::None };
    if node.display != want {
        node.display = want;
    }
}

/// What each does, its dot and its switch.
pub fn draw_rows(
    clock: Res<SimClock>,
    registry: Res<ScriptRegistry>,
    mut works: ResMut<Works>,
    mut dots: Query<(&Dot, &mut BackgroundColor), Without<Track>>,
    mut does: Query<(&Does, &mut Text, &mut TextColor)>,
    mut tracks: Query<(&Track, &mut BackgroundColor, &mut Node)>,
) {
    let on = |name: &str| registry.find_for(LOCAL_PLAYER, name).is_some_and(|s| s.enabled);
    for (Dot(name), mut color) in &mut dots {
        let work = works.0.get(name);
        let now = match work {
            _ if !on(name) => kit::BUTTON_HOVER,
            Some(Work { fault: Some(_), .. }) => kit::RED,
            Some(work) if work.since < BLINK_SECS => CLAUDE.mix(&Color::WHITE, 0.75 * (1.0 - work.since / BLINK_SECS)),
            _ => CLAUDE.with_alpha(0.75),
        };
        color.set_if_neq(BackgroundColor(now));
    }
    for (Does(name), mut text, mut ink) in &mut does {
        let work = works.0.get_mut(name);
        let (words, rows, color) = match work {
            _ if !on(name) => ("off", 1, kit::FAINT),
            Some(Work { fault: Some(fault), .. }) => (fault.why.as_str(), 2, kit::RED),
            Some(work) => (work.deeds.words(clock.tick).unwrap_or("waits"), 1, kit::FAINT),
            None => ("waits", 1, kit::FAINT),
        };
        kit::put(&mut text, &kit::cut(words, rows * LETTERS));
        ink.set_if_neq(TextColor(color));
    }
    for (Track(name), mut color, mut node) in &mut tracks {
        let (back, side) =
            if on(name) { (CLAUDE, JustifyContent::FlexEnd) } else { (kit::BUTTON, JustifyContent::FlexStart) };
        color.set_if_neq(BackgroundColor(back));
        if node.justify_content != side {
            node.justify_content = side;
        }
    }
}

pub fn press_panel(
    buttons: Query<(&LieutenantButton, &Interaction), Changed<Interaction>>,
    fit: Res<kit::Fit>,
    works: Res<Works>,
    (mut follows, mut view): (ResMut<Follows>, ResMut<View>),
    mut folded: ResMut<Folded>,
    mut registry: ResMut<ScriptRegistry>,
    mut own: ResMut<OwnLieutenants>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
) {
    for (button, _) in buttons.iter().filter(|(_, i)| **i == Interaction::Pressed) {
        // The click is for the panel, not for the ground below it. To forget the whole button would
        // leave the switch pressed, and it would not hear the next click.
        mouse.clear_just_pressed(MouseButton::Left);
        match button {
            LieutenantButton::Follow => (*follows, *view) = (Follows(true), View::default()),
            LieutenantButton::Fold => folded.0 = Some(!folded.0.unwrap_or(fit.small())),
            LieutenantButton::Switch(name) => {
                let script = registry.scripts.iter_mut().find(|s| is_lieutenant(s) && s.name == *name);
                if let Some(script) = script {
                    script.enabled = !script.enabled;
                    own.switched(name, script.enabled);
                }
            }
            LieutenantButton::New => open_text("", NEW, ""),
            LieutenantButton::Read(name) => {
                if let Some(script) = registry.find_for(LOCAL_PLAYER, name) {
                    let fault = works.0.get(name).and_then(|w| w.fault.as_ref());
                    open_text(name, &script.source, fault.map_or("", |f| &f.why));
                }
            }
        }
    }
}

/// What stands in a new one: it works as it is.
const NEW: &str = "-- Who stands about goes for the nearest enemy.
for _, cat in ipairs(ctx:idle_units()) do
  local foe = ctx:nearest_enemy(cat.x, cat.y)
  if foe then ctx:attack_units({ cat.id }, foe.id) end
end
";

// ------------------------------------------------------------------ their texts

/// Let the page show a text, and what is `wrong` with it. One without a name is
/// new. On a desk `ui::construct_mode` is for that.
fn open_text(_name: &str, _text: &str, _wrong: &str) {
    #[cfg(target_arch = "wasm32")]
    crate::web::open_script(&serde_json::json!({"name": _name, "text": _text, "wrong": _wrong}));
}

/// Take the texts the page sends, and tell it what is wrong with them. The first
/// one waits until the page has fetched its Lua.
#[cfg(target_arch = "wasm32")]
pub fn keep_texts(world: &mut World, mut waits: Local<Option<crate::web::Written>>) {
    use cc_agent::lua_runtime::{LuaState, load, state};
    *waits = crate::web::written().or(waits.take());
    if waits.is_some() && matches!(state(), LuaState::NotLoaded | LuaState::Loading) {
        load();
        return;
    }
    let Some(crate::web::Written { name, text, new }) = waits.take() else { return };
    let taken = new && world.resource::<ScriptRegistry>().find_for(LOCAL_PLAYER, &name).is_some();
    let kept = if name.is_empty() {
        Err("It needs a name.".into())
    } else if taken {
        Err("There is one of that name.".into())
    } else if !new && text.trim().is_empty() {
        world.resource_mut::<ScriptRegistry>().scripts.retain(|s| !(is_lieutenant(s) && s.name == name));
        world.resource_mut::<OwnLieutenants>().dismissed(&name);
        Ok(())
    } else {
        cc_agent::commander::frontier::rewrite_script(world, &name, &text)
            .inspect(|()| world.resource_mut::<OwnLieutenants>().kept(&name, &text, new))
    };
    crate::web::answer_script(kept);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_agent::commander::frontier::rewrite_script;
    use cc_agent::commander::{Profile, Seat, call::Call};
    use cc_core::components::UnitKind;
    use cc_core::coords::GridPos;
    use serde_json::json;

    fn a_battle() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, cc_sim::SimPlugin));
        app.init_resource::<ScriptRegistry>();
        let mut commands = app.world_mut().commands();
        for (player, x) in [(LOCAL_PLAYER, 10), (1, 13)] {
            let at = GridPos::new(x, 10);
            cc_sim::systems::production_system::spawn_unit(&mut commands, UnitKind::Hisser, player, at, &default());
        }
        app.update();
        app
    }

    #[test]
    fn what_stands_in_a_new_one_works() {
        let mut app = a_battle();
        let world = app.world_mut();
        rewrite_script(world, "mine", NEW).unwrap();
        assert!(is_lieutenant(world.resource::<ScriptRegistry>().find_for(LOCAL_PLAYER, "mine").unwrap()));
        let Call::Done(out) = Seat::new(Profile::Frontier).call(world, 0.0, "command", &json!({"lua": NEW})) else {
            panic!("it waits")
        };
        assert_eq!(out.first_json().unwrap()["lua_orders"], 1, "{out:?}");
    }

    #[test]
    fn a_text_with_a_mistake_is_not_kept() {
        let mut app = a_battle();
        let world = app.world_mut();
        rewrite_script(world, "mine", NEW).unwrap();
        world.resource_mut::<ScriptRegistry>().scripts[0].tick_interval = 7;
        let wrong = |world: &mut World, text: &str| rewrite_script(world, "mine", text).unwrap_err();
        let typo = wrong(world, "local a = 1\nlocal b = = 2");
        assert!(typo.starts_with("line 2: ") && !typo.contains("cc://"), "{typo}");
        let fails = wrong(world, "local a = nil\n\nreturn a.x");
        assert!(fails.starts_with("line 3: "), "{fails}");
        assert_eq!(world.resource::<ScriptRegistry>().scripts[0].source, NEW);

        rewrite_script(world, "mine", "return 1").unwrap();
        assert_eq!(world.resource::<ScriptRegistry>().scripts[0].tick_interval, 7, "nobody changed that");
        rewrite_script(world, "mine", "-- @interval: 20\nreturn 1").unwrap();
        assert_eq!(world.resource::<ScriptRegistry>().scripts[0].tick_interval, 20);
    }
}
