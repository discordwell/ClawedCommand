//! What the tricks that are aimed look like (`cc_sim::tricks`): the wall of fur,
//! the melon on its way down, the bomb in the ground, the spark that takes
//! somebody over, the scream. And while somebody aims, what a click would do.
//! What all tricks show, these too: `signs`.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::sprite::Anchor;

use cc_core::abilities::{AbilityId, ability_def};
use cc_core::components::{BuriedBomb, FallingFruit, FurWall, Owner, Position};
use cc_core::coords::{TILE_HALF_HEIGHT, TILE_HALF_WIDTH, WorldPos};
use cc_core::tuning::{FRUIT_FALL_TICKS, FRUIT_RADIUS, FUR_TICKS, SONIC_BARRAGE_WIDTH, TRAP_RADIUS};
use cc_sim::resources::MapResource;
use cc_sim::tricks::{Shown, TrickShown, fur_tiles};

use crate::LOCAL_PLAYER;
use crate::input::aim::Aimed;
use crate::renderer::fog::FogOfWar;
use crate::renderer::hits::{puff, scatter};
use crate::renderer::mark_images::MarkImages;
use crate::renderer::selection::{Side, side_color};
use crate::renderer::tweens::TweenState;
use crate::renderer::units::ground_point;
use crate::renderer::vfx::{MAX_PARTICLES, Particle};

/// Over the units, under the fog.
pub const IN_THE_AIR: f32 = 90.0;
/// Flat on the ground, under everybody.
pub const ON_THE_GROUND: f32 = -5.0;

pub const BLAST: Color = Color::srgb(1.0, 0.62, 0.2);
const JUICE: Color = Color::srgb(0.95, 0.27, 0.42);
const EARTH: Color = Color::srgb(0.55, 0.4, 0.26);
const FUR: Color = Color::srgb(0.79, 0.56, 0.34);
const SPARK: Color = Color::srgb(0.49, 0.95, 1.0);
const SCREAM: Color = Color::srgb(0.9, 0.62, 1.0);

pub struct TrickViewPlugin;

impl Plugin for TrickViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, load_trick_art)
            .insert_gizmo_config(
                AimLines,
                GizmoConfig { line: GizmoLineConfig { width: 3.0, ..default() }, ..default() },
            )
            .add_systems(
                Update,
                (
                    show_tricks,
                    (raise_fur, shake_fur).chain(),
                    (let_fall, fall).chain(),
                    (bury, blink_bombs).chain(),
                    lob,
                    draw_aim.after(crate::input::aim::take_aim),
                )
                    .run_if(resource_exists::<MapResource>),
            );
    }
}

#[derive(Resource)]
struct TrickArt {
    fur: [Handle<Image>; 2],
    melon: Handle<Image>,
    splat: Handle<Image>,
    bomb: Handle<Image>,
    wave: Handle<Image>,
    crater: Handle<Image>,
}

fn load_trick_art(mut commands: Commands, server: Res<AssetServer>) {
    let art = |name: &str| server.load(format!("sprites/tricks/{name}.png"));
    commands.insert_resource(TrickArt {
        fur: [art("fur"), art("fur_2")],
        melon: art("melon"),
        splat: art("splat"),
        bomb: art("bomb"),
        wave: art("wave"),
        crater: server.load("sprites/scenery/crater.png"),
    });
}

fn picture(image: &Handle<Image>, size: f32) -> Sprite {
    Sprite { image: image.clone(), custom_size: Some(Vec2::splat(size)), ..default() }
}

/// The map, and whether the player sees a place on it.
#[derive(SystemParam)]
struct Ground<'w> {
    map: Res<'w, MapResource>,
    fog: Option<Res<'w, FogOfWar>>,
}

impl Ground<'_> {
    fn sees(&self, at: WorldPos) -> bool {
        self.fog.as_ref().is_none_or(|fog| fog.in_sight(at.nearest_tile()))
    }

    fn point(&self, at: WorldPos) -> Vec3 {
        ground_point(&self.map.map, at)
    }
}

// ------------------------------------------------------------------ in the moment it happens

/// Flies in a bow from one place to another, and is gone.
#[derive(Component)]
struct Lob {
    from: Vec2,
    to: Vec2,
    age: f32,
}

const LOB_SECS: f32 = 0.34;
/// The cat has to bring it up first.
const COUGH_SECS: f32 = 0.2;

