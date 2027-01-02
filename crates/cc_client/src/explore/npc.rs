//! Explore NPCs: placeholder figures or sprites that idle, wander, walk
//! routes, and walk where scripts send them.

use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::coords::{GridPos, TILE_HALF_HEIGHT, TILE_HALF_WIDTH, WorldPos, depth_z};
use cc_core::explore::{Npc, NpcMovement};
use cc_core::map::GameMap;
use cc_core::math::Fixed;
use cc_puppet::motion::{cadence, lengthened, slope};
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
    /// Somebody else says where they are: they walk beside the hero.
    led: bool,
    /// Where they look, whichever way they go.
    pub looks: Option<Vec2>,
    /// Walking a script's MoveNpc; report arrival when done.
    scripted: bool,
    /// Sits, sleeps and the like: a picture of its own instead of the figure.
    pub look: Option<String>,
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
            led: false,
            looks: None,
            scripted: false,
            look: None,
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

    /// They are here now, and nowhere else until they get an order of their own.
    pub fn led(&mut self, at: Vec2) {
        (self.pos, self.home, self.led) = (at, GridPos::new(at.x.round() as i32, at.y.round() as i32), true);
        self.path.clear();
    }

    /// Path to a tile past others, over the first of these maps on which there is
    /// a way; the NPC adopts it as its new home.
    pub fn walk_to(&mut self, via: &[GridPos], to: GridPos, maps: &[&GameMap]) {
        (self.scripted, self.led, self.looks) = (true, false, None);
        self.look = None;
        self.home = to;
        self.path.clear();
        let mut from = self.tile();
        for &next in via.iter().chain([&to]) {
            let way = maps.iter().find_map(|map| find_path_basic(map, from, next));
            self.path.extend(way.unwrap_or_else(|| vec![next]));
            from = next;
        }
        if self.path.front() == Some(&self.tile()) {
            self.path.pop_front();
        }
    }

    /// Be somewhere else from one picture to the next. Who had a round to walk
    /// stays there.
    pub fn place(&mut self, at: GridPos, look: Option<String>) {
        self.pos = Vec2::new(at.x as f32, at.y as f32);
        (self.home, self.look, self.scripted) = (at, look, false);
        self.path.clear();
        if matches!(self.movement, NpcMovement::Route { .. }) {
            self.movement = NpcMovement::Idle;
        }
    }

    /// On the way through one of these tiles.
    pub fn goes_through(&self, tiles: &[GridPos]) -> bool {
        self.path.iter().chain([&self.tile()]).any(|t| tiles.contains(t))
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
        if self.led {
            return false;
        }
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
        if !ambient || self.look.is_some() {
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
/// out of their own conversation, and whom the hero is on the way to waits.
pub fn npc_movement(
    time: Res<Time>,
    mut state: ResMut<ExploreState>,
    map: Res<MapResource>,
    mut npcs: Query<&mut ExploreNpc>,
) {
    let ambient = state.together.is_some() || state.runtime.as_ref().is_some_and(|r| !r.is_busy());
    let dt = time.delta_secs();
    let floor = state.ground.as_ref().map_or(&map.map, |g| &g.floor);
    let arrived: Vec<String> = npcs
        .iter_mut()
        .filter_map(|mut npc| {
            let wanted = !npc.scripted && state.interact_request.as_ref() == Some(&npc.id);
            if wanted && npc.path.len() > 1 {
                npc.path.truncate(1);
            }
            npc.advance(dt, floor, ambient && !wanted).then(|| npc.id.clone())
        })
        .collect();
    state.npc_arrivals.extend(arrived);
}

/// The picture of somebody who sits or sleeps, and which one it shows
/// (`ExploreNpc::look`).
#[derive(Component, Default)]
pub struct LookPicture(Option<String>);

/// Somebody has drawn them that way.
pub fn has_look(npc: &Npc, look: &str) -> bool {
    npc.looks(look).is_some_and(|path| crate::content::asset_exists(&path))
}

/// Who sits or sleeps is a picture; who stands again is a figure, or the picture
/// of themselves if they have no joints. Who sits turns the head to what they look at.
pub fn npc_looks(
    state: Res<ExploreState>,
    assets: Res<AssetServer>,
    mut npcs: Query<(&ExploreNpc, &Children, Option<&mut Figure>)>,
    mut pictures: Query<(&mut LookPicture, &mut Sprite, &mut Visibility)>,
) {
    let Some(runtime) = state.runtime.as_ref() else {
        return;
    };
    for (npc, children, mut figure) in npcs.iter_mut() {
        for child in children.iter() {
            let Ok((mut picture, mut sprite, mut shown)) = pictures.get_mut(child) else {
                continue;
            };
            let def = || runtime.scene().npcs.iter().find(|n| n.id == npc.id);
            let wanted = npc.look.as_ref().map(|look| {
                let side = npc.looks.map(|way| if way.x < way.y { "left" } else { "right" });
                let turned = side.map(|side| format!("{look}_{side}"));
                turned.filter(|turned| def().is_some_and(|d| has_look(d, turned))).unwrap_or(look.clone())
            });
            if picture.0 == wanted {
                continue;
            }
            let (def, look) = (def(), wanted.as_ref().and_then(|look| def()?.looks(look)));
            picture.0 = wanted;
            if let Some(figure) = figure.as_mut() {
                figure.grown = if look.is_some() { 0.0 } else { 1.0 };
            }
            let standing = def.and_then(|d| d.sprite.clone()).filter(|_| figure.is_none());
            let picture = look.or(standing);
            *shown = if picture.is_some() { Visibility::Inherited } else { Visibility::Hidden };
            if let Some(picture) = picture {
                sprite.image = assets.load(picture);
            }
        }
    }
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
        let on_foot = way.length() > 0.001 && pixels_of(way) < 40.0;
        if let Some(way) = npc.looks.or(on_foot.then_some(way)) {
            person.facing.look(way);
        }
        let pixels = pixels_of(way);
        let speed = if dt > 0.0 && pixels < 40.0 { pixels / dt / person.size } else { 0.0 };
        let walks = if speed > 0.2 { 1.0 } else { 0.0 };
        m.walk += (walks - m.walk) * (dt * 9.0).min(1.0);
        let puppet = figure.puppet;
        if walks > 0.0 {
            let (p, m) = (figures.puppet_at(puppet), &mut figure.moment);
            m.stride += cadence(p, speed) * dt;
            m.long = lengthened(p, speed);
            m.slope += (slope(Vec2::new(across, (way.x + way.y) * TILE_HALF_HEIGHT)) - m.slope) * (dt * 9.0).min(1.0);
        }
    }
}

/// How far a step goes on the screen. Up and down count double: the ground is
/// seen from the side.
fn pixels_of(way: Vec2) -> f32 {
    Vec2::new((way.x - way.y) * TILE_HALF_WIDTH, (way.x + way.y) * TILE_HALF_WIDTH).length()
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
        n.walk_to(&[], GridPos::new(6, 2), &[&map]);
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
