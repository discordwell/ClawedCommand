//! Explore scenes in the client: the thin adapter around
//! [`cc_core::explore::ExploreRuntime`].
//!
//! A mission whose id has a scene file in `assets/campaign/scenes/` plays as
//! an explore scene: the player walks the scene's hero (WASD or left click),
//! the camera follows, F uses the nearest interactable or NPC, and scripts
//! drive dialogue, choices, cutscenes, fades and cards. Every other mission
//! gets a bare runtime that plays presentation effects forwarded by RTS
//! triggers (`ScriptEffectEvent`), such as a `Choice`.

mod npc;
pub mod pointer;
mod stroll;
mod ui;

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use bevy::prelude::*;

use cc_core::components::{HeroIdentity, MoveTarget, MovementSpeed, Owner, Path, Position, Selected};
use cc_core::map::GameMap;
use cc_core::coords::{GridPos, WorldPos, world_to_screen};
use cc_core::explore::{
    Ctx, ExploreOutput, ExploreRuntime, ExploreScene, Focus, ScriptStore,
};
use cc_core::math::Fixed;
use cc_core::mission::{FocusTarget, TriggerAction};
use cc_core::stroll::Stroll;
use cc_sim::campaign::mutator_state::MutatorState;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::{ScriptEffectEvent, end_mission};

use crate::LOCAL_PLAYER;
use crate::audio::{PlaySound, Sound};
use crate::content;
use crate::ui::dialogue::DialogueState;
use crate::renderer::units::Facing;
use crate::ui::goals::FreeStep;

pub use npc::ExploreNpc;
use pointer::{Pictures, Spot};

/// Under the first goal of a scene, until the first click on the map.
const FIRST_HINT: &str = "Click where to go. Click a thing or a person to use it.";

/// On the way to something that has been used before, until somebody has done it.
const HURRY_HINT: &str = "Click it again to walk faster.";
/// What a script's `Zoom` leaves on the screen at the least, across, in map pixels.
const NEAREST: f32 = 800.0;
/// How much faster.
const HURRY: f32 = 2.0;

/// Every loaded explore scene by mission id.
#[derive(Resource, Default)]
pub struct ExploreScenes(pub HashMap<String, Arc<ExploreScene>>);

impl ExploreScenes {
    pub fn get(&self, mission_id: &str) -> Option<&Arc<ExploreScene>> {
        self.0.get(mission_id)
    }
}

/// Load every scene file at startup.
pub fn load_explore_scenes(mut scenes: ResMut<ExploreScenes>) {
    for id in content::ron_names("campaign/scenes") {
        match content::read(&format!("campaign/scenes/{id}.ron"))
            .and_then(|s| ron::from_str::<ExploreScene>(&s).map_err(|e| e.to_string()))
        {
            Ok(scene) => {
                scenes.0.insert(id, Arc::new(scene));
            }
            Err(e) => error!("explore scene {id}: {e}"),
        }
    }
    info!("Loaded {} explore scenes", scenes.0.len());
}

/// Whether the current mission is an explore scene.
pub fn is_explore_mission(campaign: &CampaignState, scenes: &ExploreScenes) -> bool {
    campaign
        .current_mission
        .as_ref()
        .is_some_and(|m| scenes.get(&m.id).is_some())
}

/// A line over someone's head.
#[derive(Debug, Clone)]
pub struct SayBubble {
    /// NPC id, or `None` for the hero.
    pub who: Option<String>,
    pub speaker: String,
    pub text: String,
    /// Seconds until it shows: a later line from the same speaker in the
    /// same tick waits for the one before it.
    pub delay: f32,
    pub left: f32,
}

impl SayBubble {
    pub fn shown(&self) -> bool {
        self.delay <= 0.0
    }
}

/// Where to stand for something: the tile within `radius` of `target` that the
/// hero gets to first. The nearest one as the crow flies can be behind a wall.
pub fn stand_tile(map: &cc_core::map::GameMap, hero: GridPos, target: GridPos, radius: i32) -> GridPos {
    (-radius..=radius)
        .flat_map(|dy| (-radius..=radius).map(move |dx| GridPos::new(target.x + dx, target.y + dy)))
        .filter(|p| map.is_passable(*p))
        .filter_map(|p| {
            let steps = cc_sim::pathfinding::find_path_basic(map, hero, p)?.len();
            Some((steps, (p.x - hero.x).abs() + (p.y - hero.y).abs(), p))
        })
        .min_by_key(|(steps, apart, _)| (*steps, *apart))
        .map_or(target, |(.., p)| p)
}

/// Pictures one walks over or through.
const OPEN: [&str; 5] = ["door", "sunbeam", "blanket", "smoke", "rug"];

/// Where one can walk in a scene as it is now.
pub struct Ground {
    /// The map, with a wall where a door is shut.
    pub walls: GameMap,
    /// The same with the furniture in the way, so that nobody walks through a
    /// desk while there is a way around it.
    pub floor: GameMap,
    /// What was shut and what was there when this was made.
    made_for: Vec<bool>,
}

impl Ground {
    fn new(map: &GameMap, scene: &ExploreScene, now: Vec<bool>) -> Self {
        let wall = |map: &mut GameMap, at: GridPos| {
            if let Some(tile) = map.get_mut(at) {
                tile.terrain = cc_core::terrain::TerrainType::Rock;
            }
        };
        let (shut, there) = now.split_at(scene.doors.len());
        let mut walls = map.clone();
        for (door, _) in scene.doors.iter().zip(shut).filter(|(_, shut)| **shut) {
            door.tiles.iter().for_each(|at| wall(&mut walls, *at));
        }
        let mut floor = walls.clone();
        let things = scene.interactables.iter().map(|i| (i.pos, &i.sprite));
        let decor = scene.decor.iter().map(|d| (d.pos, if d.flat { &None } else { &d.sprite }));
        for ((at, picture), _) in things.chain(decor).zip(there).filter(|(_, there)| **there) {
            if picture.as_ref().is_some_and(|p| !OPEN.iter().any(|open| p.contains(open))) {
                wall(&mut floor, at);
            }
        }
        Self { walls, floor, made_for: now }
    }

    /// Which doors are shut, and which things are there.
    fn now(runtime: &ExploreRuntime, store: &dyn ScriptStore) -> Vec<bool> {
        let scene = runtime.scene();
        let doors = (0..scene.doors.len()).map(|i| runtime.door_shut(i, store));
        let things = scene.interactables.iter().map(|i| runtime.is_visible(&i.id, store, None));
        let decor = (0..scene.decor.len()).map(|i| runtime.decor_visible(i, store));
        doors.chain(things).chain(decor).collect()
    }
}

