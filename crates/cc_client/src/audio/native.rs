//! Sounds through Bevy's own audio. A machine without a sound card plays the
//! same game in silence.

use std::collections::HashMap;
use std::io::Write;
use std::time::Duration;

use bevy::audio::{SpatialListener, Volume as Loudness};
use bevy::prelude::*;

use super::{Hear, MusicLevels, Outbox, Track};

/// Ears one unit to either side of the origin, sounds this far in front of
/// them: the nearest that Bevy's distance formula turns into a clean left and
/// right. In the middle that leaves 0.3 of the loudness, which `MIDDLE` returns.
const FRONT: f32 = 1.2;
const MIDDLE: f32 = 3.25;

pub(super) fn register(app: &mut App) {
    app.init_resource::<Files>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(SpatialListener::new(2.0));
        })
        .add_systems(PostUpdate, play.in_set(Hear::Play))
        // Not beside the engine, which begins in `PostUpdate` what was asked for: a sound
        // that was taken away while it was being started took the whole game down.
        .add_systems(Last, (give_up, music));
    if let Some(file) = std::env::var_os("CC_SOUND_LOG")
        .and_then(|path| std::fs::File::create(path).ok())
    {
        app.insert_resource(SoundLog(file))
            .add_systems(PostUpdate, write_log.after(Hear::Mix).before(Hear::Play));
    }
}

/// `CC_SOUND_LOG=<file>`: write down what is heard, for a machine that has no
/// loudspeaker. `tools/sound_log.py` turns the file into a recording.
#[derive(Resource)]
struct SoundLog(std::fs::File);

fn write_log(
    time: Res<Time<Real>>,
    out: Res<Outbox>,
    levels: Res<MusicLevels>,
    mut log: ResMut<SoundLog>,
) {
    let at = time.elapsed_secs();
    for sound in &out.0 {
        let _ = writeln!(log.0, "{at:.3} {} {:.4} {:.3} {:.2}", sound.file, sound.gain, sound.rate, sound.pan);
    }
    if levels.is_changed() {
        for (track, level) in Track::ALL.into_iter().zip(levels.0) {
            let _ = writeln!(log.0, "{at:.3} {} {:.4}", track.file(), level.unwrap_or(-1.0));
        }
    }
}

/// Loaded files by name, kept so that each is read once.
#[derive(Resource, Default)]
struct Files(HashMap<String, Handle<AudioSource>>);

impl Files {
    fn get(&mut self, name: &str, server: &AssetServer) -> Handle<AudioSource> {
        self.0
            .entry(name.to_string())
            .or_insert_with(|| server.load(format!("audio/{name}.mp3")))
            .clone()
    }
}

/// When a sound was asked for.
#[derive(Component)]
struct AskedAt(f32);

fn play(
    mut commands: Commands,
    time: Res<Time<Real>>,
    server: Res<AssetServer>,
    mut files: ResMut<Files>,
    mut out: ResMut<Outbox>,
) {
    for sound in out.0.drain(..) {
        commands.spawn((
            AudioPlayer(files.get(&sound.file, &server)),
            PlaybackSettings::DESPAWN
                .with_spatial(true)
                .with_volume(Loudness::Linear(sound.gain * MIDDLE))
                .with_speed(sound.rate),
            Transform::from_xyz(sound.pan * 0.75, 0.0, FRONT),
            AskedAt(time.elapsed_secs()),
        ));
    }
}

/// A sound that has not begun by now (its file is still loading, or there is no
/// sound card) would be out of place later.
fn give_up(
    mut commands: Commands,
    time: Res<Time<Real>>,
    waiting: Query<(Entity, &AskedAt), Without<SpatialAudioSink>>,
) {
    for (entity, asked) in &waiting {
        if time.elapsed_secs() - asked.0 > 0.4 {
            commands.entity(entity).despawn();
        }
    }
}

#[derive(Component)]
struct Music(Track);

fn music(
    mut commands: Commands,
    levels: Res<MusicLevels>,
    server: Res<AssetServer>,
    sources: Res<Assets<AudioSource>>,
    mut files: ResMut<Files>,
    mut playing: Query<(Entity, &Music, Option<&mut AudioSink>)>,
) {
    for (entity, music, sink) in &mut playing {
        match (levels.0[music.0 as usize], sink) {
            (None, _) => commands.entity(entity).despawn(),
            (Some(level), Some(mut sink)) => {
                sink.set_volume(Loudness::Linear(level));
                // In a paused game the piece waits where it is.
                if level == 0.0 && levels.0.iter().flatten().all(|l| *l == 0.0) {
                    sink.pause();
                } else {
                    sink.play();
                }
            }
            _ => {}
        }
    }
    let missing: Vec<(Track, Handle<AudioSource>)> = Track::ALL
        .into_iter()
        .filter(|t| levels.0[*t as usize].is_some() && !playing.iter().any(|(_, m, _)| m.0 == *t))
        .map(|t| (t, files.get(t.file(), &server)))
        .collect();
    // Pieces that keep time with each other begin in the same frame.
    if missing.iter().all(|(_, file)| sources.contains(file)) {
        for (track, file) in missing {
            commands.spawn((
                Music(track),
                AudioPlayer(file),
                PlaybackSettings {
                    start_position: Some(Duration::from_secs_f32(Track::LEAD)),
                    duration: Some(Duration::from_secs_f32(track.seconds())),
                    volume: Loudness::Linear(levels.0[track as usize].unwrap_or(0.0)),
                    ..PlaybackSettings::LOOP
                },
            ));
        }
    }
}
