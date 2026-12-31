pub mod animation;
#[cfg(test)]
mod asset_checks;
pub mod autotile;
pub mod box_select;
pub mod building_gen;
pub mod buildings;
pub mod camera;
pub mod crowd;
pub mod cursor;
pub mod death;
pub mod fog;
pub mod fonts;
pub mod health_bars;
pub mod highlight;
pub mod hits;
pub mod mark_images;
pub mod minimap;
pub mod mips;
pub mod order_marks;
pub mod projectile_assets;
pub mod projectiles;
pub mod props;
pub mod rally_flag;
pub mod resource_nodes;
pub mod screenshot;
pub mod selection;
pub mod terrain_atlas;
pub mod terrain_borders;
pub mod tile_gen;
pub mod tilemap;
pub mod tweens;
pub mod unit_art;
pub mod unit_gen;
pub mod units;
pub mod vfx;
pub mod voice_ping;
pub mod water;
pub mod zoom_lod;

use bevy::prelude::*;

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        fonts::install_default_font(app);
        app.add_plugins((
            health_bars::HealthBarPlugin,
            selection::GroundMarksPlugin,
            highlight::HighlightPlugin,
            order_marks::OrderMarksPlugin,
            hits::HitsPlugin,
            cursor::CursorPlugin,
        ));
        app.init_resource::<terrain_atlas::TerrainAtlas>()
            .init_resource::<screenshot::ScreenshotConfig>()
            .init_resource::<fog::FogOfWar>()
            .init_resource::<zoom_lod::ZoomTier>()
            .init_resource::<minimap::MinimapClickConsumed>()
            // Phase 0: Generate sprite assets before anything else (PreStartup)
            .add_systems(
                PreStartup,
                (
                    unit_gen::generate_unit_sprites,
                    resource_nodes::generate_resource_sprites,
                    building_gen::generate_building_sprites,
                    unit_art::load_unit_art.after(unit_gen::generate_unit_sprites),
                    mark_images::make_mark_images,
                    projectile_assets::load_projectile_assets,
                ),
            )
            // Phase 1: Generate terrain tiles at Startup (no map dependency)
            .add_systems(Startup, tile_gen::generate_terrain_tiles)
            // Phase 2: setup_game creates map + spawns units (needs sprite resources)
            // setup_game is registered in main.rs; tilemap runs after both tile_gen and setup_game
            .add_systems(
                Startup,
                tilemap::spawn_tilemap
                    .after(tile_gen::generate_terrain_tiles)
                    .after(crate::setup::setup_game),
            )
            // Phase 3: Systems that depend on the tilemap being spawned
            .add_systems(
                Startup,
                (
                    props::spawn_props.after(tilemap::spawn_tilemap),
                    props::spawn_wall_props.after(tilemap::spawn_tilemap),
                ),
            )
            .add_systems(
                Startup,
                minimap::setup_minimap.after(tilemap::spawn_tilemap),
            )
            .add_systems(
                Startup,
                (
                    fog::init_fog.after(tilemap::spawn_tilemap),
                    fog::spawn_fog_overlays.after(fog::init_fog),
                ),
            )
            .add_systems(
                Update,
                (
                    camera::camera_system,
                    zoom_lod::detect_zoom_tier.after(camera::camera_system),
                    zoom_lod::toggle_lod_visuals
                        .after(zoom_lod::detect_zoom_tier)
                        .run_if(resource_changed::<zoom_lod::ZoomTier>),
                    units::sync_unit_sprites,
                    units::spawn_unit_visuals,
                    buildings::spawn_building_visuals,
                    buildings::sync_building_sprites,
                    buildings::render_placement_preview,
                    (death::begin_death, death::fall_apart)
                        .chain()
                        .after(units::sync_unit_sprites),
                    terrain_borders::draw_terrain_borders.run_if(zoom_lod::is_tactical),
                    water::animate_water.run_if(zoom_lod::is_tactical),
                    minimap::update_minimap,
                    minimap::minimap_click.after(camera::camera_system),
                ),
            )
            .add_systems(
                Update,
                (
                    buildings::raise_construction.after(buildings::spawn_building_visuals),
                    buildings::update_building_damage_tint,
                ),
            )
            .add_systems(
                Update,
                (
                    box_select::render_box_select,
                    rally_flag::rally_flag_system,
                    projectiles::spawn_projectile_sprites,
                    projectiles::sync_projectile_sprites,
                    fog::update_fog_visibility,
                    fog::render_fog_overlays.after(fog::update_fog_visibility),
                    fog::toggle_fog_hotkey,
                    #[cfg(not(target_arch = "wasm32"))]
                    screenshot::screenshot_hotkey,
                    #[cfg(not(target_arch = "wasm32"))]
                    screenshot::screenshot_auto_toggle,
                    #[cfg(not(target_arch = "wasm32"))]
                    screenshot::screenshot_auto_capture,
                ),
            )
            // Animation systems
            .add_systems(
                Update,
                (
                    crowd::make_room,
                    animation::derive_anim_state,
                    animation::advance_animation,
                    units::turn_units,
                    tweens::flinch_when_hit,
                    tweens::apply_unit_tweens,
                )
                    .chain()
                    .after(units::sync_unit_sprites),
            )
            .add_systems(Update, mips::smooth_loaded_sprites)
            // VFX particle systems
            .add_systems(
                Update,
                (
                    vfx::update_particles,
                    vfx::spawn_trail_particles.run_if(zoom_lod::is_tactical),
                    vfx::spawn_impact_vfx.run_if(zoom_lod::is_tactical),
                ),
            )
            // Voice-command sonar-ping VFX
            .add_systems(
                Update,
                (
                    voice_ping::update_voice_pings,
                    #[cfg(feature = "native")]
                    voice_ping::spawn_voice_pings_from_events,
                ),
            );
    }
}
