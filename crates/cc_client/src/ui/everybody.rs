//! The button that picks all of the player's units, wherever they are (V), and
//! brings them into view. Who was left behind or lost from sight is one click
//! away. Workers stay at their work.

use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, UiScale};

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{
    Backdrop, BuildOrder, Dead, Gathering, HeroIdentity, Owner, Position, UnitType,
};
use cc_core::mutator::is_dream_mission;
use cc_sim::campaign::junk::Load;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{CommandQueue, MapResource};

use super::kit;
use super::unit_panel::PanelBody;
use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::input::InputMode;
use crate::renderer::ground::relief::on_ground;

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
            left: Val::Px(12.0),
            bottom: Val::Px(0.0),
            column_gap: Val::Px(8.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(kit::BUTTON),
        Visibility::Hidden,
        ZIndex(44),
        children![kit::label("V", 15.0, kit::GOLD), kit::label("Everybody", 15.0, kit::INK)],
    ));
}

/// It stands over the small map, and on a phone over the panel of the units.
pub fn place_everybody(
    campaign: Res<CampaignState>,
    explore: Option<Res<ExploreState>>,
    narrow: Res<kit::Narrow>,
    window: Single<&Window>,
    scale: Res<UiScale>,
    unit_panel: Query<(&ComputedNode, &UiGlobalTransform), With<PanelBody>>,
    mut button: Query<(&mut Visibility, &mut Node), With<EverybodyButton>>,
    talk: Option<Res<cc_sim::campaign::state::Talk>>,
) {
    let fights = match campaign.phase {
        CampaignPhase::Inactive => true,
        CampaignPhase::InMission => {
            let dream = campaign.current_mission.as_ref().is_some_and(|m| is_dream_mission(&m.mutators));
            !dream && !explore.is_some_and(|e| e.is_scene)
        }
        _ => false,
    };
    let over_small_map = 152.0;
    let over_panel = unit_panel.iter().next().filter(|(node, _)| node.size().y > 0.0).map(
        |(node, at)| {
            let top = at.translation.y - node.size().y / 2.0;
            (window.height() - top / window.scale_factor()) / scale.0 + 8.0
        },
    );
    let bottom = Val::Px(if narrow.0 { over_panel.unwrap_or(60.0) } else { over_small_map });
    for (mut vis, mut node) in button.iter_mut() {
        // In a scene nobody takes orders.
        kit::show(&mut vis, fights && !talk.as_ref().is_some_and(|t| t.holds));
        if node.bottom != bottom {
            node.bottom = bottom;
        }
    }
}

pub fn pick_everybody(
    keys: Res<ButtonInput<KeyCode>>,
    campaign: Res<CampaignState>,
    mode: Res<InputMode>,
    window: Single<&Window>,
    map: Res<MapResource>,
    mut queue: ResMut<CommandQueue>,
    button: Query<&Interaction, (With<EverybodyButton>, Changed<Interaction>)>,
    shown: Query<&InheritedVisibility, With<EverybodyButton>>,
    heroes: Query<(&HeroIdentity, &Owner, &Position), (Without<Dead>, Without<Backdrop>)>,
    units: Query<(Entity, &Owner, &Position, &UnitType), (Without<Dead>, Without<Gathering>, Without<BuildOrder>, Without<Backdrop>, Without<Load>)>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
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
    }
    if mine.is_empty() {
        return;
    }
    queue.push(GameCommand::Deselect);
    let unit_ids = mine.iter().map(|(e, ..)| EntityId::from_entity(*e)).collect();
    queue.push(GameCommand::Select { unit_ids });

    let places: Vec<Vec2> = mine.iter().map(|(_, _, p, _)| on_ground(&map.map, p.world)).collect();
    let (ref mut view, projection) = *camera;
    let Projection::Orthographic(lens) = projection else {
        return;
    };
    let half = Vec2::new(window.width(), window.height()) * lens.scale * 0.4;
    let here = view.translation.truncate();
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
            view.translation = at.extend(view.translation.z);
        }
    }
}
