//! The one way a mission or a skirmish starts, restarts or ends.
//!
//! Every caller (world map, debrief, dream auto-advance, pause menu, title
//! screen, `--mission`, `--demo`) writes a [`MissionRequest`] into
//! [`PendingMissionRequest`]. [`process_mission_requests`] runs at the start of
//! the next frame and calls [`start_mission`] / [`start_skirmish`], which tear
//! the old world down completely and build the new one from its definition.

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use cc_core::components::{Owner, Position, Selected, UnitType};
use cc_core::coords::{GridPos, WorldPos, world_to_screen};
use cc_core::map::GameMap;
use cc_core::map_format::MapDefinition;
use cc_core::map_gen::{self, MapGenParams};
use cc_core::mission::{MissionCategory, MissionDefinition, MissionMap};
use cc_sim::ai::MultiAiState;
use cc_sim::ai::fsm::AiState;
use cc_sim::campaign::mutator_state::{ControlRestrictions, FogState, MutatorState};
use cc_sim::campaign::mutator_systems::mutator_init;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::wave_spawner::{MissionStarted, WaveTracker, mission_setup_system};
use cc_sim::resources::{
    CombatStats, CommandQueue, ControlGroups, GameState, MapResource, PlayerResourceState,
    PlayerResources, SimClock, SimRng, SpawnPositions, VoiceOverride,
};

use crate::content;
use crate::cutscene::CutsceneCamera;
use crate::dream::DreamEntity;
use crate::dream_strait::StraitInput;
use crate::input::InputMode;
use crate::renderer::ground::{self, MapVisual};
use crate::renderer::{fog, minimap, projectiles, rally_flag, vfx, voice_ping};
use crate::ui::act_title_card::ActTitleTimer;
use crate::ui::briefing::{BriefingTypewriter, skips_briefing};
use crate::ui::debrief::DebriefState;
use crate::ui::dialogue::{DialogueState, HeardLines};

/// Camera zoom used when a mission starts (no cutscene override).
const MISSION_CAMERA_ZOOM: f32 = 1.0;

/// Where the definition of a mission to start comes from.
#[derive(Debug, Clone)]
pub enum MissionSource {
    /// `assets/campaign/<id>.ron`.
    Id(String),
    /// A definition built in code (demos).
    Definition(Box<MissionDefinition>),
}

/// Which screen a started mission opens on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissionEntry {
    /// Act title card (new act, story missions) then briefing. A mission
    /// whose `DreamSequence` says `skip_briefing` goes straight in.
    Briefing,
    /// Straight into play (harness, `--mission <id> --no-briefing`).
    InMission,
}

/// A request to change what the game is playing.
#[derive(Debug, Clone)]
pub enum MissionRequest {
    Start {
        source: MissionSource,
        entry: MissionEntry,
    },
    /// Start the current mission again: straight into play, and without the
    /// lines the player has heard.
    Restart,
    /// The seed-42 two-player skirmish against the built-in AI.
    Skirmish,
    /// Leave the mission for the campaign world map.
    QuitToWorldMap,
    /// Leave everything for the title screen.
    QuitToTitle,
}

impl MissionRequest {
    pub fn start_id(id: impl Into<String>) -> Self {
        Self::Start {
            source: MissionSource::Id(id.into()),
            entry: MissionEntry::Briefing,
        }
    }
}

/// The request to apply at the start of the next frame (last one wins).
#[derive(Resource, Default)]
pub struct PendingMissionRequest(pub Option<MissionRequest>);

impl PendingMissionRequest {
    pub fn set(&mut self, request: MissionRequest) {
        self.0 = Some(request);
    }
}

pub struct MissionLoaderPlugin;

impl Plugin for MissionLoaderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingMissionRequest>()
            .add_systems(PreUpdate, process_mission_requests);
    }
}

// ---------------------------------------------------------------------------
// Mission files
// ---------------------------------------------------------------------------

