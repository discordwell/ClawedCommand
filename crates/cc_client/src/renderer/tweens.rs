//! What a unit is doing, told to its puppet: how fast it really walks, when it
//! draws back and strikes, that it was hit, how high it flies.

use bevy::prelude::*;
use bevy::time::Fixed as Steps;

use crate::renderer::figures::{Figure, Figures};
use crate::renderer::ground::relief::height_at;
use crate::renderer::hits::UnitHit;
use crate::renderer::units::{Facing, Stood};
use crate::setup::UnitMesh;
use crate::who::Who;
use cc_core::status_effects::{StatusEffectId, StatusEffects};
use cc_core::components::{AttackStats, AttackTarget, AttackType, AttackTypeMarker, Dead, Downed, GatherState, Gathering, MoveTarget, Position};
use cc_core::coords::world_to_screen;
use cc_puppet::motion::{cadence, lengthened, slope};
use cc_sim::campaign::birds::Flies;
use cc_sim::campaign::junk::Grown;
use cc_sim::resources::MapResource;

/// Seconds of the one-shot moves.
const SPAWN_SECS: f32 = 0.32;
const FLINCH_SECS: f32 = 0.28;
/// Seconds of a step of the simulation.
const STEP_SECS: f32 = 0.1;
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
    lunge_way: Vec2,
    spawn: f32,
    /// How far a flying bird is off the ground, 0 to 1, and the height it has
    /// kept from the ground before: cliffs pass below it.
    aloft: f32,
    height: Option<f32>,
    /// Where the figure is drawn, from the point on the ground it stands on.
    pub offset: Vec2,
    /// In sizes of itself per second.
    speed: f32,
    /// Ticks to the next blow when last looked, and seconds since the last
    /// one and from one to the next.
    cooldown: u32,
    since_blow: f32,
    between: f32,
    /// How far it has puffed itself up.
    large: f32,
}

impl TweenState {
    pub fn new(who: Who) -> Self {
        let size = who.size();
        Self {
            size,
            weight: ((size - 28.0) / 27.0).clamp(0.0, 1.0),
            flies: who.flies(),
            lunge_way: Vec2::ZERO,
            spawn: SPAWN_SECS,
            aloft: 0.0,
            height: None,
            offset: Vec2::ZERO,
            speed: 0.0,
            cooldown: 0,
            since_blow: 9.0,
            between: 1.0,
            large: 1.0,
        }
    }
}

impl TweenState {
    /// Off the ground now, on wings of its own or while it is carried over.
    pub fn aloft(&self) -> bool {
        self.flies || self.aloft > 0.3
    }

    /// The blow without anybody it lands on: who uses a trick is seen to.
    pub fn gesture(&mut self) {
        (self.since_blow, self.between, self.lunge_way) = (0.0, 1.0, Vec2::ZERO);
    }
}

/// How somebody holds itself because of what works on it: how low it sits (1,
/// or less when it braces itself), whether it sleeps, sees stars, lies there
/// for dead, and how large it is.
fn posture(effects: Option<&StatusEffects>) -> (f32, f32, f32, bool, f32) {
    let (mut low, mut doze, mut reel, mut lies, mut large) = (0.0_f32, 0.0, 0.0, false, 1.0);
    for effect in effects.iter().flat_map(|e| &e.effects).filter(|e| e.remaining_ticks > 0) {
        match effect.effect {
            StatusEffectId::LoafModeActive | StatusEffectId::JunkMortarDeployed | StatusEffectId::Entrenched => low = 1.0,
            StatusEffectId::SiegeNapDeployed | StatusEffectId::Drowsed | StatusEffectId::PowerNapping => {
                (low, doze) = (1.0, 1.0);
            }
            StatusEffectId::ArmorBuff => low = low.max(0.45),
            StatusEffectId::Stunned => reel = 1.0,
            StatusEffectId::PlayingDead => lies = true,
            StatusEffectId::InflatedBombardment => large = 1.3,
            _ => {}
        }
    }
    (low, doze, reel, lies, large)
}

