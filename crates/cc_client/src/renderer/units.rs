use bevy::prelude::*;
use bevy::time::Fixed as Steps;

use crate::renderer::figures::{Figure, Figures};
use crate::renderer::ground::relief::on_ground;
use crate::renderer::tweens::TweenState;
use crate::setup::UnitMesh;
use crate::who::Who;
use cc_core::components::{AttackTarget, Dead, HeroIdentity, Look, Path, Position, UnitType, Velocity};
use cc_core::coords::{WorldPos, depth_z};
use cc_core::math::{Fixed, approx_distance};
use cc_sim::campaign::front::Place;
use cc_sim::resources::MapResource;

/// Which way a unit looks. The pictures look right; `left` mirrors them.
#[derive(Component, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facing {
    pub left: bool,
    /// Up the screen: one sees its back, if there is a picture of that.
    pub back: bool,
}

impl Facing {
    /// Look along a way on the map. Who goes straight up or down the screen
    /// keeps the side, and who goes straight across it shows the face.
    pub fn look(&mut self, way: Vec2) {
        let (across, down, long) = (way.x - way.y, way.x + way.y, way.length());
        if across.abs() > ASIDE * long {
            self.left = across < 0.0;
        }
        if down < -0.35 * long {
            self.back = true;
        } else if down > -0.2 * long {
            self.back = false;
        }
    }
}

/// Slower than this, in tiles per tick, it stands.
const TURN_SPEED: f32 = 0.01;
/// So many steps ahead on its path it looks.
const AHEAD: usize = 2;
/// Who goes straighter up or down the screen than this keeps looking the way it did.
const ASIDE: f32 = 0.3;

/// Where a map position is drawn: on the ground there, at its height.
pub fn ground_point(map: &cc_core::map::GameMap, at: WorldPos) -> Vec3 {
    on_ground(map, at).extend(depth_z(at))
}

/// Where something stood when the simulation last began a step. It steps ten
/// times a second and the screen is drawn far more often, so whatever moves is
/// drawn on the way from there to where it is now.
#[derive(Component, Clone, Copy, Debug)]
pub struct Stood(pub WorldPos);

/// Farther than this in one step is no walk, in tiles: it is simply there.
const LEAP: f32 = 2.0;

impl Stood {
    /// The place to draw it at, a part `t` of a step after the last one.
    pub fn on_the_way(self, to: WorldPos, t: f32) -> WorldPos {
        let t = Fixed::from_num(t.clamp(0.0, 1.0));
        let (dx, dy) = (to.x - self.0.x, to.y - self.0.y);
        if approx_distance(dx, dy) > Fixed::from_num(LEAP) {
            return to;
        }
        WorldPos::new(self.0.x + dx * t, self.0.y + dy * t)
    }
}

/// Runs before every step of the simulation.
pub fn remember_places(mut moving: Query<(&Position, &mut Stood)>) {
    for (pos, mut stood) in moving.iter_mut() {
        stood.0 = pos.world;
    }
}

/// Put every unit where the simulation has it. The transform is the point
/// between its feet; tweens add their hop, lean and scale to it later.
pub fn sync_unit_sprites(
    map_res: Res<MapResource>,
    steps: Res<Time<Steps>>,
    mut query: Query<(&Position, &Stood, &mut Transform), With<UnitMesh>>,
) {
    let t = steps.overstep_fraction();
    for (pos, stood, mut transform) in query.iter_mut() {
        transform.translation = ground_point(&map_res.map, stood.on_the_way(pos.world, t));
    }
}

/// Look where it goes, or at what it fights. Where it goes is a little way
/// along its path: on the way straight down a push from a neighbour would turn
/// it round, or a corner of the path.
pub fn turn_units(
    mut units: Query<
        (&Position, &Velocity, Option<&Path>, Option<&AttackTarget>, Option<&Place>, &mut Facing),
        (With<UnitMesh>, Without<Dead>),
    >,
    positions: Query<&Position>,
) {
    for (pos, velocity, path, target, place, mut facing) in units.iter_mut() {
        let to = |at: WorldPos| Vec2::new((at.x - pos.world.x).to_num(), (at.y - pos.world.y).to_num());
        let speed = Vec2::new(velocity.dx.to_num(), velocity.dy.to_num());
        let goes = speed.length() >= TURN_SPEED;
        let foe = target.and_then(|t| positions.get(Entity::try_from_bits(t.target.0)?).ok()).map(|at| at.world);
        let way = path.and_then(|p| p.waypoints.get(AHEAD).or(p.waypoints.back()));
        let towards = match way.filter(|_| goes) {
            Some(at) => to(WorldPos::from_grid(*at)),
            None if goes => speed,
            // Who waits in the front looks at where the enemy is.
            None => foe.or(place.map(|p| WorldPos::from_grid(p.ahead))).map_or(Vec2::ZERO, to),
        };
        let mut now = *facing;
        now.look(towards);
        if now != *facing {
            *facing = now;
        }
    }
}

/// Give every unit the simulation made (mission, production, summons) its
/// pictures and moving parts.
pub fn spawn_unit_visuals(
    mut commands: Commands,
    figures: Option<Res<Figures>>,
    map_res: Res<MapResource>,
    new_units: Query<
        (Entity, &UnitType, &Position, Option<&HeroIdentity>, Option<&Look>),
        Without<UnitMesh>,
    >,
) {
    let Some(figures) = figures else {
        return;
    };
    for (entity, unit, pos, hero, look) in new_units.iter() {
        let who = Who::new(unit.kind, hero, look);
        // A hero nobody has drawn yet wears the picture of its kind.
        let Some(puppet) = figures.of(who).or_else(|| figures.of(Who::Kind(unit.kind))) else {
            continue;
        };
        commands.entity(entity).insert((
            UnitMesh,
            who,
            Stood(pos.world),
            Figure::new(puppet, entity.index_u32()),
            Transform::from_translation(ground_point(&map_res.map, pos.world)),
            Visibility::default(),
            Facing::default(),
            TweenState::new(who),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> WorldPos {
        WorldPos::new(Fixed::from_num(x), Fixed::from_num(y))
    }

    /// Regression: units stood still for a tenth of a second and then jumped,
    /// however many pictures were drawn in between.
    #[test]
    fn a_walk_has_a_new_place_in_every_picture() {
        let places: Vec<f32> = (0..=12)
            .map(|i| Stood(at(4.0, 4.0)).on_the_way(at(4.24, 4.0), i as f32 / 12.0).x.to_num())
            .collect();
        assert!(places.windows(2).all(|p| (p[1] - p[0] - 0.02).abs() < 1e-3), "{places:?}");
    }

    #[test]
    fn who_is_put_somewhere_else_does_not_slide_there() {
        let there = at(30.0, 9.0);
        assert_eq!(Stood(at(4.0, 4.0)).on_the_way(there, 0.1), there);
    }
}
