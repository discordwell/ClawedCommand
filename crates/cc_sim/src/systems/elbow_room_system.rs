//! Elbow room: units that stand on one spot make way for each other, so that
//! an army is a crowd and not a heap. Who is in a fight slides around the one
//! it hits and not away from it, and so an enemy gets surrounded.

use bevy::prelude::*;

use cc_core::components::{
    AttackStats, AttackTarget, Backdrop, Born, BuildOrder, Building, ChasingTarget, Dead, Downed, Gathering, HoldPosition,
    MoveTarget,
    Owner, Position, StatModifiers, Swims, UnderWater, UnitKind, UnitType, Velocity,
};
use cc_core::coords::WorldPos;
use cc_core::math::{FIXED_ONE, FIXED_ZERO, Fixed, approx_distance};
use cc_core::terrain::FactionId;

use crate::campaign::barriers::Bars;
use crate::campaign::birds::Flies;
use crate::campaign::instincts::{DugIn, Lookout};
use crate::campaign::thief::Flighty;
use crate::resources::MapResource;

/// Two units want to be this far apart, in tiles. Less than a melee reaches.
const ROOM: f32 = 0.8;
/// Friends keep farther apart: in a heap nobody can tell who is who.
const FRIENDS_ROOM: f32 = 0.95;
/// Who shoots need not stand so near to anybody, and their pictures are wider
/// than a tile.
const SHOOTERS_ROOM: f32 = 1.3;
const SHOOTS: i32 = 3;
/// But mice are small, and live of being many at one place.
const MICE_ROOM: f32 = 0.7;
/// Nor do birds in the air need so much, and they keep off nobody below.
const BIRDS_ROOM: f32 = 0.6;
/// Part of an overlap that goes away in a tick, and the longest step of that
/// kind, in tiles.
const PUSH: f32 = 0.2;
const LONGEST_STEP: f32 = 0.06;
/// Nobody stands about on a house, or under it: so far from its middle, in tiles.
const HOUSE_ROOM: f32 = 1.7;
/// Less than this is not worth a step.
const LEAST_STEP: f32 = 0.008;

/// Who runs at an enemy stops behind a friend who fights there, when it is
/// nearer to it than this share of their room, and looks for a way around at
/// this share of its pace.
const BEHIND_A_FRIEND: f32 = 0.85;
const AROUND: f32 = 0.5;

/// Ways for two who stand on the very same point.
const WAYS: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)];

fn is_mouse(kind: UnitKind) -> bool {
    matches!(
        kind,
        UnitKind::Swarmer | UnitKind::Gnawer | UnitKind::Plaguetail | UnitKind::Sparks | UnitKind::Shrieker | UnitKind::Nibblet
    )
}

struct Body {
    entity: Entity,
    born: Born,
    side: u8,
    mouse: bool,
    flies: bool,
    shoots: bool,
    at: WorldPos,
    /// Stays where it is and only pushes others.
    firm: bool,
    /// The one it hits from where it stands.
    fights: Option<WorldPos>,
    /// Two fight on one spot, and it is farther from its enemy than the other:
    /// it goes back into the second row.
    yields: bool,
    /// Where it walks to, and how far it got in this tick.
    goes: Option<(WorldPos, Fixed)>,
    /// Runs at an enemy, by this much in this tick.
    runs: Option<(Fixed, Fixed)>,
    /// A friend stands in its way: to the left (more than 0) or to the right.
    blocked: Option<Fixed>,
    walker: FactionId,
    push: (Fixed, Fixed),
}

