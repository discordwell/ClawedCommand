//! How far the pictures are.
//!
//! The play page lifts its curtain as soon as the title screen's own picture
//! is there (`cc_get_loading_progress`); units and buildings go on arriving
//! behind the menu. Scenarios wait for all of them (`complete`).

use bevy::asset::UntypedAssetId;
use bevy::prelude::*;

#[cfg(target_arch = "wasm32")]
use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// 0.0 = the title's picture is on its way, 1.0 = it is there (f32 bits).
#[cfg(target_arch = "wasm32")]
static LOADING_PROGRESS: AtomicU32 = AtomicU32::new(0);

/// For the page: 1.0 once the title screen can be shown.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn cc_get_loading_progress() -> f32 {
    f32::from_bits(LOADING_PROGRESS.load(Ordering::Relaxed))
}

/// Resource that tracks asset handles to monitor loading progress.
#[derive(Resource, Default)]
pub struct LoadingTracker {
    /// Asset IDs to track. Once all are loaded, progress = 1.0.
    pub assets: Vec<UntypedAssetId>,
    /// Set to true once all assets report loaded.
    pub complete: bool,
}

impl LoadingTracker {
    /// Register an asset handle for tracking.
    pub fn track<A: Asset>(&mut self, handle: &Handle<A>) {
        self.assets.push(handle.id().untyped());
    }
}

/// System that checks asset loading progress each frame.
fn track_loading_system(asset_server: Res<AssetServer>, mut tracker: ResMut<LoadingTracker>) {
    if tracker.complete || tracker.assets.is_empty() {
        return;
    }

    let total = tracker.assets.len();
    let loaded = tracker
        .assets
        .iter()
        .filter(|id| {
            matches!(
                asset_server.get_load_state(**id),
                Some(bevy::asset::LoadState::Loaded | bevy::asset::LoadState::Failed(_))
            )
        })
        .count();

    if loaded == total {
        tracker.complete = true;
        info!("All {} tracked assets loaded", total);
    }
}

/// The one picture the title screen needs.
#[cfg(target_arch = "wasm32")]
#[derive(Resource)]
struct TitlePicture(Handle<Image>);

#[cfg(target_arch = "wasm32")]
fn load_title_picture(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(TitlePicture(asset_server.load("portraits/hero_kelpie.png")));
}

#[cfg(target_arch = "wasm32")]
fn report_title_picture(asset_server: Res<AssetServer>, title: Res<TitlePicture>) {
    use bevy::asset::LoadState;
    if let Some(LoadState::Loaded | LoadState::Failed(_)) = asset_server.get_load_state(&title.0) {
        LOADING_PROGRESS.store(1.0f32.to_bits(), Ordering::Relaxed);
    }
}

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadingTracker>()
            .add_systems(Update, track_loading_system);
        // Before the other pictures ask, so it is first in the queue.
        #[cfg(target_arch = "wasm32")]
        app.add_systems(PreStartup, load_title_picture.before(crate::renderer::unit_gen::generate_unit_sprites))
            .add_systems(Update, report_title_picture);
    }
}
