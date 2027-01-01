//! What the player owns: a small picture and a number each, top left.

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::components::{Building, BuildingKind, Owner};
use cc_sim::resources::{PlayerResourceState, PlayerResources, SimClock};

use super::kit;
use crate::LOCAL_PLAYER;

#[derive(Component)]
pub struct ResourceBarRoot;

/// One number of the bar.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Counter {
    Food,
    Gpu,
    Nft,
    Supply,
    Time,
}

/// Around a counter, to leave one out.
#[derive(Component)]
pub struct Holder(Counter);

/// The word under a number.
#[derive(Component)]
pub struct CounterName(Counter);

/// The picture beside the food, which is scrap to the raccoons.
#[derive(Component)]
pub struct FoodPicture;

impl Counter {
    const ALL: [Counter; 5] =
        [Counter::Food, Counter::Gpu, Counter::Nft, Counter::Supply, Counter::Time];

    fn picture(self) -> Option<&'static str> {
        match self {
            Counter::Food => Some("sprites/ui/food.png"),
            Counter::Gpu => Some("sprites/ui/gpu.png"),
            Counter::Nft => Some("sprites/ui/nft.png"),
            Counter::Supply => Some("sprites/ui/supply.png"),
            Counter::Time => None,
        }
    }

    /// What Le Chat calls it, too.
    fn name(self) -> &'static str {
        match self {
            Counter::Food => "food",
            Counter::Gpu => "GPU",
            Counter::Nft => "NFT",
            Counter::Supply => "beds",
            Counter::Time => "",
        }
    }

    fn read(self, purse: &PlayerResourceState, tick: u64) -> String {
        match self {
            Counter::Food => purse.food.to_string(),
            Counter::Gpu => purse.gpu_cores.to_string(),
            Counter::Nft => purse.nfts.to_string(),
            Counter::Supply => format!("{}/{}", purse.supply, purse.supply_cap),
            Counter::Time => format!("{:02}:{:02}", tick / 600, tick / 10 % 60),
        }
    }
}

pub fn spawn_resource_bar(mut commands: Commands, server: Option<Res<AssetServer>>) {
    commands
        .spawn((
            ResourceBarRoot,
            Node {
                position_type: PositionType::Absolute,
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(kit::PANEL),
        ))
        .with_children(|bar| {
            for counter in Counter::ALL {
                bar.spawn((Holder(counter), Node {
                    column_gap: Val::Px(5.0),
                    align_items: AlignItems::Center,
                    ..default()
                }))
                .with_children(|item| {
                    if let (Some(path), Some(server)) = (counter.picture(), &server) {
                        let mut picture = item.spawn((
                            ImageNode::new(server.load(path)),
                            Node { width: Val::Px(20.0), height: Val::Px(20.0), ..default() },
                        ));
                        if counter == Counter::Food {
                            picture.insert(FoodPicture);
                        }
                    }
                    let ink = if counter == Counter::Time { kit::FAINT } else { kit::INK };
                    item.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|lines| {
                        lines.spawn((counter, kit::Letters(15.0, 13.0), kit::label("", 15.0, ink)));
                        if counter != Counter::Time {
                            lines.spawn((CounterName(counter), kit::label(counter.name(), 10.0, kit::FAINT)));
                        }
                    });
                });
            }
        });
}

/// Show scrap while the player's home is a dumpster.
pub fn picture_the_food(
    server: Res<AssetServer>,
    homes: Query<(&Building, &Owner), Changed<Building>>,
    mut pictures: Query<&mut ImageNode, With<FoodPicture>>,
    mut names: Query<(&CounterName, &mut Text)>,
) {
    let Some((home, _)) = homes.iter().find(|(home, owner)| {
        owner.player_id == LOCAL_PLAYER && building_stats(home.kind).build_time == 0
    }) else {
        return;
    };
    let scrap = home.kind == BuildingKind::TheDumpster;
    for mut picture in pictures.iter_mut() {
        picture.image = server.load(if scrap { "sprites/ui/scrap.png" } else { "sprites/ui/food.png" });
    }
    for (_, mut text) in names.iter_mut().filter(|(n, _)| n.0 == Counter::Food) {
        text.0 = if scrap { "scrap" } else { "food" }.into();
    }
}

pub fn update_resource_bar(
    purses: Res<PlayerResources>,
    clock: Option<Res<SimClock>>,
    fit: Option<Res<kit::Fit>>,
    mut bar: Query<&mut Node, With<ResourceBarRoot>>,
    mut counters: Query<(&Counter, &mut Text, &mut TextColor)>,
    mut holders: Query<(&Holder, &mut Node), Without<ResourceBarRoot>>,
    mut names: Query<&mut Node, (With<CounterName>, Without<Holder>, Without<ResourceBarRoot>)>,
) {
    let Some(purse) = purses.players.get(LOCAL_PLAYER as usize) else {
        return;
    };
    let small = fit.is_some_and(|f| f.small());
    let (corner, gap, padding) = if small { (8.0, 9.0, (8.0, 5.0)) } else { (10.0, 14.0, (12.0, 7.0)) };
    for mut node in bar.iter_mut().filter(|n| n.top != Val::Px(corner)) {
        (node.top, node.left) = (Val::Px(corner), Val::Px(corner));
        node.column_gap = Val::Px(gap);
        node.padding = UiRect::axes(Val::Px(padding.0), Val::Px(padding.1));
        // The pictures have to do on a phone.
        for mut name in &mut names {
            name.display = if small { Display::None } else { Display::Flex };
        }
    }
    // Most armies never see an NFT.
    for (_, mut node) in holders.iter_mut().filter(|(h, _)| h.0 == Counter::Nft) {
        let display = if purse.nfts > 0 { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    let tick = clock.map_or(0, |c| c.tick);
    for (counter, mut text, mut color) in counters.iter_mut() {
        let now = counter.read(purse, tick);
        if text.0 != now {
            text.0 = now;
        }
        if *counter == Counter::Supply {
            let full = purse.supply >= purse.supply_cap;
            color.set_if_neq(TextColor(if full { kit::RED } else { kit::INK }));
        }
    }
}
