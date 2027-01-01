//! Elbow room. In the simulation any number of units may stand on one spot,
//! and in a melee they do. Drawn like that, a fight of eight is one blob. So
//! units that would cover each other step aside a little, on the screen only.

use bevy::prelude::*;

use crate::renderer::tweens::TweenState;
use crate::setup::UnitMesh;
use cc_core::components::Dead;

/// How a unit makes room.
#[derive(Component, Default)]
pub struct Elbow {
    /// How far it is drawn from where it is, on the ground.
    offset: Vec2,
    /// 0 with room around it, 1 in the thick of it. There it gets an outline
    /// in the colour of its side (`highlight`), since its ring is covered.
    pub tight: f32,
}

/// The ground is seen from the side: one step up the screen is two on it.
const FORESHORTEN: Vec2 = Vec2::new(1.0, 2.0);
/// Space between two units, in parts of their size.
const ROOM: f32 = 0.72;
/// Never further than this from the true place, less than half a tile.
const FURTHEST: f32 = 28.0;
/// Part of an overlap that is resolved per second, and of the way home.
const PUSH: f32 = 9.0;
const HOME: f32 = 2.5;

/// Runs right after the units got their places, before anything looks at them.
pub fn make_room(
    time: Res<Time>,
    mut commands: Commands,
    newcomers: Query<Entity, (With<UnitMesh>, Without<Elbow>)>,
    mut units: Query<(&mut Transform, &mut Elbow, &TweenState), (With<UnitMesh>, Without<Dead>)>,
) {
    for unit in newcomers.iter() {
        commands.entity(unit).insert(Elbow::default());
    }
    let dt = time.delta_secs().min(0.05);
    let mut crowd: Vec<(Vec2, f32, Vec2)> = units
        .iter()
        .map(|(at, elbow, tween)| {
            let place = at.translation.truncate() * FORESHORTEN;
            (place, tween.size * ROOM, elbow.offset)
        })
        .collect();
    step(&mut crowd, dt);
    for ((mut at, mut elbow, _), (_, _, offset)) in units.iter_mut().zip(crowd) {
        elbow.offset = offset;
        let squeezed = if offset.length() > 1.5 { 1.0 } else { 0.0 };
        elbow.tight += (squeezed - elbow.tight) * (dt * 6.0).min(1.0);
        at.translation += (offset / FORESHORTEN).extend(0.0);
        // Who is drawn lower stands nearer; see `depth_z`.
        at.translation.z -= offset.y / FORESHORTEN.y * 0.01 / 16.0;
    }
}

/// One step of everybody pushing everybody. Each is (place, room, offset).
fn step(crowd: &mut [(Vec2, f32, Vec2)], dt: f32) {
    let mut order: Vec<usize> = (0..crowd.len()).collect();
    order.sort_by(|&a, &b| crowd[a].0.x.total_cmp(&crowd[b].0.x));
    let widest = crowd.iter().map(|c| c.1).fold(0.0, f32::max) + 2.0 * FURTHEST;
    let mut push = vec![Vec2::ZERO; crowd.len()];
    for (n, &i) in order.iter().enumerate() {
        for &j in &order[n + 1..] {
            if crowd[j].0.x - crowd[i].0.x > widest {
                break;
            }
            let room = (crowd[i].1 + crowd[j].1) / 2.0;
            let apart = (crowd[j].0 + crowd[j].2) - (crowd[i].0 + crowd[i].2);
            let distance = apart.length();
            if distance >= room {
                continue;
            }
            // Two on the very same spot part along a direction of their own.
            let way = apart
                .try_normalize()
                .unwrap_or_else(|| Vec2::from_angle((i * 7 + j * 3) as f32 * 2.4));
            let share = way * (room - distance) / 2.0;
            push[j] += share;
            push[i] -= share;
        }
    }
    for (unit, push) in crowd.iter_mut().zip(push) {
        let pull = if push == Vec2::ZERO { HOME } else { 0.0 };
        unit.2 += push * (PUSH * dt).min(1.0) - unit.2 * (pull * dt).min(1.0);
        unit.2 = unit.2.clamp_length_max(FURTHEST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heap_opens_up_and_stays_near() {
        let mut crowd = vec![(Vec2::new(100.0, 40.0), 26.0, Vec2::ZERO); 5];
        for _ in 0..120 {
            step(&mut crowd, 1.0 / 60.0);
        }
        for i in 0..5 {
            assert!(crowd[i].2.length() <= FURTHEST + 0.01);
            for j in 0..i {
                let gap = crowd[i].2.distance(crowd[j].2);
                assert!(gap > 14.0, "{i} and {j} are {gap} apart");
            }
        }
    }

    #[test]
    fn those_with_room_stand_where_they_are() {
        let mut crowd = vec![
            (Vec2::ZERO, 26.0, Vec2::ZERO),
            (Vec2::new(45.0, 0.0), 26.0, Vec2::new(4.0, 0.0)),
        ];
        for _ in 0..300 {
            step(&mut crowd, 1.0 / 60.0);
        }
        assert_eq!(crowd[0].2, Vec2::ZERO);
        assert!(crowd[1].2.length() < 0.1);
    }
}
