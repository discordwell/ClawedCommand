//! How long the game's own systems take per frame, for the `Timing` scenario step.
//!
//! The clock runs from before the first schedule of a frame to after the last,
//! so it leaves out the time the graphics card (or its stand-in on a machine
//! without one) needs to draw.

use std::time::Instant;

use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct FrameStart;
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct FrameEnd;

#[derive(Resource, Default)]
struct FrameTimes {
    started: Option<Instant>,
    millis: Vec<f32>,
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
        "systems per frame: median {:.2} ms, slowest tenth {:.2} ms over {} frames; {} entities, {visible} drawn",
        at(0.5),
        at(0.9),
        ms.len(),
        world.query::<Entity>().iter(world).count(),
    )
}