/// Read, parse and validate `assets/campaign/<id>.ron`.
pub fn load_mission_definition(id: &str) -> Result<MissionDefinition, String> {
    let text = content::read(&format!("campaign/{id}.ron"))?;
    let mut mission: MissionDefinition =
        ron::from_str(&text).map_err(|e| format!("failed to parse {id}.ron: {e}"))?;
    for line in mission.dialogue.iter_mut().filter(|l| l.portrait.is_empty()) {
        line.portrait = crate::ui::portraits::key_of_speaker(&line.speaker).unwrap_or_default();
    }
    if mission.id != id {
        return Err(format!("{id}.ron declares id '{}'", mission.id));
    }
    mission
        .validate()
        .map_err(|errors| format!("{id}.ron is invalid: {errors:?}"))?;
    Ok(mission)
}

/// The missions a player can reach: every id except the `demo_` and `test_`
/// fixtures.
pub fn campaign_mission_ids() -> Vec<String> {
    all_mission_ids()
        .into_iter()
        .filter(|id| !id.starts_with("demo_") && !id.starts_with("test_"))
        .collect()
}

/// Every mission file in the campaign directory (demos included), sorted by id.
pub fn all_mission_ids() -> Vec<String> {
    content::ron_names("campaign")
}

// ---------------------------------------------------------------------------
// Request processing
// ---------------------------------------------------------------------------

/// Exclusive system: apply the pending request, if any.
pub fn process_mission_requests(world: &mut World) {
    let Some(request) = world
        .get_resource_mut::<PendingMissionRequest>()
        .and_then(|mut pending| pending.0.take())
    else {
        return;
    };

    match request {
        MissionRequest::Start { source, entry } => {
            let mission = match source {
                MissionSource::Definition(def) => Ok(*def),
                MissionSource::Id(id) => load_mission_definition(&id),
            };
            match mission {
                Ok(mission) => {
                    reset_if_present::<HeardLines>(world);
                    start_mission(world, mission, entry);
                }
                Err(e) => {
                    warn!("Cannot start mission: {e}");
                    world.resource_mut::<CampaignState>().phase = CampaignPhase::WorldMap;
                }
            }
        }
        MissionRequest::Restart => {
            let current = world
                .resource::<CampaignState>()
                .current_mission
                .as_ref()
                .map(|m| (**m).clone());
            match current {
                Some(mission) => {
                    if let Some(mut heard) = world.get_resource_mut::<HeardLines>() {
                        heard.skip = true;
                    }
                    start_mission(world, mission, MissionEntry::InMission);
                }
                None => start_skirmish(world),
            }
        }
        MissionRequest::Skirmish => start_skirmish(world),
        MissionRequest::QuitToWorldMap => {
            teardown_world(world);
            reset_session_resources(world, None);
            world.resource_mut::<CampaignState>().phase = CampaignPhase::WorldMap;
        }
        MissionRequest::QuitToTitle => {
            teardown_world(world);
            reset_session_resources(world, None);
            clear_demo_extras(world);
            let mut campaign = world.resource_mut::<CampaignState>();
            campaign.current_mission = None;
            campaign.objective_status.clear();
            campaign.phase = CampaignPhase::MainMenu;
        }
    }
}

// ---------------------------------------------------------------------------
// Starting
// ---------------------------------------------------------------------------

