//! The panel at the bottom: who is selected (picture, name, health, what it
//! is good at) and what one can tell them to do, as buttons that show their
//! keys. What is on offer comes from [`crate::input::orders`].

use std::collections::HashMap;

use bevy::prelude::*;

use crate::LOCAL_PLAYER;
use crate::input::InputMode;
use crate::input::orders::{Desk, OrderCard, Ready};
use crate::renderer::building_gen::{
    BuildingRole, BuildingSprites, building_kind_index, building_role,
};
use crate::renderer::health_bars::fill_color;
use crate::renderer::selection::{Side, side_color, side_of};
use crate::renderer::unit_art::UnitArt;
use crate::ui::dialogue::PortraitHandles;
use crate::ui::portraits::{Portrait, portrait_image, resolve};
use crate::who::Who;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    AttackStats, AttackType, AttackTypeMarker, Building, Health, Owner, ProductionQueue, Selected,
    UnderConstruction,
};
use cc_core::hero::hero_slug;
use cc_sim::campaign::levers::{Lever, Turning};

/// Holds the panel's place; hidden in scenes without an army.
#[derive(Component)]
pub struct UnitPanelRoot;

/// How far from the left it begins: right of the minimap.
pub const LEFT: f32 = 222.0;

/// The panel itself, there while something is selected.
#[derive(Component)]
pub struct PanelBody;

#[derive(Component)]
pub struct Picture;
#[derive(Component)]
pub struct PictureFrame;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum PanelText {
    Name,
    About,
    Health,
}

#[derive(Component)]
pub struct HealthFill;
#[derive(Component)]
pub struct HealthRow;
/// Row of the kinds in a mixed selection.
#[derive(Component)]
pub struct KindRow;

/// One kind in a mixed selection; a click keeps only these.
#[derive(Component)]
pub struct KindButton(usize);
#[derive(Component)]
pub struct KindPicture(usize);
#[derive(Component)]
pub struct KindCount(usize);

/// Where the order buttons stand, in one row or more.
#[derive(Component)]
pub struct OrderRows;

/// An order's button, by its place in the [`OrderCard`].
#[derive(Component)]
pub struct OrderButton(pub usize);
#[derive(Component)]
pub struct OrderKey(usize);
#[derive(Component)]
pub struct OrderLabel(usize);
#[derive(Component)]
pub struct OrderNote(usize);

const MAX_ORDERS: usize = 10;
const MAX_KINDS: usize = 6;

const PANEL: Color = Color::srgba(0.055, 0.07, 0.11, 0.93);
const BUTTON: Color = Color::srgb(0.13, 0.17, 0.25);
const BUTTON_HOVER: Color = Color::srgb(0.2, 0.28, 0.4);
const BUTTON_PRESSED: Color = Color::srgb(0.1, 0.42, 0.5);
const BUTTON_ON: Color = Color::srgb(0.45, 0.16, 0.14);
const BUTTON_OFF: Color = Color::srgb(0.09, 0.11, 0.15);
const INK: Color = Color::srgb(0.95, 0.96, 0.98);
const DIM: Color = Color::srgb(0.62, 0.68, 0.76);
const KEY: Color = Color::srgb(1.0, 0.86, 0.45);

fn text(content: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(content),
        TextFont { font_size: size, ..default() },
        TextColor(color),
        TextLayout::new_with_no_wrap(),
    )
}

