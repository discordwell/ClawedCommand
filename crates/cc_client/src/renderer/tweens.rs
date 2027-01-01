//! How units move between the places the simulation puts them: they breathe,
//! hop along, lunge at what they hit and flinch when hit. This works on the
//! transform alone, so it also brings the many units to life that have only
//! one picture.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::renderer::animation::AnimState;
use crate::renderer::ground::relief::height_at;
use crate::renderer::hits::UnitHit;
use crate::renderer::unit_art::{ArtMeasures, FRAME, UnitArt};
use crate::renderer::units::Facing;
use crate::setup::UnitMesh;
use crate::who::Who;
use cc_core::components::{AttackTarget, AttackType, AttackTypeMarker, Dead, Downed, MoveTarget, Position};
use cc_core::coords::world_to_screen;
use cc_sim::campaign::birds::Flies;
use cc_sim::campaign::junk::Grown;
use cc_sim::resources::MapResource;

/// Seconds of the one-shot moves.
const SPAWN_SECS: f32 = 0.32;
const LUNGE_SECS: f32 = 0.26;
const FLINCH_SECS: f32 = 0.18;
/// How fast a walk blends in and out, per second.
const WALK_BLEND: f32 = 9.0;
/// How high a flier hangs over its shadow, in map pixels.
const FLY_HEIGHT: f32 = 20.0;

/// How far the lowest foot is below the spot a unit stands on, in sizes.
const STANCE: f32 = 0.12;

/// Quadratic ease-out: decelerates toward 1.0.
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// 0 at both ends, 1 a quarter of the way: out fast, back slowly.
fn there_and_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.25 {
        ease_out(t / 0.25)
    } else {
        let back = (t - 0.25) / 0.75;
        1.0 - back * back * (3.0 - 2.0 * back)
    }
}

/// 0 to 1 with a little too much in between.
fn pop(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let u = t - 1.0;
    1.0 + 2.7 * u * u * u + 1.7 * u * u
}

/// Runtime state of one unit's motion.
#[derive(Component)]
pub struct TweenState {
    /// Figure size on the map, see [`Who::size`].
    pub size: f32,
    /// 0 for the smallest, 1 for the largest: large ones move slowly and little.
    weight: f32,
    flies: bool,
    clock: f32,
    /// 0 standing, 1 walking.
    walk: f32,
    lunge: f32,
    lunge_way: Vec2,
    flinch: f32,
    spawn: f32,
    was: AnimState,
    /// How far a flying bird is off the ground, 0 to 1, and the height it has
    /// kept from the ground before: cliffs pass below it.
    aloft: f32,
    height: Option<f32>,
    /// Where the figure is drawn, from the point on the ground it stands on.
    pub offset: Vec2,
}

impl TweenState {
    pub fn new(who: Who) -> Self {
        let size = who.size();
        Self {
            size,
            weight: ((size - 28.0) / 27.0).clamp(0.0, 1.0),
            flies: who.flies(),
            clock: 0.0,
            walk: 0.0,
            lunge: 0.0,
            lunge_way: Vec2::ZERO,
            flinch: 0.0,
            spawn: SPAWN_SECS,
            was: AnimState::Idle,
            aloft: 0.0,
            height: None,
            offset: Vec2::ZERO,
        }
    }
}

/// Offset, lean and stretch of one moment.
struct Motion {
    offset: Vec2,
    lean: f32,
    stretch: Vec2,
}

/// Breathing, and a step: a hop from foot to foot. A walk sheet has the steps
/// drawn already and only bobs.
fn stand_and_walk(clock: f32, walk: f32, weight: f32, has_sheet: bool) -> Motion {
    use std::f32::consts::TAU;
    let light = 1.0 - weight;
    let breath = (clock * (1.9 + light)).sin() * 0.018 * (1.0 - walk);
    let (hop, tilt, squash) = if has_sheet {
        (1.2, 0.02, 0.0)
    } else {
        (3.0 + 3.5 * light, 0.07 + 0.05 * light, 0.07)
    };
    let step = clock * (1.6 + 0.9 * light) * TAU / 2.0;
    let up = step.sin().abs();
    let land = (1.0 - up).powi(4) * squash * walk;
    Motion {
        offset: Vec2::new(0.0, up * hop * walk),
        lean: step.cos() * tilt * walk,
        stretch: Vec2::new(1.0 - breath + land, 1.0 + breath - land),
    }
}

pub fn flinch_when_hit(mut hits: MessageReader<UnitHit>, mut units: Query<&mut TweenState>) {
    for hit in hits.read() {
        if let Ok(mut tween) = units.get_mut(hit.unit) {
            tween.flinch = FLINCH_SECS;
        }
    }
}