/// Add a line over someone's head. A line replaces what that speaker was
/// saying, except one from the same tick (`said_this_tick`), which queues
/// behind it so both are read.
fn push_say(
    says: &mut Vec<SayBubble>,
    said_this_tick: &mut Vec<Option<String>>,
    who: Option<String>,
    speaker: String,
    text: String,
) {
    let delay = if said_this_tick.contains(&who) {
        says.iter()
            .filter(|b| b.who == who)
            .map(|b| b.delay.max(0.0) + b.left)
            .fold(0.0, f32::max)
    } else {
        says.retain(|b| b.who != who);
        said_this_tick.push(who.clone());
        0.0
    };
    let left = (2.0 + text.chars().count() as f32 * 0.06).clamp(3.0, 8.0);
    says.push(SayBubble {
        who,
        speaker,
        text,
        delay,
        left,
    });
}

/// Run the timers of lines over heads.
fn tick_says(says: &mut Vec<SayBubble>, dt: f32) {
    for b in says.iter_mut() {
        if b.shown() {
            b.left -= dt;
        } else {
            b.delay -= dt;
        }
    }
    says.retain(|b| b.left > 0.0);
}

/// An open choice prompt.
#[derive(Debug, Clone)]
pub struct ChoicePrompt {
    pub prompt: String,
    pub options: Vec<String>,
    /// Which one Enter takes. In a mission none, until an arrow key or the
    /// pointer has been at one: there Enter begins an order in words.
    pub selected: Option<usize>,
}

/// A full-screen title card on show.
#[derive(Debug, Clone)]
pub struct ShownCard {
    pub text: String,
    /// Picture behind the text.
    pub image: Option<Handle<Image>>,
    /// The text stands at its foot.
    pub low: bool,
    pub total: f32,
    pub left: f32,
}

impl ShownCard {
    /// Opacity: fades in and out over 0.4 s at either end.
    pub fn alpha(&self) -> f32 {
        ((self.total - self.left) / 0.4).min(self.left / 0.4).clamp(0.0, 1.0)
    }
}

/// Client-side explore state.
#[derive(Resource, Default)]
pub struct ExploreState {
    pub runtime: Option<ExploreRuntime>,
    /// Identity of the loaded mission instance (its `Arc` address); 0 = none.
    mission_key: usize,
    /// A real scene, not the bare RTS runner.
    pub is_scene: bool,
    pub ground: Option<Ground>,
    /// The pictures of who sits and sleeps, kept ready: from one picture to the
    /// next there is no time to load them.
    looks: Vec<Handle<Image>>,
    pub hero: Option<Entity>,
    hero_found: bool,
    camera_zoom_set: bool,
    /// How near the camera is to be, from a script (`Zoom`).
    zoom_to: Option<f32>,
    pub focus: Option<Focus>,
    pub camera_target: Option<FocusTarget>,
    /// The hero and somebody else walk and talk.
    pub together: Option<stroll::Together>,
    hero_move_target: Option<GridPos>,
    dialogue_open: bool,
    pub fade_alpha: f32,
    fade_target: f32,
    fade_rate: f32,
    pub card: Option<ShownCard>,
    pub busy: Option<(String, f32, f32)>,
    pub says: Vec<SayBubble>,
    pub choice: Option<ChoicePrompt>,
    /// Set by the choice UI; consumed by the tick.
    pub choice_pick: Option<usize>,
    npc_arrivals: Vec<String>,
    last_step_target: Option<GridPos>,
    /// Where the player clicked. A click on a prop or a person walks up to it
    /// and uses it; anywhere else it just walks.
    pub clicked: Option<Spot>,
    /// Where the pointer is on the map; none over buttons.
    pub pointer: Option<Spot>,
    /// What a click there would use.
    pub pointed: Option<Focus>,
    /// The player has found out that a click walks.
    walked: bool,
    /// What to do next, for the goal line and its arrow.
    pub goal: Option<FreeStep>,
    /// A tile the hero should walk to by the shortest way: a click or a
    /// `MoveHero` effect. Consumed by [`explore_hero_walk`].
    pub walk_to: Option<GridPos>,
    /// An interactable or NPC id to press F on once it is in the hero's reach,
    /// even while something nearer holds the focus (the commander's `explore
    /// interact`, "talk to Rex" by voice). Cleared when pressed.
    pub interact_request: Option<String>,
    /// Where the one of the request stood when the hero set out for it.
    request_at: Option<GridPos>,
    /// Where the last click sends the hero, and whether a second one on the
    /// same goal has made him run.
    walks_to: Option<GridPos>,
    hurries: bool,
    /// The player has found out that one can.
    hurried: bool,
}

impl ExploreState {
    /// The player may walk and press F.
    pub fn player_can_move(&self) -> bool {
        self.is_scene
            && self.choice.is_none()
            && self.card.is_none()
            && self.runtime.as_ref().is_some_and(|r| !r.is_busy() && !r.ended())
    }
}

/// Everything an explore scene spawned; despawned when the mission ends.
#[derive(Component)]
pub struct ExploreEntity;

pub struct ExplorePlugin;

impl Plugin for ExplorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExploreScenes>()
            .init_resource::<ExploreState>()
            .add_systems(Startup, load_explore_scenes)
            .add_systems(
                Update,
                (
                    explore_lifecycle,
                    explore_hero_setup,
                    // The pause menu freezes the scene: no walking, no script
                    // time, no wandering, no choices. Drawing keeps running.
                    explore_hero_walk.run_if(cc_sim::systems::game_is_playing),
                    stroll::walk_together.run_if(cc_sim::systems::game_is_playing),
                    explore_tick.run_if(cc_sim::systems::game_is_playing),
                    npc::npc_movement.run_if(cc_sim::systems::game_is_playing),
                    (npc::npc_transforms, npc::npc_steps.after(npc::npc_movement), npc::npc_looks),
                    (ui::door_leaves, hero_shown, stroll::hide_names),
                    ui::choice_input.run_if(cc_sim::systems::game_is_playing),
                    ui::press_prompt.run_if(cc_sim::systems::game_is_playing),
                    ui::dress_props,
                    ui::update_explore_ui,
                    ui::place_card_text,
                    ui::place_hud,
                )
                    .chain()
                    .after(crate::ui::dialogue::update_dialogue)
                    .before(crate::renderer::units::sync_unit_sprites),
            )
            .add_systems(
                PreUpdate,
                stroll::skip_walk
                    .run_if(cc_sim::systems::game_is_playing)
                    .after(crate::ui::command_line::take_keys)
                    .before(crate::ui::pause_menu::pause_menu_toggle),
            )
            .add_systems(
                Update,
                (
                    explore_camera_follow.after(crate::renderer::camera::camera_system),
                    ui::hide_rts_ui,
                ),
            );
    }
}