pub fn spawn_unit_panel(mut commands: Commands) {
    let root = commands
        .spawn((
            UnitPanelRoot,
            Node {
                position_type: PositionType::Absolute,
                // Right of the minimap, above the line one types orders into.
                left: Val::Px(LEFT),
                right: Val::Px(12.0),
                bottom: Val::Px(46.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .id();
    commands.entity(root).with_children(|root| {
        root.spawn((
            PanelBody,
            Node {
                display: Display::None,
                padding: UiRect::all(Val::Px(8.0)),
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            // Takes the pointer, so that a click here is no order on the map.
            Interaction::default(),
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    PictureFrame,
                    super::kit::WideOnly,
                    Node {
                        width: Val::Px(84.0),
                        height: Val::Px(84.0),
                        flex_shrink: 0.0,
                        border: UiRect::all(Val::Px(3.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        overflow: Overflow::clip(),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BorderColor::all(side_color(Side::Mine)),
                    BackgroundColor(Color::srgb(0.16, 0.2, 0.27)),
                ))
                .with_children(|frame| {
                    frame.spawn((
                        Picture,
                        ImageNode::default(),
                        Node { width: Val::Px(78.0), height: Val::Px(78.0), ..default() },
                    ));
                });
            panel
                .spawn(Node {
                    width: Val::Px(262.0),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(spawn_facts);
            panel
                .spawn((
                    OrderRows,
                    Node {
                        flex_wrap: FlexWrap::Wrap,
                        max_width: Val::Px(490.0),
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(6.0),
                        ..default()
                    },
                ))
                .with_children(|card| {
                    for i in 0..MAX_ORDERS {
                        spawn_order_button(card, i);
                    }
                });
        });
    });
}

fn spawn_facts(facts: &mut ChildSpawnerCommands) {
    facts.spawn((PanelText::Name, text("", 19.0, INK)));
    facts
        .spawn((
            HealthRow,
            Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() },
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    width: Val::Px(150.0),
                    height: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.03, 0.03, 0.05)),
                BorderColor::all(Color::srgb(0.03, 0.03, 0.05)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    HealthFill,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        border_radius: BorderRadius::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                ));
            });
            row.spawn((PanelText::Health, text("", 14.0, INK)));
        });
    facts
        .spawn((KindRow, Node { display: Display::None, column_gap: Val::Px(5.0), ..default() }))
        .with_children(|row| {
            for i in 0..MAX_KINDS {
                row.spawn((
                    KindButton(i),
                    Button,
                    Node {
                        width: Val::Px(39.0),
                        height: Val::Px(44.0),
                        align_items: AlignItems::FlexEnd,
                        justify_content: JustifyContent::FlexEnd,
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(BUTTON),
                ))
                .with_children(|button| {
                    button.spawn((
                        KindPicture(i),
                        ImageNode::default(),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(1.0),
                            top: Val::Px(0.0),
                            width: Val::Px(37.0),
                            height: Val::Px(37.0),
                            ..default()
                        },
                    ));
                    button.spawn((KindCount(i), text("", 14.0, KEY), TextShadow::default()));
                });
            }
        });
    facts.spawn((PanelText::About, text("", 14.0, DIM)));
}

fn spawn_order_button(card: &mut ChildSpawnerCommands, i: usize) {
    card.spawn((
        OrderButton(i),
        Button,
        Node {
            display: Display::None,
            min_width: Val::Px(116.0),
            height: Val::Px(40.0),
            padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
            column_gap: Val::Px(8.0),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(BUTTON),
    ))
    .with_children(|button| {
        button.spawn((OrderKey(i), text("", 13.0, KEY)));
        button
            .spawn(Node { flex_direction: FlexDirection::Column, ..default() })
            .with_children(|lines| {
                lines.spawn((OrderLabel(i), text("", 15.0, INK)));
                lines.spawn((OrderNote(i), text("", 11.0, DIM)));
            });
    });
}

/// What the left side of the panel says.
#[derive(Default)]
struct Facts {
    name: String,
    about: String,
    health: Option<(f32, f32)>,
    side: Option<Side>,
    picture: Handle<Image>,
    kinds: Vec<(Who, Handle<Image>, Vec<Entity>)>,
}

type SelectedUnit<'a> = (
    Entity,
    &'a UnitArt,
    &'a Owner,
    &'a Health,
    &'a AttackStats,
    Option<&'a AttackTypeMarker>,
);

type SelectedBuilding<'a> = (
    &'a Building,
    &'a Owner,
    &'a Health,
    Option<&'a UnderConstruction>,
    Option<&'a ProductionQueue>,
    Option<&'a Lever>,
);

/// The kinds shown in the mixed selection, for their buttons.
#[derive(Resource, Default)]
pub struct ShownKinds(Vec<Vec<Entity>>);

pub fn update_unit_panel(
    units: Query<SelectedUnit, With<Selected>>,
    buildings: Query<SelectedBuilding, With<Selected>>,
    building_sprites: Option<Res<BuildingSprites>>,
    mut portraits: ResMut<PortraitHandles>,
    server: Res<AssetServer>,
    mut shown: ResMut<ShownKinds>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<PanelBody>>,
        Query<&mut Node, With<HealthRow>>,
        Query<&mut Node, With<KindRow>>,
        Query<(&mut Node, &mut BackgroundColor), With<HealthFill>>,
        Query<(&KindButton, &mut Node)>,
    )>,
    mut images: ParamSet<(
        Query<&mut ImageNode, With<Picture>>,
        Query<(&KindPicture, &mut ImageNode)>,
    )>,
    mut frame: Query<&mut BorderColor, With<PictureFrame>>,
    mut texts: ParamSet<(Query<(&PanelText, &mut Text)>, Query<(&KindCount, &mut Text)>)>,
) {
    let mut facts = match units.iter().count() {
        0 => buildings
            .iter()
            .next()
            .map(|b| building_facts(b, building_sprites.as_deref(), &server)),
        1 => units.single().ok().map(unit_facts),
        _ => Some(group_facts(units.iter().collect())),
    };
    // Heroes show the face they speak with.
    if let Some(facts) = facts.as_mut()
        && let Some((Who::Hero(hero), _, _)) = facts.kinds.first()
    {
        let key = format!("portrait_{}", hero_slug(*hero));
        if matches!(resolve(&key), Portrait::File(_)) {
            facts.picture = portrait_image(&key, &mut portraits, &server);
        }
    }

    let show = |on: bool| if on { Display::Flex } else { Display::None };
    for mut node in nodes.p0().iter_mut() {
        set_display(&mut node, show(facts.is_some()));
    }
    let Some(facts) = facts else {
        shown.0.clear();
        return;
    };
    let mixed = facts.kinds.iter().map(|(_, _, who)| who.len()).sum::<usize>() > 1;
    for mut node in nodes.p1().iter_mut() {
        set_display(&mut node, show(facts.health.is_some()));
    }
    for mut node in nodes.p2().iter_mut() {
        set_display(&mut node, show(mixed));
    }
    let side = facts.side.unwrap_or(Side::Mine);
    if let Some((now, max)) = facts.health {
        let ratio = (now / max.max(1.0)).clamp(0.0, 1.0);
        for (mut node, mut color) in nodes.p3().iter_mut() {
            node.width = Val::Percent(ratio * 100.0);
            color.0 = fill_color(side, ratio);
        }
    }
    for (button, mut node) in nodes.p4().iter_mut() {
        set_display(&mut node, show(button.0 < facts.kinds.len()));
    }
    for mut image in images.p0().iter_mut() {
        if image.image != facts.picture {
            image.image = facts.picture.clone();
        }
    }
    for (place, mut image) in images.p1().iter_mut() {
        if let Some((_, picture, _)) = facts.kinds.get(place.0)
            && image.image != *picture
        {
            image.image = picture.clone();
        }
    }
    for mut border in frame.iter_mut() {
        border.set_if_neq(BorderColor::all(side_color(side)));
    }
    for (which, mut text) in texts.p0().iter_mut() {
        let want = match which {
            PanelText::Name => facts.name.clone(),
            PanelText::About => facts.about.clone(),
            PanelText::Health => facts
                .health
                .map(|(now, max)| format!("{:.0}/{max:.0}", now.ceil()))
                .unwrap_or_default(),
        };
        set_text(&mut text, want);
    }
    for (place, mut text) in texts.p1().iter_mut() {
        if let Some((_, _, all)) = facts.kinds.get(place.0) {
            set_text(&mut text, all.len().to_string());
        }
    }
    shown.0 = facts.kinds.into_iter().map(|(_, _, all)| all).collect();
}

