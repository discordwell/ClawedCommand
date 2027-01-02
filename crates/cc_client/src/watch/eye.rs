//! The view goes by itself where something happens: to the largest fight one
//! can see, or else to where Claude sent somebody last, or to its army. So it
//! does for who watches a battle, and for who lets their own Claude command one.
//! As soon as somebody moves it, it is theirs, until they press "Follow".

use bevy::prelude::*;

use cc_core::components::{AttackTarget, Building, Dead, Owner, Position, Selected, UnitType};
use cc_core::coords::WorldPos;
use cc_core::math::Fixed;
use cc_sim::resources::{GameState, MapResource, SimClock};
use cc_voice::VoiceScene;
use cc_voice::words::world::ClaudeListens;

use super::Watching;
use crate::LOCAL_PLAYER;
use crate::renderer::camera::{View, camera_system};
use crate::renderer::ground::relief::on_ground;
use crate::renderer::order_marks::{MarkAt, OrderMark, Whose};
use crate::ui::kit::Fit;
use crate::ui::stage::Stage;

/// Seconds between two looks for something better.
const LOOK: f32 = 0.5;
/// So near to each other, in tiles, they fight in one fight.
const ONE_FIGHT: f32 = 7.0;
/// A fight one looks at is left only for one so many times as large.
const LARGER: f32 = 1.6;
/// It stays at a place at least so long, in seconds.
const STAYS: f32 = 3.5;
/// How fast it gets there: so much of the way in a second, over and over.
const HASTE: f32 = 2.2;

/// The view goes by itself now.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct Follows(pub bool);

/// Run condition of the same.
pub fn follows(now: Option<Res<Follows>>) -> bool {
    now.is_some_and(|f| f.0)
}

#[derive(Resource)]
struct Aim {
    at: Option<Vec2>,
    since: f32,
    look: f32,
    /// Where Claude sent somebody last, and how long ago.
    sent: Option<(Vec2, f32)>,
}

impl Default for Aim {
    fn default() -> Self {
        // It looks at once, and is free to go anywhere.
        Self { at: None, since: STAYS, look: 0.0, sent: None }
    }
}

pub fn register(app: &mut App) {
    app.init_resource::<Aim>().init_resource::<Follows>().add_systems(
        Update,
        (
            begin.run_if(resource_added::<Watching>),
            begin_with_claude.run_if(not(resource_exists::<Watching>)),
            let_go.run_if(follows),
            follow.run_if(follows),
        )
            .chain()
            .after(camera_system),
    );
}

/// From farther away than one plays: who watches wants to see all of a fight.
fn begin(mut follows: ResMut<Follows>, fit: Res<Fit>, mut camera: Single<&mut Projection, With<Camera2d>>) {
    follows.set_changed();
    follows.0 = true;
    if let Projection::Orthographic(lens) = &mut **camera {
        lens.scale = if fit.small() { 1.7 } else { 1.25 };
    }
}

/// With a Claude of one's own it begins when that one comes, and with every
/// battle; but who has moved the view or picked somebody is playing.
fn begin_with_claude(
    claude: Option<Res<ClaudeListens>>,
    clock: Res<SimClock>,
    view: Res<View>,
    picked: Query<(), With<Selected>>,
    mut follows: ResMut<Follows>,
    mut before: Local<(bool, u64)>,
) {
    let here = claude.is_some_and(|c| c.0);
    let anew = here && (!before.0 || clock.tick < before.1);
    *before = (here, clock.tick);
    let now = if anew { *view == View::default() && picked.is_empty() } else { here && follows.0 };
    follows.set_if_neq(Follows(now));
}

/// It is the player's as soon as they move it. In a battle of their own a click
/// on the map is enough: nothing may slip away from under the pointer.
fn let_go(
    view: Res<View>,
    watching: Option<Res<Watching>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<&Interaction>,
    picked: Query<(), Added<Selected>>,
    mut follows: ResMut<Follows>,
) {
    let clicks = mouse.any_just_pressed([MouseButton::Left, MouseButton::Right])
        && buttons.iter().all(|i| *i == Interaction::None);
    if view.just_moved() || watching.is_none() && (clicks || !picked.is_empty()) {
        follows.set_if_neq(Follows(false));
    }
}

