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
mod ui;

use std::collections::HashMap;
use std::sync::Arc;

use bevy::prelude::*;

use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{HeroIdentity, MovementSpeed, Owner, Position, Selected};
use cc_core::coords::{GridPos, WorldPos, world_to_screen};
use cc_core::explore::{
    Ctx, ExploreOutput, ExploreRuntime, ExploreScene, Focus, ScriptStore,
};
use cc_core::math::Fixed;
use cc_core::mission::{FocusTarget, TriggerAction};
use cc_sim::campaign::mutator_state::MutatorState;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::{ScriptEffectEvent, end_mission};
use cc_sim::resources::CommandQueue;

use crate::LOCAL_PLAYER;
use crate::ui::dialogue::DialogueState;

pub use npc::ExploreNpc;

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
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign/scenes");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "ron") {
            continue;
        }
        let id = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| ron::from_str::<ExploreScene>(&s).map_err(|e| e.to_string()))
        {
            Ok(scene) => {
                scenes.0.insert(id, Arc::new(scene));
            }
            Err(e) => error!("explore scene {}: {e}", path.display()),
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
    pub left: f32,
}

/// An open choice prompt.
#[derive(Debug, Clone)]
pub struct ChoicePrompt {
    pub prompt: String,
    pub options: Vec<String>,
    pub selected: usize,
}

/// Client-side explore state.
#[derive(Resource, Default)]
pub struct ExploreState {
    pub runtime: Option<ExploreRuntime>,
    /// Identity of the loaded mission instance (its `Arc` address); 0 = none.
    mission_key: usize,
    /// A real scene, not the bare RTS runner.
    pub is_scene: bool,
    pub hero: Option<Entity>,
    hero_speed_set: bool,
    camera_zoom_set: bool,
    pub focus: Option<Focus>,
    pub camera_target: Option<FocusTarget>,
    hero_move_target: Option<GridPos>,
    dialogue_open: bool,
    pub fade_alpha: f32,
    fade_target: f32,
    fade_rate: f32,
    pub card: Option<(String, f32, f32)>,
    pub busy: Option<(String, f32, f32)>,
    pub says: Vec<SayBubble>,
    pub choice: Option<ChoicePrompt>,
    /// Set by the choice UI; consumed by the tick.
    pub choice_pick: Option<usize>,
    npc_arrivals: Vec<String>,
    last_step_target: Option<GridPos>,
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
                    explore_hero_keys,
                    explore_tick,
                    npc::npc_movement,
                    npc::npc_transforms,
                    ui::choice_input,
                    ui::update_explore_ui,
                )
                    .chain()
                    .after(crate::ui::dialogue::update_dialogue),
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
            ui::spawn_scene(&mut commands, scene, &asset_server, &mut meshes, &mut materials);
        }
        None => state.runtime = Some(ExploreRuntime::bare()),
    }
    ui::spawn_overlays(&mut commands);
}

/// Find the hero, set its walk speed, drop its selection ring.
fn explore_hero_setup(
    mut commands: Commands,
    mut state: ResMut<ExploreState>,
    mut heroes: Query<(Entity, &HeroIdentity, &Owner, &mut MovementSpeed)>,
) {
    if !state.is_scene || state.hero_speed_set {
        return;
    }
    let Some(hero_id) = state.runtime.as_ref().map(|r| r.scene().hero) else {
        return;
    };
    let speed = state.runtime.as_ref().map(|r| r.scene().walk_speed).unwrap_or(3.5);
    for (entity, identity, owner, mut movement) in heroes.iter_mut() {
        if identity.hero_id == hero_id && owner.player_id == LOCAL_PLAYER {
            // The sim moves units 10 times a second.
            movement.speed = Fixed::from_num(speed / 10.0);
            commands.entity(entity).remove::<Selected>();
            state.hero = Some(entity);
            state.hero_speed_set = true;
            return;
        }
    }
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

fn explore_hero_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<ExploreState>,
    dialogue: Res<DialogueState>,
    heroes: Query<&Position>,
    map: Res<cc_sim::resources::MapResource>,
    mut queue: ResMut<CommandQueue>,
) {
    if !state.player_can_move() || dialogue.active {
        state.last_step_target = None;
        return;
    }
    let Some(hero) = state.hero else {
        return;
    };
    let Ok(pos) = heroes.get(hero) else {
        return;
    };
    let p = |k: KeyCode| keys.pressed(k);
    let (dx, dy) = screen_dir_to_grid(
        p(KeyCode::KeyW) || p(KeyCode::ArrowUp),
        p(KeyCode::KeyS) || p(KeyCode::ArrowDown),
        p(KeyCode::KeyA) || p(KeyCode::ArrowLeft),
        p(KeyCode::KeyD) || p(KeyCode::ArrowRight),
    );
    let here = pos.world.to_grid();
    if (dx, dy) == (0, 0) {
        if let Some(_) = state.last_step_target.take() {
            queue.push(GameCommand::Move {
                unit_ids: vec![EntityId::from_entity(hero)],
                target: here,
            });
        }
        return;
    }
    // Aim two tiles ahead; slide along walls when the straight step is blocked.
    let candidates = [(dx, dy), (dx, 0), (0, dy)];
    let target = candidates
        .iter()
        .filter(|(x, y)| (*x, *y) != (0, 0))
        .find_map(|(x, y)| {
            [2, 1].into_iter().find_map(|n| {
                let t = GridPos::new(here.x + x * n, here.y + y * n);
                let step = GridPos::new(here.x + x, here.y + y);
                (map.map.is_passable(step) && map.map.is_passable(t)).then_some(t)
            })
        });
    if let Some(target) = target
        && state.last_step_target != Some(target)
    {
        state.last_step_target = Some(target);
        queue.push(GameCommand::Move {
            unit_ids: vec![EntityId::from_entity(hero)],
            target,
        });
    }
}

