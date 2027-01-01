pub mod animation;
#[cfg(test)]
mod asset_checks;
pub mod box_select;
pub mod building_gen;
pub mod buildings;
pub mod camera;
pub mod crowd;
pub mod cursor;
pub mod death;
pub mod fog;
pub mod fonts;
pub mod ground;
pub mod health_bars;
pub mod highlight;
pub mod hits;
pub mod mark_images;
pub mod minimap;
pub mod mips;
pub mod order_marks;
pub mod projectile_assets;
pub mod projectiles;
pub mod rally_flag;
pub mod resource_nodes;
pub mod screenshot;
pub mod selection;
pub mod tweens;
pub mod unit_art;
pub mod unit_gen;
pub mod units;
pub mod vfx;
pub mod voice_ping;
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
        // The ground, the fog and the minimap are built per map by `mission_loader`.
        app.add_plugins((ground::GroundPlugin, fog::FogPlugin));
        app.init_resource::<screenshot::ScreenshotConfig>()
            .init_resource::<zoom_lod::ZoomTier>()
            .init_resource::<minimap::MinimapClickConsumed>()
            // Generate sprite assets before anything else (PreStartup)
            .add_systems(
                PreStartup,
                (
                    unit_gen::generate_unit_sprites,
                    resource_nodes::load_resource_sprites,
                    building_gen::generate_building_sprites,
                    unit_art::load_unit_art.after(unit_gen::generate_unit_sprites),
                    mark_images::make_mark_images,
                    projectile_assets::load_projectile_assets,
                ),
            )
            .add_systems(
                Update,
                (
                    camera::camera_system,
                    zoom_lod::detect_zoom_tier.after(camera::camera_system),
                    units::sync_unit_sprites,
                    units::spawn_unit_visuals,
                    buildings::spawn_building_visuals,
                    (resource_nodes::draw_deposits, resource_nodes::fade_empty_deposits),
                    buildings::sync_building_sprites,
                    buildings::render_placement_preview,
                    (death::begin_death, death::fall_apart)
                        .chain()
                        .after(units::sync_unit_sprites),
                    minimap::minimap_click.after(camera::camera_system),
                    (
                        minimap::collect_minimap_pings,
                        minimap::update_minimap,
                        minimap::move_minimap_frame,
                    )
                        .chain()
                        .after(minimap::minimap_click),
                ),
            )
            .add_systems(
                Update,
                (
                    (buildings::collapse, buildings::raise_construction)
                        .chain()
                        .after(buildings::spawn_building_visuals),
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
                    voice_ping::spawn_voice_pings_from_events,
                ),
            );
    }
}
