#[cfg(test)]
mod asset_checks;
pub mod box_select;
pub mod building_gen;
pub mod buildings;
pub mod camera;
pub mod crowd;
pub mod cursor;
pub mod death;
pub mod ears;
pub mod figures;
pub mod fog;
pub mod fonts;
pub mod ground;
pub mod health_bars;
pub mod highlight;
pub mod hits;
pub mod mark_images;
pub mod measure;
pub mod minimap;
pub mod mips;
pub mod order_marks;
pub mod projectile_assets;
pub mod projectiles;
pub mod rally_flag;
pub mod resource_nodes;
#[cfg(not(target_arch = "wasm32"))]
pub mod screenshot;
pub mod selection;
pub mod signs;
pub mod trick_view;
pub mod tweens;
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
            ears::EarsPlugin,
            figures::FiguresPlugin,
            (crate::orders_given::OrdersGivenPlugin, order_marks::OrderMarksPlugin),
            hits::HitsPlugin,
            cursor::CursorPlugin,
            trick_view::TrickViewPlugin,
            signs::SignsPlugin,
        ));
        // The ground, the fog and the minimap are built per map by `mission_loader`.
        app.add_plugins((ground::GroundPlugin, fog::FogPlugin));
        #[cfg(not(target_arch = "wasm32"))]
        app.init_resource::<screenshot::ScreenshotConfig>();
        app.init_resource::<zoom_lod::ZoomTier>()
            .init_resource::<minimap::MinimapClickConsumed>()
            .init_resource::<camera::View>()
            .add_systems(
                PreStartup,
                (
                    resource_nodes::load_resource_sprites,
                    building_gen::generate_building_sprites,
                    figures::load.after(mark_images::make_mark_images),
                    mark_images::make_mark_images,
                    projectile_assets::load_projectile_assets,
                ),
            )
            .add_systems(FixedPreUpdate, units::remember_places)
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
                    (death::begin_death, death::fall_down)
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
                    units::turn_units,
                    tweens::move_figures,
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