/// Feed input and world facts to the runtime and collect its outputs.
fn explore_tick(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<ExploreState>,
    mut campaign: ResMut<CampaignState>,
    mut dialogue: ResMut<DialogueState>,
    mut script_events: MessageReader<ScriptEffectEvent>,
    heroes: Query<(&Position, Has<cc_core::components::MoveTarget>)>,
    mut queue: ResMut<CommandQueue>,
    mut mutators: Option<ResMut<MutatorState>>,
    map: Res<cc_sim::resources::MapResource>,
    mut npc_q: Query<&mut ExploreNpc>,
) {
    let forwarded: Vec<Vec<TriggerAction>> = script_events.read().map(|e| e.effects.clone()).collect();
    let Some(mut runtime) = state.runtime.take() else {
        return;
    };
    let hero_info = state.hero.and_then(|h| heroes.get(h).ok());
    let hero_pos = hero_info.map(|(p, _)| p.world.to_grid());
    let npc_pos: HashMap<String, GridPos> = npc_q.iter().map(|n| (n.id.clone(), n.tile())).collect();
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
        if keys.just_pressed(KeyCode::KeyF)
            && let Some(focus) = state.focus.clone()
        {
            runtime.interact(&focus.id, &mut ctx);
            state.focus = None;
        }
    }
    for err in runtime.take_errors() {
        warn!("explore script: {err}");
    }
    let outputs = runtime.take_outputs();
    state.runtime = Some(runtime);

    for out in outputs {
        match out {
            ExploreOutput::Say { who, speaker, text } => {
                state.says.retain(|b| b.who != who);
                let left = (2.0 + text.chars().count() as f32 * 0.06).clamp(3.0, 8.0);
                state.says.push(SayBubble {
                    who,
                    speaker,
                    text,
                    left,
                });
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
                    selected: 0,
                });
            }
            ExploreOutput::Busy { seconds, label } => state.busy = Some((label, seconds, seconds)),
            ExploreOutput::MoveNpc { npc, to } => {
                if let Some(mut n) = npc_q.iter_mut().find(|n| n.id == npc) {
                    n.walk_to(to, &map.map);
                }
            }
            ExploreOutput::MoveHero { to } => {
                if let Some(hero) = state.hero {
                    queue.push(GameCommand::Move {
                        unit_ids: vec![EntityId::from_entity(hero)],
                        target: to,
                    });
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
            ExploreOutput::Card { text, seconds } => state.card = Some((text, seconds, seconds)),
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
    for b in state.says.iter_mut() {
        b.left -= dt;
    }
    state.says.retain(|b| b.left > 0.0);
    if let Some((_, _, left)) = state.busy.as_mut() {
        *left -= dt;
    }
    if state.busy.as_ref().is_some_and(|b| b.2 <= 0.0) {
        state.busy = None;
    }
    if let Some((_, _, left)) = state.card.as_mut() {
        *left -= dt;
    }
    if state.card.as_ref().is_some_and(|c| c.2 <= 0.0) {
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
            .map(|p| iso(p.world)),
        Some(FocusTarget::Pos(p)) => Some(iso(WorldPos::from_grid(*p))),
        Some(FocusTarget::Npc(id)) => npcs.iter().find(|n| &n.id == id).map(|n| n.screen_pos()),
        Some(FocusTarget::Interactable(id)) => runtime
            .scene()
            .interactables
            .iter()
            .find(|i| &i.id == id)
            .map(|i| iso(WorldPos::from_grid(i.pos))),
        Some(FocusTarget::Hero) => None,
    };
    let (ref mut transform, ref mut projection) = *camera;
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
