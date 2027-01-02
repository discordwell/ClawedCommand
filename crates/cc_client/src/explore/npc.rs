//! Explore NPCs: placeholder figures or sprites that idle, wander, walk
//! routes, and walk where scripts send them.

use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::coords::{GridPos, TILE_HALF_WIDTH, WorldPos, depth_z};
use cc_core::explore::{Npc, NpcMovement};
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_puppet::motion::cadence;
use cc_sim::campaign::state::CampaignState;
use cc_sim::pathfinding::find_path_basic;
use cc_sim::resources::MapResource;

use super::{ExploreState, iso_on};
use crate::renderer::figures::{Figure, Figures, Passerby};

/// Default NPC walk speed in tiles per second.
const NPC_SPEED: f32 = 2.0;

/// A person in an explore scene.
#[derive(Component, Debug)]
#[require(WasAt)]
pub struct ExploreNpc {
    pub id: String,
    /// Grid position as floats (x, y), so movement is smooth.
    pub pos: Vec2,
    pub home: GridPos,
    movement: NpcMovement,
    speed: f32,
    path: VecDeque<GridPos>,
    /// Walking a script's MoveNpc; report arrival when done.
    scripted: bool,
    pause: f32,
    route_index: usize,
    rng: u64,
}

impl ExploreNpc {
    pub fn new(def: &Npc, seed: u64) -> Self {
        Self {
            id: def.id.clone(),
            pos: Vec2::new(def.home.x as f32, def.home.y as f32),
            home: def.home,
            movement: def.movement.clone(),
            speed: def.speed.unwrap_or(NPC_SPEED),
            path: VecDeque::new(),
            scripted: false,
            pause: 1.0 + (seed % 3) as f32,
            route_index: 0,
            rng: seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407),
        }
    }

    pub fn tile(&self) -> GridPos {
        GridPos::new(self.pos.x.round() as i32, self.pos.y.round() as i32)
    }

    fn world(&self) -> WorldPos {
        WorldPos {
            x: Fixed::from_num(self.pos.x),
            y: Fixed::from_num(self.pos.y),
        }
    }

    /// Bevy-space screen position, raised by the ground it stands on.
    pub fn screen_pos(&self, map: &GameMap) -> Vec2 {
        iso_on(map, self.world())
    }

    /// Path to a tile, over the free floor if there is a way; the NPC adopts
    /// it as its new home.
    pub fn walk_to(&mut self, to: GridPos, floor: &GameMap, map: &GameMap) {
        self.scripted = true;
        self.home = to;
        self.path = find_path_basic(floor, self.tile(), to)
            .or_else(|| find_path_basic(map, self.tile(), to))
            .map(VecDeque::from)
            .unwrap_or_else(|| VecDeque::from([to]));
        if self.path.front() == Some(&self.tile()) {
            self.path.pop_front();
        }
    }

    fn next_random(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    fn pick_idle_goal(&mut self, map: &GameMap) -> Option<GridPos> {
        match self.movement.clone() {
            NpcMovement::Idle => (self.tile() != self.home).then_some(self.home),
            NpcMovement::Wander { radius, .. } => {
                let r = radius.max(1) as i64;
                for _ in 0..8 {
                    let dx = (self.next_random() % (2 * r as u64 + 1)) as i64 - r;
                    let dy = (self.next_random() % (2 * r as u64 + 1)) as i64 - r;
                    let t = GridPos::new(self.home.x + dx as i32, self.home.y + dy as i32);
                    if t != self.tile() && map.is_passable(t) {
                        return Some(t);
                    }
                }
                None
            }
            NpcMovement::Route { points, looping, .. } => {
                if points.is_empty() {
                    return None;
                }
                if self.route_index >= points.len() {
                    if !looping {
                        return None;
                    }
                    self.route_index = 0;
                }
                let t = points[self.route_index];
                self.route_index += 1;
                Some(t)
            }
        }
    }

    fn idle_pause(&self) -> f32 {
        match &self.movement {
            NpcMovement::Wander { pause, .. } | NpcMovement::Route { pause, .. } => pause.unwrap_or(2.5),
            NpcMovement::Idle => 1.0,
        }
    }

    /// Step along the path. Returns true when a scripted walk just ended.
    fn advance(&mut self, dt: f32, map: &GameMap, ambient: bool) -> bool {
        if let Some(next) = self.path.front().copied() {
            let goal = Vec2::new(next.x as f32, next.y as f32);
            let delta = goal - self.pos;
            let step = self.speed * dt;
            if delta.length() <= step {
                self.pos = goal;
                self.path.pop_front();
            } else {
                self.pos += delta.normalize() * step;
            }
            if self.path.is_empty() && self.scripted {
                self.scripted = false;
                self.pause = self.idle_pause();
                return true;
            }
            return false;
        }
        if !ambient {
            return false;
        }
        self.pause -= dt;
        if self.pause > 0.0 {
            return false;
        }
        self.pause = self.idle_pause();
        if let Some(goal) = self.pick_idle_goal(map)
            && let Some(path) = find_path_basic(map, self.tile(), goal)
        {
            // find_path leaves out the start tile.
            self.path = path.into_iter().collect();
        }
        false
    }
}