fn lob(mut commands: Commands, time: Res<Time>, mut balls: Query<(Entity, &mut Lob, &mut Transform)>) {
    for (entity, mut ball, mut at) in balls.iter_mut() {
        ball.age += time.delta_secs();
        let t = ball.age / LOB_SECS;
        if t < 0.0 {
            continue;
        }
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let place = ball.from.lerp(ball.to, t) + Vec2::Y * (70.0 * t * (1.0 - t) * 4.0 + 20.0 * (1.0 - t));
        at.translation = place.extend(IN_THE_AIR);
        at.rotation = Quat::from_rotation_z(-9.0 * t);
        at.scale = Vec3::splat(0.4 + 0.5 * t);
    }
}

fn show_tricks(
    mut commands: Commands,
    mut events: MessageReader<TrickShown>,
    ground: Ground,
    art: Res<TrickArt>,
    images: Res<MarkImages>,
    present: Query<(), With<Particle>>,
    mut n: Local<u32>,
) {
    for trick in events.read().filter(|t| ground.sees(t.at) || ground.sees(t.from)) {
        *n = n.wrapping_add(31);
        let room = MAX_PARTICLES.saturating_sub(present.iter().count()) as u32;
        let (from, at) = (ground.point(trick.from).truncate(), ground.point(trick.at).truncate());
        // `count` of them out of one place in all directions, flat as the ground is.
        let mut burst = |sprite: Sprite, place: Vec2, count: u32, speed: f32, secs: f32| {
            for i in 0..count.min(room / 2) {
                let around = std::f32::consts::TAU * (i as f32 + scatter(*n + i)) / count as f32;
                let fast = speed * (0.55 + 0.9 * scatter(*n + 50 + i));
                let way = Vec2::new(around.cos(), around.sin() * 0.6 + 0.35) * fast;
                commands.spawn((
                    Particle::moving(secs * (0.7 + 0.6 * scatter(*n + 90 + i)), way, 1.0, 0.35).fading(1.0, 0.0),
                    sprite.clone(),
                    Transform::from_translation(place.extend(IN_THE_AIR)),
                ));
            }
        };
        let flash = |color: Color, size: f32| Sprite { color, ..picture(&images.burst, size) };
        match trick.what {
            Shown::FurThrown => {
                burst(puff(&images, FUR, 6.0), from + Vec2::Y * 18.0, 7, 40.0, 0.5);
                commands.spawn((
                    Lob { from, to: at, age: -COUGH_SECS },
                    picture(&art.fur[0], 60.0),
                    Transform::from_translation(from.extend(IN_THE_AIR)).with_scale(Vec3::ZERO),
                ));
            }
            Shown::FurGone => burst(puff(&images, FUR, 11.0), at, 20, 60.0, 0.9),
            Shown::FruitFalls => {}
            Shown::FruitLands => {
                burst(puff(&images, JUICE, 11.0), at, 22, 130.0, 0.5);
                commands.spawn((
                    Particle::still(0.16, 0.5, 1.25).fading(1.0, 0.5),
                    flash(JUICE.mix(&Color::WHITE, 0.55), 110.0),
                    Transform::from_translation(at.extend(IN_THE_AIR + 0.1)),
                ));
                commands.spawn((
                    Particle::still(6.0, 1.0, 1.08).fading(1.25, 0.0),
                    picture(&art.splat, 150.0),
                    Transform::from_translation(at.extend(ON_THE_GROUND)),
                ));
            }
            Shown::Tagged => {
                burst(puff(&images, side_color(Side::Enemy), 6.0), at + Vec2::Y * 24.0, 8, 60.0, 0.35);
            }
            Shown::TrapLaid if trick.by != LOCAL_PLAYER => {}
            Shown::TrapLaid => burst(puff(&images, EARTH, 9.0), at, 10, 45.0, 0.5),
            Shown::TrapSprung => {
                burst(puff(&images, BLAST, 14.0), at, 18, 170.0, 0.45);
                burst(puff(&images, Color::srgb(0.3, 0.28, 0.3), 20.0), at, 10, 70.0, 1.1);
                burst(puff(&images, EARTH, 8.0), at, 14, 200.0, 0.5);
                for (size, color, secs) in [(170.0, BLAST, 0.26), (105.0, Color::srgb(1.0, 0.95, 0.75), 0.18)] {
                    commands.spawn((
                        Particle::still(secs, 0.4, 1.2).fading(1.0, 0.2),
                        flash(color, size),
                        Transform::from_translation((at + Vec2::Y * 14.0).extend(IN_THE_AIR + 0.1)),
                    ));
                }
                commands.spawn((
                    Particle::still(14.0, 1.0, 1.0).fading(1.3, 0.0),
                    picture(&art.crater, 96.0),
                    Transform::from_translation(at.extend(ON_THE_GROUND)),
                ));
            }
            Shown::Overridden | Shown::Returned => {
                let body = at + Vec2::Y * 24.0;
                burst(puff(&images, SPARK, 6.0), body, 14, 110.0, 0.4);
                commands.spawn((
                    Particle::still(0.3, 0.3, 1.3).fading(0.9, 0.0),
                    flash(SPARK, 90.0),
                    Transform::from_translation(body.extend(IN_THE_AIR + 0.1)),
                ));
                if trick.what == Shown::Overridden {
                    // A spark jumps over, in jerks.
                    let hand = from + Vec2::Y * 46.0;
                    let links = ((body - hand).length() / 9.0).clamp(4.0, 30.0) as u32;
                    for i in 0..links {
                        let t = i as f32 / links as f32;
                        let aside = (body - hand).normalize_or_zero().perp() * (scatter(*n + i) - 0.5) * 26.0;
                        let place = hand.lerp(body, t) + aside * (4.0 * t * (1.0 - t)).min(1.0);
                        commands.spawn((
                            Particle::still(0.24 + 0.26 * t, 1.2, 0.3).fading(1.0, 0.2),
                            puff(&images, SPARK.mix(&Color::WHITE, 0.4), 11.0),
                            Transform::from_translation(place.extend(IN_THE_AIR + 0.2)),
                        ));
                    }
                }
            }
            Shown::Barrage => {
                let way = at - from;
                for i in 1..8 {
                    burst(puff(&images, Color::srgb(0.86, 0.8, 0.68), 9.0), from + way * (i as f32 / 8.0), 3, 40.0, 0.6);
                }
                let turn = Quat::from_rotation_z(way.y.atan2(way.x));
                let mouth = from + Vec2::Y * 16.0;
                for i in 0..5 {
                    let late = i as f32 * 0.11;
                    let secs = 0.62;
                    commands.spawn((
                        Particle::moving(secs - late * 0.5, way / secs, 0.55, 1.9).fading(1.0 - late, 0.0),
                        Sprite { color: SCREAM, ..picture(&art.wave, 66.0) },
                        Transform::from_translation((mouth - way * late * 0.45).extend(IN_THE_AIR)).with_rotation(turn),
                    ));
                }
            }
        }
    }
}