#[allow(clippy::type_complexity)]
pub fn elbow_room_system(
    map: Res<MapResource>,
    mut units: Query<
        (
            Entity,
            &mut Position,
            (&Owner, &UnitType),
            (Has<HoldPosition>, Has<DugIn>, Has<Lookout>),
            Option<&AttackTarget>,
            (Option<&MoveTarget>, Option<&Velocity>, Has<ChasingTarget>),
            (Option<&StatModifiers>, Option<&AttackStats>),
            (Has<Swims>, Has<Flies>, &Born),
        ),
        (
            Without<Dead>,
            Without<Downed>,
            Without<Backdrop>,
            Without<Gathering>,
            Without<BuildOrder>,
            Without<Flighty>,
            Without<UnderWater>,
        ),
    >,
    houses: Query<(&Position, Has<Bars>), (With<Building>, Without<UnitType>, Without<Dead>)>,
) {
    let (foes, friends) = (Fixed::from_num(ROOM), Fixed::from_num(FRIENDS_ROOM));
    let shooters = Fixed::from_num(SHOOTERS_ROOM);
    let (mice, birds) = (Fixed::from_num(MICE_ROOM), Fixed::from_num(BIRDS_ROOM));
    let place_of = |foe: Entity| {
        units.get(foe).map(|u| u.1.world).ok().or_else(|| houses.get(foe).map(|(p, _)| p.world).ok())
    };
    let mut bodies: Vec<Body> = units
        .iter()
        .map(|(entity, at, (owner, kind), still, target, (walks, pace, chases), (mods, stats), (swims, flies, born))| Body {
            entity,
            born: *born,
            side: owner.player_id,
            mouse: is_mouse(kind.kind),
            flies,
            shoots: stats.is_some_and(|s| s.range >= SHOOTS),
            at: at.world,
            firm: still.0 || still.1 || still.2 || mods.is_some_and(|m| m.immobilized),
            fights: target.filter(|_| walks.is_none()).and_then(|t| place_of(Entity::from_bits(t.target.0))),
            yields: false,
            runs: pace.filter(|_| chases && walks.is_some()).map(|v| (v.dx, v.dy)),
            blocked: None,
            goes: walks.map(|w| (w.target, pace.map_or(FIXED_ZERO, |v| approx_distance(v.dx, v.dy)))),
            walker: FactionId::of_walker(owner.player_id, swims),
            push: (FIXED_ZERO, FIXED_ZERO),
        })
        .collect();
    let (behind, around) = (Fixed::from_num(BEHIND_A_FRIEND), Fixed::from_num(AROUND));
    // From west to east, so that each looks only at its neighbours.
    bodies.sort_by_key(|b| (b.at.x, b.at.y, b.born));
    for i in 0..bodies.len() {
        for j in i + 1..bodies.len() {
            let (dx, dy) = (bodies[j].at.x - bodies[i].at.x, bodies[j].at.y - bodies[i].at.y);
            if dx >= shooters {
                break;
            }
            if bodies[i].flies != bodies[j].flies {
                continue;
            }
            let room = match bodies[i].side == bodies[j].side {
                _ if bodies[i].flies => birds,
                true if bodies[i].shoots && bodies[j].shoots => shooters,
                true if bodies[i].mouse && bodies[j].mouse => mice,
                true => friends,
                false => foes,
            };
            let apart = approx_distance(dx, dy);
            if apart >= room || bodies[i].firm && bodies[j].firm {
                continue;
            }
            if bodies[i].side == bodies[j].side && apart < room * behind {
                if let (Some(a), Some(b)) = (bodies[i].fights, bodies[j].fights) {
                    let farther = bodies[i].at.distance_squared(a) > bodies[j].at.distance_squared(b);
                    bodies[if farther { i } else { j }].yields = true;
                }
                for (who, other, ox, oy) in [(i, j, dx, dy), (j, i, -dx, -dy)] {
                    let Some((vx, vy)) = bodies[who].runs.filter(|_| bodies[other].fights.is_some()) else { continue };
                    if vx * ox + vy * oy > FIXED_ZERO {
                        *bodies[who].blocked.get_or_insert(FIXED_ZERO) += vx * oy - vy * ox;
                    }
                }
            }
            let (wx, wy) = if apart > FIXED_ZERO {
                (dx / apart, dy / apart)
            } else {
                let (x, y) = WAYS[(i * 3 + j) % WAYS.len()];
                (Fixed::from_num(x), Fixed::from_num(y))
            };
            // Who stands firm leaves the whole way to the other.
            let share = if bodies[i].firm || bodies[j].firm { 1.0 } else { 0.5 };
            let step = (room - apart) * Fixed::from_num(PUSH * share);
            bodies[j].push.0 += wx * step;
            bodies[j].push.1 += wy * step;
            bodies[i].push.0 -= wx * step;
            bodies[i].push.1 -= wy * step;
        }
    }

    let least_length = Fixed::from_num(0.1);
    // Out of the way of the houses, rather to the front, where one is seen.
    let wide = Fixed::from_num(HOUSE_ROOM);
    let front = Fixed::from_num(0.25);
    for (house, _) in houses.iter().filter(|(_, bars)| !bars) {
        for body in bodies.iter_mut().filter(|b| !b.firm && !b.flies && b.goes.is_none() && b.fights.is_none()) {
            let (dx, dy) = (body.at.x - house.world.x, body.at.y - house.world.y);
            if dx.abs() >= wide || dy.abs() >= wide {
                continue;
            }
            let apart = approx_distance(dx, dy);
            if apart >= wide {
                continue;
            }
            let (wx, wy) = (dx + front, dy + front);
            let length = approx_distance(wx, wy).max(least_length);
            let step = (wide - apart) * Fixed::from_num(PUSH);
            body.push.0 += wx * step / length;
            body.push.1 += wy * step / length;
        }
    }

    let longest = Fixed::from_num(LONGEST_STEP);
    let least = Fixed::from_num(LEAST_STEP);
    for body in bodies.iter().filter(|b| !b.firm) {
        let (mut x, mut y) = body.push;
        if let Some(foe) = body.fights.filter(|_| !body.yields) {
            // Around the enemy, not away from it.
            let (rx, ry) = (body.at.x - foe.x, body.at.y - foe.y);
            let out = x * rx + y * ry;
            let square = rx * rx + ry * ry;
            if out > FIXED_ZERO && square > least {
                x -= rx * out / square;
                y -= ry * out / square;
            }
        }
        let mut longest = longest;
        if let (Some((vx, vy)), Some(side)) = (body.runs, body.blocked) {
            // Not into the heap: back where it was, and past the friend on the
            // other side.
            let way = if side > FIXED_ZERO { around } else { -around };
            (x, y) = (x - vx + vy * way, y - vy - vx * way);
            longest = approx_distance(vx, vy) * (FIXED_ONE + around);
        } else if let Some((goal, step)) = body.goes {
            // A crowd shoves whoever walks aside, never back, and by less than
            // they walk: nobody is kept from a place, or circles around it.
            longest = longest.min(step / 3);
            let (wx, wy) = (goal.x - body.at.x, goal.y - body.at.y);
            let on = x * wx + y * wy;
            let square = wx * wx + wy * wy;
            if on < FIXED_ZERO && square > least {
                x -= wx * on / square;
                y -= wy * on / square;
            }
        }
        let far = approx_distance(x, y);
        if far < least {
            continue;
        }
        if far > longest {
            x = x * longest / far;
            y = y * longest / far;
        }
        let to = WorldPos::new(body.at.x + x, body.at.y + y);
        let (from_tile, to_tile) = (body.at.to_grid(), to.to_grid());
        let open = from_tile == to_tile
            || body.flies
            || map.map.is_passable_for(to_tile, body.walker) && map.map.can_move_between(from_tile, to_tile);
        if open && let Ok((_, mut at, ..)) = units.get_mut(body.entity) {
            at.world = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::components::{BuildingKind, MovementSpeed, Path};
    use cc_core::coords::GridPos;
    use cc_core::map::GameMap;

    fn crowd(n: usize, at: GridPos) -> (World, Schedule, Vec<Entity>) {
        let mut world = World::new();
        world.insert_resource(MapResource { map: GameMap::new(20, 20) });
        let units = (0..n)
            .map(|_| {
                let at = Position { world: WorldPos::from_grid(at) };
                world.spawn((at, Owner { player_id: 0 }, UnitType { kind: UnitKind::Hisser })).id()
            })
            .collect();
        let mut schedule = Schedule::default();
        schedule.add_systems(elbow_room_system);
        (world, schedule, units)
    }

    fn apart(world: &World, a: Entity, b: Entity) -> f32 {
        let at = |e| world.get::<Position>(e).unwrap().world;
        let (a, b) = (at(a), at(b));
        (a.x - b.x).to_num::<f32>().hypot((a.y - b.y).to_num::<f32>())
    }

    #[test]
    fn six_on_one_tile_make_way_for_each_other_and_come_to_rest() {
        let (mut world, mut schedule, units) = crowd(6, GridPos::new(10, 10));
        for _ in 0..120 {
            schedule.run(&mut world);
        }
        for (i, a) in units.iter().enumerate() {
            for b in &units[..i] {
                let gap = apart(&world, *a, *b);
                assert!(gap > 0.55, "two are only {gap} tiles apart");
            }
        }
        let before: Vec<_> = units.iter().map(|u| world.get::<Position>(*u).unwrap().world).collect();
        schedule.run(&mut world);
        let after: Vec<_> = units.iter().map(|u| world.get::<Position>(*u).unwrap().world).collect();
        assert_eq!(before, after, "the crowd never comes to rest");
    }

    /// Regression: a king who wanted to leave was held for ever by the crowd
    /// around him, and four heavy badgers circled around one waypoint.
    #[test]
    fn everybody_arrives_through_a_crowd_and_in_one() {
        let (mut world, _, units) = crowd(4, GridPos::new(6, 10));
        for (x, y) in [(9, 10), (9, 9), (9, 11), (10, 10)] {
            for _ in 0..3 {
                let at = Position { world: WorldPos::from_grid(GridPos::new(x, y)) };
                world.spawn((at, Owner { player_id: 1 }, UnitType { kind: UnitKind::Chonk }));
            }
        }
        for unit in &units {
            world.entity_mut(*unit).insert((
                Velocity::zero(),
                MovementSpeed { speed: Fixed::from_num(0.05) },
                MoveTarget { target: WorldPos::from_grid(GridPos::new(7, 10)) },
                Path { waypoints: (7..=14).map(|x| GridPos::new(x, 10)).collect() },
            ));
        }
        let mut schedule = Schedule::default();
        schedule.add_systems((super::super::movement_system::movement_system, elbow_room_system).chain());
        for _ in 0..260 {
            schedule.run(&mut world);
        }
        for unit in &units {
            assert!(world.get::<MoveTarget>(*unit).is_none(), "one of them never arrived");
            let x = world.get::<Position>(*unit).unwrap().world.to_grid().x;
            assert!((13..=15).contains(&x), "one of them stands at {x}");
        }
    }

    #[test]
    fn nobody_stands_about_on_a_house() {
        let (mut world, mut schedule, units) = crowd(10, GridPos::new(10, 10));
        let house = Position { world: WorldPos::from_grid(GridPos::new(10, 10)) };
        let house = world.spawn((house, Building { kind: BuildingKind::CatTree })).id();
        for _ in 0..200 {
            schedule.run(&mut world);
        }
        for unit in &units {
            let far = apart(&world, *unit, house);
            assert!(far > 1.3, "one of them stands {far} tiles from the middle of the house");
        }
    }

    /// Regression: a dozen who ran at one enemy ended on one spot, a ball in
    /// which nobody could find their own.
    #[test]
    fn a_dozen_who_run_at_one_enemy_do_not_end_in_a_heap() {
        let (mut world, _, units) = crowd(12, GridPos::new(4, 10));
        let at = WorldPos::from_grid(GridPos::new(9, 10));
        let foe = world.spawn((Position { world: at }, Owner { player_id: 1 }, UnitType { kind: UnitKind::Chonk }, HoldPosition)).id();
        let target = cc_core::commands::EntityId::from_entity(foe);
        for unit in &units {
            world.entity_mut(*unit).insert((Velocity::zero(), MovementSpeed { speed: Fixed::from_num(0.15) }, AttackTarget { target }));
        }
        let mut schedule = Schedule::default();
        schedule.add_systems((super::super::movement_system::movement_system, elbow_room_system).chain());
        for _ in 0..200 {
            // As the combat system does it: who is out of reach runs at it.
            for unit in &units {
                let reached = apart(&world, *unit, foe) <= 1.8;
                let mut unit = world.entity_mut(*unit);
                match reached {
                    true => unit.remove::<(MoveTarget, ChasingTarget)>(),
                    false => unit.insert((MoveTarget { target: at }, ChasingTarget { target })),
                };
            }
            schedule.run(&mut world);
        }
        let near = |a: &Entity| {
            let gaps = units.iter().filter(|b| *b != a).map(|b| apart(&world, *a, *b));
            gaps.fold(f32::MAX, f32::min)
        };
        let gap = units.iter().map(near).sum::<f32>() / units.len() as f32;
        assert!(gap > 0.6, "the next one stands {gap} tiles away");
    }

    #[test]
    fn who_fights_goes_around_the_enemy_and_not_away_from_it() {
        let (mut world, mut schedule, units) = crowd(4, GridPos::new(10, 10));
        let foe = world
            .spawn((
                Position { world: WorldPos::from_grid(GridPos::new(11, 10)) },
                Owner { player_id: 1 },
                UnitType { kind: UnitKind::Chonk },
                HoldPosition,
            ))
            .id();
        for unit in &units {
            let target = cc_core::commands::EntityId::from_entity(foe);
            world.entity_mut(*unit).insert(AttackTarget { target });
        }
        for _ in 0..60 {
            schedule.run(&mut world);
        }
        for unit in &units {
            let far = apart(&world, *unit, foe);
            // No farther than the second row, which reaches over the first.
            assert!(far < 1.8, "pushed {far} tiles away from the enemy it hits");
        }
    }
}