fn set_display(node: &mut Mut<Node>, want: Display) {
    if node.display != want {
        node.display = want;
    }
}

/// Writing a text lays it out again, so only when it changes.
fn set_text(text: &mut Mut<Text>, want: String) {
    if text.0 != want {
        text.0 = want;
    }
}

fn unit_facts((entity, art, owner, health, attack, reach): SelectedUnit) -> Facts {
    let far = reach.is_some_and(|r| r.attack_type == AttackType::Ranged);
    let mut about = art.who.good_at().to_string();
    if about.is_empty() {
        let damage = attack.damage.to_num::<f32>();
        about = format!("{damage:.0} a hit, {}", if far { "from afar" } else { "up close" });
    }
    Facts {
        name: art.who.name().to_string(),
        about,
        health: Some((health.current.to_num(), health.max.to_num())),
        side: Some(side_of(owner)),
        picture: art.idle.clone(),
        kinds: vec![(art.who, art.idle.clone(), vec![entity])],
    }
}

fn group_facts(units: Vec<SelectedUnit>) -> Facts {
    let mut by_kind: HashMap<Who, (Handle<Image>, Vec<Entity>)> = HashMap::new();
    for (entity, art, ..) in &units {
        let entry = by_kind.entry(art.who);
        let (_, all) = entry.or_insert_with(|| (art.idle.clone(), Vec::new()));
        all.push(*entity);
    }
    let mut kinds: Vec<_> = by_kind.into_iter().map(|(who, (p, all))| (who, p, all)).collect();
    // Leaders first, then the many; the name settles ties, so buttons stay put.
    kinds.sort_by_key(|(who, _, all)| (!who.is_leader(), usize::MAX - all.len(), who.name()));
    let name = match kinds.as_slice() {
        [(who, _, all)] => format!("{} {}", all.len(), plural(who.name())),
        _ => format!("{} units", units.len()),
    };
    Facts {
        name,
        about: "Keep them: Shift+1. Call them: 1".into(),
        health: None,
        side: units.first().map(|u| side_of(u.2)),
        picture: kinds[0].1.clone(),
        kinds,
    }
}

