//! Battles that Claude played, shown again in the game itself: the simulation
//! runs from its orders ([`cc_sim::record`]), and beside it stands what it
//! thought. Who watches moves the view and the clock, and gives no orders.
//!
//! [`Watch`] is what the rest of the game needs to know: set `list` to open the
//! list, or `wanted` to start a battle by its name.

mod eye;
mod list;
mod pace;
mod screen;

pub use eye::{Follows, follows};

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, LoadState};
use bevy::prelude::*;
use serde::Deserialize;

use cc_sim::record::{End, Record, Replay, Setup};
use cc_sim::resources::GameState;

use crate::content;
use crate::mission_loader::{MissionRequest, PendingMissionRequest, process_mission_requests};
use crate::skirmish::SkirmishSetup;

use pace::Pace;

/// What somebody wants to watch.
#[derive(Resource, Default)]
pub struct Watch {
    /// The list of battles is open.
    pub list: bool,
    /// The name of a battle to start: a file in `assets/battles`.
    pub wanted: Option<String>,
    /// It is on its way.
    coming: Option<Handle<Battle>>,
    /// It did not arrive.
    failed: bool,
}

impl Watch {
    /// Something of this is on the screen in the place of the title.
    pub fn covers_title(&self) -> bool {
        self.list || self.wanted.is_some() || self.coming.is_some()
    }
}

/// A battle is being watched. It goes with its [`Replay`].
#[derive(Resource)]
pub struct Watching {
    paused: bool,
    pace: Pace,
    /// How long it has been going, in seconds of whoever watches.
    pub took: f32,
    /// Only the head of the panel is there.
    folded: bool,
    /// What the player had picked for a game of their own.
    before: SkirmishSetup,
}

/// Run condition: the player plays, or may.
pub fn nobody_watches(watching: Option<Res<Watching>>) -> bool {
    watching.is_none()
}

/// A line of `assets/battles/list.ron`, which the tool `record` writes.
#[derive(Clone, Deserialize)]
struct Entry {
    name: String,
    setup: Setup,
    end: End,
    /// A line of Claude's.
    words: String,
}

fn entries() -> Vec<Entry> {
    content::read("battles/list.ron").ok().and_then(|text| ron::from_str(&text).ok()).unwrap_or_default()
}

fn clock(tick: u64) -> String {
    format!("{}:{:02}", tick / 600, tick / 10 % 60)
}

#[derive(Asset, TypePath)]
struct Battle(Record);

#[derive(Default, TypePath)]
struct BattleLoader;

impl AssetLoader for BattleLoader {
    type Asset = Battle;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<Battle, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(Battle(serde_json::from_slice(&bytes)?))
    }

    fn extensions(&self) -> &[&str] {
        &["json"]
    }
}

pub struct WatchPlugin;

impl Plugin for WatchPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<Battle>()
            .init_asset_loader::<BattleLoader>()
            .init_resource::<Watch>()
            .add_systems(First, come_and_go)
            .add_systems(FixedPreUpdate, give_orders.run_if(resource_exists::<Replay>))
            .add_systems(FixedPostUpdate, look_at_everybody.run_if(resource_exists::<Replay>));
        eye::register(app);
        pace::register(app);
        list::register(app);
        screen::register(app);
    }
}

fn give_orders(world: &mut World) {
    world.resource_scope(|world, mut replay: Mut<Replay>| replay.give(world));
}

fn look_at_everybody(world: &mut World) {
    world.resource_scope(|world, mut replay: Mut<Replay>| replay.look(world));
}

/// Fetch a battle, begin it, and let go of it when something else begins.
fn come_and_go(world: &mut World) {
    if let Some(request) = &world.resource::<PendingMissionRequest>().0 {
        let to_title = matches!(request, MissionRequest::QuitToTitle);
        leave(world);
        // The list is a part of the title.
        if !to_title {
            *world.resource_mut::<Watch>() = Watch::default();
        }
        return;
    }
    if let Some(name) = world.resource_mut::<Watch>().wanted.take() {
        let battle = world.resource::<AssetServer>().load(format!("battles/{name}.json"));
        let mut watch = world.resource_mut::<Watch>();
        (watch.coming, watch.failed) = (Some(battle), false);
    }
    let Some(coming) = world.resource::<Watch>().coming.clone() else { return };
    let record = world.resource::<Assets<Battle>>().get(&coming).map(|battle| battle.0.clone());
    if let Some(record) = record {
        *world.resource_mut::<Watch>() = Watch::default();
        begin(world, record);
    } else if let Some(LoadState::Failed(e)) = world.resource::<AssetServer>().get_load_state(&coming) {
        warn!("No battle to watch: {e}");
        *world.resource_mut::<Watch>() = Watch { list: true, failed: true, ..default() };
    }
}

fn begin(world: &mut World, record: Record) {
    leave(world);
    let before = *world.resource::<SkirmishSetup>();
    let Setup { map, mine, enemy, level } = record.setup.clone();
    let map = content::ron_names("skirmish").iter().position(|name| *name == map).unwrap_or(0);
    world.insert_resource(SkirmishSetup { mine, enemy, difficulty: level, map });
    world.insert_resource(Replay::new(record));
    world.insert_resource(Watching { paused: false, pace: Pace::Auto, took: 0.0, folded: false, before });
    world.resource_mut::<PendingMissionRequest>().set(MissionRequest::Skirmish);
    process_mission_requests(world);
}

fn leave(world: &mut World) {
    world.remove_resource::<Replay>();
    if let Some(Watching { before, .. }) = world.remove_resource::<Watching>() {
        world.insert_resource(before);
        let mut time = world.resource_mut::<Time<Virtual>>();
        time.unpause();
        time.set_relative_speed(1.0);
    }
}

/// Whether it was won, once it is over.
fn over(game: &GameState) -> Option<bool> {
    match game {
        GameState::Victory { winner } => Some(*winner == crate::LOCAL_PLAYER),
        _ => None,
    }
}
