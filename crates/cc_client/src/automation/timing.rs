//! How long the game's own systems take per frame, for the `Timing` scenario step.
//!
//! The clock runs from before the first schedule of a frame to after the last,
//! so it leaves out the time the graphics card (or its stand-in on a machine
//! without one) needs to draw. Draws are counted in the render world: runs of
//! things the graphics card gets in one go, without the user interface.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use bevy::app::MainScheduleOrder;
use bevy::core_pipeline::core_2d::{AlphaMask2d, Opaque2d, Transparent2d};
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::render::render_phase::{
    BinnedPhaseItem, BinnedRenderPhase, PhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases,
};
use bevy::render::{Render, RenderApp, RenderSystems};

#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct FrameStart;
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct FrameEnd;

#[derive(Resource, Default)]
struct FrameTimes {
    started: Option<Instant>,
    millis: Vec<f32>,
}

/// Draws of the last frame, written by the render world.
#[derive(Resource, Clone, Default)]
struct Draws(Arc<AtomicUsize>);

fn count_draws(
    draws: Res<Draws>,
    blended: Res<ViewSortedRenderPhases<Transparent2d>>,
    opaque: Res<ViewBinnedRenderPhases<Opaque2d>>,
    masked: Res<ViewBinnedRenderPhases<AlphaMask2d>>,
) {
    fn bins<T: BinnedPhaseItem>(phase: &BinnedRenderPhase<T>) -> usize {
        phase.multidrawable_meshes.values().map(|set| set.len()).sum::<usize>()
            + phase.batchable_meshes.len()
            + phase.unbatchable_meshes.values().map(|bin| bin.entities.len()).sum::<usize>()
    }
    let mut count = opaque.values().map(bins).sum::<usize>() + masked.values().map(bins).sum::<usize>();
    for phase in blended.values() {
        let mut i = 0;
        while let Some(item) = phase.items.get(i) {
            let drawn = item.batch_range().len();
            count += usize::from(drawn > 0);
            i += drawn.max(1);
        }
    }
    draws.0.store(count, Ordering::Relaxed);
}

pub struct TimingPlugin;

impl Plugin for TimingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FrameTimes>()
            .init_schedule(FrameStart)
            .init_schedule(FrameEnd)
            .add_systems(FrameStart, |mut t: ResMut<FrameTimes>| t.started = Some(Instant::now()))
            .add_systems(FrameEnd, |mut t: ResMut<FrameTimes>| {
                if let Some(started) = t.started.take() {
                    t.millis.push(started.elapsed().as_secs_f32() * 1000.0);
                }
            });
        let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
        order.insert_before(First, FrameStart);
        order.insert_after(Last, FrameEnd);

        let draws = Draws::default();
        app.insert_resource(draws.clone());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(draws)
                .add_systems(Render, count_draws.in_set(RenderSystems::Render));
        }
    }
}

pub fn start(world: &mut World) {
    world.resource_mut::<FrameTimes>().millis.clear();
}

pub fn report(world: &mut World) -> String {
    let mut ms = world.resource::<FrameTimes>().millis.clone();
    ms.sort_by(f32::total_cmp);
    let at = |share: f32| ms.get((ms.len() as f32 * share) as usize).copied().unwrap_or(0.0);
    let visible = world
        .query::<&ViewVisibility>()
        .iter(world)
        .filter(|v| v.get())
        .count();
    format!(
        "systems per frame: median {:.2} ms, fastest tenth {:.2} ms, slowest tenth {:.2} ms over {} frames; {} entities, {visible} in view, {} draws",
        at(0.5),
        at(0.1),
        at(0.9),
        ms.len(),
        world.query::<Entity>().iter(world).count(),
        world.resource::<Draws>().0.load(Ordering::Relaxed),
    )
}