/// Tell every puppet what its unit is doing.
pub fn move_figures(
    time: Res<Time>,
    steps: Res<Time<Steps>>,
    figures: Option<Res<Figures>>,
    mut hits: MessageReader<UnitHit>,
    mut units: Query<
        (
            (Entity, &Position, &Stood),
            (Option<&AttackTarget>, Option<&AttackTypeMarker>, Option<&AttackStats>, Has<Downed>, Option<&StatusEffects>),
            (Has<Flies>, Has<MoveTarget>, Option<&Grown>, Option<&Gathering>),
            (&mut TweenState, &mut Figure, &Facing, &mut Transform),
        ),
        (With<UnitMesh>, Without<Dead>),
    >,
    positions: Query<&Position>,
    map: Res<MapResource>,
) {
    let Some(figures) = figures else {
        return;
    };
    for hit in hits.read() {
        if let Ok((.., (_, mut figure, ..))) = units.get_mut(hit.unit) {
            figure.moment.hit = 1.0;
        }
    }
    let dt = time.delta_secs();
    let part = steps.overstep_fraction();
    for ((_, pos, stood), (target, attack_type, stats, down, effects), (wings, moving, grown_by, gathers), parts) in units.iter_mut() {
        let (mut tween, mut figure, facing, mut transform) = parts;
        let (tween, figure) = (&mut *tween, &mut *figure);
        let m = &mut figure.moment;
        m.clock += dt;
        m.hit = (m.hit - dt / FLINCH_SECS).max(0.0);

        // How fast it really goes, on the ground, in sizes of itself per second.
        let (a, b) = (world_to_screen(stood.0), world_to_screen(pos.world));
        let way = Vec2::new(b.x - a.x, (b.y - a.y) * 2.0).length();
        let speed = if way < 200.0 { way / STEP_SECS / tween.size } else { 0.0 };
        tween.speed += (speed - tween.speed) * (dt * 10.0).min(1.0);
        let walking = ((tween.speed - 0.15) / 0.5).clamp(0.0, 1.0);
        m.walk += (walking - m.walk) * (dt * WALK_BLEND).min(1.0);
        if m.walk > 0.01 {
            let puppet = figures.puppet_at(figure.puppet);
            m.stride += cadence(puppet, tween.speed) * dt;
            m.long = lengthened(puppet, tween.speed);
            let goes = Vec2::new(b.x - a.x, b.y - a.y);
            m.slope += (slope(goes) - m.slope) * (dt * WALK_BLEND).min(1.0);
        } else {
            // Who sets out together does not march in step.
            m.stride = (m.seed % 13) as f32 / 13.0;
        }

        // A blow: drawn back while the next one comes near, struck when it lands.
        let cooldown = stats.map_or(0, |s| s.cooldown_remaining);
        if cooldown > tween.cooldown {
            tween.since_blow = part * STEP_SECS;
            tween.between = cooldown as f32 * STEP_SECS;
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
            tween.lunge_way = way * if melee { 7.0 - 3.0 * tween.weight } else { -2.0 };
        } else {
            tween.since_blow += dt;
        }
        tween.cooldown = cooldown;
        let back = (tween.between * 0.55).clamp(0.25, 0.5);
        let wind = (tween.between * 0.35).clamp(0.12, 0.3);
        let until = cooldown as f32 * STEP_SECS - part * STEP_SECS;
        m.blow = if tween.since_blow < back {
            Some(tween.since_blow / back)
        } else if target.is_some() && cooldown > 0 && until < wind && m.walk < 0.4 {
            Some(-(until / wind).clamp(0.0, 1.0))
        } else {
            None
        };

        let works = gathers.is_some_and(|g| matches!(g.state, GatherState::Harvesting { .. }));
        m.work += (f32::from(u8::from(works)) - m.work) * (dt * 6.0).min(1.0);

        let (low, doze, reel, plays_dead, large) = posture(effects);
        let soon = (dt * 9.0).min(1.0);
        // Who walks gets up for it.
        m.low += (low * (1.0 - m.walk) - m.low) * soon;
        m.doze += (doze - m.doze) * soon;
        m.reel += (reel - m.reel) * soon;
        tween.large += (large - tween.large) * soon;

        // Who has fallen lies there until somebody helps.
        let lies = if down || plays_dead { 1.0 } else { 0.0 };
        m.fall = (m.fall + (lies - m.fall).clamp(-dt * 3.0, dt * 1.8)).clamp(0.0, 1.0);

        tween.aloft += (if wings && moving { 1.0 } else { 0.0 } - tween.aloft) * (dt * 5.0).min(1.0);
        let mut offset = Vec2::new(0.0, if tween.flies { FLY_HEIGHT } else { 0.0 });
        if wings {
            let ground = height_at(&map.map, pos.world);
            let kept = tween.height.unwrap_or(ground);
            let kept = kept + (ground - kept) * (dt * 5.0).min(1.0);
            tween.height = Some(kept);
            offset.y += kept - ground + tween.aloft * FLY_HEIGHT;
        }
        if let Some(b) = m.blow.filter(|b| *b >= 0.0) {
            offset += tween.lunge_way * there_and_back(b);
        }
        // The feet are apart in depth, so the lower one stands before the spot.
        offset.y -= tween.size * STANCE;
        tween.offset = offset;
        transform.translation += offset.extend(0.0);

        tween.spawn = (tween.spawn - dt).max(0.0);
        let parts = grown_by.map_or(0, |g| g.times) as f32;
        figure.grown = pop(1.0 - tween.spawn / SPAWN_SECS).max(0.0) * (1.0 + 0.09 * parts.min(8.0)) * tween.large;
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
}
