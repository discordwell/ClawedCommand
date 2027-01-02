//! What a mission draws on the map besides units and ground: how far lookouts
//! see, and the glances the camera takes at places the story points to.

use bevy::prelude::*;

use cc_core::components::{
    AttackTarget, Building, Dead, HeroIdentity, Look, MoveTarget, Owner, Position, Selected, UnitType,
};
use cc_core::coords::{TILE_HALF_HEIGHT, TILE_HALF_WIDTH, WorldPos, depth_z};
use cc_core::hero::HeroId;
use cc_core::mission::FocusTarget;
use cc_sim::campaign::instincts::{ALARM_TICKS, Lookout};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::MapResource;

use crate::LOCAL_PLAYER;
use crate::explore::ExploreState;
use crate::ui::dialogue::DialogueState;
use crate::ui::goals::GoalLine;
use crate::ui::kit::Fit;
use crate::ui::stage::Stage;
use crate::who::Who;
use crate::renderer::camera::View;
use crate::renderer::figures::Figure;
use crate::renderer::fog::FogOfWar;
use crate::renderer::ground::relief::on_ground;
use crate::renderer::minimap::{FOES, MinimapPings};

/// Over the fog, under every screen.
const Z: f32 = 101.0;

/// What a lookout sees: a soft disc that turns red while it has somebody in
/// sight. It shows through the fog, because Kelpie hears the enemy's radio.
#[derive(Component)]
pub struct SightDisc(Entity);

pub fn update_sight_discs(
    mut commands: Commands,
    map: Res<MapResource>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    lookouts: Query<(Entity, &Lookout, &Position), Without<Dead>>,
    mut discs: Query<(Entity, &SightDisc, &mut Transform, &MeshMaterial2d<ColorMaterial>)>,
) {
    let mut drawn = Vec::new();
    for (disc, of, mut transform, material) in discs.iter_mut() {
        let Ok((lookout_id, lookout, pos)) = lookouts.get(of.0) else {
            commands.entity(disc).despawn();
            continue;
        };
        drawn.push(lookout_id);
        transform.translation = on_ground(&map.map, pos.world).extend(Z);
        let color = shade(lookout.noticed);
        if materials.get(&material.0).is_some_and(|m| m.color != color)
            && let Some(material) = materials.get_mut(&material.0)
        {
            material.color = color;
        }
    }
    for (id, lookout, pos) in lookouts.iter().filter(|(id, ..)| !drawn.contains(id)) {
        let reach = lookout.sight as f32 * std::f32::consts::SQRT_2;
        commands.spawn((
            SightDisc(id),
            Mesh2d(meshes.add(Ellipse::new(reach * TILE_HALF_WIDTH, reach * TILE_HALF_HEIGHT))),
            MeshMaterial2d(materials.add(shade(lookout.noticed))),
            Transform::from_translation(on_ground(&map.map, pos.world).extend(Z)),
        ));
    }
}

/// Calm yellow, then red as the alarm comes nearer.
fn shade(noticed: u32) -> Color {
    let alarm = (noticed as f32 / ALARM_TICKS as f32).min(1.0);
    Color::srgba(1.0, 0.82 - 0.7 * alarm, 0.3 - 0.2 * alarm, 0.13 + 0.25 * alarm)
}

/// How quickly the camera glides: the share of the way it covers in a second.
const GLIDE: f32 = 4.5;

/// So far from their middle those who talk to each other are seen together.
const TOGETHER: f32 = 260.0;