fn plural(name: &str) -> String {
    match name.strip_suffix('y') {
        // Monkeys, but no other y before a consonant is on the roster.
        Some(stem) if !stem.ends_with(['e', 'a', 'o']) => format!("{stem}ies"),
        _ if name.ends_with(['s', 'x']) => format!("{name}es"),
        _ => format!("{name}s"),
    }
}

fn building_facts(
    (building, owner, health, work, queue, lever): SelectedBuilding,
    sprites: Option<&BuildingSprites>,
    server: &AssetServer,
) -> Facts {
    let about = if let Some(work) = work {
        format!("Being built, {:.0}%", work.progress_f32() * 100.0)
    } else if let Some((kind, ticks)) = queue.and_then(|q| q.queue.front()) {
        let more = queue.map_or(0, |q| q.queue.len() - 1);
        let next = if more > 0 { format!(", {more} more") } else { String::new() };
        format!("{} in {} s{next}", Who::Kind(*kind).name(), ticks.div_ceil(10))
    } else {
        match building_role(building.kind) {
            BuildingRole::Hq => "Home. Trains workers",
            BuildingRole::Barracks => "Trains fighters",
            BuildingRole::ResourceDepot => "Food is brought here",
            BuildingRole::SupplyDepot => "Room for ten more units",
            BuildingRole::TechBuilding => "Trains the big ones",
            BuildingRole::Research => "Makes everybody better",
            BuildingRole::Garrison => "A gate that holds",
            BuildingRole::DefenseTower => "Shoots at who comes near",
        }
        .to_string()
    };
    if let Some(lever) = lever {
        let about = match lever.turning {
            Turning::Hindered => "Enemies are in the way".to_string(),
            Turning::Ready => "Ready. It waits until they are in".to_string(),
            Turning::Turns => "It turns".to_string(),
            Turning::Still if lever.wait > 0 => {
                format!("The pool behind it fills again: {} s", lever.wait.div_ceil(10))
            }
            Turning::Still => "Send somebody here, and the water comes".to_string(),
        };
        let mut name = format!("{} wheel", lever.name);
        name[..1].make_ascii_uppercase();
        let picture = server.load("sprites/scenery/wheel.png");
        return Facts { name, about, health: None, side: Some(side_of(owner)), picture, kinds: Vec::new() };
    }
    Facts {
        name: building.kind.display_name().to_string(),
        about,
        health: Some((health.current.to_num(), health.max.to_num())),
        side: Some(side_of(owner)),
        picture: sprites
            .map(|s| s.sprites[building_kind_index(building.kind)].clone())
            .unwrap_or_default(),
        kinds: Vec::new(),
    }
}

