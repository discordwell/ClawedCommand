//! Hands the page what belongs on the poster, and the place for it.

use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::ui::{CalculatedClip, UiGlobalTransform, UiSystems};
use wasm_bindgen::prelude::*;

use cc_sim::ai::fsm::AiDifficulty;
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::resources::{GameState, SimClock};

use super::album::{Album, Eye, SIDE, Scene, WIDEST, blank, eye_on};
use super::replay::{Clip, Stage, Tape, clear_the_stage};
use super::watch::{Battle, SECOND};
use super::{PosterPlace, fun, over};
use crate::skirmish::{SkirmishSetup, army_name};
use crate::ui::portraits::{Portrait, key_of_speaker, resolve};

/// The functions of `site/play/moment.js`.
#[wasm_bindgen]
extern "C" {
    /// Make the poster from its words (JSON) and the pixels of a square picture.
    #[wasm_bindgen(js_namespace = ccMoment, js_name = make, catch)]
    fn js_make(words: &str, pixels: &[u8], side: u32) -> Result<(), JsValue>;
    /// Begin to play it, the best moment as it comes with `frame`, until `cut`.
    /// False while the poster is not ready.
    #[wasm_bindgen(js_namespace = ccMoment, js_name = play, catch)]
    fn js_play() -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = ccMoment, js_name = frame, catch)]
    fn js_frame(pixels: &[u8], width: u32, height: u32) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = ccMoment, js_name = cut, catch)]
    fn js_cut() -> Result<(), JsValue>;
    /// Show it here, in pixels of the page; no wider than nothing hides it. Above
    /// `from` and below `to` a card that scrolls has cut it off.
    #[wasm_bindgen(js_namespace = ccMoment, js_name = place, catch)]
    fn js_place(left: f32, top: f32, width: f32, height: f32, from: f32, to: f32) -> Result<(), JsValue>;
}

/// The letters of the game, for what the page draws itself.
#[wasm_bindgen]
pub fn cc_font() -> Vec<u8> {
    crate::renderer::fonts::UI_FONT_DATA.to_vec()
}

/// How far the poster of this battle is.
#[derive(Resource, Default)]
enum Poster {
    #[default]
    None,
    /// The battle is over; for so long the last loss may still become a picture.
    Waiting(f32),
    /// Its picture comes from the graphics card.
    Reading { ask: Entity, words: String, scene: Scene, clip: Clip },
    /// The page has it and waits for the card.
    Made { scene: Scene, clip: Clip },
    /// The best moment plays.
    Playing { scene: Scene, film: Handle<Image>, next: f32 },
    Done,
}

/// The last house falls in the same moment the battle ends.
const LAST_LOSS_SECS: f32 = 0.7;
/// The film on the poster, in pixels, and its pictures per second.
const FILM: UVec2 = UVec2::new(704, 448);
const FILM_RATE: f32 = 30.0;
/// The order and its answer are read before anything moves, in steps of the simulation.
const READING_STEPS: u32 = 24;

pub fn register(app: &mut App) {
    app.init_resource::<Poster>()
        .add_systems(First, ask_once)
        .add_systems(Update, (make_poster, play_it).chain())
        .add_systems(SpawnScene, film_it)
        .add_systems(PostUpdate, place_poster.after(UiSystems::PostLayout))
        .add_observer(hand_over);
}

fn make_poster(
    mut commands: Commands,
    time: Res<Time<Real>>,
    game: Res<GameState>,
    campaign: Res<CampaignState>,
    clock: Res<SimClock>,
    setup: Res<SkirmishSetup>,
    battle: Res<Battle>,
    tape: Res<Tape>,
    mut album: ResMut<Album>,
    camera: Query<&Transform, (With<Camera2d>, Without<Eye>)>,
    mut poster: ResMut<Poster>,
    mut places: Query<&mut Node, With<PosterPlace>>,
) {
    let Some(won) = over(&game, &campaign) else {
        if !matches!(*poster, Poster::None) {
            *poster = Poster::None;
            commands.insert_resource(Stage::default());
            open_places(&mut places, false);
        }
        return;
    };
    match *poster {
        Poster::None => {
            // Scenes in which nobody fights and nobody is told anything leave nothing to show.
            if album.stills.is_empty() && !album.waits() && battle.orders.is_empty() {
                return;
            }
            open_places(&mut places, true);
            *poster = Poster::Waiting(LAST_LOSS_SECS);
        }
        Poster::Waiting(left) if left > 0.0 || album.waits() => {
            *poster = Poster::Waiting(left - time.delta_secs().min(0.1));
        }
        Poster::Waiting(_) => {
            let order = fun::funniest(&battle.orders);
            let Some(still) = fun::best_still(&album.stills, order) else {
                // Orders but no fight: what one looks at now.
                if let Ok(eye) = camera.single() {
                    let at = eye.translation.truncate();
                    album.wish(Scene { tick: clock.tick, at, across: WIDEST, worth: 1.0, alone: None });
                }
                return;
            };
            let mut words = fun::choose(&battle, &album.stills, won);
            words.won = won;
            let secs = clock.tick / SECOND;
            words.time = format!("{}:{:02}", secs / 60, secs % 60);
            words.face = face_of(&battle, if words.answered_by.is_empty() { &words.by } else { &words.answered_by });
            words.place = match &campaign.current_mission {
                Some(mission) if campaign.phase != CampaignPhase::Inactive => mission.name.clone(),
                _ => {
                    let level = match setup.difficulty {
                        AiDifficulty::Easy => "easy",
                        AiDifficulty::Medium => "normal",
                        AiDifficulty::Hard => "hard",
                    };
                    format!("{} vs {}, {level}", army_name(setup.mine), army_name(setup.enemy))
                }
            };
            let Ok(words) = serde_json::to_string(&words) else { return };
            let clip = if still.clip.is_empty() { tape.around(still.scene.tick) } else { still.clip.clone() };
            let ask = commands.spawn(Readback::texture(still.image.clone())).id();
            *poster = Poster::Reading { ask, words, scene: still.scene.clone(), clip };
        }
        _ => {}
    }
}

