//! How far the pictures are, and on the web in which order they come.
//!
//! The title needs none: the play page shows Kelpie itself. So nothing is
//! fetched before the first screen stands ([`first_screen`]), and then a few at
//! a time, what a player meets first before the rest. What the game asks for
//! later, because it is on the screen, goes before all that still waits.

use bevy::asset::UntypedAssetId;
use bevy::prelude::*;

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

/// For the page: say when the first screen stands, and let the pictures come.
#[cfg(target_arch = "wasm32")]
fn first_screen(
    campaign: Res<cc_sim::campaign::state::CampaignState>,
    (skirmish, watch): (Res<crate::skirmish::SkirmishMenuOpen>, Res<crate::watch::Watch>),
    mut drawn: Local<u32>,
) {
    use cc_sim::campaign::state::CampaignPhase;
    let title = campaign.phase == CampaignPhase::MainMenu;
    crate::web::show_title(title && !skirmish.0 && !watch.covers_title());
    *drawn = drawn.saturating_add(1);
    // This is the end of the second picture. The shaders are made for the first.
    if *drawn == 2 {
        crate::web::set_ready();
    }
    // A mission that the address names needs its pictures, the title does not.
    if *drawn == 2 || (*drawn == 1 && !title) {
        queue::open();
    }
}

/// Have the pictures come in order. Call before `DefaultPlugins`.
#[cfg(target_arch = "wasm32")]
pub fn queue_pictures(app: &mut App) {
    use bevy::asset::io::{AssetSourceBuilder, AssetSourceId};
    app.register_asset_source(AssetSourceId::Default, AssetSourceBuilder::new(|| Box::new(queue::Pictures::new())));
}

#[cfg(target_arch = "wasm32")]
mod queue {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::future::poll_fn;
    use std::path::{Path, PathBuf};
    use std::task::{Poll, Waker};

    use bevy::asset::io::wasm::HttpWasmAssetReader;
    use bevy::asset::io::{AssetReader, AssetReaderError, PathStream, Reader, VecReader};

    /// So many at once: enough to fill a line, few enough to keep the order.
    const AT_ONCE: usize = 8;

    /// What a player meets in the first missions and in a skirmish, by the
    /// beginning of its path. First things first; the rest comes after them.
    const EARLY: [&str; 8] = [
        "sprites/puppets/cast",
        "sprites/puppets/cats",
        "sprites/puppets/mice",
        "sprites/projectiles/",
        "sprites/resources/",
        "sprites/buildings/",
        "sprites/tricks/",
        "sprites/puppets/",
    ];

    /// Its place in the queue: the rank, then the order of asking.
    type Place = (usize, u32);

    #[derive(Default)]
    struct Queue {
        open: bool,
        running: usize,
        asked: u32,
        waiting: BTreeMap<Place, Waker>,
    }

    thread_local! {
        static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
    }

    pub fn open() {
        let woken: Vec<Waker> = QUEUE.with_borrow_mut(|q| {
            q.open = true;
            q.waiting.values().take(AT_ONCE).cloned().collect()
        });
        woken.into_iter().for_each(Waker::wake);
    }

    /// A picture on its way. Dropped when it has arrived.
    struct Turn;

    impl Turn {
        async fn of(path: &Path) -> Self {
            let place = QUEUE.with_borrow_mut(|q| {
                q.asked += 1;
                let rank = EARLY.iter().position(|early| path.to_string_lossy().starts_with(early));
                // Asked for while the game runs: it is on the screen.
                (if q.open { 0 } else { 1 + rank.unwrap_or(EARLY.len()) }, q.asked)
            });
            poll_fn(|context| {
                QUEUE.with_borrow_mut(|q| {
                    let first = q.waiting.first_key_value().is_none_or(|(ahead, _)| *ahead >= place);
                    if q.open && q.running < AT_ONCE && first {
                        q.waiting.remove(&place);
                        q.running += 1;
                        return Poll::Ready(());
                    }
                    q.waiting.insert(place, context.waker().clone());
                    Poll::Pending
                })
            })
            .await;
            // There may be room for one more.
            wake_next();
            Self
        }
    }

    impl Drop for Turn {
        fn drop(&mut self) {
            QUEUE.with_borrow_mut(|q| q.running -= 1);
            wake_next();
        }
    }

    fn wake_next() {
        let next = QUEUE.with_borrow(|q| q.waiting.values().next().cloned());
        if let Some(waker) = next {
            waker.wake();
        }
    }

    pub struct Pictures(HttpWasmAssetReader);

    impl Pictures {
        pub fn new() -> Self {
            Self(HttpWasmAssetReader::new("assets"))
        }
    }

    impl AssetReader for Pictures {
        async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
            let _turn = Turn::of(path).await;
            // With what it holds in the address, a browser can keep it for good (site/caddy.conf).
            let address = match crate::content::version(path) {
                Some(version) => PathBuf::from(format!("{}?v={version:08x}", path.display())),
                None => path.to_path_buf(),
            };
            let mut bytes = Vec::new();
            self.0.read(&address).await?.read_to_end(&mut bytes).await?;
            Ok(VecReader::new(bytes))
        }

        async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
            self.0.read_meta(path).await
        }

        async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
            self.0.read_directory(path).await
        }

        async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
            self.0.is_directory(path).await
        }
    }
}

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadingTracker>()
            .add_systems(Update, track_loading_system);
        #[cfg(target_arch = "wasm32")]
        app.add_systems(Last, first_screen);
    }
}
