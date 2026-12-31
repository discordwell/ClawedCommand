pub mod anim_assets;
pub mod animation;
#[cfg(test)]
mod asset_checks;
pub mod box_select;
pub mod building_anim_assets;
pub mod building_gen;
pub mod buildings;
pub mod camera;
pub mod death;
pub mod fog;
pub mod fonts;
pub mod ground;
pub mod health_bars;
pub mod hero_sprites;
pub mod minimap;
pub mod mips;
pub mod projectile_assets;
pub mod projectiles;
pub mod rally_flag;
pub mod resource_nodes;
pub mod screenshot;
pub mod selection;
pub mod tweens;
pub mod unit_gen;
pub mod units;
pub mod vfx;
pub mod voice_ping;
pub mod zoom_lod;

use bevy::prelude::*;

/// Default building sprite/mesh size in pixels (width and height).
pub const BUILDING_SPRITE_SIZE: f32 = 28.0;

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        fonts::install_default_font(app);
        app.add_plugins(health_bars::HealthBarPlugin);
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
                    anim_assets::load_anim_assets,
                    building_anim_assets::load_building_anim_assets,
                    projectile_assets::load_projectile_assets,
                    hero_sprites::load_hero_sprites,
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
                    selection::render_selection_indicators.after(zoom_lod::detect_zoom_tier),
                    death::isolate_dead_material,
                    death::death_fade_system
                        .after(death::isolate_dead_material)
                        .run_if(zoom_lod::is_tactical),
                    selection::pulse_selection_rings.run_if(zoom_lod::is_tactical),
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
            // Construction visuals (separate block to avoid tuple size limit)
            .add_systems(
                Update,
                (
                    buildings::spawn_construction_bars.after(buildings::spawn_building_visuals),
                    buildings::update_construction_bars,
                    buildings::remove_construction_bars,
                    buildings::update_construction_alpha_sprite,
                    buildings::update_construction_alpha_mesh,
                    buildings::update_building_damage_tint,
                ),
            )
            // Building animation systems (chained for deterministic ordering)
            .add_systems(
                Update,
                (
                    buildings::init_building_anim.after(buildings::spawn_building_visuals),
                    buildings::transition_building_to_ambient.after(buildings::init_building_anim),
                    buildings::advance_building_construction_anim
                        .after(buildings::transition_building_to_ambient),
                    buildings::advance_building_ambient_anim
                        .after(buildings::transition_building_to_ambient),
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
                    animation::derive_anim_state,
                    animation::advance_animation.after(animation::derive_anim_state),
                    tweens::apply_unit_tweens
                        .after(units::sync_unit_sprites)
                        .after(selection::render_selection_indicators)
                        .after(animation::advance_animation)
                        .run_if(zoom_lod::is_tactical),
                ),
            )
            .add_systems(Update, mips::smooth_loaded_sprites)
            // VFX particle systems
            .add_systems(
                Update,
                (
                    vfx::update_particles,
                    vfx::update_emitters,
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
