//! The button that picks all of the player's units, wherever they are (V), and
//! brings them into view. Who was left behind or lost from sight is one click
//! away. Workers stay at their work. And where it stands, with the small map
//! and the notice of an attack.

use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, UiScale};

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    Backdrop, BuildOrder, Dead, Downed, Gathering, HeroIdentity, Owner, Position, UnitType,
};
use cc_core::mutator::is_dream_mission;
use cc_sim::campaign::junk::Load;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{CommandQueue, GameState, MapResource};

use super::kit;
use super::under_attack::Notice;
use super::unit_panel::PanelBody;
use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::input::InputMode;
use crate::renderer::camera::View;
use crate::renderer::ground::relief::on_ground;
use crate::renderer::minimap::{self, MinimapNode};

const KEY: KeyCode = KeyCode::KeyV;

#[derive(Component)]
pub struct EverybodyButton;

pub fn spawn_everybody(mut commands: Commands) {
    commands.spawn((
        EverybodyButton,
        Button,
        kit::PLAIN,
        Node {
            position_type: PositionType::Absolute,
            column_gap: Val::Px(8.0),
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(kit::BUTTON),
        Visibility::Hidden,
        // Over the line of orders, whose row it shares on a phone.
        ZIndex(46),
        children![
            (kit::KeyName, Node::default(), kit::label("V", 15.0, kit::GOLD)),
            kit::label("Everybody", 15.0, kit::INK),
        ],
    ));
}

/// In a scene nobody takes orders.
pub fn show_everybody(
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    scene: Option<Res<super::letterbox::InScene>>,
    game: Res<GameState>,
    mut button: Query<&mut Visibility, With<EverybodyButton>>,
) {
    let over = crate::moments::over(&game, &campaign).is_some();
    let fights = !over && match campaign.phase {
        CampaignPhase::Inactive => true,
        CampaignPhase::InMission => {
            let dream = campaign.current_mission.as_ref().is_some_and(|m| is_dream_mission(&m.mutators));
            !dream && !explore.is_some_and(|e| e.is_scene)
        }
        _ => false,
    };
    for mut vis in &mut button {
        kit::show(&mut vis, fights && !scene.as_ref().is_some_and(|s| s.0));
    }
}

/// The small map, the button that picks everybody and the notice of an attack
/// stand over each other in the lower left corner. A phone held sideways has
/// the map in the upper corner, one held upright over the panel of the units,
/// and the button in the row of the orders, where the thumbs are.
pub fn place_corner(
    fit: Res<kit::Fit>,
    window: Single<&Window>,
    scale: Res<UiScale>,
    unit_panel: Query<(&ComputedNode, &UiGlobalTransform), With<PanelBody>>,
    purse: Query<(&ComputedNode, &InheritedVisibility), With<super::resource_bar::ResourceBarRoot>>,
    mut small_map: Query<(&mut Node, &Children), (With<MinimapNode>, Without<EverybodyButton>, Without<Notice>)>,
    mut picture: Query<&mut Node, (Without<MinimapNode>, Without<EverybodyButton>, Without<Notice>)>,
    mut button: Query<&mut Node, (With<EverybodyButton>, Without<Notice>)>,
    mut notice: Query<&mut Node, (With<Notice>, Without<EverybodyButton>)>,
) {
    let drawn = minimap::drawn_size(*fit);
    let high = drawn.y + 2.0 * minimap::PADDING;
    // Left, right, top, bottom.
    let (map_at, button_at, notice_at) = if fit.low {
        let row = purse.iter().next().filter(|(node, seen)| seen.get() && node.size().y > 0.0);
        let top = row.map_or(8.0, |(node, _)| 14.0 + node.size().y * node.inverse_scale_factor());
        let below = top + high + 6.0;
        (
            [Some(8.0), None, Some(top), None],
            [Some(8.0), None, None, Some(10.0)],
            [Some(8.0), None, Some(below), None],
        )
    } else if fit.narrow {
        let panel = unit_panel.iter().next().filter(|(node, _)| node.size().y > 0.0);
        let over_panel = panel.map_or(0.0, |(node, at)| {
            let top = at.translation.y - node.size().y / 2.0;
            (window.height() - top / window.scale_factor()) / scale.0 + 8.0
        });
        // As high as over the panel of a group, so that it stays when somebody is picked.
        let bottom = over_panel.max(262.0);
        (
            [Some(12.0), None, None, Some(bottom)],
            [None, Some(16.0), None, Some(9.0)],
            // Beside the map, where it hides nobody.
            [Some(drawn.x + 32.0), None, None, Some(bottom)],
        )
    } else {
        (
            [Some(10.0), None, None, Some(10.0)],
            [Some(12.0), None, None, Some(152.0)],
            [Some(12.0), None, None, Some(192.0)],
        )
    };
    let stand = |mut node: Mut<Node>, at: [Option<f32>; 4]| {
        let [left, right, top, bottom] = at.map(|v| v.map_or(Val::Auto, |v| Val::Px(v.round())));
        if [node.left, node.right, node.top, node.bottom] != [left, right, top, bottom] {
            (node.left, node.right, node.top, node.bottom) = (left, right, top, bottom);
        }
    };
    let size = |mut node: Mut<Node>, to: Vec2| {
        if (node.width, node.height) != (Val::Px(to.x), Val::Px(to.y)) {
            (node.width, node.height) = (Val::Px(to.x), Val::Px(to.y));
        }
    };
    for (node, children) in &mut small_map {
        size(node, drawn + 2.0 * minimap::PADDING);
        if let Some(inner) = children.first().and_then(|c| picture.get_mut(*c).ok()) {
            size(inner, drawn);
        }
    }
    for (node, _) in &mut small_map {
        stand(node, map_at);
    }
    for node in &mut button {
        stand(node, button_at);
    }
    // No wider than the small map over it, or it runs into the talk; beside it, up to the edge.
    let widest = match *fit {
        f if f.low => Val::Px(drawn.x + 2.0 * minimap::PADDING),
        f if f.narrow => Val::Px((window.width() / scale.0 - drawn.x - 44.0).round()),
        _ => Val::Auto,
    };
    for mut node in &mut notice {
        if node.max_width != widest {
            node.max_width = widest;
        }
        stand(node, notice_at);
    }
}

pub fn pick_everybody(
    keys: Res<ButtonInput<KeyCode>>,
    campaign: Res<CampaignState>,
    mode: Res<InputMode>,
    window: Single<&Window>,
    fit: Option<Res<kit::Fit>>,
    map: Res<MapResource>,
    mut queue: ResMut<CommandQueue>,
    button: Query<&Interaction, (With<EverybodyButton>, Changed<Interaction>)>,
    shown: Query<&InheritedVisibility, With<EverybodyButton>>,
    heroes: Query<(&HeroIdentity, &Owner, &Position), (Without<Dead>, Without<Backdrop>)>,
    units: Query<(Entity, &Owner, &Position, &UnitType), (Without<Dead>, Without<Gathering>, Without<BuildOrder>, Without<Backdrop>, Without<Load>)>,
    everyone: Query<(Entity, &Owner, &Position, &UnitType), Without<Dead>>,
    fallen: Query<(), With<Downed>>,
    (mut camera, mut whose): (Single<(&mut Transform, &Projection), With<Camera2d>>, ResMut<View>),
) {
    let clicked = button.iter().any(|i| *i == Interaction::Pressed);
    let key = *mode == InputMode::Normal && keys.just_pressed(KEY);
    if !(clicked || key && shown.iter().any(|v| v.get())) {
        return;
    }
    let mut mine: Vec<_> = units.iter().filter(|(_, o, ..)| o.player_id == LOCAL_PLAYER).collect();
    let base = campaign.current_mission.as_ref().is_some_and(|m| !m.builds.is_empty());
    if campaign.phase == CampaignPhase::Inactive || base {
        mine.retain(|(.., unit)| !unit.kind.is_worker());
        // No fighter stands any more: then it is the workers who can help.
        if !mine.iter().any(|(unit, ..)| !fallen.contains(*unit)) {
            mine = everyone.iter().filter(|(_, o, _, u)| o.player_id == LOCAL_PLAYER && u.kind.is_worker()).collect();
        }
    }
    if mine.is_empty() {
        return;
    }
    queue.push(GameCommand::Deselect);
    let unit_ids = mine.iter().map(|(e, ..)| EntityId::from_entity(*e)).collect();
    queue.push(GameCommand::Select { unit_ids });
    *whose = View::ComesAlong;

    let places: Vec<Vec2> = mine.iter().map(|(_, _, p, _)| on_ground(&map.map, p.world)).collect();
    let (ref mut view, projection) = *camera;
    let Projection::Orthographic(lens) = projection else {
        return;
    };
    let free = fit.map_or(kit::Fit::default(), |f| *f).free(&window);
    let half = free.size * lens.scale * 0.4;
    let middle_off = free.middle * lens.scale;
    let here = view.translation.truncate() + middle_off;
    // Most of them out of view: go there.
    let seen = places.iter().filter(|p| (**p - here).abs().cmple(half).all()).count();
    if seen * 2 < places.len() {
        let middle = places.iter().sum::<Vec2>() / places.len() as f32;
        let nearest = places.iter().min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)));
        // The story is where its hero is, not where the most of them wait.
        let hero = heroes
            .iter()
            .find(|(hero, owner, _)| hero.mission_critical && owner.player_id == LOCAL_PLAYER)
            .map(|(.., p)| on_ground(&map.map, p.world));
        let nearest = hero.as_ref().or(nearest);
        if let Some(at) = nearest {
            view.translation = (at - middle_off).extend(view.translation.z);
        }
    }
}