/// On the stage the camera glides to the place a trigger names, else to those who
/// speak and stand on the map, and stays as long as the scene. Before the first
/// order it glides back to where the player was looking. In play the view is the
/// player's.
pub fn look_there(
    time: Res<Time<Real>>,
    stage: Res<Stage>,
    (view, follows): (Res<View>, Option<Res<crate::watch::Follows>>),
    map: Res<MapResource>,
    (campaign, dialogue): (Res<CampaignState>, Res<DialogueState>),
    mut explore: ResMut<ExploreState>,
    mut home: Local<Option<Vec2>>,
    people: Query<(&UnitType, Option<&HeroIdentity>, Option<&Look>, &Position), Without<Dead>>,
    window: Single<&Window>,
    fit: Res<Fit>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
) {
    let (ref mut camera, projection) = *camera;
    if explore.is_scene || explore.runtime.is_none() {
        *home = None;
        return;
    }
    let here = camera.translation.truncate();
    let to = if stage.is_up() {
        let off = match projection {
            Projection::Orthographic(lens) => fit.free(&window).middle * lens.scale,
            _ => Vec2::ZERO,
        };
        let named = match &explore.camera_target {
            Some(FocusTarget::Pos(place)) => Some(on_ground(&map.map, WorldPos::from_grid(*place))),
            _ => None,
        };
        // All of them if they fit, else whoever speaks just now.
        let cast = || {
            let spots = |speaks: &dyn Fn(&str) -> bool| -> Vec<Vec2> {
                let who = people.iter().filter(|(unit, hero, look, _)| speaks(Who::new(unit.kind, *hero, *look).name()));
                who.map(|(.., at)| on_ground(&map.map, at.world)).collect()
            };
            let all = spots(&|name| stage.cast.iter().any(|c| name.ends_with(c.as_str())));
            let middle = all.iter().sum::<Vec2>() / all.len().max(1) as f32;
            if !all.is_empty() && all.iter().all(|at| at.distance(middle) < TOGETHER) {
                return Some(middle);
            }
            let now = dialogue.line()?;
            spots(&|name| name.ends_with(now.speaker.as_str())).first().copied()
        };
        let Some(there) = named.or_else(cast) else { return };
        home.get_or_insert(here);
        there - off
    } else {
        explore.camera_target = None;
        // It goes back to nothing when it goes along with a fight by itself.
        let elsewhere = follows.is_some_and(|f| f.0);
        let over = campaign.won_at.is_some() || campaign.last_order || view.just_moved() || elsewhere;
        match *home {
            Some(back) if !over && here.distance(back) > 6.0 => back,
            _ => {
                *home = None;
                return;
            }
        }
    };
    let share = (time.delta_secs() * GLIDE).min(1.0);
    camera.translation += ((to - here) * share).extend(0.0);
}

/// `PanCamera` in play: a ring on the small map.
pub fn ring_there(mut campaign: ResMut<CampaignState>, mut pings: Option<ResMut<MinimapPings>>) {
    if campaign.rings.is_empty() {
        return;
    }
    for at in std::mem::take(&mut campaign.rings) {
        if let Some(pings) = pings.as_mut() {
            pings.add(WorldPos::from_grid(at), FOES);
        }
    }
}

/// A picture of the mission's `scenery`, and the trigger that takes it away.
#[derive(Component)]
pub struct SceneryPicture(Option<String>);

/// Stand the scenery of a mission on its map, once a mission.
pub fn place_scenery(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    assets: Res<AssetServer>,
    pictures: Query<(Entity, &SceneryPicture)>,
    mut placed: Local<u64>,
) {
    let up = campaign.current_mission.as_ref().filter(|_| campaign.phase != CampaignPhase::MainMenu);
    if up.is_none() || *placed != campaign.mission_generation {
        for (picture, _) in pictures.iter() {
            commands.entity(picture).despawn();
        }
        *placed = if up.is_some() { campaign.mission_generation } else { 0 };
        for thing in up.iter().flat_map(|m| &m.scenery) {
            let at = WorldPos::from_grid(thing.at);
            // It stands on the lower third of its picture.
            let foot = Vec2::Y * thing.width * 0.36;
            let z = if thing.flat { -0.55 } else { depth_z(at) };
            let mut picture = commands.spawn((
                SceneryPicture(thing.until.clone()),
                Sprite {
                    image: assets.load(format!("sprites/scenery/{}.png", thing.picture)),
                    custom_size: Some(Vec2::splat(thing.width)),
                    ..default()
                },
                Transform::from_translation((on_ground(&map.map, at) + foot).extend(z)),
            ));
            if thing.picture == "taser_rod" {
                picture.insert(RodOnTheGround);
            }
        }
        return;
    }
    for (picture, SceneryPicture(until)) in pictures.iter() {
        if until.as_ref().is_some_and(|t| campaign.fired_triggers.contains(t)) {
            commands.entity(picture).despawn();
        }
    }
}

/// Kelpie's taser rod, as long as it lies on the ground.
#[derive(Component)]
pub struct RodOnTheGround;

