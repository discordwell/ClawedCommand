//! How richly the map is drawn. Everybody starts with all of it. A computer that
//! cannot keep up gets a plainer drawing of the same map after a few seconds of
//! play, and then fewer trees. It never goes back up, so nothing flickers
//! between two looks.
//!
//! `?plain` in the page address, or `CC_PLAIN=1`, draws plainly from the start;
//! `?plain=no` and `CC_PLAIN=no` draw everything and never step down.

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState};

use super::GroundMaterial;
use super::scatter::{Scatter, spawn_scatter};
use crate::loading::LoadingTracker;
use crate::renderer::fog::FogMaterial;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Full,
    /// One reading of noise in place of three, still water, a plain edge to the
    /// fog, no smoothing of edges.
    Plain,
    /// The same with fewer trees.
    Sparse,
}

#[derive(Resource)]
pub struct Detail {
    pub level: Level,
    /// Whether to step down when pictures come too slowly.
    pub watching: bool,
    /// Milliseconds between pictures since the last look at them.
    gaps: Vec<f32>,
    /// Seconds of play still to leave out: the first pictures of a map are slow
    /// everywhere.
    settling: f32,
    long_gaps: u32,
}

/// Slower than this (milliseconds from picture to picture) is too slow.
const TOO_SLOW: f32 = 26.0;
/// How long it has to last, in seconds.
const PATIENCE: f32 = 3.0;
/// A gap this long (milliseconds) is a hidden page or a hitch, not a slow card...
const INTERRUPTION: f32 = 1500.0;
/// ...unless so many follow one another.
const LONG_GAPS: u32 = 3;

impl Detail {
    pub fn from_choice(choice: Option<&str>) -> Self {
        let (level, watching) = match choice {
            None => (Level::Full, true),
            Some("no" | "0") => (Level::Full, false),
            Some(_) => (Level::Plain, true),
        };
        Self { level, watching, gaps: Vec::new(), settling: PATIENCE, long_gaps: 0 }
    }

    /// For the shaders: 1 for a plain drawing, 0 for a full one.
    pub fn plain(&self) -> f32 {
        f32::from(u8::from(self.level > Level::Full))
    }

    /// Start measuring afresh.
    fn settle(&mut self) {
        self.gaps.clear();
        self.settling = PATIENCE;
    }

    /// Take in the time since the last picture; true when it was too slow for
    /// too long.
    fn too_slow(&mut self, gap: f32) -> bool {
        if gap > INTERRUPTION {
            self.settle();
            self.long_gaps += 1;
            return self.long_gaps >= LONG_GAPS;
        }
        self.long_gaps = 0;
        if self.settling > 0.0 {
            self.settling -= gap / 1000.0;
            return false;
        }
        self.gaps.push(gap);
        if self.gaps.iter().sum::<f32>() < PATIENCE * 1000.0 {
            return false;
        }
        self.gaps.sort_by(f32::total_cmp);
        let middle = self.gaps[self.gaps.len() / 2];
        self.gaps.clear();
        middle > TOO_SLOW
    }
}

impl Default for Detail {
    fn default() -> Self {
        #[cfg(target_arch = "wasm32")]
        let choice = crate::web::query_value("plain");
        #[cfg(not(target_arch = "wasm32"))]
        let choice = std::env::var("CC_PLAIN").ok();
        Self::from_choice(choice.as_deref())
    }
}

/// Step down when play is too slow.
pub fn watch_speed(
    time: Res<Time<Real>>,
    campaign: Res<CampaignState>,
    loading: Option<Res<LoadingTracker>>,
    mut detail: ResMut<Detail>,
) {
    let detail = detail.bypass_change_detection();
    if !detail.watching || detail.level == Level::Sparse {
        return;
    }
    let playing = matches!(campaign.phase, CampaignPhase::InMission | CampaignPhase::Inactive);
    if !playing || loading.is_some_and(|l| !l.complete) {
        detail.settle();
        return;
    }
    if detail.too_slow(time.delta_secs() * 1000.0) {
        let level = if detail.level == Level::Full { Level::Plain } else { Level::Sparse };
        info!("Pictures come too slowly: the map is drawn {level:?} from here on");
        detail.level = level;
        detail.settle();
        detail.long_gaps = 0;
    }
}

/// Bring what is on the screen to the level, whenever either changes.
pub fn apply_detail(
    mut commands: Commands,
    detail: Res<Detail>,
    mut shown: Local<Option<Level>>,
    windows: Query<&Window>,
    mut cameras: Query<&mut Msaa, With<Camera2d>>,
    mut grounds: ResMut<Assets<GroundMaterial>>,
    mut fogs: ResMut<Assets<FogMaterial>>,
    scatter: Query<Entity, With<Scatter>>,
) {
    // Screens this sharp need no smoothing of edges, and it is the dearest there.
    let sharp = windows.iter().any(|w| w.scale_factor() > 1.4);
    let smoothing = if sharp || detail.level > Level::Full { Msaa::Off } else { Msaa::Sample4 };
    for mut msaa in cameras.iter_mut() {
        msaa.set_if_neq(smoothing);
    }
    let before = shown.replace(detail.level).unwrap_or(Level::Full);
    if before == detail.level {
        return;
    }
    for (_, ground) in grounds.iter_mut() {
        ground.set_plain(true);
    }
    for (_, fog) in fogs.iter_mut() {
        fog.set_plain(true);
    }
    if detail.level == Level::Sparse && !scatter.is_empty() {
        for entity in scatter.iter() {
            commands.entity(entity).despawn();
        }
        commands.run_system_cached(spawn_scatter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Play `seconds` at a steady time from picture to picture.
    fn play(detail: &mut Detail, gap: f32, seconds: f32) -> bool {
        (0..(seconds * 1000.0 / gap) as u32).any(|_| detail.too_slow(gap))
    }

    #[test]
    fn a_slow_computer_steps_down_and_a_quick_one_does_not() {
        assert!(!play(&mut Detail::from_choice(None), 16.7, 60.0));
        assert!(play(&mut Detail::from_choice(None), 33.3, 7.0));
        assert!(!play(&mut Detail::from_choice(None), 33.3, 5.0), "not before it lasted");
    }

    #[test]
    fn hitches_and_a_hidden_page_are_not_slowness() {
        let mut detail = Detail::from_choice(None);
        for _ in 0..20 {
            assert!(!play(&mut detail, 16.7, 1.0));
            assert!(!detail.too_slow(200.0), "a hitch");
        }
        assert!(!detail.too_slow(60_000.0), "the page was hidden");
        assert!(!play(&mut detail, 16.7, 10.0));
    }

    #[test]
    fn pictures_that_take_seconds_each_are_slowness() {
        // Regression: every one of them passed for a hidden page, so a computer
        // that draws without a graphics card kept the richest drawing.
        assert!(play(&mut Detail::from_choice(None), 2000.0, 20.0));
    }
}