/// Tear down whatever is running and start `mission` on its own map.
pub fn start_mission(world: &mut World, mission: MissionDefinition, entry: MissionEntry) {
    info!("Starting mission '{}'", mission.id);
    let previous_act = world
        .resource::<CampaignState>()
        .current_mission
        .as_ref()
        .map(|m| m.act);

    teardown_world(world);
    let (map, generated) = build_mission_map(&mission.map);
    world.resource_mut::<MapResource>().map = map;
    reset_session_resources(world, mission.skirmish_ai_player);
    world.insert_resource(mission_player_resources(&mission));

    let camera_focus = camera_focus_for(&mission);
    let story_act_change =
        mission.category == MissionCategory::Story && previous_act != Some(mission.act);
    let act = mission.act;

    // Per-mission campaign state (objectives, triggers, flags, generation).
    world.resource_mut::<CampaignState>().load_mission(mission);

    // Mutators (hazards, control restrictions, fog rules).
    {
        let campaign = world.resource::<CampaignState>();
        let mission = campaign.current_mission.clone().expect("just loaded");
        let mut restrictions = ControlRestrictions::default();
        let mut mutator_state = MutatorState::default();
        let mut fog_state = FogState::default();
        mutator_init(
            campaign,
            &mission,
            &mut restrictions,
            &mut mutator_state,
            &mut fog_state,
        );
        world.insert_resource(restrictions);
        world.insert_resource(mutator_state);
        world.insert_resource(fog_state);
    }

    // Heroes, units, buildings and Immediate waves, with their owners.
    if let Err(e) = world.run_system_once(mission_setup_system) {
        warn!("Mission setup failed: {e}");
    }
    if let Err(e) = world.run_system_once(select_everybody) {
        warn!("Nobody is selected: {e}");
    }
    // A generated map brings its resource deposits (no bases: the mission
    // places its own).
    if let Some(def) = generated
        && let Err(e) =
            world.run_system_once_with(crate::setup::spawn_deposits, def)
    {
        warn!("Resource deposits failed: {e}");
    }

    rebuild_world_visuals(world);
    point_camera(world, camera_focus);

    let campaign = world.resource::<CampaignState>();
    let at_once = campaign.current_mission.as_ref().is_some_and(|m| skips_briefing(m, campaign));
    let mut campaign = world.resource_mut::<CampaignState>();
    campaign.phase = match entry {
        MissionEntry::InMission => CampaignPhase::InMission,
        MissionEntry::Briefing if at_once => CampaignPhase::InMission,
        MissionEntry::Briefing if story_act_change => {
            campaign.entering_act = Some(act);
            CampaignPhase::ActTitleCard
        }
        MissionEntry::Briefing => CampaignPhase::Briefing,
    };
}

/// The player's units start selected, so that the first click already moves
/// somebody.
fn select_everybody(
    mut commands: Commands,
    units: Query<(Entity, &Owner), With<UnitType>>,
) {
    for (unit, owner) in units.iter() {
        if owner.player_id == crate::LOCAL_PLAYER {
            commands.entity(unit).insert(Selected);
        }
    }
}

/// The map lays ponds so close to a base that its house hides them: move those
/// out to where they are seen.
fn clear_the_houses(def: &mut MapDefinition, map: &GameMap) {
    const APART: i32 = 3;
    for i in 0..def.resources.len() {
        let (x, y) = def.resources[i].pos;
        let near = def.spawn_points.iter().map(|sp| sp.pos).find(|(bx, by)| {
            (x - bx).abs().max((y - by).abs()) < APART
        });
        let Some((bx, by)) = near else {
            continue;
        };
        // The same side of the house, and where the camera sees it: in front.
        let (dx, dy) = ((x - bx).signum(), (y - by).signum());
        let ring = (-APART..=APART).flat_map(|a| (-APART..=APART).map(move |b| (a, b)));
        let free = ring
            .filter(|(a, b)| a.abs().max(b.abs()) == APART)
            .filter(|(a, b)| {
                let at = (bx + a, by + b);
                map.is_passable(GridPos::new(at.0, at.1)) && def.resources.iter().all(|r| r.pos != at)
            })
            .max_by_key(|(a, b)| 2 * (a * dx + b * dy) + a + b);
        if let Some((a, b)) = free {
            def.resources[i].pos = (bx + a, by + b);
        }
    }
}

