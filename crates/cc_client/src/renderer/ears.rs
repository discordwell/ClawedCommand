//! How they take it when somebody speaks to them. Who is meant lights up and
//! pricks up its ears while the sentence is still being said, a yell makes
//! everybody jump, after a whisper they go on tiptoe, and what is no order has
//! them dance, purr, or tilt their heads.

use bevy::prelude::*;
use bevy::sprite::Text2dShadow;
use bevy::time::Real;

use cc_core::commands::EntityId;
use cc_core::components::{AttackTarget, Dead, Downed, Owner, UnitType};
use cc_voice::events::{Antic, VoiceOutcome, Volume};
use cc_voice::status::Activity;
use cc_voice::words::world::Meant;
use cc_voice::{VoiceScene, VoiceSet, VoiceStatus};

use crate::LOCAL_PLAYER;
use crate::audio::{Animal, PlaySound, Sound};
use crate::renderer::figures::Figure;
use crate::renderer::tweens::{TweenState, move_figures};
use crate::renderer::zoom_lod;
use crate::setup::UnitMesh;

/// From here on it is a yell, and they jump.
pub const YELL: f32 = 0.84;
/// And no second time for the same one.
const CALM: f32 = 0.7;
const HOP_SECS: f32 = 0.42;
/// How far the front of a yell gets in a second, in map pixels.
const SOUND_SPEED: f32 = 1500.0;
/// So long a whisper keeps them on their toes.
const QUIET_SECS: f32 = 7.0;
/// Under the fog's edge and over every unit, where the signs are.
const OVER_THEM: f32 = 92.0;
/// So many say or show it; more would hide the field.
const SPEAKERS: usize = 6;

const CALLED: Color = Color::srgb(1.0, 0.84, 0.32);
const PINK: Color = Color::srgb(1.0, 0.50, 0.66);
const HUSH: Color = Color::srgb(0.70, 0.84, 1.0);

/// What somebody does about what was said, for the eye only.
#[derive(Component, Default)]
pub struct Ears {
    heed: f32,
    /// Seconds since it jumped; before that they are below zero.
    hop: Option<f32>,
    high: f32,
    /// And so many jumps more.
    again: u8,
    sneaks: f32,
    antic: Option<(Antic, f32)>,
    dance: f32,
}

impl Ears {
    fn jump(&mut self, after: f32, high: f32, again: u8) {
        (self.hop, self.high, self.again) = (Some(-after), high, again);
    }
}

/// Something small that goes up and is gone.
#[derive(Component)]
struct Rises {
    age: f32,
}
const RISE_SECS: f32 = 1.3;

pub struct EarsPlugin;

impl Plugin for EarsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                give_ears,
                take_it.after(VoiceSet::Report),
                show_it.after(move_figures),
            )
                .chain()
                .run_if(zoom_lod::is_tactical),
        )
        .add_systems(Update, rise);
    }
}

fn give_ears(mut commands: Commands, units: Query<Entity, (With<UnitMesh>, With<Figure>, Without<Ears>, Without<Dead>)>) {
    for unit in &units {
        commands.entity(unit).insert(Ears::default());
    }
}

/// A word or a sign over somebody, `after` so many seconds.
fn small(text: &str, color: Color, at: &Transform, after: f32) -> impl Bundle {
    let place = at.translation.truncate() + Vec2::new(0.0, 34.0);
    (
        Rises { age: -after },
        Text2d::new(text),
        TextFont { font_size: 30.0, ..default() },
        TextColor(color.with_alpha(0.0)),
        Text2dShadow { offset: Vec2::new(2.0, -2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.0) },
        Transform::from_translation(place.extend(OVER_THEM)),
    )
}

type Listeners<'a> = (Entity, &'a mut Ears, &'a Transform, &'a Owner, &'a UnitType, Has<AttackTarget>);