fn mission_key(campaign: &CampaignState) -> usize {
    if campaign.phase != CampaignPhase::InMission {
        return 0;
    }
    campaign
        .current_mission
        .as_ref()
        .map(|m| Arc::as_ptr(m) as usize)
        .unwrap_or(0)
}

/// Build or tear down the scene when the mission instance changes.
fn explore_lifecycle(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    scenes: Res<ExploreScenes>,
    mut state: ResMut<ExploreState>,
    spawned: Query<Entity, With<ExploreEntity>>,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut fog: Option<ResMut<crate::renderer::fog::FogOfWar>>,
    map: Res<cc_sim::resources::MapResource>,
    figures: Option<Res<crate::renderer::figures::Figures>>,
) {
    let key = mission_key(&campaign);
    if key == state.mission_key {
        return;
    }
    for e in spawned.iter() {
        commands.entity(e).despawn();
    }
    *state = ExploreState {
        mission_key: key,
        ..default()
    };
    if key == 0 {
        return;
    }
    let mission = campaign.current_mission.as_ref().expect("key != 0");
    let scene = scenes.get(&mission.id);
    if let Some(fog) = fog.as_mut() {
        fog.enabled = scene.is_none_or(|s| s.fog_of_war);
    }
    match scene {
        Some(scene) => {
            state.runtime = Some(ExploreRuntime::from_arc(Arc::clone(scene)));
            state.is_scene = true;
            state.looks = looks_of(scene).map(|path| asset_server.load(path)).collect();
            ui::spawn_scene(&mut commands, scene, &map.map, &asset_server, &mut meshes, &mut materials, figures.as_deref());
        }
        None => state.runtime = Some(ExploreRuntime::bare()),
    }
    ui::spawn_overlays(&mut commands);
}

/// The pictures of everybody who sits or sleeps somewhere in a scene.
fn looks_of(scene: &ExploreScene) -> impl Iterator<Item = String> {
    let mut found = std::collections::BTreeSet::new();
    for step in scene.cutscenes.iter().flat_map(|c| &c.steps) {
        step.visit(&mut |a| {
            if let TriggerAction::Place { npc, look: Some(look), .. } = a {
                let Some(npc) = scene.npcs.iter().find(|n| &n.id == npc) else { return };
                found.extend(npc.looks(look));
                let turned = ["left", "right"].map(|side| format!("{look}_{side}"));
                found.extend(turned.iter().filter(|look| npc::has_look(npc, look)).filter_map(|look| npc.looks(look)));
            }
        });
    }
    found.into_iter()
}

/// Find the hero, drop its selection ring.
fn explore_hero_setup(
    mut commands: Commands,
    mut state: ResMut<ExploreState>,
    heroes: Query<(Entity, &HeroIdentity, &Owner)>,
) {
    if !state.is_scene || state.hero_found {
        return;
    }
    let Some(hero_id) = state.runtime.as_ref().map(|r| r.scene().hero) else {
        return;
    };
    for (entity, identity, owner) in heroes.iter() {
        if identity.hero_id == hero_id && owner.player_id == LOCAL_PLAYER {
            commands.entity(entity).remove::<Selected>();
            state.hero = Some(entity);
            state.hero_found = true;
            return;
        }
    }
}

/// A script can take the hero away while a picture stands for him.
fn hero_shown(state: Res<ExploreState>, mut heroes: Query<&mut Visibility>, mut was: Local<bool>) {
    let hidden = state.runtime.as_ref().is_some_and(|r| !r.hero_shown());
    if (hidden || *was)
        && let Some(mut shown) = state.hero.and_then(|h| heroes.get_mut(h).ok())
    {
        *shown = if hidden { Visibility::Hidden } else { Visibility::Inherited };
    }
    *was = hidden;
}

/// Screen-relative WASD/arrow walking. Up on screen is grid (-1, -1).
pub fn screen_dir_to_grid(up: bool, down: bool, left: bool, right: bool) -> (i32, i32) {
    let mut gx: i32 = 0;
    let mut gy: i32 = 0;
    if up {
        gx -= 1;
        gy -= 1;
    }
    if down {
        gx += 1;
        gy += 1;
    }
    if left {
        gx -= 1;
        gy += 1;
    }
    if right {
        gx += 1;
        gy -= 1;
    }
    (gx.signum(), gy.signum())
}

/// Walk the hero: to a clicked or scripted tile, or along WASD.
///
/// The hero is steered with `MoveTarget` and `Path` directly, along straight
/// lines, never through the sim's per-tile path. The sim snaps a unit onto
/// each waypoint it reaches and drops the rest of that tick, so a per-tile
/// path costs part of a tick per tile: about 2.8 tiles/s on a grid diagonal
/// against 3.5 on a straight line.
fn explore_hero_walk(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<ExploreState>,
    dialogue: Res<DialogueState>,
    mut heroes: Query<(&Position, &mut MovementSpeed)>,
    map: Res<cc_sim::resources::MapResource>,
) {
    let Some(hero) = state.hero else {
        return;
    };
    let Ok((pos, mut pace)) = heroes.get_mut(hero) else {
        return;
    };
    // The sim moves units 10 times a second.
    let usual = state.runtime.as_ref().map_or(3.5, |r| r.scene().walk_speed) / 10.0;
    let hurries = state.hurries || state.player_can_move() && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let speed = Fixed::from_num(if hurries { usual * HURRY } else { usual });
    if pace.speed != speed {
        pace.speed = speed;
    }
    if let Some(to) = state.walk_to.take() {
        state.last_step_target = None;
        let (floor, walls) = state.ground.as_ref().map_or((&map.map, &map.map), |g| (&g.floor, &g.walls));
        // Where nobody gets to, as near to it as one can walk.
        let near = |map: &GameMap, most: i32| {
            let apart = |p: &GridPos| ((p.x - to.x).pow(2) + (p.y - to.y).pow(2), p.x, p.y);
            let near = cc_core::explore::reachable_tiles(map, nearest_tile(pos.world)).into_iter().min_by_key(apart)?;
            (apart(&near).0 <= most).then(|| walk_path(map, pos.world, near))?
        };
        let way = walk_path(floor, pos.world, to)
            .or_else(|| near(floor, 4))
            .or_else(|| walk_path(walls, pos.world, to))
            .or_else(|| near(walls, i32::MAX));
        if let Some(waypoints) = way {
            commands.entity(hero).insert((
                MoveTarget {
                    target: WorldPos::from_grid(waypoints[0]),
                },
                Path { waypoints },
            ));
        }
        return;
    }
    if !state.player_can_move() || dialogue.active {
        state.last_step_target = None;
        return;
    }
    let p = |k: KeyCode| keys.pressed(k);
    let dir = screen_dir_to_grid(
        p(KeyCode::KeyW) || p(KeyCode::ArrowUp),
        p(KeyCode::KeyS) || p(KeyCode::ArrowDown),
        p(KeyCode::KeyA) || p(KeyCode::ArrowLeft),
        p(KeyCode::KeyD) || p(KeyCode::ArrowRight),
    );
    let target = if dir == (0, 0) {
        // Released: stop on the nearest tile.
        if state.last_step_target.take().is_none() {
            return;
        }
        let nearest = nearest_tile(pos.world);
        if map.map.is_passable(nearest) { nearest } else { pos.world.to_grid() }
    } else {
        // Walking off by hand takes back a click on something.
        state.interact_request = None;
        state.hurries = false;
        state.walked = true;
        let walls = state.ground.as_ref().map_or(&map.map, |g| &g.walls);
        let Some(t) = wasd_target(walls, pos.world, dir) else {
            return;
        };
        if state.last_step_target == Some(t) {
            return;
        }
        state.last_step_target = Some(t);
        t
    };
    commands.entity(hero).insert((
        MoveTarget {
            target: WorldPos::from_grid(target),
        },
        Path {
            waypoints: VecDeque::from([target]),
        },
    ));
}

