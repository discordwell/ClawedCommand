//! What one sees of a trick, made by kinds and not one by one: its name over who
//! does it and a ring as far as it reaches, and over everybody it works on one
//! small sign for as long as it lasts, the same for friends and foes. What a
//! trick does the simulation says (`cc_core::abilities::strikes` and
//! `self_buff_effects`). The signs are on the sheet of the figures and are drawn
//! with them (`figures::marks`). Those that are aimed have more to show:
//! `trick_view`.

use bevy::prelude::*;

use cc_core::abilities::{AbilityId, Strike, self_buff_effects, strikes};
use cc_core::components::{Aura, AuraType, Building, Dead, Overridden, Owner, Position, VisibleThroughFog};
use cc_core::status_effects::{StatusEffectId, StatusEffects};
use cc_sim::resources::MapResource;
use cc_sim::tricks::TrickDone;

use crate::input::orders::called;
use crate::renderer::figures::Figure;
use crate::renderer::hits::{puff, scatter};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::selection::{Side, side_of};
use crate::renderer::trick_view::{BLAST, IN_THE_AIR, ON_THE_GROUND, on_the_floor};
use crate::renderer::tweens::{TweenState, move_figures};
use crate::renderer::units::ground_point;
use crate::renderer::vfx::{MAX_PARTICLES, Particle};
use crate::renderer::zoom_lod;
use crate::setup::UnitMesh;

/// What holds somebody now. In the order of the pictures in
/// `sprites/tricks/signs.png`, the gravest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Tagged,
    Taken,
    Asleep,
    Silenced,
    Slower,
    Weaker,
    /// Everything hurts it more.
    Open,
    Stronger,
    Safer,
    Faster,
    /// It shoots farther.
    Farther,
    Gathers,
    /// Its tricks are ready sooner.
    Sooner,
    /// The fog does not hide it.
    Seen,
    /// Has no picture: stars go round its head.
    Stunned,
}

impl Sign {
    /// How many have a picture.
    pub const PICTURES: usize = Self::Stunned as usize;
    const ALL: [Self; Self::PICTURES + 1] = {
        use Sign::*;
        [
            Tagged, Taken, Asleep, Silenced, Slower, Weaker, Open, Stronger, Safer, Faster, Farther, Gathers, Sooner,
            Seen, Stunned,
        ]
    };

    /// The colour of a ring that brings it.
    fn color(self) -> Color {
        match self {
            Self::Tagged | Self::Open => Color::srgb(1.0, 0.38, 0.3),
            Self::Taken | Self::Sooner => Color::srgb(0.45, 0.9, 1.0),
            Self::Asleep => Color::srgb(0.78, 0.68, 1.0),
            Self::Silenced => Color::srgb(1.0, 0.55, 0.85),
            Self::Slower => Color::srgb(0.38, 0.68, 1.0),
            Self::Weaker => Color::srgb(0.72, 0.52, 1.0),
            Self::Stronger | Self::Farther | Self::Gathers => Color::srgb(1.0, 0.72, 0.25),
            Self::Safer => Color::srgb(0.3, 0.92, 0.6),
            Self::Faster => Color::srgb(0.72, 1.0, 0.35),
            Self::Seen => Color::srgb(0.3, 0.95, 0.8),
            Self::Stunned => Color::srgb(1.0, 0.88, 0.3),
        }
    }
}

/// What an effect shows. Those that come with every blow of somebody and not
/// from a trick show nothing: in a fight everybody would have them.
fn signs_of(effect: StatusEffectId) -> &'static [Sign] {
    use Sign::*;
    use StatusEffectId as Is;
    match effect {
        Is::Tagged => &[Tagged],
        Is::Overridden => &[Taken],
        Is::Drowsed | Is::PowerNapping => &[Asleep],
        Is::Silenced => &[Silenced],
        Is::Stunned => &[Stunned],
        Is::Disoriented | Is::LullabyDebuff | Is::Waterlogged => &[Slower],
        Is::Tilted => &[Slower, Weaker],
        Is::Rattled => &[Weaker],
        Is::Exposed => &[Open],
        Is::HarmonicBuff | Is::DamageBuff => &[Stronger],
        Is::Entrenched => &[Stronger, Safer],
        Is::LoafModeActive | Is::ArmorBuff | Is::PlayingDead | Is::NineLivesReviving => &[Safer],
        Is::Zoomies | Is::SpeedBuff => &[Faster],
        Is::SiegeNapDeployed => &[Safer, Farther],
        Is::JunkMortarDeployed | Is::InflatedBombardment => &[Farther],
        Is::SpiteCarryBuff => &[Gathers],
        Is::TacticalLink => &[Sooner],
        Is::Annoyed | Is::Corroded | Is::Motivated | Is::CcImmune => &[],
    }
}

/// What hangs over a unit, and since when; and how far around it sings, if it does.
#[derive(Default)]
pub struct Signs {
    pub over: Vec<(Sign, f32)>,
    /// Half the width and height of a ring on the ground, and its colour.
    pub song: Option<(Vec2, Color)>,
}

pub struct SignsPlugin;