/// The picture of whoever speaks, if there is one.
fn face_of(battle: &Battle, speaker: &str) -> String {
    let known = battle.spoken.iter().find(|s| s.speaker == speaker && !s.portrait.is_empty());
    let key = known.map(|s| s.portrait.clone()).or_else(|| key_of_speaker(speaker));
    match key.map(|k| resolve(&k)) {
        Some(Portrait::File(file)) if file.contains('/') => file.into(),
        Some(Portrait::File(file)) => format!("portraits/{file}"),
        _ => String::new(),
    }
}

/// Once the card is up, the best moment plays on it.
fn play_it(
    mut commands: Commands,
    time: Res<Time<Real>>,
    window: Single<&Window>,
    mut poster: ResMut<Poster>,
    mut images: ResMut<Assets<Image>>,
    stage: Res<Stage>,
    places: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<PosterPlace>>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
) {
    match &mut *poster {
        Poster::Made { scene, clip } => {
            let card = places.iter().find(|(node, _, seen)| seen.get() && node.size().x > 1.0);
            let Some((_, place, _)) = card else { return };
            if clip.is_empty() {
                *poster = Poster::Done;
                return;
            }
            if !js_play().unwrap_or(false) {
                return;
            }
            // On the map it plays behind the poster, where nobody reads.
            let (eye, projection) = &mut *camera;
            if let Projection::Orthographic(lens) = projection {
                let off = place.translation / window.scale_factor() - window.size() / 2.0;
                eye.translation.x = scene.at.x - off.x * lens.scale;
                eye.translation.y = scene.at.y + off.y * lens.scale;
            }
            commands.run_system_cached(clear_the_stage);
            commands.insert_resource(Stage::play(std::mem::take(clip), READING_STEPS));
            let film = images.add(blank(FILM.x, FILM.y));
            *poster = Poster::Playing { scene: scene.clone(), film, next: 0.0 };
        }
        Poster::Playing { next, .. } => {
            *next -= time.delta_secs();
            if stage.is_over() {
                let _ = js_cut();
                *poster = Poster::Done;
            }
        }
        _ => {}
    }
}

fn film_it(
    mut commands: Commands,
    mut poster: ResMut<Poster>,
    stage: Res<Stage>,
    game: Query<(&Transform, &Msaa), (With<Camera2d>, Without<Eye>)>,
) {
    let Poster::Playing { scene, film, next } = &mut *poster else { return };
    let Ok((eye, msaa)) = game.single() else { return };
    if *next > 0.0 || stage.hold > 3 {
        return;
    }
    *next = (*next + 1.0 / FILM_RATE).max(0.0);
    commands.spawn(eye_on(scene, FILM.y as f32 / FILM.x as f32, film.clone(), eye.translation.z, *msaa));
    commands.spawn(Readback::texture(film.clone()));
}

/// Who asks for a picture would get it again and again.
fn ask_once(mut commands: Commands, asked: Query<Entity, With<Readback>>) {
    for ask in &asked {
        commands.entity(ask).despawn();
    }
}

/// A picture has come from the graphics card.
fn hand_over(picture: On<ReadbackComplete>, mut poster: ResMut<Poster>, mut places: Query<&mut Node, With<PosterPlace>>) {
    match &mut *poster {
        Poster::Reading { ask, words, scene, clip } if *ask == picture.entity => {
            if let Err(e) = js_make(words, &picture.data, SIDE) {
                warn!("No poster: {e:?}");
                open_places(&mut places, false);
                *poster = Poster::Done;
                return;
            }
            *poster = Poster::Made { scene: scene.clone(), clip: std::mem::take(clip) };
        }
        Poster::Playing { .. } => {
            let _ = js_frame(&picture.data, FILM.x, FILM.y);
        }
        _ => {}
    }
}

fn open_places(places: &mut Query<&mut Node, With<PosterPlace>>, open: bool) {
    for mut node in places.iter_mut() {
        node.display = if open { Display::Flex } else { Display::None };
    }
}

/// Keep the page's poster where the card has left room for it.
fn place_poster(
    window: Single<&Window>,
    places: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&CalculatedClip>), With<PosterPlace>>,
    mut shown: Local<[f32; 6]>,
) {
    let on_page = 1.0 / window.scale_factor();
    let now = places
        .iter()
        .find(|(node, _, seen, _)| seen.get() && node.size().x > 1.0)
        .map_or([0.0; 6], |(node, at, _, clip)| {
            let size = node.size() * on_page;
            let corner = at.translation * on_page - size / 2.0;
            let (from, to) = clip.map_or((0.0, window.height()), |c| (c.clip.min.y * on_page, c.clip.max.y * on_page));
            [corner.x, corner.y, size.x, size.y, from, to]
        });
    if now != *shown {
        *shown = now;
        let [left, top, width, height, from, to] = now;
        let _ = js_place(left, top, width, height, from, to);
    }
}