/// The tile the hero stands closest to.
fn nearest_tile(p: WorldPos) -> GridPos {
    let half = Fixed::from_num(0.5);
    WorldPos::new(p.x + half, p.y + half).to_grid()
}

/// Where WASD steers the hero: two tiles ahead along the line it can walk
/// straight, sliding along a wall when the straight way is blocked.
fn wasd_target(map: &GameMap, from: WorldPos, (dx, dy): (i32, i32)) -> Option<GridPos> {
    // The nearest tile, not the floored one: flooring moves the target early
    // on falling axes only, which bent diagonal walks into a zigzag.
    let here = nearest_tile(from);
    [(dx, dy), (dx, 0), (0, dy)]
        .into_iter()
        .filter(|d| *d != (0, 0))
        .find_map(|(x, y)| {
            [2, 1]
                .into_iter()
                .map(|n| GridPos::new(here.x + x * n, here.y + y * n))
                .find(|t| straight_way_clear(map, from, *t))
        })
}

/// The waypoints of the shortest walk from `from` to `to`: the sim's A*
/// path pulled taut into straight lines the hero can walk.
/// `None` when `to` cannot be reached.
fn walk_path(map: &GameMap, from: WorldPos, to: GridPos) -> Option<VecDeque<GridPos>> {
    let tiles = cc_sim::pathfinding::find_path_basic(map, nearest_tile(from), to)?;
    let mut waypoints = VecDeque::new();
    let mut at = from;
    let mut i = 0;
    while i < tiles.len() {
        // The farthest path tile in straight view; the next tile always is,
        // since A* only steps between neighbours.
        let next = (i + 1..tiles.len())
            .rev()
            .find(|&j| straight_way_clear(map, at, tiles[j]))
            .unwrap_or(i);
        waypoints.push_back(tiles[next]);
        at = WorldPos::from_grid(tiles[next]);
        i = next + 1;
    }
    Some(waypoints)
}

/// The straight line from `from` to `to` crosses only passable tiles and
/// steps between them the way the sim's pathing allows (no cliff without a
/// ramp). A tile is drawn centred on its grid point, so the line is walked
/// tile by tile over cells shifted half a tile. Through an exact corner it
/// steps diagonally, as A* does.
fn straight_way_clear(map: &GameMap, from: WorldPos, to: GridPos) -> bool {
    let (x0, y0) = (from.x.to_num::<f64>() + 0.5, from.y.to_num::<f64>() + 0.5);
    let (dx, dy) = (to.x as f64 + 0.5 - x0, to.y as f64 + 0.5 - y0);
    let mut cell = GridPos::new(x0.floor() as i32, y0.floor() as i32);
    if !map.is_passable(cell) {
        return false;
    }
    // Per axis: the step, the line parameter at the next boundary, and the
    // parameter between boundaries.
    let axis = |d: f64, start: f64, c: i32| -> (i32, f64, f64) {
        if d > 0.0 {
            (1, (c as f64 + 1.0 - start) / d, 1.0 / d)
        } else if d < 0.0 {
            (-1, (start - c as f64) / -d, -1.0 / d)
        } else {
            (0, f64::INFINITY, f64::INFINITY)
        }
    };
    let (sx, mut tx, ddx) = axis(dx, x0, cell.x);
    let (sy, mut ty, ddy) = axis(dy, y0, cell.y);
    let most = (to.x - cell.x).abs() + (to.y - cell.y).abs();
    for _ in 0..most {
        if cell == to {
            break;
        }
        let prev = cell;
        if (tx - ty).abs() < 1e-9 {
            cell = GridPos::new(cell.x + sx, cell.y + sy);
            tx += ddx;
            ty += ddy;
        } else if tx < ty {
            cell.x += sx;
            tx += ddx;
        } else {
            cell.y += sy;
            ty += ddy;
        }
        if !map.is_passable(cell) || !map.can_move_between(prev, cell) {
            return false;
        }
    }
    cell == to
}