impl Plugin for SignsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                hang_signs.after(move_figures),
                show_tricks_done.after(move_figures).run_if(zoom_lod::is_tactical),
                let_names_rise,
            )
                .run_if(resource_exists::<MapResource>),
        );
    }
}

#[allow(clippy::type_complexity)]
fn hang_signs(
    time: Res<Time>,
    mut units: Query<
        (&mut Figure, Option<&StatusEffects>, Option<&Aura>, Option<&VisibleThroughFog>, Has<Overridden>, &Owner),
        (With<UnitMesh>, Without<Dead>),
    >,
) {
    for (mut figure, effects, aura, shown, taken, owner) in units.iter_mut() {
        let mut wanted = 0u32;
        for effect in effects.iter().flat_map(|e| &e.effects).filter(|e| e.remaining_ticks > 0) {
            signs_of(effect.effect).iter().for_each(|sign| wanted |= 1 << *sign as u32);
        }
        let has = |wanted: u32, sign: Sign| wanted & 1 << sign as u32 != 0;
        if taken {
            wanted |= 1 << Sign::Taken as u32;
        }
        // A tag says so already.
        if shown.is_some() && !has(wanted, Sign::Tagged) && side_of(owner) == Side::Enemy {
            wanted |= 1 << Sign::Seen as u32;
        }
        let song = aura.filter(|a| a.active).and_then(|a| {
            let sign = match a.aura_type {
                AuraType::HarmonicResonance => Sign::Stronger,
                AuraType::Lullaby => Sign::Slower,
                AuraType::TacticalUplink => Sign::Sooner,
                _ => return None,
            };
            Some((on_the_floor(a.radius.to_num()), sign.color()))
        });
        if wanted == 0 && song.is_none() && figure.signs.over.is_empty() && figure.signs.song.is_none() {
            continue;
        }
        let signs = &mut figure.signs;
        signs.song = song;
        signs.over.retain_mut(|(sign, age)| {
            *age += time.delta_secs();
            has(wanted, *sign)
        });
        for sign in Sign::ALL.into_iter().filter(|sign| has(wanted, *sign)) {
            if !signs.over.iter().any(|(s, _)| *s == sign) {
                signs.over.push((sign, 0.0));
            }
        }
        signs.over.sort_by_key(|(sign, _)| *sign as u32);
    }
}

// ------------------------------------------------------------------ in the moment it happens

/// The name of a trick, on its way up from who did it.
#[derive(Component)]
struct Name {
    trick: AbilityId,
    age: f32,
}

const NAME_SECS: f32 = 1.5;
/// When many do the same together it is said once.
const SAID_SECS: f32 = 0.8;
const SAID_NEAR: f32 = 190.0;
const MOST_NAMES: usize = 7;
/// Most of those it hurts who get a star of their own.
const MOST_STARS: usize = 14;