/// Move NPCs. Ambient wandering pauses while a script runs so nobody walks
/// out of their own conversation.
pub fn npc_movement(
    time: Res<Time>,
    mut state: ResMut<ExploreState>,
    map: Res<MapResource>,
    mut npcs: Query<&mut ExploreNpc>,
) {
    let ambient = state.runtime.as_ref().is_some_and(|r| !r.is_busy());
    let dt = time.delta_secs();
    let floor = state.floor.as_ref().unwrap_or(&map.map);
    let arrived: Vec<String> = npcs
        .iter_mut()
        .filter_map(|mut npc| npc.advance(dt, floor, ambient).then(|| npc.id.clone()))
        .collect();
    state.npc_arrivals.extend(arrived);
}

/// Their legs move as fast as they go, and they look where they walk.
pub fn npc_steps(
    time: Res<Time>,
    figures: Option<Res<Figures>>,
    mut npcs: Query<(&ExploreNpc, &mut Figure, &mut Passerby, &mut WasAt)>,
) {
    let (Some(figures), dt) = (figures, time.delta_secs()) else {
        return;
    };
    for (npc, mut figure, mut person, mut was) in npcs.iter_mut() {
        let way = npc.pos - was.0.unwrap_or(npc.pos);
        was.0 = Some(npc.pos);
        let m = &mut figure.moment;
        m.clock += dt;
        let across = (way.x - way.y) * TILE_HALF_WIDTH;
        if across.abs() > 0.05 {
            person.left = across < 0.0;
        }
        // Up and down count double: the ground is seen from the side.
        let pixels = Vec2::new(across, (way.x + way.y) * TILE_HALF_WIDTH).length();
        let speed = if dt > 0.0 && pixels < 40.0 { pixels / dt / person.size } else { 0.0 };
        let walks = if speed > 0.2 { 1.0 } else { 0.0 };
        m.walk += (walks - m.walk) * (dt * 9.0).min(1.0);
        let puppet = figure.puppet;
        if walks > 0.0 {
            figure.moment.stride += cadence(figures.puppet_at(puppet), speed) * dt;
        }
    }
}

/// Where somebody was in the last picture.
#[derive(Component, Default)]
pub struct WasAt(Option<Vec2>);

/// Place NPC figures and apply Hide/Show/present.
pub fn npc_transforms(
    state: Res<ExploreState>,
    campaign: Res<CampaignState>,
    map: Res<MapResource>,
    mut npcs: Query<(&ExploreNpc, &mut Transform, &mut Visibility)>,
) {
    let Some(runtime) = state.runtime.as_ref() else {
        return;
    };
    let hero = None;
    for (npc, mut transform, mut vis) in npcs.iter_mut() {
        let p = npc.screen_pos(&map.map);
        transform.translation = Vec3::new(p.x, p.y, depth_z(npc.world()));
        *vis = if runtime.is_visible(&npc.id, &*campaign, hero) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::terrain::TerrainType;

    fn npc(movement: &str) -> ExploreNpc {
        let def: Npc = ron::from_str(&format!(
            r#"(id: "n", name: "N", home: (x: 2, y: 2), movement: {movement})"#
        ))
        .unwrap();
        ExploreNpc::new(&def, 7)
    }

    fn walled_map() -> GameMap {
        // 8x8 open map with a wall line at x = 4 except a door at y = 6.
        let mut map = GameMap::new(8, 8);
        for y in 0..8 {
            if y != 6
                && let Some(t) = map.get_mut(GridPos::new(4, y))
            {
                t.terrain = TerrainType::DryWall;
            }
        }
        map
    }

    #[test]
    fn scripted_walks_go_around_walls_and_report_arrival_once() {
        let map = walled_map();
        let mut n = npc("Idle");
        n.walk_to(GridPos::new(6, 2), &map, &map);
        let mut arrived = 0;
        for _ in 0..600 {
            if n.advance(0.05, &map, true) {
                arrived += 1;
            }
            let t = n.tile();
            assert!(map.is_passable(t), "walked into a wall at {t:?}");
        }
        assert_eq!(arrived, 1);
        assert_eq!(n.tile(), GridPos::new(6, 2));
        assert_eq!(n.home, GridPos::new(6, 2), "stays where the script left it");
    }

    #[test]
    fn wanderers_stay_near_home_on_passable_tiles() {
        let map = walled_map();
        let mut n = npc("Wander(radius: 1, pause: Some(0.1))");
        let mut moved = false;
        for _ in 0..2000 {
            n.advance(0.05, &map, true);
            let t = n.tile();
            assert!(map.is_passable(t));
            assert!((t.x - 2).abs() <= 1 && (t.y - 2).abs() <= 1, "{t:?}");
            moved |= t != GridPos::new(2, 2);
        }
        assert!(moved);
    }

    #[test]
    fn ambient_movement_pauses_while_scripts_run() {
        let map = walled_map();
        let mut n = npc("Wander(radius: 2, pause: Some(0.1))");
        for _ in 0..200 {
            n.advance(0.05, &map, false);
        }
        assert_eq!(n.tile(), GridPos::new(2, 2));
    }
}