/// Tear down whatever is running and start the classic skirmish: the seed-42
/// large map, a base per player, and the built-in AI as the picked enemy.
pub fn start_skirmish(world: &mut World) {
    info!("Starting skirmish");
    teardown_world(world);
    let mut def = map_gen::generate_map(&MapGenParams {
        map_size: cc_core::map_gen::MapSize::Large,
        num_players: 2,
        seed: 42,
        ..Default::default()
    });
    world.resource_mut::<MapResource>().map = def.to_game_map();
    reset_session_resources(world, Some(1));
    world.insert_resource(PlayerResources::default());
    world.insert_resource(ControlRestrictions::default());
    world.insert_resource(MutatorState::default());
    world.insert_resource(FogState::default());
    {
        let mut campaign = world.resource_mut::<CampaignState>();
        campaign.current_mission = None;
        campaign.objective_status.clear();
        campaign.last_mission_result = None;
        campaign.phase = CampaignPhase::Inactive;
    }
    let home = def
        .spawn_points
        .iter()
        .find(|sp| sp.player == crate::LOCAL_PLAYER)
        .map(|sp| GridPos::new(sp.pos.0, sp.pos.1));
    let spawn_points = def.spawn_points.clone();
    clear_the_houses(&mut def, &world.resource::<MapResource>().map);
    if let Err(e) = world.run_system_once_with(crate::setup::spawn_deposits, def) {
        warn!("Resource deposits failed: {e}");
    }
    if let Err(e) = world.run_system_once_with(crate::skirmish::spawn_bases, spawn_points) {
        warn!("Skirmish setup failed: {e}");
    }
    rebuild_world_visuals(world);
    let map = &world.resource::<MapResource>().map;
    let focus = home.unwrap_or(GridPos::new(map.width as i32 / 2, map.height as i32 / 2));
    point_camera(
        world,
        CameraFocus {
            grid: focus,
            zoom: MISSION_CAMERA_ZOOM,
        },
    );
}

/// Build the terrain for a mission map. A generated map also returns its
/// definition (resource deposits, spawn points).
pub fn build_mission_map(
    map: &MissionMap,
) -> (GameMap, Option<MapDefinition>) {
    match map {
        MissionMap::Inline {
            width,
            height,
            tiles,
            elevation,
        } => (
            crate::setup::game_map_from_inline(*width, *height, tiles, elevation),
            None,
        ),
        MissionMap::Generated {
            seed,
            width,
            height,
        } => {
            let def = map_gen::generate_map(&MapGenParams {
                width: *width,
                height: *height,
                num_players: 2,
                seed: *seed,
                ..Default::default()
            });
            (def.to_game_map(), Some(def))
        }
    }
}

/// Starting resources for every player the mission mentions (at least two).
fn mission_player_resources(mission: &MissionDefinition) -> PlayerResources {
    let setup = &mission.player_setup;
    let max_player = setup
        .heroes
        .iter()
        .map(|h| h.player_id)
        .chain(setup.units.iter().map(|u| u.player_id))
        .chain(setup.buildings.iter().map(|b| b.player_id))
        .chain(
            mission
                .enemy_waves
                .iter()
                .flat_map(|w| w.units.iter().map(|u| u.player_id)),
        )
        .max()
        .unwrap_or(0);
    let count = (max_player as usize + 1).max(2);
    PlayerResources {
        players: (0..count)
            .map(|_| PlayerResourceState {
                food: setup.starting_food,
                gpu_cores: setup.starting_gpu,
                nfts: setup.starting_nfts,
                supply: 0,
                supply_cap: 0,
                ..Default::default()
            })
            .collect(),
    }
}

// ---------------------------------------------------------------------------
// Teardown and reset
// ---------------------------------------------------------------------------