/// Then she cannot have it in her hand.
pub fn hold_the_rod(
    lies_there: Query<(), With<RodOnTheGround>>,
    mut figures: Query<(&HeroIdentity, &mut Figure)>,
) {
    for (hero, mut figure) in &mut figures {
        let empty = hero.hero_id == HeroId::Kelpie && !lies_there.is_empty();
        if figure.moment.empty_handed != empty {
            figure.moment.empty_handed = empty;
        }
    }
}

/// The name of a place on the map, by its number in the mission.
#[derive(Component)]
pub struct PlaceName(usize);

/// A house so near to a place, in squared tiles, bears its name.
const NAMED_HOUSE: f32 = 9.0;

/// Under the units, over the ground they stand on.
const NAMES_Z: f32 = -0.4;

/// What people call a place stands small on the ground there, where a house is
/// or where the goal line speaks of it.
pub fn name_places(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    fog: Option<Res<FogOfWar>>,
    goal: Res<GoalLine>,
    explore: Res<ExploreState>,
    houses: Query<&Position, (With<Building>, Without<Dead>)>,
    camera: Single<&Projection, With<Camera2d>>,
    mut names: Query<(Entity, &PlaceName, &mut Transform, &mut Visibility)>,
    mut written: Local<u64>,
) {
    let mission = campaign.current_mission.as_ref().filter(|_| campaign.phase == CampaignPhase::InMission && !explore.is_scene);
    let now = if mission.is_some() { campaign.mission_generation } else { 0 };
    if *written != now {
        *written = now;
        for (name, ..) in &names {
            commands.entity(name).despawn();
        }
        for (i, place) in mission.iter().flat_map(|m| m.places.iter().enumerate()) {
            let name = place.name.strip_prefix("the ").unwrap_or(&place.name);
            commands.spawn((
                PlaceName(i),
                Text2d::new(format!(" {name} ")),
                TextFont { font_size: 13.0, ..default() },
                TextColor(Color::srgba(0.93, 0.95, 0.97, 0.9)),
                TextBackgroundColor(Color::srgba(0.02, 0.03, 0.06, 0.45)),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        return;
    }
    let Some(mission) = mission else {
        return;
    };
    // As large on the glass however far away.
    let zoom = match *camera {
        Projection::Orthographic(lens) => lens.scale.max(0.8),
        _ => 1.0,
    };
    for (_, name, mut at, mut vis) in &mut names {
        let Some(place) = mission.places.get(name.0) else {
            continue;
        };
        let here = WorldPos::from_grid(place.at);
        let spoken_of = goal.text().contains(place.name.strip_prefix("the ").unwrap_or(&place.name));
        let shown = spoken_of || houses.iter().any(|h| h.world.distance_squared(here) < NAMED_HOUSE);
        vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        let under = Vec2::Y * (54.0 + 12.0 * zoom);
        // Where nobody looks there is nobody to cover, but the dark.
        let z = if fog.as_ref().is_none_or(|f| f.in_sight(place.at)) { NAMES_Z } else { Z };
        let to = Transform::from_translation((on_ground(&map.map, here) - under).extend(z)).with_scale(Vec3::splat(zoom));
        at.set_if_neq(to);
    }
}

/// The army may walk this far from the middle of the window before the camera
/// comes along, as a share of the window.
const FREE_SHARE: Vec2 = Vec2::new(0.22, 0.18);

/// While the goal is out of view the camera looks ahead of the army towards it,
/// by this share of the window.
const AHEAD_SHARE: f32 = 0.3;

/// In a mission the camera comes along when the selected units walk out of the
/// middle of the window, and looks ahead to a goal that is out of view, so that
/// a click on the arrow at the edge always leads on. What the player holds
/// himself ([`View`]) it leaves alone, and the ground under a box he draws, and a
/// fight of the others that he can see.
pub fn come_along(
    time: Res<Time<Real>>,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    explore: Res<ExploreState>,
    window: Single<&Window>,
    army: Query<(&Position, &Owner, Has<MoveTarget>), (With<Selected>, With<UnitType>)>,
    others: Query<(&Position, &Owner), (With<AttackTarget>, Without<Selected>, Without<Dead>)>,
    goal: Res<GoalLine>,
    fit: Res<Fit>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut whose: ResMut<View>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
) {
    let (ref mut view, projection) = *camera;
    let Projection::Orthographic(lens) = projection else {
        return;
    };
    let mine = || army.iter().filter(|(_, owner, _)| owner.player_id == LOCAL_PLAYER);
    let walking = mine().any(|(.., moving)| moving);
    let mine: Vec<Vec2> = mine().map(|(pos, ..)| on_ground(&map.map, pos.world)).collect();
    let mut middle = mine.iter().sum::<Vec2>() / mine.len().max(1) as f32;
    let free_part = fit.free(&window);
    let view_size = free_part.size * lens.scale;
    let here = view.translation.truncate() + free_part.middle * lens.scale;
    let seen = |at: Vec2| (at - here).abs().cmple(view_size / 2.0).all();
    let in_view = !mine.is_empty() && seen(middle);
    let watches = others.iter().any(|(at, owner)| owner.player_id == LOCAL_PLAYER && seen(on_ground(&map.map, at.world)));
    if mouse.pressed(MouseButton::Left) {
        whose.touch();
    }
    let free = whose.free(time.delta_secs(), in_view) && !mouse.pressed(MouseButton::Left) && !watches;
    let mission = campaign.phase == CampaignPhase::InMission && campaign.current_mission.is_some();
    // A skirmish has a mark once it is time to march.
    let marches = campaign.phase == CampaignPhase::Inactive && goal.mark.is_some();
    if !free || mine.is_empty() || !(mission || marches) || explore.is_scene || explore.camera_target.is_some() {
        return;
    }
    let roams = view_size * FREE_SHARE;
    match goal.mark.filter(|_| goal.off_screen && in_view) {
        Some(mark) => {
            let way = on_ground(&map.map, mark) - middle;
            middle += way.clamp_length_max(view_size.min_element() * AHEAD_SHARE);
        }
        None if !walking => return,
        None => {}
    }
    let off = middle - here;
    let too_far = off - off.clamp(-roams, roams);
    view.translation += (too_far * (time.delta_secs() * 3.0).min(1.0)).extend(0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Two cats that march, and a view the player has just moved by `by` pixels.
    /// How far it has moved by itself after so many seconds.
    fn slid(by: f32, secs: u32) -> f32 {
        let mut app = App::new();
        let mut campaign = CampaignState::default();
        campaign.load_mission(default());
        campaign.phase = CampaignPhase::InMission;
        app.insert_resource(campaign)
            .insert_resource(Time::<Real>::default())
            .insert_resource(MapResource { map: cc_core::map::GameMap::new(64, 64) })
            .init_resource::<ExploreState>()
            .init_resource::<GoalLine>()
            .init_resource::<Fit>()
            .init_resource::<View>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, come_along);
        app.world_mut().spawn(Window::default());
        let feet = WorldPos::from_grid(cc_core::coords::GridPos::new(30, 30));
        let eye = on_ground(&app.world().resource::<MapResource>().map, feet) + Vec2::X * by;
        let lens = Projection::Orthographic(OrthographicProjection::default_2d());
        let camera = app.world_mut().spawn((Camera2d, Transform::from_translation(eye.extend(0.0)), lens)).id();
        for _ in 0..2 {
            app.world_mut().spawn((
                Position { world: feet },
                Owner { player_id: LOCAL_PLAYER },
                UnitType { kind: cc_core::components::UnitKind::Hisser },
                MoveTarget { target: feet },
                Selected,
            ));
        }
        app.world_mut().resource_mut::<View>().hold();
        for _ in 0..secs * 10 {
            app.world_mut().resource_mut::<Time<Real>>().advance_by(Duration::from_millis(100));
            app.update();
        }
        app.world().get::<Transform>(camera).unwrap().translation.truncate().distance(eye)
    }

    /// Regression: on a phone one moved the map to the others, and it slid back to
    /// those who were still picked while a box was drawn around the others.
    #[test]
    fn a_view_that_was_moved_by_hand_stays() {
        assert_eq!(slid(3000.0, 60), 0.0, "away from who is picked it stays for good");
        assert_eq!(slid(600.0, 7), 0.0, "and while they are still in it for a good while");
        assert!(slid(600.0, 12) > 1.0, "then it comes along again");
    }
}