/// Feed input and world facts to the runtime and collect its outputs.
fn explore_tick(
    time: Res<Time>,
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    mut state: ResMut<ExploreState>,
    mut campaign: ResMut<CampaignState>,
    mut dialogue: ResMut<DialogueState>,
    mut script_events: MessageReader<ScriptEffectEvent>,
    heroes: Query<(&Position, Has<cc_core::components::MoveTarget>)>,
    mut mutators: Option<ResMut<MutatorState>>,
    map: Res<cc_sim::resources::MapResource>,
    mut npc_q: Query<(&mut ExploreNpc, Option<&mut crate::renderer::figures::Passerby>)>,
    asset_server: Res<AssetServer>,
    pictures: Pictures,
    mut sounds: MessageWriter<PlaySound>,
) {
    let forwarded: Vec<Vec<TriggerAction>> = script_events.read().map(|e| e.effects.clone()).collect();
    let Some(mut runtime) = state.runtime.take() else {
        return;
    };
    let ground = state.ground.take();
    // A click passes a card that has been up for a moment.
    let onward = mouse.just_pressed(MouseButton::Left)
        || keys.any_just_pressed([KeyCode::Space, KeyCode::Enter]);
    if let Some(card) = state.card.as_mut().filter(|c| onward && c.total - c.left > 0.5) {
        card.left = card.left.min(0.4);
        runtime.hurry(0.4);
    }
    if onward {
        runtime.seen_enough();
    }
    let hero_info = state.hero.and_then(|h| heroes.get(h).ok());
    let hero_pos = hero_info.map(|(p, _)| p.world.to_grid());
    let npc_pos: HashMap<String, GridPos> = npc_q.iter().map(|(n, _)| (n.id.clone(), n.tile())).collect();
    {
        let store: &mut dyn ScriptStore = &mut *campaign;
        let mut ctx = Ctx {
            store,
            hero_pos,
            npc_pos: &npc_pos,
        };
        for effects in forwarded {
            runtime.run_script(effects, &mut ctx);
        }
        if state.dialogue_open && !dialogue.active {
            state.dialogue_open = false;
            runtime.dialogue_closed(&mut ctx);
        }
        let walk = state.together.as_ref().map(|w| &w.stroll);
        if let Some(walk) = walk {
            match dialogue.number() {
                Some(line) => runtime.walk_says(line, &mut ctx),
                None if walk.is_there() => runtime.walk_over(&mut ctx),
                None => {}
            }
            if !matches!(runtime.wait(), Some(cc_core::explore::Wait::Walk { .. })) {
                state.together = None;
                state.zoom_to = Some(runtime.scene().camera_zoom.unwrap_or(0.9));
                npc_q.iter_mut().for_each(|(mut npc, _)| npc.looks = None);
            }
        }
        if let Some(target) = state.hero_move_target
            && let Some((_, moving)) = hero_info
            && (hero_pos == Some(target) || !moving)
        {
            state.hero_move_target = None;
            runtime.hero_arrived(&mut ctx);
        }
        for npc in std::mem::take(&mut state.npc_arrivals) {
            runtime.npc_arrived(&npc, &mut ctx);
        }
        if let Some(pick) = state.choice_pick.take()
            && runtime.choose(pick, &mut ctx)
        {
            state.choice = None;
        }
        runtime.tick(time.delta_secs(), &mut ctx);

        let can_interact = state.is_scene
            && state.choice.is_none()
            && state.card.is_none()
            && !dialogue.active
            && !runtime.is_busy()
            && !runtime.ended();
        state.focus = match (can_interact, hero_pos) {
            (true, Some(h)) => runtime.focus(&*ctx.store, h, &npc_pos),
            _ => None,
        };
        let (floor, walls) = ground.as_ref().map_or((&map.map, &map.map), |g| (&g.floor, &g.walls));
        let beside = |hero: GridPos, at: GridPos| match stand_tile(floor, hero, at, 1) {
            tile if tile == at => stand_tile(walls, hero, at, 1),
            tile => tile,
        };
        // What a spot is meant for: whose picture is there, or who stands on
        // that tile. The free floor beside a thing is only floor.
        let on = |spot: Spot| {
            let place = |id: &str| {
                let thing = runtime.scene().interactables.iter().find(|i| i.id == id).map(|i| i.pos);
                thing.or_else(|| npc_pos.get(id).copied())
            };
            let shown = spot.at.and_then(|at| pictures.at(at));
            shown
                .and_then(|id| runtime.focus_on(id, &*ctx.store, place(id)?, &npc_pos))
                .or_else(|| runtime.focus(&*ctx.store, spot.tile, &npc_pos).filter(|f| f.pos == spot.tile))
        };
        state.pointed = state.pointer.take().filter(|_| can_interact).and_then(on);
        let clicked = state.clicked.take();
        let only_there = clicked.is_some_and(|spot| spot.at.is_none()) && runtime.no_hurry(&*ctx.store);
        let thing = clicked.filter(|_| !only_there).and_then(on);
        let refused = clicked.is_some_and(|spot| {
            let at = spot.at.and_then(|at| pictures.at(at)).map(String::from);
            at.is_some_and(|id| runtime.refuses(&id, &*ctx.store))
        });
        if let (Some(spot), Some(h)) = (clicked.filter(|_| !refused), hero_pos) {
            let to = match &thing {
                Some(thing) => beside(h, thing.pos),
                None if only_there => beside(h, spot.tile),
                None => spot.tile,
            };
            // Once more on the same goal: faster.
            let moving = hero_info.is_some_and(|(_, moving)| moving);
            state.hurries = moving
                && match (&thing, &state.interact_request) {
                    (Some(f), Some(id)) => f.id == *id,
                    (None, None) => state.walks_to.is_some_and(|t| (t.x - to.x).abs().max((t.y - to.y).abs()) <= 1),
                    _ => false,
                };
            state.hurried |= state.hurries;
            state.walks_to = Some(to);
            state.walked = true;
            state.walk_to = Some(to);
            state.request_at = thing.as_ref().map(|f| f.pos);
            state.interact_request = thing.map(|f| f.id);
        }
        // Whoever was clicked may have walked on meanwhile.
        if let (Some(id), Some(h), Some((_, false))) = (&state.interact_request, hero_pos, hero_info)
            && let (Some(at), Some(now)) = (state.request_at, npc_pos.get(id))
            && at != *now
            && state.walk_to.is_none()
        {
            let (to, now) = (beside(h, *now), *now);
            (state.walk_to, state.request_at) = (Some(to), Some(now));
        }
        // A requested interact (a click, a word, the commander) presses on its
        // own target once the hero is in reach, even while something nearer
        // holds the focus.
        let requested = match (&state.interact_request, can_interact, hero_pos) {
            (Some(id), true, Some(h)) => runtime.focus_on(id, &*ctx.store, h, &npc_pos),
            _ => None,
        };
        let pressed = keys.just_pressed(KeyCode::KeyF).then(|| state.focus.clone()).flatten();
        if let Some(focus) = requested.clone().or(pressed) {
            runtime.interact(&focus.id, &mut ctx);
            state.focus = None;
            if requested.is_some() {
                state.interact_request = None;
            }
        }
    }
    for err in runtime.take_errors() {
        warn!("explore script: {err}");
    }
    let outputs = runtime.take_outputs();
    let goal = runtime.goal(&*campaign).filter(|_| state.is_scene);
    let now = if state.is_scene { Ground::now(&runtime, &*campaign) } else { Vec::new() };
    let same = ground.filter(|g| g.made_for == now || !state.is_scene);
    state.ground = same.or_else(|| state.is_scene.then(|| Ground::new(&map.map, runtime.scene(), now)));
    state.runtime = Some(runtime);
    let free = state.player_can_move() && !dialogue.active;
    // It makes room for what a script shows, but not for a moment's work.
    let known = state.interact_request.as_ref().is_some_and(|id| {
        state.runtime.as_ref().is_some_and(|r| r.seen.get(id).is_some_and(|n| *n > 0))
    });
    let hint = match (state.walked, state.hurried) {
        (false, _) => FIRST_HINT,
        (_, false) if known => HURRY_HINT,
        _ => "",
    };
    state.goal = goal.filter(|_| free || state.busy.is_some()).map(|(text, at)| FreeStep {
        text,
        hint: hint.to_string(),
        mark: free.then(|| WorldPos::from_grid(at)),
    });

    let mut said_this_tick = Vec::new();
    for out in outputs {
        match out {
            ExploreOutput::Say { who, speaker, text } => {
                push_say(&mut state.says, &mut said_this_tick, who, speaker, text);
            }
            ExploreOutput::Dialogue(lines) => {
                // The dialogue box takes over from lines over heads.
                state.says.clear();
                dialogue.push_lines(&lines);
                state.dialogue_open = true;
            }
            ExploreOutput::MissionDialogue(indices) => {
                let lines: Vec<_> = campaign
                    .current_mission
                    .as_ref()
                    .map(|m| indices.iter().filter_map(|i| m.dialogue.get(*i).cloned()).collect())
                    .unwrap_or_default();
                let lines = state
                    .runtime
                    .as_ref()
                    .map(|r| r.resolve_portraits(&lines))
                    .unwrap_or(lines);
                state.says.clear();
                dialogue.push_lines(&lines);
                state.dialogue_open = true;
            }
            ExploreOutput::Choice { prompt, options, .. } => {
                state.choice = Some(ChoicePrompt {
                    prompt,
                    options,
                    selected: state.is_scene.then_some(0),
                });
            }
            ExploreOutput::Busy { seconds, label } => state.busy = Some((label, seconds, seconds)),
            ExploreOutput::WalkTogether { with, side, from, zoom, way } => {
                let mission = campaign.current_mission.as_ref();
                let lines: Vec<_> = way.iter().filter_map(|s| mission?.dialogue.get(s.says).cloned()).collect();
                let seconds = lines.iter().map(crate::ui::dialogue::time_of).collect();
                let lines = state.runtime.as_ref().map_or(lines.clone(), |r| r.resolve_portraits(&lines));
                state.says.clear();
                dialogue.push_lines(&lines);
                state.together = Some(stroll::Together::new(Stroll::new(from, side, way, seconds), with, zoom));
            }
            ExploreOutput::MoveNpc { npc, via, to } => {
                // Who walked beside the hero goes his own way from here.
                if let Some(walk) = state.together.as_mut() {
                    walk.part(&npc);
                }
                if let Some((mut n, _)) = npc_q.iter_mut().find(|(n, _)| n.id == npc) {
                    let (floor, walls) = state.ground.as_ref().map_or((&map.map, &map.map), |g| (&g.floor, &g.walls));
                    // A door that is shut for the hero is not for everybody.
                    n.walk_to(&via, to, &[floor, walls, &map.map]);
                }
            }
            ExploreOutput::Place { npc, at, look, right } => {
                if let Some((mut n, person)) = npc_q.iter_mut().find(|(n, _)| n.id == npc) {
                    n.place(at, look);
                    if let Some(mut person) = person {
                        person.facing = Facing { left: !right, back: false };
                    }
                }
            }
            ExploreOutput::Sound(name) => match Sound::named(&name) {
                Some(sound) => {
                    sounds.write(PlaySound::new(sound));
                }
                None => warn!("explore: no sound '{name}'"),
            },
            ExploreOutput::Zoom(part) => {
                let usual = state.runtime.as_ref().and_then(|r| r.scene().camera_zoom).unwrap_or(0.9);
                state.zoom_to = Some(usual * part);
            }
            ExploreOutput::MoveHero { to } => {
                state.hurries = false;
                if state.hero.is_some() {
                    state.walk_to = Some(to);
                    state.hero_move_target = Some(to);
                }
            }
            ExploreOutput::CameraFocus(target) => {
                state.camera_target = match target {
                    FocusTarget::Hero => None,
                    other => Some(other),
                };
            }
            ExploreOutput::Fade { to, seconds } => {
                state.fade_target = to.clamp(0.0, 1.0);
                state.fade_rate = if seconds > 0.0 {
                    (state.fade_target - state.fade_alpha).abs() / seconds
                } else {
                    f32::INFINITY
                };
            }
            ExploreOutput::Card { text, seconds, image, low } => {
                state.card = Some(ShownCard {
                    text,
                    image: image.map(|path| asset_server.load(path)),
                    low,
                    total: seconds,
                    left: seconds,
                });
            }
            ExploreOutput::EndMission { result, reason } => end_mission(&mut campaign, result, &reason),
            ExploreOutput::Sim(action) => match action {
                TriggerAction::SpawnWave(id) => {
                    campaign.spawned_waves.insert(id);
                }
                TriggerAction::CompleteObjective(id) => campaign.complete_objective(&id),
                TriggerAction::ToggleMutator {
                    mutator_index,
                    active,
                } => {
                    if let Some(m) = mutators.as_mut()
                        && mutator_index < m.active.len()
                    {
                        m.active[mutator_index] = active;
                    }
                }
                other => warn!("explore: {other:?} is not supported in scripts yet"),
            },
        }
    }

    // Timers for presentation.
    let dt = time.delta_secs();
    tick_says(&mut state.says, dt);
    if let Some((_, _, left)) = state.busy.as_mut() {
        *left -= dt;
    }
    if state.busy.as_ref().is_some_and(|b| b.2 <= 0.0) {
        state.busy = None;
    }
    if let Some(card) = state.card.as_mut() {
        card.left -= dt;
    }
    if state.card.as_ref().is_some_and(|c| c.left <= 0.0) {
        state.card = None;
    }
    if state.fade_alpha != state.fade_target {
        let step = state.fade_rate * dt;
        state.fade_alpha = if state.fade_alpha < state.fade_target {
            (state.fade_alpha + step).min(state.fade_target)
        } else {
            (state.fade_alpha - step).max(state.fade_target)
        };
    }
}

