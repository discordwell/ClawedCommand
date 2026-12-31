//! Which music plays and how loud. The back ends only follow [`MusicLevels`].

use bevy::prelude::*;

use cc_core::mutator::MissionMutator;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::GameState;

use super::{Hear, PlaySound, Sound, Volume};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Track {
    Menu,
    Calm,
    Fight,
    Strait,
}

impl Track {
    pub const ALL: [Self; 4] = [Self::Menu, Self::Calm, Self::Fight, Self::Strait];

    /// File name in `assets/audio/`, without `.mp3`.
    pub fn file(self) -> &'static str {
        match self {
            Self::Menu => "music_menu",
            Self::Calm => "music_calm",
            Self::Fight => "music_fight",
            Self::Strait => "music_strait",
        }
    }

    /// Length of the piece in seconds. Its file goes on with 0.6 s of its own
    /// beginning, so a player that repeats from [`Track::LEAD`] never meets the
    /// silence that mp3 puts at either end.
    pub fn seconds(self) -> f32 {
        if self == Self::Strait { 60.0 } else { 48.0 }
    }

    pub const LEAD: f32 = 0.2;
}

/// How loud each piece is now, in the order of [`Track::ALL`]; `None` is off.
/// `Calm` and `Fight` are two sides of one piece: they are on together and
/// keep time, and only their loudness trades places.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub struct MusicLevels(pub [Option<f32>; 4]);

/// How much fighting there is in view. Grows with every blow, fades by itself.
#[derive(Resource, Default)]
pub struct FightHeat {
    heat: f32,
    /// Seconds the fight music still goes on at least.
    hold: f32,
}

impl FightHeat {
    pub fn add(&mut self, blow: f32) {
        self.heat = (self.heat + blow).min(12.0);
    }

    /// Whether it is a fight, `dt` seconds later.
    fn cool(&mut self, dt: f32) -> bool {
        self.heat *= (-dt / 2.5).exp();
        self.hold = if self.heat > 2.5 { 6.0 } else { (self.hold - dt).max(0.0) };
        self.hold > 0.0
    }
}

pub(super) fn register(app: &mut App) {
    app.init_resource::<FightHeat>()
        .init_resource::<MusicLevels>()
        .add_systems(PostUpdate, follow_mood.in_set(Hear::Mix));
}

#[derive(Default)]
struct Fades {
    tracks: [f32; 4],
    /// Seconds the music still makes room for a fanfare.
    room: f32,
}

fn follow_mood(
    time: Res<Time<Real>>,
    campaign: Res<CampaignState>,
    game: Res<GameState>,
    volume: Res<Volume>,
    mut heat: ResMut<FightHeat>,
    mut sounds: MessageReader<PlaySound>,
    mut fades: Local<Fades>,
    mut levels: ResMut<MusicLevels>,
) {
    let dt = time.delta_secs().min(0.3);
    let fight = heat.cool(dt);
    let mood = match campaign.phase {
        CampaignPhase::MainMenu | CampaignPhase::WorldMap | CampaignPhase::ActTitleCard => Track::Menu,
        _ if is_dream(&campaign) => Track::Strait,
        CampaignPhase::InMission | CampaignPhase::Inactive if fight => Track::Fight,
        _ => Track::Calm,
    };
    if sounds.read().any(|s| matches!(s.sound, Sound::Victory | Sound::Defeat)) {
        fades.room = 2.6;
    }
    fades.room = (fades.room - dt).max(0.0);
    let paused = *game == GameState::Paused && !volume.just_changed(time.elapsed_secs());

    for (track, now) in Track::ALL.into_iter().zip(&mut fades.tracks) {
        let goal = if track == mood && !paused { 1.0 } else { 0.0 };
        // Into a fight at once, out of it slowly.
        let seconds = match (goal > *now, mood) {
            _ if paused => 0.25,
            (true, Track::Fight) => 0.8,
            (false, Track::Fight) => 1.2,
            (true, _) => 3.0,
            (false, _) => 2.0,
        };
        let step = dt / seconds;
        *now = if goal > *now { (*now + step).min(1.0) } else { (*now - step).max(0.0) };
    }

    let loudest = volume.music_gain() * if fades.room > 0.0 { 0.25 } else { 1.0 };
    let on = |track: Track| match track {
        Track::Calm | Track::Fight => {
            matches!(mood, Track::Calm | Track::Fight) || fades.tracks[1] + fades.tracks[2] > 0.0
        }
        _ => track == mood || fades.tracks[track as usize] > 0.0,
    };
    let mut next = [None; 4];
    for (i, track) in Track::ALL.into_iter().enumerate() {
        // A sine keeps the sum of two crossing pieces equally loud.
        let level = (fades.tracks[i] * std::f32::consts::FRAC_PI_2).sin() * loudest;
        // Muted music is off, so that it costs nothing.
        next[i] = (on(track) && loudest > 0.0).then_some(level);
    }
    levels.set_if_neq(MusicLevels(next));
}

fn is_dream(campaign: &CampaignState) -> bool {
    campaign.current_mission.as_ref().is_some_and(|m| {
        m.mutators.iter().any(|mu| matches!(mu, MissionMutator::DreamSequence { .. }))
    })
}