#[allow(clippy::type_complexity)]
fn show_tricks_done(
    mut commands: Commands,
    mut done: MessageReader<TrickDone>,
    map: Res<MapResource>,
    images: Res<MarkImages>,
    mut doers: Query<
        (&Transform, &Position, &Owner, &mut TweenState, &InheritedVisibility),
        (With<UnitMesh>, Without<Name>),
    >,
    others: Query<(&Position, &Owner), (Without<Dead>, Or<(With<UnitMesh>, With<Building>)>)>,
    names: Query<(&Name, &Transform), Without<UnitMesh>>,
    present: Query<(), With<Particle>>,
    mut n: Local<u32>,
) {
    let mut said: Vec<(AbilityId, Vec2)> =
        names.iter().filter(|(name, _)| name.age < SAID_SECS).map(|(n, at)| (n.trick, at.translation.truncate())).collect();
    let mut room = MAX_PARTICLES.saturating_sub(present.iter().count());
    for trick in done.read().filter(|t| t.on) {
        let Ok((feet, at, owner, mut tween, seen)) = doers.get_mut(trick.by) else { continue };
        if !seen.get() {
            continue;
        }
        *n = n.wrapping_add(41);
        let body = feet.translation.truncate();
        let ground = ground_point(&map.map, at.world).truncate();
        let size = tween.size;
        tween.gesture();

        let heard = said.iter().any(|(id, place)| *id == trick.trick && place.distance(body) < SAID_NEAR);
        if !heard && said.len() < MOST_NAMES {
            said.push((trick.trick, body));
            let color = match side_of(owner) {
                Side::Mine => Color::srgb(1.0, 0.95, 0.72),
                Side::Enemy => Color::srgb(1.0, 0.56, 0.5),
            };
            commands.spawn((
                Name { trick: trick.trick, age: 0.0 },
                Text2d::new(called(trick.trick)),
                TextFont { font_size: 30.0, ..default() },
                TextColor(color),
                bevy::sprite::Text2dShadow { offset: Vec2::new(2.5, -2.5), color: Color::BLACK },
                Transform::from_translation((body + Vec2::Y * (size * 1.3 + 34.0)).extend(IN_THE_AIR + 3.0))
                    .with_scale(Vec3::splat(0.6)),
            ));
        }

        let mut spawn = |particle: Particle, sprite: Sprite, place: Vec3| {
            if room > 0 {
                room -= 1;
                commands.spawn((particle, sprite, Transform::from_translation(place)));
            }
        };
        // As far as it reaches: the edge at once, and a wave that runs there.
        for strike in strikes(trick.trick) {
            let (radius, color) = match strike {
                Strike::Hurts { radius, .. } => (radius, BLAST),
                Strike::Puts { radius, effect, .. } => {
                    (radius, signs_of(effect).first().map_or(Color::WHITE, |sign| sign.color()))
                }
                Strike::Pushes { radius, .. } => (radius, Color::srgb(1.0, 0.93, 0.75)),
                Strike::Shows { radius, .. } => (radius, Sign::Seen.color()),
            };
            let half = on_the_floor(radius.to_num());
            let ring = Sprite { image: images.wave.clone(), color, custom_size: Some(half * 2.0), ..default() };
            let inwards = matches!(strike, Strike::Pushes { tiles, .. } if tiles < 0);
            let (from, to) = if inwards { (1.0, 0.15) } else { (0.15, 1.0) };
            spawn(Particle::still(0.45, from, to).fading(1.0, 0.6), ring.clone(), ground.extend(ON_THE_GROUND + 0.1));
            spawn(Particle::still(0.9, 1.0, 1.0).fading(0.7, 0.0), ring, ground.extend(ON_THE_GROUND));

            let Strike::Hurts { .. } = strike else { continue };
            for i in 0..12 {
                let around = std::f32::consts::TAU * (i as f32 + scatter(*n + i)) / 12.0;
                let way = Vec2::from_angle(around) * half / 0.35;
                let bit = puff(&images, if i % 3 == 0 { Color::srgb(1.0, 0.9, 0.6) } else { BLAST }, 11.0);
                spawn(Particle::moving(0.35, way, 1.2, 0.5).fading(1.0, 0.2), bit, (body + Vec2::Y * size * 0.4).extend(IN_THE_AIR));
            }
            let reached = others
                .iter()
                .filter(|(o, whose)| whose.player_id != owner.player_id && o.world.distance_squared(at.world) <= radius * radius);
            for (foe, _) in reached.take(MOST_STARS) {
                let place = ground_point(&map.map, foe.world).truncate() + Vec2::Y * 20.0;
                let star = Sprite { image: images.burst.clone(), color: BLAST, custom_size: Some(Vec2::splat(46.0)), ..default() };
                spawn(Particle::still(0.32, 0.5, 1.25).fading(1.0, 0.1), star, place.extend(IN_THE_AIR + 0.2));
            }
        }
        // What it does to itself goes up around it.
        if let Some(sign) = self_buff_effects(trick.trick).iter().flat_map(|(effect, _)| signs_of(*effect)).next() {
            let wide = size * 1.3 + 8.0;
            for (late, high) in [(0.0, 52.0), (0.35, 88.0)] {
                let ring = Sprite {
                    image: images.wave.clone(),
                    color: sign.color(),
                    custom_size: Some(Vec2::new(wide, wide * 0.5)),
                    ..default()
                };
                spawn(
                    Particle::moving(0.55 + late, Vec2::Y * high, 1.15, 0.8).fading(1.0, 0.0),
                    ring,
                    body.extend(IN_THE_AIR + 0.1),
                );
            }
        }
    }
}

fn let_names_rise(
    mut commands: Commands,
    time: Res<Time>,
    mut names: Query<(Entity, &mut Name, &mut Transform, &mut TextColor)>,
) {
    for (entity, mut name, mut at, mut color) in names.iter_mut() {
        name.age += time.delta_secs();
        let t = name.age / NAME_SECS;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        at.translation.y += 24.0 * (1.0 - t) * time.delta_secs();
        // Too large for a moment, then its size.
        at.scale = Vec3::splat(0.6 * (1.0 + 0.5 * (1.0 - name.age / 0.16).max(0.0)));
        color.0.set_alpha(1.0 - ((t - 0.65) / 0.35).max(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tricks::what_it_does;
    use crate::who::ALL_KINDS;
    use cc_core::abilities::{Aim, aim_of, unit_abilities};

    /// Whatever has a button shows something on the map: where it reaches, or
    /// what it does to who uses it. Songs have their ring (`hang_signs`).
    #[test]
    fn every_button_has_something_to_see() {
        use AbilityId::{HarmonicResonance, Lullaby, TacticalUplink};
        let blind: Vec<AbilityId> = ALL_KINDS
            .into_iter()
            .flat_map(unit_abilities)
            .copied()
            .filter(|id| what_it_does(*id).is_some() && aim_of(*id) == Aim::Here)
            .filter(|id| !matches!(id, HarmonicResonance | Lullaby | TacticalUplink))
            .filter(|id| strikes(*id).is_empty())
            .filter(|id| !self_buff_effects(*id).iter().any(|(effect, _)| !signs_of(*effect).is_empty()))
            .collect();
        assert!(blind.is_empty(), "{blind:?}");
    }
}