/// Centre the camera on the hero (or a scripted focus target), smoothly.
fn explore_camera_follow(
    time: Res<Time>,
    mut state: ResMut<ExploreState>,
    heroes: Query<&Position>,
    npcs: Query<&ExploreNpc>,
    map: Res<cc_sim::resources::MapResource>,
    window: Single<&Window>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Some(runtime) = state.runtime.as_ref() else {
        return;
    };
    if !state.is_scene || !runtime.scene().camera_follow {
        return;
    }
    let zoom = runtime.scene().camera_zoom.unwrap_or(0.9);
    let target_world: Option<Vec2> = match &state.camera_target {
        None => state
            .hero
            .and_then(|h| heroes.get(h).ok())
            .map(|p| iso_on(&map.map, p.world)),
        Some(FocusTarget::Pos(p)) => Some(iso_on(&map.map, WorldPos::from_grid(*p))),
        Some(FocusTarget::Npc(id)) => npcs.iter().find(|n| &n.id == id).map(|n| n.screen_pos(&map.map)),
        Some(FocusTarget::Interactable(id)) => runtime
            .scene()
            .interactables
            .iter()
            .find(|i| &i.id == id)
            .map(|i| iso_on(&map.map, WorldPos::from_grid(i.pos))),
        Some(FocusTarget::Hero) => None,
    };
    let walk = stroll::view(&mut state, &map);
    let (ref mut transform, ref mut projection) = *camera;
    if let (Some((at, close, first)), Projection::Orthographic(ortho)) = (walk, &mut **projection) {
        let to = close.unwrap_or(zoom);
        ortho.scale += (to - ortho.scale) * (time.delta_secs() * 2.5).min(1.0);
        if first {
            ortho.scale = to;
            transform.translation = at.extend(transform.translation.z);
            state.camera_zoom_set = true;
        }
    }
    let target_world = walk.map(|(at, ..)| at).or(target_world);
    if let (Some(to), Projection::Orthographic(ortho)) = (state.zoom_to, &mut **projection) {
        // On a narrow screen it does not come so near that the room is lost.
        let to = to.max((NEAREST / window.width()).min(zoom));
        ortho.scale += (to - ortho.scale) * (time.delta_secs() * 5.0).min(1.0);
        if (to - ortho.scale).abs() < 0.002 {
            ortho.scale = to;
            state.zoom_to = None;
        }
    }
    if !state.camera_zoom_set
        && let Projection::Orthographic(ortho) = &mut **projection
    {
        ortho.scale = zoom;
        state.camera_zoom_set = true;
        if let Some(t) = target_world {
            transform.translation.x = t.x;
            transform.translation.y = t.y;
        }
    }
    let Some(target) = target_world else {
        return;
    };
    let k = (time.delta_secs() * 6.0).min(1.0);
    transform.translation.x += (target.x - transform.translation.x) * k;
    transform.translation.y += (target.y - transform.translation.y) * k;
}