#[allow(clippy::too_many_arguments)]
fn take_it(
    mut commands: Commands,
    status: Res<VoiceStatus>,
    meant: Res<Meant>,
    scene: Res<VoiceScene>,
    mut outcomes: MessageReader<VoiceOutcome>,
    mut sounds: MessageWriter<PlaySound>,
    time: Res<Time<Real>>,
    mut units: Query<Listeners, (Without<Dead>, Without<Downed>)>,
    camera: Query<&GlobalTransform, With<Camera2d>>,
    mut calm: Local<f32>,
) {
    if *scene != VoiceScene::Rts {
        outcomes.clear();
        return;
    }
    let dt = time.delta_secs();
    *calm = (*calm - dt).max(0.0);
    let listening = status.activity == Activity::Listening;
    let speaks = listening && status.partial.as_ref().is_some_and(|p| !p.is_empty());
    let id = |e: Entity| EntityId(e.to_bits());
    for (unit, mut ears, _, owner, ..) in &mut units {
        let mine = owner.player_id == LOCAL_PLAYER;
        let want = match () {
            () if !mine || !listening => 0.0,
            () if meant.who.contains(&id(unit)) => 1.0,
            () if speaks => 0.3,
            () => 0.0,
        };
        if want > 0.0 || ears.heed > 0.0 {
            let step = dt * if want > ears.heed { 9.0 } else { 4.0 };
            ears.heed += (want - ears.heed).clamp(-step, step);
        }
    }
    let from = camera.iter().next().map_or(Vec2::ZERO, |c| c.translation().truncate());
    let late = |at: &Transform| at.translation.truncate().distance(from) / SOUND_SPEED;
    // At the yell itself and not when it is understood. The others hear it too.
    if listening && status.loudness.is_some_and(|l| l > YELL) && *calm <= 0.0 {
        *calm = CALM;
        for (_, mut ears, at, owner, ..) in &mut units {
            ears.jump(late(at), if owner.player_id == LOCAL_PLAYER { 13.0 } else { 6.0 }, 0);
        }
    }
    for heard in outcomes.read() {
        let echo = &heard.echo;
        let mut speakers = 0;
        for (i, unit) in echo.who.iter().enumerate() {
            let Some(unit) = Entity::try_from_bits(unit.0) else { continue };
            let Ok((_, mut ears, at, _, kind, fights)) = units.get_mut(unit) else { continue };
            let spread = (i * 7 % 11) as f32 * 0.03;
            // A yell is answered by more than one.
            if echo.volume == Volume::Yelled && echo.antic.is_none() && i % 3 == 0 && i < 9 {
                let yes = Sound::Accept(Animal::of(kind.kind, None));
                sounds.write(PlaySound::new(yes).at(at.translation.truncate()).rate(0.9 + 0.07 * i as f32));
            }
            match echo.volume {
                Volume::Whispered if echo.antic.is_none() => {
                    ears.sneaks = QUIET_SECS;
                    if speakers < 2 {
                        speakers += 1;
                        commands.spawn(small("shh", HUSH, at, spread));
                    }
                }
                Volume::Yelled if *calm <= 0.0 => ears.jump(late(at), 13.0, 0),
                _ if echo.antic.is_none() && !echo.typed && ears.hop.is_none() => ears.jump(spread, 4.5, 0),
                _ => {}
            }
            let Some(antic) = echo.antic.filter(|a| !fights || matches!(a, Antic::Jump | Antic::Puzzled)) else { continue };
            ears.antic = Some((antic, -spread));
            let mut voice = |rate: f32| {
                let animal = Animal::of(kind.kind, None);
                sounds.write(PlaySound::new(Sound::Select(animal)).at(at.translation.truncate()).rate(rate));
            };
            let speaks = speakers < SPEAKERS;
            match antic {
                Antic::Jump => ears.jump(spread, 24.0, 2),
                Antic::Purr if speaks => {
                    ears.jump(spread, 5.0, 1);
                    commands.spawn(small("\u{2665}", PINK, at, spread));
                    if speakers < 2 { voice(0.7 + 0.1 * i as f32) }
                }
                Antic::Meow if speaks => {
                    commands.spawn(small("\u{266a}", CALLED, at, spread));
                    voice(0.85 + spread);
                }
                Antic::Puzzled if speaks => {
                    commands.spawn(small("?", Color::WHITE, at, spread));
                }
                Antic::Dance if speaks => {
                    for again in 0..3 {
                        commands.spawn(small("\u{266a}", CALLED, at, spread + again as f32 * 1.4));
                    }
                }
                _ => {}
            }
            speakers += 1;
        }
    }
}