/// Despawn everything that belongs to the running mission or skirmish: sim
/// entities (anything with a `Position`), the ground, trees, fog, the minimap,
/// dream and strait scenery, projectiles and effects. UI, cameras and windows
/// stay.
pub fn teardown_world(world: &mut World) {
    let mut doomed: Vec<Entity> = Vec::new();
    let mut query = world.query_filtered::<Entity, (
        Without<ChildOf>,
        Or<(
            With<Position>,
            With<MapVisual>,
            With<minimap::MinimapNode>,
            With<DreamEntity>,
            With<vfx::Particle>,
            With<rally_flag::RallyFlag>,
            With<voice_ping::VoicePing>,
            With<projectiles::ProjectileSprite>,
        )>,
    )>();
    doomed.extend(query.iter(world));
    // Children carrying a marker whose parent is not doomed (rare) go too.
    let mut child_query = world.query_filtered::<(Entity, &ChildOf), Or<(
        With<Position>,
        With<DreamEntity>,
    )>>();
    let children: Vec<(Entity, Entity)> = child_query
        .iter(world)
        .map(|(e, parent)| (e, parent.parent()))
        .collect();
    for (child, parent) in children {
        if !doomed.contains(&parent) {
            doomed.push(child);
        }
    }
    for entity in doomed {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
}

/// Reset every per-session resource to its fresh state. `ai_player` is the
/// player the built-in AI drives, if any.
fn reset_session_resources(world: &mut World, ai_player: Option<u8>) {
    world.insert_resource(SimClock::default());
    world.insert_resource(GameState::Playing);
    world.insert_resource(CommandQueue::default());
    world.insert_resource(ControlGroups::default());
    world.insert_resource(SpawnPositions::default());
    world.insert_resource(VoiceOverride::default());
    world.insert_resource(SimRng::default());
    world.insert_resource(CombatStats::default());
    world.insert_resource(WaveTracker::default());
    world.insert_resource(MissionStarted::default());
    world.insert_resource(AiState {
        player_id: ai_player.unwrap_or(1),
        ..Default::default()
    });

    reset_if_present::<DialogueState>(world);
    reset_if_present::<DebriefState>(world);
    reset_if_present::<BriefingTypewriter>(world);
    reset_if_present::<ActTitleTimer>(world);
    // Explore scenes rebuild their own state per mission (explore::explore_lifecycle).
    // The Strait resets its own sim per attempt (dream_strait::strait_lifecycle).
    reset_if_present::<StraitInput>(world);
    reset_if_present::<InputMode>(world);
    reset_if_present::<crate::ui::pause_menu::PauseMenuOpen>(world);
}

fn reset_if_present<R: Resource + Default>(world: &mut World) {
    if world.contains_resource::<R>() {
        world.insert_resource(R::default());
    }
}

/// Demo-only resources that must not leak into a campaign started later.
fn clear_demo_extras(world: &mut World) {
    world.remove_resource::<CutsceneCamera>();
    world.insert_resource(MultiAiState::default());
    #[cfg(any(feature = "native", feature = "wasm-agent"))]
    reset_if_present::<cc_agent::script_registry::ScriptRegistry>(world);
}

/// Draw the ground, fog and minimap for the map in `MapResource`. Skipped when
/// the render assets are absent (a bare headless world).
fn rebuild_world_visuals(world: &mut World) {
    if !world.contains_resource::<ground::GroundNoise>() {
        return;
    }
    let results = [
        world.run_system_once(ground::spawn_ground).err(),
        world.run_system_once(ground::scatter::spawn_scatter).err(),
        world.run_system_once(fog::spawn_fog).err(),
        world.run_system_once(minimap::setup_minimap).err(),
    ];
    for e in results.into_iter().flatten() {
        warn!("World rebuild step failed: {e}");
    }
}

// ---------------------------------------------------------------------------
// Camera
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct CameraFocus {
    grid: GridPos,
    zoom: f32,
}

/// Cutscene override, else the first local hero, else the first local unit,
/// else the map center.
fn camera_focus_for(mission: &MissionDefinition) -> CameraFocus {
    let setup = &mission.player_setup;
    let grid = setup
        .heroes
        .iter()
        .find(|h| h.player_id == crate::LOCAL_PLAYER)
        .map(|h| h.position)
        .or_else(|| {
            setup
                .units
                .iter()
                .find(|u| u.player_id == crate::LOCAL_PLAYER)
                .map(|u| u.position)
        })
        .unwrap_or_else(|| {
            let (w, h) = mission.map_size();
            GridPos::new(w as i32 / 2, h as i32 / 2)
        });
    CameraFocus {
        grid,
        zoom: MISSION_CAMERA_ZOOM,
    }
}

fn point_camera(world: &mut World, focus: CameraFocus) {
    let focus = world
        .get_resource::<CutsceneCamera>()
        .map(|cc| CameraFocus {
            grid: cc.focus,
            zoom: cc.zoom,
        })
        .unwrap_or(focus);
    let screen = world_to_screen(WorldPos::from_grid(focus.grid));
    let mut cameras = world.query_filtered::<(&mut Transform, &mut Projection), With<Camera2d>>();
    for (mut transform, mut projection) in cameras.iter_mut(world) {
        transform.translation.x = screen.x;
        transform.translation.y = -screen.y;
        if let Projection::Orthographic(ortho) = projection.as_mut() {
            ortho.scale = focus.zoom;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    use cc_core::components::{HeroIdentity, Owner};
    use cc_sim::campaign::triggers::DialogueEvent;

    /// A headless app with the real sim plus the render asset stores the
    /// world rebuild writes to (no window, no GPU).
    fn headless_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin {
                file_path: "../../assets".to_string(),
                ..default()
            })
            .init_asset::<Mesh>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            .init_asset::<ground::GroundMaterial>()
            .init_asset::<fog::FogMaterial>()
            .insert_resource(ground::GroundNoise(Handle::default()))
            .init_resource::<ground::GroundChanges>()
            .init_resource::<ground::detail::Detail>()
            .init_resource::<ClearColor>()
            .add_plugins(cc_sim::SimPlugin)
            .add_plugins(MissionLoaderPlugin)
            .init_resource::<fog::FogOfWar>()
            .init_resource::<DialogueState>()
            .init_resource::<DebriefState>()
            .init_resource::<crate::renderer::zoom_lod::ZoomTier>();
        app.world_mut().spawn((
            Camera2d,
            Transform::default(),
            Projection::Orthographic(OrthographicProjection::default_2d()),
        ));
        app
    }

    /// Everything that belongs to a mission: sim entities and map visuals.
    fn mission_entities(world: &mut World) -> HashSet<Entity> {
        let mut q = world.query_filtered::<Entity, Or<(
            With<Position>,
            With<MapVisual>,
            With<minimap::MinimapNode>,
        )>>();
        q.iter(world).collect()
    }

    fn count<F: bevy::ecs::query::QueryFilter>(world: &mut World) -> usize {
        world.query_filtered::<(), F>().iter(world).count()
    }

    /// Every RON in assets/campaign, back to back in one world: each one gets
    /// its own map, its own heroes with the right owners, nothing from the
    /// mission before, and a clock at zero.
    #[test]
    fn every_campaign_mission_starts_clean_back_to_back() {
        let mut app = headless_app();
        let ids = all_mission_ids();
        for must in ["prologue", "act1_m1_pond_defense", "act5_m5_epilogue", "dream_office", "dream_strait"] {
            assert!(ids.iter().any(|id| id == must), "{must} missing from {ids:?}");
        }

        let mut previous: HashSet<Entity> = HashSet::new();
        for id in &ids {
            let mission = load_mission_definition(id).unwrap_or_else(|e| panic!("{e}"));
            let (w, h) = mission.map_size();
            let expected_heroes: Vec<_> = mission
                .player_setup
                .heroes
                .iter()
                .map(|s| (s.hero_id, s.player_id))
                .collect();

            // Leave state behind that must not survive: a dialogue box,
            // a ticking clock, a paused game.
            {
                let world = app.world_mut();
                world.resource_mut::<DialogueState>().active = true;
                world.resource_mut::<SimClock>().tick = 777;
                world.insert_resource(GameState::Paused);
            }

            app.world_mut()
                .resource_mut::<PendingMissionRequest>()
                .set(MissionRequest::start_id(id.clone()));
            app.update();
            let world = app.world_mut();

            let map = &world.resource::<MapResource>().map;
            assert_eq!((map.width, map.height), (w, h), "{id}: map size");
            assert!(count::<With<MapVisual>>(world) > 0, "{id}: the map is drawn");
            // A mission without a briefing is already playing.
            let at_once = world.resource::<CampaignState>().phase == CampaignPhase::InMission;
            let tick = world.resource::<SimClock>().tick;
            assert!(if at_once { tick < 5 } else { tick == 0 }, "{id}: clock at {tick}");
            assert_eq!(*world.resource::<GameState>(), GameState::Playing, "{id}");
            assert!(!world.resource::<DialogueState>().active, "{id}: dialogue leaked");

            let campaign = world.resource::<CampaignState>();
            assert_eq!(campaign.current_mission.as_ref().unwrap().id, *id);
            assert!(
                matches!(
                    campaign.phase,
                    CampaignPhase::Briefing | CampaignPhase::ActTitleCard
                ) || skips_briefing(&mission, campaign),
                "{id}: opens on {:?}",
                campaign.phase
            );

            let mut heroes: Vec<_> = world
                .query::<(&HeroIdentity, &Owner)>()
                .iter(world)
                .map(|(hi, o)| (hi.hero_id, o.player_id))
                .collect();
            let mut want = expected_heroes.clone();
            heroes.sort_by_key(|(h, p)| (format!("{h:?}"), *p));
            want.sort_by_key(|(h, p)| (format!("{h:?}"), *p));
            assert_eq!(heroes, want, "{id}: heroes and owners");

            if matches!(mission.map, MissionMap::Generated { .. }) {
                assert!(
                    count::<With<cc_core::components::ResourceDeposit>>(world) > 0,
                    "{id}: a generated map brings its resource deposits"
                );
            }

            let survivors: Vec<_> = previous
                .iter()
                .filter(|e| world.get_entity(**e).is_ok())
                .collect();
            assert!(survivors.is_empty(), "{id}: {} entities survived", survivors.len());
            previous = mission_entities(world);
        }
    }

    /// The briefing freezes the clock, so the first lines of a mission play
    /// after BEGIN. (The office's opening is an explore cutscene now;
    /// scenarios/bug_opening_dialogue_after_briefing.ron covers it.)
    #[test]
    fn opening_dialogue_plays_after_the_briefing() {
        for (id, trigger, ticks) in [("act1_m1_pond_defense", "opening", 5)] {
            let mut app = headless_app();
            app.world_mut()
                .resource_mut::<PendingMissionRequest>()
                .set(MissionRequest::start_id(id));
            app.update();
            // A long read of the briefing: nothing simulates.
            for _ in 0..50 {
                app.world_mut().run_schedule(FixedUpdate);
            }
            assert_eq!(app.world().resource::<SimClock>().tick, 0, "{id}");

            app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
            for _ in 0..ticks {
                app.world_mut().run_schedule(FixedUpdate);
            }
            let campaign = app.world().resource::<CampaignState>();
            assert!(
                campaign.fired_triggers.contains(trigger),
                "{id}: {trigger} did not fire by tick {ticks}"
            );
            assert!(
                !app.world().resource::<Messages<DialogueEvent>>().is_empty(),
                "{id}: no dialogue sent"
            );
        }
    }

    /// Restart (pause menu, debrief Retry) builds a fresh copy of the mission.
    #[test]
    fn restart_builds_a_fresh_mission() {
        let mut app = headless_app();
        app.world_mut()
            .resource_mut::<PendingMissionRequest>()
            .set(MissionRequest::start_id("prologue"));
        app.update();
        app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::InMission;
        for _ in 0..20 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let before = mission_entities(app.world_mut());
        let heroes_before = count::<With<HeroIdentity>>(app.world_mut());

        app.world_mut()
            .resource_mut::<PendingMissionRequest>()
            .set(MissionRequest::Restart);
        app.update();
        let world = app.world_mut();
        assert!(before.iter().all(|e| world.get_entity(*e).is_err()));
        assert_eq!(count::<With<HeroIdentity>>(world), heroes_before);
        assert!(world.resource::<SimClock>().tick < 20, "the clock starts anew");
        let campaign = world.resource::<CampaignState>();
        assert_eq!(campaign.phase, CampaignPhase::InMission, "a retry is one click");
    }

    fn living_heroes(world: &mut World) -> Vec<(String, u8)> {
        world
            .query_filtered::<(&HeroIdentity, &Owner), Without<cc_core::components::Dead>>()
            .iter(world)
            .map(|(h, o)| (format!("{:?}", h.hero_id), o.player_id))
            .collect()
    }

    /// Press NEW CAMPAIGN on the title screen through the real menu system.
    fn press_new_campaign(app: &mut App) {
        use crate::ui::campaign_menu::{TitleButton, update_campaign_menu};
        let button = app
            .world_mut()
            .spawn((
                TitleButton::NewCampaign,
                Button,
                Interaction::Pressed,
                BackgroundColor(Color::BLACK),
                Visibility::Inherited,
            ))
            .id();
        app.world_mut().init_resource::<crate::skirmish::SkirmishMenuOpen>();
        app.world_mut().run_system_once(update_campaign_menu).unwrap();
        app.world_mut().despawn(button);
    }

    /// Regression: NEW CAMPAIGN used to rewind the mission generation, so a
    /// second run of the same mission matched the stale MissionStarted and
    /// spawned no heroes.
    #[test]
    fn new_campaign_after_quit_to_title_spawns_the_setup() {
        let mut app = headless_app();
        app.world_mut().resource_mut::<CampaignState>().phase = CampaignPhase::MainMenu;
        for id in ["prologue", "act1_m1_pond_defense"] {
            let want = load_mission_definition(id).unwrap().player_setup.heroes.len();
            for round in 0..2 {
                press_new_campaign(&mut app);
                app.update();
                let campaign = app.world().resource::<CampaignState>();
                assert_eq!(campaign.phase, CampaignPhase::InMission);
                assert_eq!(campaign.current_mission.as_ref().unwrap().id, "prologue");
                app.world_mut()
                    .resource_mut::<PendingMissionRequest>()
                    .set(MissionRequest::start_id(id));
                app.update();
                let heroes = living_heroes(app.world_mut());
                assert_eq!(heroes.len(), want, "{id} round {round}: heroes {heroes:?}");
                assert!(heroes.iter().all(|(_, owner)| *owner == 0), "{heroes:?}");

                app.world_mut()
                    .resource_mut::<PendingMissionRequest>()
                    .set(MissionRequest::QuitToTitle);
                app.update();
            }
        }
    }

    /// Quit to title leaves an empty world on the title screen.
    #[test]
    fn quit_to_title_clears_the_world() {
        let mut app = headless_app();
        app.world_mut()
            .resource_mut::<PendingMissionRequest>()
            .set(MissionRequest::start_id("act1_m1_pond_defense"));
        app.update();
        app.world_mut()
            .resource_mut::<PendingMissionRequest>()
            .set(MissionRequest::QuitToTitle);
        app.update();
        let world = app.world_mut();
        assert!(mission_entities(world).is_empty());
        let campaign = world.resource::<CampaignState>();
        assert_eq!(campaign.phase, CampaignPhase::MainMenu);
        assert!(campaign.current_mission.is_none());
    }
}