/// Labels, prices and colours of the order buttons.
pub fn update_order_buttons(
    card: Res<OrderCard>,
    narrow: Res<super::kit::Narrow>,
    mut rows: Query<&mut Node, (With<OrderRows>, Without<OrderButton>, Without<OrderNote>)>,
    mut buttons: Query<(&OrderButton, &Interaction, &mut Node, &mut BackgroundColor)>,
    mut texts: ParamSet<(
        Query<(&OrderKey, &mut Text)>,
        Query<(&OrderLabel, &mut Text, &mut TextColor)>,
        Query<(&OrderNote, &mut Text, &mut Node), Without<OrderButton>>,
    )>,
) {
    for (button, interaction, mut node, mut color) in buttons.iter_mut() {
        let order = card.0.get(button.0);
        let want = if order.is_some() { Display::Flex } else { Display::None };
        set_display(&mut node, want);
        let want = match (order.map(|o| o.ready), interaction) {
            (Some(Ready::No), _) => BUTTON_OFF,
            (_, Interaction::Pressed) => BUTTON_PRESSED,
            (Some(Ready::On), _) => BUTTON_ON,
            (_, Interaction::Hovered) => BUTTON_HOVER,
            _ => BUTTON,
        };
        color.set_if_neq(BackgroundColor(want));
    }
    // A few fit beside each other. Left to the layout, the last one falls into a
    // second row wherever the scale of the window does not come out even.
    let wrap = if card.0.len() <= 3 && !narrow.0 { FlexWrap::NoWrap } else { FlexWrap::Wrap };
    if let Ok(mut rows) = rows.single_mut()
        && rows.flex_wrap != wrap
    {
        rows.flex_wrap = wrap;
    }
    if !card.is_changed() {
        return;
    }
    for (i, mut text) in texts.p0().iter_mut() {
        if let Some(order) = card.0.get(i.0) {
            set_text(&mut text, order.key_name());
        }
    }
    for (i, mut text, mut color) in texts.p1().iter_mut() {
        if let Some(order) = card.0.get(i.0) {
            set_text(&mut text, order.label.clone());
            color.0 = if order.ready == Ready::No { DIM } else { INK };
        }
    }
    for (i, mut text, mut node) in texts.p2().iter_mut() {
        if let Some(order) = card.0.get(i.0) {
            set_text(&mut text, order.note.clone());
            let want = if order.note.is_empty() { Display::None } else { Display::Flex };
            set_display(&mut node, want);
        }
    }
}

/// A click on an order's button is its key; a click on a kind keeps only it.
pub fn click_unit_panel(
    card: Res<OrderCard>,
    shown: Res<ShownKinds>,
    mut desk: Desk,
    orders: Query<(&OrderButton, &Interaction), Changed<Interaction>>,
    kinds: Query<(&KindButton, &Interaction), Changed<Interaction>>,
    owners: Query<&Owner>,
) {
    if *desk.mode == InputMode::Prompt {
        return;
    }
    for (button, interaction) in orders.iter() {
        if *interaction == Interaction::Pressed
            && let Some(order) = card.0.get(button.0)
        {
            desk.carry_out(order);
        }
    }
    for (button, interaction) in kinds.iter() {
        let Some(all) = shown.0.get(button.0) else {
            continue;
        };
        let mine = all
            .iter()
            .all(|e| owners.get(*e).is_ok_and(|o| o.player_id == LOCAL_PLAYER));
        if *interaction == Interaction::Pressed && mine {
            desk.queue.push(GameCommand::Deselect);
            desk.queue.push(GameCommand::Select {
                unit_ids: all.iter().map(|e| EntityId(e.to_bits())).collect(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_of_a_kind_have_a_plural() {
        assert_eq!(plural("Hisser"), "Hissers");
        assert_eq!(plural("Feral Monkey"), "Feral Monkeys");
        assert_eq!(plural("Flying Fox"), "Flying Foxes");
    }
}
