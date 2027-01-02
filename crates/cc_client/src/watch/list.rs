//! The battles there are to watch, over the title: who against whom, how it came
//! out, and a line of Claude's from it.

use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use super::{Entry, Watch, clock, entries};
use crate::skirmish::{army_host, army_name, level_name};
use crate::ui::{kit, portraits};

#[derive(Component)]
struct ListRoot;

#[derive(Component, Clone)]
enum Pick {
    Battle(String),
    Back,
}

#[derive(Component)]
struct News;

pub fn register(app: &mut App) {
    app.add_systems(Update, (open_and_close, pick, tell).chain());
}

fn open_and_close(mut commands: Commands, watch: Res<Watch>, assets: Res<AssetServer>, root: Query<Entity, With<ListRoot>>) {
    let there = root.single().ok();
    match (watch.covers_title(), there) {
        (true, None) => spawn(&mut commands, &assets, if watch.list { entries() } else { Vec::new() }, watch.list),
        (false, Some(root)) => commands.entity(root).despawn(),
        _ => {}
    }
}

fn spawn(commands: &mut Commands, assets: &AssetServer, battles: Vec<Entry>, choose: bool) {
    let screen = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        padding: UiRect::all(Val::Px(12.0)),
        overflow: Overflow::scroll_y(),
        ..default()
    };
    let ground = BackgroundColor(Color::srgb(0.035, 0.05, 0.08));
    commands.spawn((ListRoot, screen, kit::Scrolls, ground, FocusPolicy::Block, ZIndex(160))).with_children(|root| {
        let column = Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(12.0),
            margin: UiRect::vertical(Val::Auto),
            flex_shrink: 0.0,
            max_width: Val::Percent(100.0),
            ..default()
        };
        root.spawn(column).with_children(|column| {
            if choose {
                column.spawn(kit::label("WATCH CLAUDE PLAY", 26.0, kit::INK));
            }
            for battle in &battles {
                row(column, assets, battle);
            }
            column.spawn((News, kit::label("", 15.0, kit::FAINT)));
            column.spawn(kit::button(Pick::Back, "Back", kit::PLAIN));
        });
    });
}

fn row(column: &mut ChildSpawnerCommands, assets: &AssetServer, battle: &Entry) {
    let setup = &battle.setup;
    let face = |army| {
        let size = Val::Px(64.0);
        let image = ImageNode::new(portraits::load(army_host(army), assets));
        (image, Node { width: size, height: size, ..default() })
    };
    let map = setup.map[..1].to_uppercase() + &setup.map[1..];
    let (came_out, color) = match battle.end.won {
        true => (format!("Won in {}", clock(battle.end.tick)), kit::GOLD),
        false => (format!("Lost after {}", clock(battle.end.tick)), kit::RED),
    };
    let text = || Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() };
    column.spawn((
        Pick::Battle(battle.name.clone()),
        Button,
        kit::PLAIN,
        Node {
            width: Val::Px(500.0),
            max_width: Val::Percent(100.0),
            column_gap: Val::Px(12.0),
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(kit::BUTTON),
        children![
            face(setup.mine),
            (
                text(),
                children![
                    kit::label(format!("{} v {}", army_name(setup.mine), army_name(setup.enemy)), 16.0, kit::INK),
                    (
                        Node { column_gap: Val::Px(10.0), flex_wrap: FlexWrap::Wrap, ..default() },
                        children![
                            kit::label(came_out, 14.0, color),
                            kit::label(format!("{map}, {}", level_name(setup.level)), 14.0, kit::FAINT),
                        ],
                    ),
                    kit::label(format!("\"{}\"", battle.words), 13.0, kit::FAINT),
                ],
            ),
            face(setup.enemy),
        ],
    ));
}

fn pick(
    mut watch: ResMut<Watch>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&Pick, &Interaction), Changed<Interaction>>,
) {
    if !watch.covers_title() {
        return;
    }
    let pressed = buttons.iter().find(|(_, touch)| **touch == Interaction::Pressed);
    match pressed.map(|(pick, _)| pick) {
        Some(Pick::Battle(name)) => watch.wanted = Some(name.clone()),
        Some(Pick::Back) => *watch = Watch::default(),
        None if keys.just_pressed(KeyCode::Escape) => *watch = Watch::default(),
        None => {}
    }
}

fn tell(watch: Res<Watch>, mut news: Query<&mut Text, With<News>>) {
    for mut text in &mut news {
        let told = match (watch.coming.is_some() || watch.wanted.is_some(), watch.failed) {
            (true, _) => "Loading",
            (_, true) => "This battle did not load",
            _ => "",
        };
        kit::put(&mut text, told);
    }
}