// ------------------------------------------------------------------ the wall of fur

/// One tile of a wall.
#[derive(Component)]
struct Tuft {
    wall: Entity,
    tile: WorldPos,
    age: f32,
}

/// Broader than a tile, so that the wall has no holes.
const TUFT: f32 = 74.0;
/// For the last of its ticks a wall looks thin.
const THIN_TICKS: f32 = 25.0;

fn raise_fur(mut commands: Commands, ground: Ground, art: Res<TrickArt>, walls: Query<(Entity, &FurWall), Added<FurWall>>) {
    for (wall, fur) in walls.iter() {
        for (i, tile) in fur.tiles.iter().enumerate() {
            let tile = WorldPos::from_grid(*tile);
            commands.spawn((
                // Later to the sides: it rolls out from where it landed.
                Tuft { wall, tile, age: -COUGH_SECS - LOB_SECS - 0.07 * (i as f32 - fur.tiles.len() as f32 / 2.0).abs() },
                Sprite { flip_x: i % 3 == 1, ..picture(&art.fur[i % 2], TUFT) },
                Anchor(Vec2::new(0.0, -0.28)),
                Transform::from_translation(ground.point(tile)).with_scale(Vec3::ZERO),
            ));
        }
    }
}

fn shake_fur(
    mut commands: Commands,
    time: Res<Time>,
    ground: Ground,
    walls: Query<&FurWall>,
    mut tufts: Query<(Entity, &mut Tuft, &mut Transform, &mut Visibility)>,
) {
    for (entity, mut tuft, mut at, mut seen) in tufts.iter_mut() {
        let Ok(wall) = walls.get(tuft.wall) else {
            commands.entity(entity).despawn();
            continue;
        };
        tuft.age += time.delta_secs();
        let age = tuft.age.max(0.0);
        // Out of the ground, past its size and back.
        let grown = (age / 0.22).min(1.0) + 0.35 * (age * 14.0).sin() * (-age * 7.0).exp();
        let thin = (wall.left as f32 / THIN_TICKS).min(1.0);
        let breath = 0.03 * (age * 3.0 + tuft.tile.x.to_num::<f32>() * 2.0).sin();
        at.scale = Vec3::new(grown * (1.0 + breath), grown * (1.0 - breath), 1.0) * (0.55 + 0.45 * thin);
        // Faster than by itself: somebody claws at it.
        let worn = (FUR_TICKS as f32 - wall.left as f32) / 10.0 > tuft.age + COUGH_SECS + LOB_SECS + 1.0;
        let tremble = if thin < 1.0 || worn { (age * 47.0).sin() * 1.8 } else { 0.0 };
        at.translation = ground.point(tuft.tile) + Vec3::X * tremble;
        seen.set_if_neq(if ground.sees(tuft.tile) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

// ------------------------------------------------------------------ the melon

#[derive(Component)]
struct Melon(Entity);
#[derive(Component)]
struct MelonShadow(Entity);

/// From so high above, in pixels.
const HEIGHT: f32 = 340.0;

fn let_fall(
    mut commands: Commands,
    ground: Ground,
    art: Res<TrickArt>,
    images: Res<MarkImages>,
    new: Query<(Entity, &Position), Added<FallingFruit>>,
) {
    for (fruit, at) in new.iter().filter(|(_, at)| ground.sees(at.world)) {
        let place = ground.point(at.world);
        commands.spawn((
            MelonShadow(fruit),
            Sprite { custom_size: Some(Vec2::new(110.0, 55.0)), ..picture(&images.shadow, 1.0) },
            Transform::from_translation(place.with_z(ON_THE_GROUND)).with_scale(Vec3::ZERO),
        ));
        commands.spawn((
            Melon(fruit),
            picture(&art.melon, 58.0),
            Transform::from_translation((place + Vec3::Y * HEIGHT).with_z(IN_THE_AIR)),
        ));
    }
}

#[allow(clippy::type_complexity)]
fn fall(
    mut commands: Commands,
    steps: Res<Time<Fixed>>,
    ground: Ground,
    fruits: Query<(&Position, &FallingFruit)>,
    mut melons: Query<(Entity, &Melon, &mut Transform), Without<MelonShadow>>,
    mut shadows: Query<(Entity, &MelonShadow, &mut Transform), Without<Melon>>,
) {
    let fallen = |fruit: &FallingFruit| {
        let passed = (FRUIT_FALL_TICKS - fruit.left.min(FRUIT_FALL_TICKS)) as f32 + steps.overstep_fraction();
        (passed / FRUIT_FALL_TICKS as f32).min(1.0)
    };
    for (entity, melon, mut place) in melons.iter_mut() {
        let Ok((at, fruit)) = fruits.get(melon.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let t = fallen(fruit);
        let up = HEIGHT * (1.0 - t * t) + 14.0;
        place.translation = (ground.point(at.world) + Vec3::Y * up).with_z(IN_THE_AIR);
        place.rotation = Quat::from_rotation_z(5.0 * t);
    }
    for (entity, shadow, mut place) in shadows.iter_mut() {
        match fruits.get(shadow.0) {
            Ok((_, fruit)) => place.scale = Vec3::splat(0.25 + 0.75 * fallen(fruit)),
            Err(_) => commands.entity(entity).despawn(),
        }
    }
}

// ------------------------------------------------------------------ the bomb

#[derive(Component)]
struct Mound(Entity);

/// Only who buried it knows where it is.
fn bury(mut commands: Commands, ground: Ground, art: Res<TrickArt>, new: Query<(Entity, &Position, &BuriedBomb), Added<BuriedBomb>>) {
    for (bomb, at, whose) in new.iter() {
        if whose.owner != LOCAL_PLAYER {
            continue;
        }
        commands.spawn((
            Mound(bomb),
            picture(&art.bomb, 46.0),
            Anchor(Vec2::new(0.0, -0.3)),
            Transform::from_translation(ground.point(at.world)),
        ));
    }
}

fn blink_bombs(
    mut commands: Commands,
    time: Res<Time>,
    bombs: Query<&BuriedBomb>,
    mut mounds: Query<(Entity, &Mound, &mut Sprite)>,
) {
    for (entity, mound, mut sprite) in mounds.iter_mut() {
        let Ok(bomb) = bombs.get(mound.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        let lit = bomb.arms_in == 0 && (time.elapsed_secs() * 1.4).fract() < 0.5;
        let light = if lit { 1.0 } else { 0.72 };
        sprite.color = Color::srgb(1.0_f32.min(light + 0.1), light, light);
    }
}

// ------------------------------------------------------------------ aiming

#[derive(Default, Reflect, GizmoConfigGroup)]
struct AimLines;

const CAN: Color = Color::srgb(1.0, 0.93, 0.45);
const CANNOT: Color = Color::srgb(1.0, 0.3, 0.22);

/// A circle on the ground, `r` tiles wide to each side.
pub fn on_the_floor(r: f32) -> Vec2 {
    Vec2::new(TILE_HALF_WIDTH, TILE_HALF_HEIGHT) * r * std::f32::consts::SQRT_2
}

fn draw_aim(
    mut gizmos: Gizmos<AimLines>,
    time: Res<Time>,
    aimed: Res<Aimed>,
    ground: Ground,
    figures: Query<(&Transform, &TweenState, &Owner)>,
) {
    let Some(shot) = aimed.0 else { return };
    let range: f32 = ability_def(shot.ability).range.to_num();
    let here = ground.point(shot.from).truncate();
    gizmos.ellipse_2d(here, on_the_floor(range), CAN.with_alpha(0.35));
    gizmos.ellipse_2d(here, on_the_floor(0.5), side_color(Side::Mine));
    let Some((target, at)) = shot.at else { return };
    let there = ground.point(at).truncate();
    let pulse = 1.0 + 0.06 * (time.elapsed_secs() * 7.0).sin();
    match shot.ability {
        AbilityId::Hairball => {
            for tile in fur_tiles(&ground.map.map, shot.from.nearest_tile(), at.nearest_tile()) {
                let middle = ground.point(WorldPos::from_grid(tile)).truncate();
                let (x, y) = (TILE_HALF_WIDTH * 0.92, TILE_HALF_HEIGHT * 0.92);
                let corners = [(0.0, y), (x, 0.0), (0.0, -y), (-x, 0.0), (0.0, y)];
                gizmos.linestrip_2d(corners.map(|(x, y)| middle + Vec2::new(x, y)), CAN);
            }
        }
        AbilityId::SonicBarrage => {
            let to = |w: WorldPos| Vec2::new(w.x.to_num::<f32>(), w.y.to_num::<f32>());
            let (from, way) = (to(shot.from), (to(at) - to(shot.from)).normalize_or_zero());
            let aside = way.perp() * SONIC_BARRAGE_WIDTH.to_num::<f32>();
            // Flat, as the line is drawn over hills as well.
            let draw = |p: Vec2| {
                let d = p - from;
                here + Vec2::new((d.x - d.y) * TILE_HALF_WIDTH, -(d.x + d.y) * TILE_HALF_HEIGHT)
            };
            let end = from + way * range;
            let corners = [from + aside, end + aside, end - aside, from - aside, from + aside];
            gizmos.linestrip_2d(corners.map(draw), CAN);
        }
        AbilityId::Tag | AbilityId::Override => {
            let cc_core::commands::AbilityTarget::Entity(foe) = target else { return };
            let Some((feet, tween, _)) = Entity::try_from_bits(foe.0).and_then(|e| figures.get(e).ok()) else { return };
            let middle = feet.translation.truncate() + Vec2::Y * tween.size * 0.6;
            gizmos.circle_2d(middle, tween.size * 0.9 * pulse, CANNOT);
            gizmos.line_2d(here + Vec2::Y * 20.0, middle, CANNOT.with_alpha(0.4));
        }
        ability => {
            let radius = if ability == AbilityId::FruitDrop { FRUIT_RADIUS } else { TRAP_RADIUS };
            gizmos.ellipse_2d(there, on_the_floor(radius.to_num()) * pulse, CAN);
            gizmos.ellipse_2d(there, on_the_floor(0.18), CAN);
        }
    }
}
