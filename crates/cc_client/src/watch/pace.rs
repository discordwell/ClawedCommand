//! How fast a battle goes by while somebody watches: as they like, or by
//! itself. Then it hurries while nobody fights, and takes its time as soon as
//! blows fall or a wave is in sight.

use bevy::prelude::*;

use cc_core::components::{AttackTarget, Building, Dead, Owner, Position, UnitType};
use cc_core::coords::WorldPos;
use cc_core::math::Fixed;
use cc_sim::record::Replay;
use cc_sim::resources::SimClock;

use super::Watching;
use super::screen::{Reading, read};
use crate::LOCAL_PLAYER;

#[derive(Clone, Copy, PartialEq)]
pub enum Pace {
    Auto,
    Times(f32),
}

/// How much is going on, as far as one can see it.
#[derive(Resource, Default, Clone, Copy)]
struct Heat {
    /// Everybody who hits somebody or something, of both sides.
    strikers: usize,
    /// Those of them who hit one who can hit back, and not a house.
    fighters: usize,
    /// Enemies who can fight and are near somebody of ours.
    at_the_door: usize,
    /// Seconds until the next look.
    look: f32,
}

const LOOK: f32 = 0.3;
/// An enemy this near to one of ours is about to strike, in tiles.
const AT_THE_DOOR: i32 = 8;

const CALM: f32 = 4.0;
const SCRAP: f32 = 2.0;
/// So many enemies before ours are a wave, and so many who fight a battle.
const A_WAVE: usize = 5;
const A_BATTLE: usize = 8;
/// The last of it is seen as it was, in ticks.
const LAST: u64 = 80;
/// It slows down in so many seconds, and takes longer to hurry again.
const SLOWS: f32 = 0.35;
const HURRIES: f32 = 1.0;

pub fn register(app: &mut App) {
    app.init_resource::<Heat>()
        .add_systems(Update, (look_around, keep_pace).chain().after(read).run_if(resource_exists::<Watching>));
}

fn look_around(
    time: Res<Time<Real>>,
    mut heat: ResMut<Heat>,
    people: Query<(&Position, &Owner, &UnitType, Option<&AttackTarget>, &InheritedVisibility), Without<Dead>>,
    houses: Query<(&Position, &Owner), (With<Building>, Without<Dead>)>,
) {
    heat.look -= time.delta_secs();
    if heat.look > 0.0 {
        return;
    }
    let ours = |owner: &Owner| owner.player_id == LOCAL_PLAYER;
    let mine = people.iter().map(|(at, owner, ..)| (at, owner)).chain(&houses).filter(|(_, owner)| ours(owner));
    let mine: Vec<WorldPos> = mine.map(|(at, _)| at.world).collect();
    let near = Fixed::from_num(AT_THE_DOOR * AT_THE_DOOR);
    let seen = || people.iter().filter(|(.., seen)| seen.get());
    let hit = || seen().filter_map(|(.., hits, _)| hits);
    *heat = Heat {
        strikers: hit().count(),
        fighters: hit().filter(|hits| Entity::try_from_bits(hits.target.0).is_some_and(|foe| people.contains(foe))).count(),
        at_the_door: seen()
            .filter(|(_, owner, unit, ..)| !ours(owner) && !unit.kind.is_worker())
            .filter(|(at, ..)| mine.iter().any(|one| one.distance_squared(at.world) < near))
            .count(),
        look: LOOK,
    };
}

fn wanted(heat: &Heat, left: u64) -> f32 {
    if heat.at_the_door >= A_WAVE || heat.fighters >= A_BATTLE || left < LAST {
        1.0
    } else if heat.strikers > 1 {
        SCRAP
    } else {
        CALM
    }
}

fn keep_pace(
    real: Res<Time<Real>>,
    mut time: ResMut<Time<Virtual>>,
    (now, replay, heat, reading): (Res<SimClock>, Res<Replay>, Res<Heat>, Res<Reading>),
    mut watching: ResMut<Watching>,
    mut speed: Local<f32>,
) {
    let dt = real.delta_secs().min(0.1);
    if watching.is_added() {
        *speed = CALM;
    }
    *speed = match watching.pace {
        Pace::Times(times) => times,
        Pace::Auto => {
            let left = replay.record.end.tick.saturating_sub(now.tick);
            let to = wanted(&heat, left).min(reading.lets(&replay.record, now.tick));
            let secs = if to < *speed { SLOWS } else { HURRIES };
            // As far from twice to four times as from once to twice.
            (speed.max(0.5).ln() + (to.ln() - speed.max(0.5).ln()) * (1.0 - (-dt / secs).exp())).exp()
        }
    };
    if time.relative_speed() != *speed {
        time.set_relative_speed(*speed);
    }
    if watching.paused != time.is_paused() {
        if watching.paused { time.pause() } else { time.unpause() }
    }
    watching.bypass_change_detection().took += time.delta_secs() / speed.max(0.5);
}