/// Runs after everything that decides where a unit is and what it does.
pub fn apply_unit_tweens(
    time: Res<Time>,
    measures: Res<ArtMeasures>,
    mut query: Query<
        (
            Entity,
            (&AnimState, &Facing, &UnitArt, &Position),
            (Option<&AttackTarget>, Option<&AttackTypeMarker>, Has<Downed>),
            (Has<Flies>, Has<MoveTarget>, Option<&Grown>),
            &mut TweenState,
            &mut Transform,
            &mut Sprite,
            &mut Anchor,
        ),
        (With<UnitMesh>, Without<Dead>),
    >,
    positions: Query<&Position>,
    map: Res<MapResource>,
) {
    let dt = time.delta_secs();
    for (entity, unit, attack, (wings, moving, grown_by), mut tween, mut transform, mut sprite, mut anchor) in
        query.iter_mut()
    {
        let (anim, facing, art, pos) = unit;
        let (target, attack_type, down) = attack;
        if tween.clock == 0.0 {
            // Neighbours do not breathe and hop in step.
            tween.clock = (entity.index_u32() % 17) as f32 * 0.37 + 0.01;
        }
        tween.clock += dt;

        if *anim == AnimState::Attack && tween.was != AnimState::Attack {
            let ahead = Vec2::new(if facing.left { -1.0 } else { 1.0 }, 0.0);
            let way = target
                .and_then(|t| Entity::try_from_bits(t.target.0))
                .and_then(|e| positions.get(e).ok())
                .map(|at| {
                    let (a, b) = (world_to_screen(pos.world), world_to_screen(at.world));
                    Vec2::new(b.x - a.x, a.y - b.y).normalize_or(ahead)
                })
                .unwrap_or(ahead);
            // Claws reach forward; a shot kicks back.
            let melee = attack_type.is_none_or(|a| a.attack_type == AttackType::Melee);
            tween.lunge_way = way * if melee { 9.0 - 3.0 * tween.weight } else { -3.5 };
            tween.lunge = LUNGE_SECS;
        }
        tween.was = *anim;

        let walking = if *anim == AnimState::Walk { 1.0 } else { 0.0 };
        tween.walk += (walking - tween.walk) * (dt * WALK_BLEND).min(1.0);

        let has_sheet = art.walk.is_some();
        tween.aloft += (if wings && moving { 1.0 } else { 0.0 } - tween.aloft) * (dt * 5.0).min(1.0);
        let mut motion = if tween.flies || tween.aloft > 0.3 {
            let wave = (tween.clock * 2.6).sin();
            Motion {
                offset: Vec2::new(0.0, if tween.flies { FLY_HEIGHT } else { 0.0 } + wave * 2.5),
                lean: if facing.left { 0.1 } else { -0.1 } * tween.walk,
                stretch: Vec2::new(1.0 - wave * 0.03, 1.0 + wave * 0.03),
            }
        } else {
            stand_and_walk(tween.clock, tween.walk, tween.weight, has_sheet)
        };
        if wings {
            let ground = height_at(&map.map, pos.world);
            let kept = tween.height.unwrap_or(ground);
            let kept = kept + (ground - kept) * (dt * 5.0).min(1.0);
            tween.height = Some(kept);
            motion.offset.y += kept - ground + tween.aloft * FLY_HEIGHT;
        }
        if tween.lunge > 0.0 {
            let reach = there_and_back(1.0 - tween.lunge / LUNGE_SECS);
            motion.offset += tween.lunge_way * reach;
            motion.lean -= tween.lunge_way.x.signum() * 0.1 * reach;
            tween.lunge = (tween.lunge - dt).max(0.0);
        }
        if tween.flinch > 0.0 {
            let f = tween.flinch / FLINCH_SECS;
            let back = if facing.left { 1.0 } else { -1.0 };
            motion.offset.x += back * f * 3.0 * (1.0 - 0.6 * tween.weight);
            motion.stretch *= Vec2::new(1.0 + 0.12 * f, 1.0 - 0.12 * f);
            tween.flinch = (tween.flinch - dt).max(0.0);
        }
        if down {
            // Who has fallen lies on their back until somebody helps.
            motion = Motion {
                offset: Vec2::new(0.0, tween.size * 0.3),
                lean: if facing.left { -1.45 } else { 1.45 },
                stretch: Vec2::ONE,
            };
        }
        let grown = pop(1.0 - tween.spawn / SPAWN_SECS);
        tween.spawn = (tween.spawn - dt).max(0.0);

        let measure = measures.get(&sprite.image);
        let mirror = if facing.left { -1.0 } else { 1.0 };
        sprite.flip_x = facing.left;
        *anchor = Anchor(measure.feet * Vec2::new(mirror, 1.0) / FRAME as f32);
        // The feet are apart in depth, so the lower one stands before the spot.
        motion.offset.y -= tween.size * STANCE;
        tween.offset = motion.offset;
        transform.translation += motion.offset.extend(0.0);
        transform.rotation = Quat::from_rotation_z(motion.lean);
        let parts = grown_by.map_or(0, |g| g.times) as f32;
        let scale = tween.size / measure.side.max(1.0) * grown.max(0.0) * (1.0 + 0.09 * parts.min(8.0));
        transform.scale = (motion.stretch * scale).extend(scale.max(1e-3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_shot_moves_end_where_they_began() {
        assert!(there_and_back(0.0).abs() < 1e-6 && there_and_back(1.0).abs() < 1e-6);
        assert!((there_and_back(0.25) - 1.0).abs() < 1e-6);
        assert!(pop(0.0).abs() < 1e-5 && (pop(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_unit_that_stands_does_not_hop() {
        for i in 0..100 {
            let m = stand_and_walk(i as f32 * 0.07, 0.0, 0.2, false);
            assert_eq!(m.offset, Vec2::ZERO);
            assert_eq!(m.lean, 0.0);
        }
    }

    #[test]
    fn a_step_never_goes_underground() {
        for i in 0..100 {
            let m = stand_and_walk(i as f32 * 0.07, 1.0, 0.2, false);
            assert!(m.offset.y >= 0.0);
        }
    }
}