/// How long each goes on.
fn lasts(antic: Antic) -> f32 {
    match antic {
        Antic::Dance => 5.0,
        Antic::PlayDead => 2.6,
        Antic::Purr => 2.0,
        Antic::Puzzled => 1.6,
        Antic::Jump | Antic::Meow => 1.0,
    }
}

fn show_it(
    time: Res<Time<Real>>,
    mut units: Query<(&mut Ears, &mut Figure, &mut Transform, &mut TweenState), (With<UnitMesh>, Without<Dead>)>,
) {
    let dt = time.delta_secs();
    for (mut ears, mut figure, mut at, mut tween) in &mut units {
        let busy = ears.heed > 0.0 || ears.hop.is_some() || ears.sneaks > 0.0 || ears.antic.is_some() || ears.dance > 0.0;
        if !busy {
            continue;
        }
        let ears = &mut *ears;
        let figure = &mut *figure;
        let m = &mut figure.moment;
        if ears.heed > 0.05 {
            // Under it the outline of who is in a crowd, in the colour of its side.
            figure.glows.push((CALLED.with_alpha(0.95 * ((ears.heed - 0.3) / 0.7).max(0.0)).to_linear(), -0.0012, 5.0));
        }
        m.heed = ears.heed;
        let mut up = 0.0;
        if let Some(t) = ears.hop.as_mut() {
            *t += dt;
            let s = (*t / HOP_SECS).clamp(0.0, 1.0);
            up = ears.high * 4.0 * s * (1.0 - s);
            m.heed = m.heed.max((s * 8.0).min(1.0) * (1.0 - s));
            if *t >= HOP_SECS {
                ears.hop = (ears.again > 0).then_some(0.0);
                ears.again = ears.again.saturating_sub(1);
                ears.high *= 0.8;
            }
        }
        ears.sneaks = (ears.sneaks - dt).max(0.0);
        m.tiptoe += (f32::from(u8::from(ears.sneaks > 0.0)) - m.tiptoe) * (dt * 5.0).min(1.0);
        let mut dances = 0.0;
        if let Some((antic, t)) = ears.antic.as_mut() {
            *t += dt;
            let left = lasts(*antic) - *t;
            let on = (*t * 4.0).clamp(0.0, 1.0) * (left * 4.0).clamp(0.0, 1.0);
            match antic {
                Antic::Dance => {
                    dances = on;
                    up += 5.0 * on * (*t * std::f32::consts::TAU).sin().abs();
                }
                Antic::PlayDead => m.fall = m.fall.max(on),
                Antic::Puzzled => m.reel = m.reel.max(0.35 * on),
                Antic::Meow => m.talk = on,
                Antic::Purr => m.low = m.low.max(0.7 * on),
                Antic::Jump => {}
            }
            if left <= 0.0 {
                (m.talk, ears.antic) = (0.0, None);
            }
        }
        m.dance = dances;
        ears.dance = dances;
        if dances > 0.0 {
            // The whole army on one beat.
            m.clock = time.elapsed_secs_wrapped();
        }
        if up > 0.0 {
            at.translation.y += up;
            tween.offset.y += up;
        }
    }
}

fn rise(mut commands: Commands, time: Res<Time<Real>>, mut all: Query<(Entity, &mut Rises, &mut Transform, &mut TextColor, &mut Text2dShadow)>) {
    for (entity, mut it, mut at, mut color, mut shadow) in &mut all {
        it.age += time.delta_secs();
        let t = it.age / RISE_SECS;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        at.translation.y += 30.0 * (1.0 - t).max(0.0) * time.delta_secs() * f32::from(u8::from(t > 0.0));
        at.scale = Vec3::splat(0.5 + 0.5 * (t * 7.0).clamp(0.0, 1.0) + 0.25 * (1.0 - (t * 7.0 - 1.0).abs()).max(0.0));
        let seen = if t < 0.0 { 0.0 } else { 1.0 - ((t - 0.6) / 0.4).max(0.0) };
        color.0.set_alpha(seen);
        shadow.color.set_alpha(0.6 * seen);
    }
}