/// Bevy-space position of a world point (y up).
pub fn iso(world: WorldPos) -> Vec2 {
    let s = world_to_screen(world);
    Vec2::new(s.x, -s.y)
}

/// Bevy-space position of something standing at a world point: [`iso`] raised by the
/// elevation of the tile under it, as the tilemap and units draw raised ground.
pub fn iso_on(map: &GameMap, world: WorldPos) -> Vec2 {
    let lift = f32::from(map.elevation_at(nearest_tile(world))) * cc_core::terrain::ELEVATION_PIXEL_OFFSET;
    iso(world) + Vec2::Y * lift
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_directions_map_to_isometric_grid_steps() {
        assert_eq!(screen_dir_to_grid(true, false, false, false), (-1, -1));
        assert_eq!(screen_dir_to_grid(false, true, false, false), (1, 1));
        assert_eq!(screen_dir_to_grid(false, false, true, false), (-1, 1));
        assert_eq!(screen_dir_to_grid(false, false, false, true), (1, -1));
        // Up + right on screen is straight along -y on the grid.
        assert_eq!(screen_dir_to_grid(true, false, false, true), (0, -1));
        assert_eq!(screen_dir_to_grid(true, true, false, false), (0, 0));
    }

    /// A hero at (32, 32) on `map`, walking at 3.5 tiles/s, with the explore
    /// steering and the sim's command and movement steps. One update is one
    /// sim tick.
    fn walk_app(map: GameMap, key: Option<KeyCode>, walk_to: Option<GridPos>) -> (App, Entity) {
        use cc_core::components::Velocity;
        let mut app = App::new();
        app.insert_resource(cc_sim::resources::MapResource { map });
        app.init_resource::<DialogueState>();
        app.init_resource::<cc_sim::resources::CommandQueue>()
            .init_resource::<cc_sim::resources::SimClock>()
            .init_resource::<cc_sim::resources::ControlGroups>()
            .init_resource::<cc_sim::resources::PlayerResources>()
            .init_resource::<cc_sim::resources::VoiceOverride>();
        let mut keys = ButtonInput::<KeyCode>::default();
        if let Some(key) = key {
            keys.press(key);
        }
        app.insert_resource(keys);
        let hero = app
            .world_mut()
            .spawn((
                Position {
                    world: WorldPos::from_grid(GridPos::new(32, 32)),
                },
                Velocity {
                    dx: Fixed::ZERO,
                    dy: Fixed::ZERO,
                },
                MovementSpeed {
                    speed: Fixed::from_num(0.35),
                },
            ))
            .id();
        app.insert_resource(ExploreState {
            runtime: Some(ExploreRuntime::bare()),
            is_scene: true,
            hero: Some(hero),
            walk_to,
            ..default()
        });
        app.add_systems(
            Update,
            (
                explore_hero_walk,
                cc_sim::systems::command_system::process_commands,
                cc_sim::systems::movement_system::movement_system,
            )
                .chain(),
        );
        (app, hero)
    }

    fn hero_at(app: &App, hero: Entity) -> WorldPos {
        app.world().get::<Position>(hero).unwrap().world
    }

    fn distance(a: WorldPos, b: WorldPos) -> f32 {
        let (dx, dy) = ((a.x - b.x).to_num::<f32>(), (a.y - b.y).to_num::<f32>());
        (dx * dx + dy * dy).sqrt()
    }

    /// Tiles walked in `ticks` sim ticks on open ground.
    fn walked(key: Option<KeyCode>, walk_to: Option<GridPos>, ticks: usize) -> f32 {
        let (mut app, hero) = walk_app(GameMap::new(64, 64), key, walk_to);
        let start = hero_at(&app, hero);
        for _ in 0..ticks {
            app.update();
        }
        distance(hero_at(&app, hero), start)
    }

    fn assert_even_speed(d: &[f32], least: f32) {
        for v in d {
            assert!(*v > least, "walked too little: {d:?}");
        }
        let (lo, hi) = d.iter().fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(hi - lo < 0.5, "directions walk at different speeds: {d:?}");
    }

    #[test]
    fn every_walk_key_walks_at_the_same_speed() {
        let d: Vec<f32> = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD]
            .into_iter()
            .map(|k| walked(Some(k), None, 40))
            .collect();
        // 40 ticks at 0.35 a tick: about 14 tiles, minus the first tick's start.
        assert_even_speed(&d, 12.5);
    }

    #[test]
    fn a_click_walks_at_walk_speed_in_every_direction() {
        // Screen right, up, left and down are grid diagonals; screen
        // down-right and up-left are grid axes.
        let d: Vec<f32> = [(42, 22), (22, 22), (22, 42), (42, 42), (44, 32), (20, 32)]
            .into_iter()
            .map(|(x, y)| walked(None, Some(GridPos::new(x, y)), 25))
            .collect();
        // 25 ticks at 0.35 a tick: 8.75 tiles, short of every target.
        assert_even_speed(&d, 8.3);
    }

    #[test]
    fn a_click_walks_around_a_wall_and_arrives() {
        let mut map = GameMap::new(64, 64);
        // A wall across the way from (32, 32) to (32, 40), open past x = 36.
        for x in 26..=36 {
            map.get_mut(GridPos::new(x, 36)).unwrap().terrain = cc_core::terrain::TerrainType::Rock;
        }
        let target = GridPos::new(32, 40);
        let (mut app, hero) = walk_app(map.clone(), None, Some(target));
        for _ in 0..80 {
            app.update();
            let at = hero_at(&app, hero);
            assert!(map.is_passable(nearest_tile(at)), "hero over a wall at {at:?}");
        }
        assert_eq!(hero_at(&app, hero), WorldPos::from_grid(target));
    }

    /// Regression: the island in the lake has a top nobody can climb. A click on it, the one
    /// place to go there, did nothing at all.
    #[test]
    fn a_click_out_of_reach_leads_as_near_as_one_can_walk() {
        let mut map = GameMap::new(64, 64);
        for (x, y) in (35..=40).flat_map(|x| (30..=34).map(move |y| (x, y))) {
            map.get_mut(GridPos::new(x, y)).unwrap().elevation = 1;
        }
        let (mut app, hero) = walk_app(map, None, Some(GridPos::new(36, 32)));
        for _ in 0..80 {
            app.update();
        }
        assert_eq!(nearest_tile(hero_at(&app, hero)), GridPos::new(34, 32));
    }

    /// Regression: Rex walked out through Kell's desk, and Kell through everybody's.
    #[test]
    fn people_walk_around_the_furniture() {
        let scene: ExploreScene = ron::from_str(
            r#"(hero: KellFisher, decor: [
                (pos: (x: 36, y: 32), sprite: Some("sprites/dream/desk_pc.png")),
                (pos: (x: 38, y: 32), sprite: Some("sprites/dream/doorframe_u.png")),
            ])"#,
        )
        .unwrap();
        let map = GameMap::new(64, 64);
        let (mut app, hero) = walk_app(map.clone(), None, Some(GridPos::new(40, 32)));
        app.world_mut().resource_mut::<ExploreState>().ground = Some(Ground::new(&map, &scene, vec![true; 2]));
        for _ in 0..60 {
            app.update();
            assert_ne!(nearest_tile(hero_at(&app, hero)), GridPos::new(36, 32), "over the desk");
        }
        assert_eq!(nearest_tile(hero_at(&app, hero)), GridPos::new(40, 32));
    }

    #[test]
    fn walking_never_climbs_a_cliff_without_a_ramp() {
        // Raised ground from y = 35 down, with no ramp: S walks into it.
        let mut map = GameMap::new(64, 64);
        for y in 35..64 {
            for x in 0..64 {
                map.get_mut(GridPos::new(x, y)).unwrap().elevation = 1;
            }
        }
        for (key, walk_to) in [(Some(KeyCode::KeyS), None), (None, Some(GridPos::new(36, 40)))] {
            let (mut app, hero) = walk_app(map.clone(), key, walk_to);
            for _ in 0..40 {
                app.update();
                let at = nearest_tile(hero_at(&app, hero));
                assert_eq!(map.elevation_at(at), 0, "climbed the cliff to {at:?}");
            }
        }
    }

    /// Props, decor and NPCs on raised ground stand on it, lifted as the tile is, instead of
    /// sinking into the terrace (the You Are a Cat park climbs two levels).
    #[test]
    fn things_on_raised_ground_are_drawn_on_it() {
        let mut map = GameMap::new(8, 8);
        map.get_mut(GridPos::new(3, 3)).unwrap().elevation = 2;
        let up = WorldPos::from_grid(GridPos::new(3, 3));
        let flat = WorldPos::from_grid(GridPos::new(2, 2));
        let lift = cc_core::terrain::ELEVATION_PIXEL_OFFSET;
        assert_eq!(iso_on(&map, up), iso(up) + Vec2::Y * 2.0 * lift);
        assert_eq!(iso_on(&map, flat), iso(flat));
    }

    #[test]
    fn two_lines_from_one_speaker_in_a_tick_are_both_shown_in_order() {
        let mut says = Vec::new();
        let mut tick = Vec::new();
        push_say(&mut says, &mut tick, None, "Kell".into(), "The folding table.".into());
        push_say(&mut says, &mut tick, None, "Kell".into(), "The ferries are boarding.".into());
        push_say(&mut says, &mut tick, Some("rex".into()), "Rex".into(), "Morning.".into());
        let shown = |says: &Vec<SayBubble>| -> Vec<String> {
            says.iter().filter(|b| b.shown()).map(|b| b.text.clone()).collect()
        };
        assert_eq!(shown(&says), ["The folding table.", "Morning."]);
        let mut seen = vec![shown(&says)];
        for _ in 0..200 {
            tick_says(&mut says, 0.1);
            seen.push(shown(&says));
        }
        assert!(seen.iter().any(|s| s.iter().any(|t| t == "The ferries are boarding.")));
        assert!(seen.iter().all(|s| s.len() <= 2), "one line per speaker at a time: {seen:?}");
        assert!(says.is_empty());

        // A line from a later tick replaces the speaker's current line.
        let mut tick = Vec::new();
        push_say(&mut says, &mut tick, None, "Kell".into(), "My unit.".into());
        let mut tick = Vec::new();
        push_say(&mut says, &mut tick, None, "Kell".into(), "Again.".into());
        assert_eq!(shown(&says), ["Again."]);
    }

    #[test]
    fn every_scene_file_parses() {
        let mut scenes = ExploreScenes::default();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign/scenes");
        let count = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        let mut app = App::new();
        app.insert_resource(std::mem::take(&mut scenes));
        app.add_systems(Update, load_explore_scenes);
        app.update();
        assert_eq!(app.world().resource::<ExploreScenes>().0.len(), count);
    }
}