#[allow(clippy::type_complexity)]
fn follow(
    time: Res<Time<Real>>,
    map: Res<MapResource>,
    (window, fit): (Single<&Window>, Res<Fit>),
    (watching, follows): (Option<Res<Watching>>, Res<Follows>),
    (scene, stage, game): (Res<VoiceScene>, Res<Stage>, Res<GameState>),
    mut aim: ResMut<Aim>,
    mut marks: MessageReader<OrderMark>,
    people: Query<(&Position, &Owner, &UnitType, Has<AttackTarget>, &InheritedVisibility), Without<Dead>>,
    houses: Query<(&Position, &Owner, &Building), Without<Dead>>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
) {
    // The stage has the view for itself, and in the pause nothing happens.
    let plays = *scene == VoiceScene::Rts && *game == GameState::Playing && !stage.is_up();
    if watching.is_none() && !plays {
        return;
    }
    if follows.is_changed() {
        *aim = Aim::default();
    }
    let dt = time.delta_secs().min(0.1);
    let flat = |at: WorldPos| Vec2::new(at.x.to_num(), at.y.to_num());
    for mark in marks.read() {
        if let (MarkAt::Ground(tile), Whose::Claude { .. }) = (mark.at, mark.whose) {
            aim.sent = Some((flat(WorldPos::from_grid(tile)), 0.0));
        }
    }
    aim.since += dt;
    aim.look -= dt;
    if let Some((_, ago)) = &mut aim.sent {
        *ago += dt;
    }
    if aim.look <= 0.0 {
        aim.look = LOOK;
        let fighters: Vec<Vec2> = people
            .iter()
            .filter(|(.., fights, seen)| *fights && seen.get())
            .map(|(at, ..)| flat(at.world))
            .collect();
        let around = |at: Vec2| fighters.iter().filter(move |f| f.distance(at) < ONE_FIGHT);
        let middle = |at: Vec2| around(at).sum::<Vec2>() / around(at).count().max(1) as f32;
        let largest = fighters.iter().map(|at| (around(*at).count(), *at)).max_by_key(|(many, _)| *many);
        let here = aim.at.map_or(0, |at| around(at).count());
        let army = || {
            let mine = people.iter().filter(|(_, o, u, ..)| o.player_id == LOCAL_PLAYER && !u.kind.is_worker());
            let all: Vec<Vec2> = mine.map(|(at, ..)| flat(at.world)).collect();
            let near = |at: Vec2| all.iter().filter(move |a| a.distance(at) < ONE_FIGHT);
            let (_, most) = all.iter().map(|at| (near(*at).count(), *at)).max_by_key(|(many, _)| *many)?;
            Some(near(most).sum::<Vec2>() / near(most).count().max(1) as f32)
        };
        let home = || {
            let mut mine = houses.iter().filter(|(_, o, b)| o.player_id == LOCAL_PLAYER && b.kind.is_hq());
            mine.next().map(|(at, ..)| flat(at.world))
        };
        // It goes along with a fight, and leaves it for a much larger one.
        let to = match largest {
            Some(_) if here > 1 && largest.is_some_and(|(many, _)| (many as f32) < here as f32 * LARGER) => {
                aim.at.map(middle)
            }
            Some((many, at)) if many > 1 => Some(middle(at)),
            _ => aim.sent.filter(|(_, ago)| *ago < STAYS).map(|(at, _)| at).or_else(army).or_else(home),
        };
        let near = |a: Vec2, b: Vec2| a.distance(b) < ONE_FIGHT;
        if let Some(to) = to
            && (aim.since >= STAYS || aim.at.is_none_or(|at| near(at, to)))
        {
            if aim.at.is_none_or(|at| !near(at, to)) {
                aim.since = 0.0;
            }
            aim.at = Some(to);
        }
    }
    let (eye, Projection::Orthographic(lens)) = &mut *camera else { return };
    let Some(at) = aim.at else { return };
    let there = WorldPos::new(Fixed::from_num(at.x), Fixed::from_num(at.y));
    let free = match &watching {
        Some(watching) => super::screen::free_middle(&fit, &window, watching.folded),
        None => fit.free(&window).middle,
    };
    let goal = on_ground(&map.map, there) - free * lens.scale;
    let here = eye.translation.truncate();
    let next = here.lerp(goal, 1.0 - (-HASTE * dt).exp());
    eye.translation = next.extend(eye.translation.z);
}
