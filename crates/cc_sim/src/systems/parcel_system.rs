//! In a skirmish a parcel falls somewhere in the middle now and then. Nobody
//! ordered it. Whoever steps on it first has the food in it, and so there is
//! something to fight for before the armies are ready.

use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::components::{Backdrop, Dead, Downed, Owner, Position, UnitType};
use cc_core::coords::{GridPos, WorldPos};
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_core::terrain::FactionId;

use crate::resources::{PlayerResources, SimClock};

/// As much as two of the cheapest fighters cost, or one thick one.
pub const PARCEL_FOOD: u32 = 100;
/// The first one falls when everybody has a few fighters, and the next one so
/// long after somebody took the last. In ticks.
const FIRST: u64 = 700;
const NEXT: u64 = 450;
/// Who comes this near has it, in tiles.
const REACH: f32 = 1.3;
/// Two places are at least this far apart, in tiles.
const ELSEWHERE: i32 = 8;
const PLACES: usize = 3;

/// It lies there and waits.
#[derive(Component)]
pub struct Parcel;

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum ParcelNews {
    Fell { at: GridPos },
    Taken { at: GridPos, by: u8 },
}

/// Only a skirmish has this.
#[derive(Resource)]
pub struct Parcels {
    /// As far from one house as from the other. They take turns.
    places: Vec<GridPos>,
    fallen: usize,
    /// `None` while one lies there.
    next: Option<u64>,
}

impl Parcels {
    pub fn new(map: &GameMap, homes: [GridPos; 2]) -> Self {
        let ways = homes.map(|home| steps_from(map, home));
        let width = map.width as usize;
        let mut fair: Vec<(u32, GridPos)> = (0..ways[0].len())
            .filter_map(|i| {
                let (a, b) = (ways[0][i]?, ways[1][i]?);
                (a.abs_diff(b) <= 1).then_some((a.max(b), GridPos::new((i % width) as i32, (i / width) as i32)))
            })
            .collect();
        fair.sort_by_key(|(far, at)| (*far, at.x, at.y));
        let mut places: Vec<GridPos> = Vec::new();
        for (_, at) in fair {
            let apart = |p: &GridPos| (p.x - at.x).abs().max((p.y - at.y).abs());
            if places.len() < PLACES && places.iter().all(|p| apart(p) >= ELSEWHERE) {
                places.push(at);
            }
        }
        Self { places, fallen: 0, next: Some(FIRST) }
    }
}

/// How many steps every tile is from there.
fn steps_from(map: &GameMap, from: GridPos) -> Vec<Option<u32>> {
    let walker = FactionId::for_player(0);
    let index = |at: GridPos| at.y as usize * map.width as usize + at.x as usize;
    let mut steps = vec![None; map.width as usize * map.height as usize];
    steps[index(from)] = Some(0);
    let mut open = VecDeque::from([from]);
    while let Some(at) = open.pop_front() {
        let here = steps[index(at)].unwrap_or(0);
        for next in map.neighbors_for_faction(at, walker) {
            if steps[index(next)].is_none() && map.can_move_between(at, next) {
                steps[index(next)] = Some(here + 1);
                open.push_back(next);
            }
        }
    }
    steps
}

pub fn parcel_system(
    mut commands: Commands,
    clock: Res<SimClock>,
    mut parcels: ResMut<Parcels>,
    mut purses: ResMut<PlayerResources>,
    lying: Query<(Entity, &Position), With<Parcel>>,
    units: Query<(&Position, &Owner), (With<UnitType>, Without<Dead>, Without<Downed>, Without<Backdrop>)>,
    mut news: MessageWriter<ParcelNews>,
) {
    if parcels.next.is_some_and(|next| clock.tick >= next) && !parcels.places.is_empty() {
        let at = parcels.places[parcels.fallen % parcels.places.len()];
        parcels.fallen += 1;
        parcels.next = None;
        commands.spawn((Parcel, Position { world: WorldPos::from_grid(at) }));
        news.write(ParcelNews::Fell { at });
    }
    let reach = Fixed::from_num(REACH * REACH);
    for (parcel, at) in &lying {
        let near = units.iter().map(|(p, o)| (p.world.distance_squared(at.world), o.player_id));
        let Some((_, by)) = near.filter(|(far, _)| *far <= reach).min() else { continue };
        if let Some(purse) = purses.players.get_mut(by as usize) {
            purse.food += PARCEL_FOOD;
        }
        commands.entity(parcel).despawn();
        parcels.next = Some(clock.tick + NEXT);
        news.write(ParcelNews::Taken { at: at.world.to_grid(), by });
    }
}
