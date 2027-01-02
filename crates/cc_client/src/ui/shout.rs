//! What somebody yells stands large over the army while it is yelled, grows
//! with how loud it is, and bursts over the field when it is obeyed. What
//! nobody understood falls down. The first mission asks for the first yell
//! here too, with the button beside the words.

use bevy::prelude::*;
use bevy::time::Real;
use bevy::ui::UiScale;

use cc_core::commands::EntityId;
use cc_core::components::{Dead, Owner, WaveMember};
use cc_core::mission::{GuideMark, GuideStep};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_voice::events::{VoiceOutcome, Volume};
use cc_voice::status::{Activity, Availability, MicMode};
use cc_voice::words::read::{heard_of, is_somebody, tokens};
use cc_voice::words::world::Meant;
use cc_voice::{VoiceScene, VoiceSet, VoiceStatus};

use crate::LOCAL_PLAYER;
use crate::renderer::camera::View;
use crate::renderer::ears::YELL;
use crate::renderer::hits::Shake;
use crate::renderer::mark_images::MarkImages;
use crate::renderer::vfx::Particle;
use crate::setup::UnitMesh;
use crate::ui::command_line::{BarButton, CommandLine, TalkNotice};
use crate::ui::kit::{self, Fit};
use crate::ui::stage::InScene;

/// The size of the letters in a usual window and in a small one.
const LETTERS: f32 = 50.0;
const LETTERS_SMALL: f32 = 32.0;
/// More words than anybody yells.
const WORDS: usize = 14;
const BARS: usize = 15;
/// A new word is a moment too large.
const POP_SECS: f32 = 0.2;
/// How long the order stands there when it is obeyed, and more for each word.
const STANDS_SECS: f32 = 0.5;
const STANDS_A_WORD: f32 = 0.08;
const FLIES_SECS: f32 = 0.55;

const KNOWN: Color = Color::srgb(1.0, 1.0, 1.0);
const SOMEBODY: Color = Color::srgb(1.0, 0.84, 0.32);
const STRANGE: Color = Color::srgb(0.66, 0.72, 0.78);
const LOST: Color = Color::srgb(1.0, 0.66, 0.42);
const WHISPERED: Color = Color::srgb(0.70, 0.84, 1.0);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Stands {
    #[default]
    Nothing,
    /// Somebody speaks.
    Grows,
    /// Obeyed, or answered: it stands, and flies apart.
    Bursts(Volume),
    /// Not understood: it drops.
    Falls,
}

/// The words over the army.
#[derive(Resource, Default)]
struct Shout {
    stands: Stands,
    since: f32,
    words: Vec<(String, f32)>,
    /// How loud, smoothed, and lately.
    loud: f32,
    lately: [f32; BARS],
    step: f32,
    at: Option<Vec2>,
    /// How long it is already loud, for the cry itself before there are words.
    cries: f32,
}

#[derive(Component)]
struct ShoutRoot;
#[derive(Component)]
struct ShoutWord(usize);
/// One bar of the meter.
#[derive(Component)]
pub struct LoudBar(pub usize);
#[derive(Component)]
struct Meter;
/// What stands under the meter: whom to allow what, and where the sound goes.
#[derive(Component)]
struct MeterText;

#[derive(Component)]
struct Invite;
#[derive(Component)]
struct InviteWords;
#[derive(Component)]
struct InviteHow;
#[derive(Component)]
struct InviteNote;
#[derive(Component)]
struct Pulses;

pub struct ShoutPlugin;

impl Plugin for ShoutPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shout>()
            .add_systems(Startup, (spawn_words, spawn_invite))
            .add_systems(Update, (listen, place, draw_words, draw_meter, (invite, look_at_both)).chain().after(VoiceSet::Report));
    }
}

fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::splat(3.0), color: Color::srgba(0.02, 0.03, 0.06, 0.92) }
}

fn spawn_words(mut commands: Commands) {
    commands
        .spawn((
            ShoutRoot,
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                ..default()
            },
            UiTransform::default(),
            Visibility::Hidden,
            // Over the map and its marks, under every panel.
            ZIndex(42),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(20.0),
                    max_width: Val::Percent(100.0),
                    ..default()
                },
            ))
            .with_children(|row| {
                for i in 0..WORDS {
                    row.spawn((
                        ShoutWord(i),
                        kit::Letters(LETTERS, LETTERS_SMALL),
                        kit::label("", LETTERS, KNOWN),
                        shadow(),
                        Node { display: Display::None, ..default() },
                        UiTransform::default(),
                    ));
                }
            });
            root.spawn((
                Meter,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(kit::PANEL.with_alpha(0.72)),
            ))
            .with_children(|meter| {
                meter.spawn(bars(26.0)).with_children(|row| one_by_one(row, 6.0));
                meter.spawn((MeterText, kit::label("", 15.0, kit::INK), TextLayout::new_with_justify(Justify::Center)));
            });
        });
}

/// A row of bars that stand as high as somebody was loud lately.
pub fn bars(high: f32) -> impl Bundle {
    Node { height: Val::Px(high), column_gap: Val::Px(3.0), align_items: AlignItems::Center, ..default() }
}

pub fn one_by_one(row: &mut ChildSpawnerCommands, wide: f32) {
    for i in 0..BARS {
        row.spawn((
            LoudBar(i),
            Node { width: Val::Px(wide), height: Val::Percent(12.0), border_radius: BorderRadius::all(Val::Px(wide * 0.5)), ..default() },
            BackgroundColor(kit::ACCENT),
        ));
    }
}

/// The screen place of a point of the map, in the units of the screens.
fn on_screen(at: Vec3, camera: (&Camera, &GlobalTransform), scale: f32) -> Option<Vec2> {
    camera.0.world_to_viewport(camera.1, at).ok().map(|p| p / scale)
}

fn listen(
    status: Res<VoiceStatus>,
    meant: Res<Meant>,
    scene: Res<VoiceScene>,
    time: Res<Time<Real>>,
    mut outcomes: MessageReader<VoiceOutcome>,
    mut shake: Option<ResMut<Shake>>,
    mut shout: ResMut<Shout>,
) {
    let now = time.elapsed_secs();
    let shout = &mut *shout;
    let dt = time.delta_secs();
    let loud = status.loudness.unwrap_or(0.0);
    shout.loud += (loud - shout.loud) * (dt * if loud > shout.loud { 18.0 } else { 5.0 }).min(1.0);
    shout.step += dt;
    while shout.step > 0.05 {
        shout.step = (shout.step - 0.05).min(0.2);
        shout.lately.rotate_left(1);
        shout.lately[BARS - 1] = loud;
    }
    let rts = *scene == VoiceScene::Rts;
    if !rts {
        outcomes.clear();
        shout.stands = Stands::Nothing;
        return;
    }
    let speaks = status.activity == Activity::Listening;
    let partial = status.partial.as_deref().unwrap_or_default();
    // A new sentence takes the place of the last one.
    if speaks && (!partial.is_empty() || !matches!(shout.stands, Stands::Bursts(_) | Stands::Falls)) {
        if shout.stands != Stands::Grows {
            (shout.stands, shout.since) = (Stands::Grows, now);
            shout.words.clear();
            shout.cries = 0.0;
        }
        if !partial.is_empty() {
            // As he understands it: "hissers", though "he says" was heard.
            shout.say(&meant.words, now);
        } else if shout.words.is_empty() || shout.cries > 0.0 {
            shout.cry(loud, dt, now);
        }
    } else if shout.stands == Stands::Grows && !speaks && partial.is_empty() && now > shout.since + 0.2 {
        shout.stands = Stands::Nothing;
    }
    for heard in outcomes.read() {
        let echo = &heard.echo;
        // What is typed is read by who typed it, unless he yells.
        if echo.typed && echo.volume != Volume::Yelled || heard.text.trim().is_empty() {
            continue;
        }
        let text = echo.meant.as_ref().unwrap_or(&heard.text);
        shout.words.clear();
        let text = match echo.volume {
            Volume::Yelled => format!("{}!", text.trim_end_matches(['.', '!', '?']).to_uppercase()),
            _ => text.to_lowercase(),
        };
        shout.say(&text, now - POP_SECS);
        shout.stands = if heard.result.is_ok() || echo.antic.is_none() && !echo.who.is_empty() { Stands::Bursts(echo.volume) } else { Stands::Falls };
        shout.since = now;
        if echo.volume == Volume::Yelled && let Some(shake) = shake.as_mut() {
            shake.by(0.9);
        }
    }
    let over = match shout.stands {
        Stands::Bursts(_) => shout.stays() + FLIES_SECS,
        Stands::Falls => shout.stays() + 0.9,
        _ => f32::INFINITY,
    };
    if now > shout.since + over {
        shout.stands = Stands::Nothing;
        shout.words.clear();
    }
}

impl Shout {
    /// So long the finished words stand still.
    fn stays(&self) -> f32 {
        STANDS_SECS + STANDS_A_WORD * self.words.len() as f32
    }

    /// Words come a moment after the voice. Until then the cry itself grows.
    fn cry(&mut self, loud: f32, dt: f32, now: f32) {
        if loud > YELL - 0.08 {
            self.cries += dt * 9.0 * loud;
        }
        if self.cries >= 1.0 {
            let long = "A".repeat((self.cries as usize).clamp(1, 12));
            match self.words.first_mut() {
                Some((word, _)) => *word = long,
                None => self.words.push((long, now)),
            }
        }
    }

    /// The words so far; those that are new, or other ones now, come in.
    fn say(&mut self, text: &str, now: f32) {
        self.cries = 0.0;
        let words: Vec<&str> = text.split_whitespace().take(WORDS).collect();
        self.words.truncate(words.len());
        for (i, word) in words.into_iter().enumerate() {
            match self.words.get_mut(i) {
                Some((old, since)) if old != word => (*old, *since) = (word.to_string(), now),
                Some(_) => {}
                None => self.words.push((word.to_string(), now)),
            }
        }
    }
}

/// Over those who are meant, or the army, where that leaves the words in view.
#[allow(clippy::too_many_arguments)]
fn place(
    mut commands: Commands,
    time: Res<Time<Real>>,
    meant: Res<Meant>,
    fit: Res<Fit>,
    scale: Res<UiScale>,
    window: Single<&Window>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    units: Query<(Entity, &GlobalTransform, &Owner), (With<UnitMesh>, Without<Dead>)>,
    images: Option<Res<MarkImages>>,
    mut shout: ResMut<Shout>,
    mut root: Single<(&mut Node, &mut Visibility, &ComputedNode, &UiTransform), With<ShoutRoot>>,
    mut rang: Local<f32>,
) {
    let up = shout.stands != Stands::Nothing;
    kit::show(&mut root.1, up);
    if !up {
        shout.at = None;
        return;
    }
    let Ok(camera) = camera.single() else { return };
    let size = Vec2::new(window.width(), window.height()) / scale.0;
    let mine = || units.iter().filter(|(_, _, owner)| owner.player_id == LOCAL_PLAYER);
    let middle = |only: bool| {
        let there: Vec<(Vec2, Vec2)> = mine()
            .filter(|(e, ..)| !only || meant.who.contains(&EntityId(e.to_bits())))
            .filter_map(|(_, at, _)| Some((on_screen(at.translation(), camera, scale.0)?, at.translation().truncate())))
            .filter(|(p, _)| p.cmpge(Vec2::ZERO).all() && p.cmple(size).all())
            .collect();
        let n = there.len() as f32;
        (n > 0.0).then(|| (there.iter().map(|(p, _)| p).sum::<Vec2>() / n, there.iter().map(|(_, p)| p).sum::<Vec2>() / n))
    };
    let over = if meant.who.is_empty() { None } else { middle(true) }.or_else(|| middle(false));
    let free = fit.free(&window);
    let (top, high) = ((size.y * 0.5 * scale.0 - free.middle.y - free.size.y * 0.5) / scale.0, free.size.y / scale.0);
    // Held sideways the goal stands over the map.
    let top = if fit.low { top + 44.0 } else { top };
    let wide = (size.x * if fit.small() { 0.94 } else { 0.84 }).min(1150.0);
    // They are larger than they are laid out.
    let tall = root.2.size().y * root.2.inverse_scale_factor() * root.3.scale.y.max(1.0);
    let army = over.map_or(size * 0.5, |(p, _)| p);
    let want = Vec2::new(
        army.x.clamp(wide * 0.5, (size.x - wide * 0.5).max(wide * 0.5)),
        // The words above their heads and not on them.
        (army.y - 96.0 - tall * 0.5).clamp(top + tall * 0.5 + 8.0, (top + high * 0.72).max(top + tall * 0.5 + 8.0)),
    );
    let step = (time.delta_secs() * 7.0).min(1.0);
    let at = shout.at.map_or(want, |at| at + (want - at) * step);
    shout.at = Some(at);
    let laid = root.2.size().y * root.2.inverse_scale_factor();
    let node = &mut root.0;
    let (left, top) = (Val::Px((at.x - wide * 0.5).round()), Val::Px((at.y - laid * 0.5).round()));
    if node.width != Val::Px(wide) || node.left != left || node.top != top {
        (node.width, node.left, node.top) = (Val::Px(wide), left, top);
    }
    // Rings run over the ground from who was told.
    if let (Stands::Bursts(volume), Some((_, ground)), Some(images)) = (shout.stands, over, images)
        && *rang != shout.since
    {
        *rang = shout.since;
        let (rings, far, color) = match volume {
            Volume::Yelled => (3, 900.0, SOMEBODY),
            Volume::Said => (1, 420.0, kit::ACCENT),
            Volume::Whispered => (0, 0.0, WHISPERED),
        };
        for i in 0..rings {
            let wide = far * (1.0 - 0.22 * i as f32);
            commands.spawn((
                Particle::still(0.75 + 0.12 * i as f32, 0.08, 1.0).fading(0.75, 0.0),
                Sprite { image: images.wave.clone(), color, custom_size: Some(Vec2::new(wide, wide * 0.5)), ..default() },
                Transform::from_translation(ground.extend(0.03)).with_scale(Vec3::splat(0.08)),
            ));
        }
    }
}

/// 0 to 1 with a little too much in between.
fn pop(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * u * u * u + 1.7 * u * u
}

/// A number of its own for every word, -1 to 1.
fn of_its_own(i: usize, salt: u32) -> f32 {
    let h = (i as u32 + 1).wrapping_mul(0x9E37_79B1).wrapping_add(salt).wrapping_mul(0x85EB_CA77);
    (h >> 16) as f32 / 32768.0 - 1.0
}

fn draw_words(
    time: Res<Time<Real>>,
    shout: Res<Shout>,
    fit: Res<Fit>,
    mut root: Single<&mut UiTransform, (With<ShoutRoot>, Without<ShoutWord>)>,
    mut words: Query<(&ShoutWord, &mut Text, &mut TextColor, &mut TextShadow, &mut Node, &mut UiTransform), Without<ShoutRoot>>,
) {
    if shout.stands == Stands::Nothing {
        return;
    }
    let now = time.elapsed_secs();
    let age = now - shout.since;
    let after = (age - shout.stays()) / FLIES_SECS;
    let yells = shout.loud > YELL;
    let size = match shout.stands {
        Stands::Grows => 0.62 + 0.85 * shout.loud.max(0.25),
        Stands::Bursts(Volume::Yelled) => 1.3 + 0.35 * (1.0 - (age / 0.18).min(1.0)),
        Stands::Bursts(Volume::Said) => 0.95 + 0.25 * (1.0 - (age / 0.18).min(1.0)),
        Stands::Bursts(Volume::Whispered) => 0.66,
        _ => 0.85,
    };
    // A long sentence has no room to grow.
    let long: usize = shout.words.iter().map(|(w, _)| w.len() + 1).sum();
    let size = size.min(if long > 34 || fit.small() { 1.12 } else { 1.6 });
    let trembles = if yells && shout.stands == Stands::Grows { Vec2::new((now * 83.0).sin(), (now * 97.0).cos()) * 3.0 } else { Vec2::ZERO };
    root.scale = Vec2::splat(size);
    root.translation = Val2::px(trembles.x, trembles.y);
    let many = shout.words.len() as f32;
    for (ShoutWord(i), mut text, mut color, mut shadow, mut node, mut at) in &mut words {
        let Some((word, since)) = shout.words.get(*i) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        let written = match shout.stands {
            Stands::Grows if yells => word.to_uppercase(),
            _ => word.clone(),
        };
        kit::put(&mut text, &written);
        let plain = tokens(word).into_iter().next().unwrap_or_default();
        let ink = match shout.stands {
            Stands::Falls => LOST,
            Stands::Bursts(Volume::Whispered) => WHISPERED,
            Stands::Bursts(Volume::Yelled) => SOMEBODY,
            _ if shout.cries > 0.0 && word.starts_with('A') && word.trim_start_matches('A').is_empty() => SOMEBODY,
            _ if is_somebody(&plain) => SOMEBODY,
            Stands::Bursts(_) => KNOWN,
            _ if heard_of(&plain) => KNOWN,
            _ => STRANGE,
        };
        let fresh = pop((now - since) / POP_SECS);
        let mut scale = 0.4 + 0.6 * fresh;
        let (mut moved, mut turn, mut seen) = (Vec2::ZERO, 0.0, 1.0);
        match shout.stands {
            Stands::Bursts(volume) if after > 0.0 => {
                let t = after.min(1.0);
                let out = 1.0 - (1.0 - t) * (1.0 - t);
                let side = if many > 1.0 { 2.0 * *i as f32 / (many - 1.0) - 1.0 } else { of_its_own(*i, 5) * 0.4 };
                let force = match volume { Volume::Yelled => 1.0, Volume::Said => 0.5, Volume::Whispered => 0.12 };
                moved = Vec2::new(side * 330.0, -130.0 - 90.0 * of_its_own(*i, 9).abs()) * out * force;
                turn = of_its_own(*i, 3) * 0.9 * out * force;
                scale *= 1.0 + 0.9 * out * force;
                seen = 1.0 - t * t;
            }
            Stands::Falls => {
                let t = ((age - shout.stays() * 0.6 - 0.05 * *i as f32) / 0.9).clamp(0.0, 1.0);
                moved = Vec2::new((now * 40.0).sin() * 4.0 * (1.0 - (age / 0.3).min(1.0)), 260.0 * t * t);
                turn = of_its_own(*i, 7) * 1.3 * t;
                seen = 1.0 - t * t;
            }
            _ => {}
        }
        at.scale = Vec2::splat(scale);
        at.rotation = Rot2::radians(turn);
        at.translation = Val2::px(moved.x, moved.y);
        color.0 = ink.with_alpha(seen);
        shadow.color = Color::srgba(0.02, 0.03, 0.06, 0.92 * seen);
    }
}

fn draw_meter(
    status: Res<VoiceStatus>,
    shout: Res<Shout>,
    notice: Res<TalkNotice>,
    mut meter: Single<&mut Node, (With<Meter>, Without<LoudBar>)>,
    text: Single<(&mut Text, &mut Node), (With<MeterText>, Without<LoudBar>, Without<Meter>)>,
    mut bars: Query<(&LoudBar, &mut Node, &mut BackgroundColor), Without<Meter>>,
) {
    let on = shout.stands == Stands::Grows && (status.mode != MicMode::OpenMic || !shout.words.is_empty());
    let want = if on { Display::Flex } else { Display::None };
    if meter.display != want {
        meter.display = want;
    }
    let listening = status.activity == Activity::Listening;
    if !listening && !on {
        return;
    }
    for (LoudBar(i), mut node, mut color) in &mut bars {
        // Where nobody can tell how loud it is, the bars move while words come.
        let high = match status.loudness {
            Some(_) => shout.lately[*i],
            None if shout.words.is_empty() => 0.0,
            None => 0.35 + 0.3 * of_its_own(*i, shout.words.len() as u32),
        };
        node.height = Val::Percent((12.0 + 88.0 * high).min(100.0).round());
        color.0 = if high > YELL { kit::GOLD } else { kit::ACCENT };
    }
    let line = match &notice.goes_to {
        Some(maker) if notice.asks => format!("Allow the microphone, then yell.\n{maker} writes down what you say."),
        None if notice.asks => "Allow the microphone, then yell.".into(),
        Some(maker) => format!("{maker} writes down what you say."),
        None if shout.words.is_empty() => "Yell!".into(),
        None => String::new(),
    };
    let (mut text, mut node) = text.into_inner();
    let want = if line.is_empty() { Display::None } else { Display::Flex };
    if node.display != want {
        node.display = want;
    }
    kit::put(&mut text, &line);
}

// ---------------------------------------------------------------------------
// The first yell
// ---------------------------------------------------------------------------

fn spawn_invite(mut commands: Commands) {
    commands.spawn((Invite, kit::strip(44), Visibility::Hidden)).with_children(|strip| {
        strip
            .spawn((
                Node {
                    column_gap: Val::Px(18.0),
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(14.0)),
                    ..default()
                },
                BackgroundColor(kit::PANEL),
                BorderColor::all(kit::GOLD),
            ))
            .with_children(|panel| {
                panel.spawn((
                    BarButton::Talk,
                    Pulses,
                    Button,
                    Node {
                        width: Val::Px(104.0),
                        height: Val::Px(74.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 0.0,
                        border_radius: BorderRadius::all(Val::Px(12.0)),
                        ..default()
                    },
                    UiTransform::default(),
                    BackgroundColor(kit::BUTTON_MAIN),
                    children![
                        kit::label("YELL", 24.0, kit::INK),
                        (kit::KeyName, kit::label("hold Space", 13.0, kit::INK)),
                    ],
                ));
                panel.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|lines| {
                    lines.spawn((InviteHow, kit::label("", 16.0, kit::INK)));
                    lines.spawn((InviteWords, kit::Letters(34.0, 24.0), kit::label("", 34.0, kit::GOLD)));
                    lines.spawn((InviteNote, kit::label("", 13.0, kit::FAINT)));
                });
            });
    });
}

/// What one is to yell now, and at which step of which mission.
fn asked(campaign: Option<&CampaignState>) -> Option<(&GuideStep, (u64, usize))> {
    let campaign = campaign.filter(|c| c.phase == CampaignPhase::InMission && c.guide_shown)?;
    let step = campaign.current_mission.as_ref()?.guide.get(campaign.guide_step)?;
    (!step.yell.is_empty()).then_some((step, (campaign.mission_generation, campaign.guide_step)))
}

/// A way of the view: from where to where, and since when.
#[derive(Default)]
struct Glide {
    of: Option<(u64, usize)>,
    way: Option<(Vec2, Vec2, f32)>,
}
const GLIDE_SECS: f32 = 1.1;

/// Whom to yell at and who is to hear it are both in view when somebody is asked to yell.
fn look_at_both(
    campaign: Option<Res<CampaignState>>,
    curtain: Res<InScene>,
    fit: Res<Fit>,
    window: Single<&Window>,
    time: Res<Time<Real>>,
    units: Query<(&Transform, &Owner, Option<&WaveMember>), (With<UnitMesh>, Without<Dead>, Without<Camera2d>)>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera2d>>,
    mut whose: ResMut<View>,
    mut glide: Local<Glide>,
) {
    let (eye, Projection::Orthographic(lens)) = &mut *camera else { return };
    if let Some((step, of)) = asked(campaign.as_deref()).filter(|(_, of)| glide.of != Some(*of) && !curtain.0) {
        let Some(GuideMark::Wave(wave)) = &step.mark else { return };
        let middle = |of_mine: bool| {
            let there = units.iter().filter(|(_, owner, in_wave)| match of_mine {
                true => owner.player_id == LOCAL_PLAYER,
                false => in_wave.is_some_and(|w| w.wave_id == *wave),
            });
            let (sum, n) = there.fold((Vec2::ZERO, 0.0), |(sum, n), (at, ..)| (sum + at.translation.truncate(), n + 1.0));
            (n > 0.0).then(|| sum / n)
        };
        let (Some(mine), Some(theirs)) = (middle(true), middle(false)) else { return };
        // A little nearer to the player's own, who are the ones to look at.
        let to = mine.lerp(theirs, 0.45) - fit.free(&window).middle * lens.scale;
        *glide = Glide { of: Some(of), way: Some((eye.translation.truncate(), to, time.elapsed_secs())) };
    }
    if let Some((from, to, since)) = glide.way {
        let t = ((time.elapsed_secs() - since) / GLIDE_SECS).min(1.0);
        eye.translation = from.lerp(to, t * t * (3.0 - 2.0 * t)).extend(eye.translation.z);
        whose.hold();
        if t >= 1.0 {
            glide.way = None;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn invite(
    status: Res<VoiceStatus>,
    scene: Res<VoiceScene>,
    campaign: Option<Res<CampaignState>>,
    notice: Res<TalkNotice>,
    line: Res<CommandLine>,
    curtain: Res<InScene>,
    fit: Res<Fit>,
    time: Res<Time<Real>>,
    mut strip: Single<(&mut Visibility, &mut Node), With<Invite>>,
    mut how: Single<&mut Text, (With<InviteHow>, Without<InviteWords>, Without<InviteNote>)>,
    mut words: Single<&mut Text, (With<InviteWords>, Without<InviteNote>)>,
    mut note: Single<&mut Text, With<InviteNote>>,
    mut pulse: Single<&mut UiTransform, With<Pulses>>,
    pressed: Query<&Interaction, With<Pulses>>,
) {
    let yell = asked(campaign.as_deref()).map(|(step, _)| step.yell.as_str());
    // It stays while one holds the button on it, and until there are words.
    let speaks = status.partial.as_ref().is_some_and(|p| !p.is_empty()) && !pressed.iter().any(|i| *i == Interaction::Pressed);
    let up = yell.is_some() && *scene == VoiceScene::Rts && !curtain.0 && !line.open && !speaks;
    kit::show(&mut strip.0, up);
    let Some(yell) = yell.filter(|_| up) else { return };
    let bottom = Val::Px(if fit.low { 62.0 } else if fit.narrow { 356.0 } else { 172.0 });
    if strip.1.bottom != bottom {
        strip.1.bottom = bottom;
    }
    let ear = matches!(status.availability, Availability::Ready { .. }) && !notice.deaf;
    let listens = status.activity == Activity::Listening && !notice.asks;
    let line = match (ear, fit.fingers) {
        (true, _) if listens => "Now yell:",
        (true, _) if notice.asks => "Allow the microphone, then yell:",
        (true, true) => "Hold the button and yell:",
        (true, false) => "Hold Space and yell:",
        (false, true) => "Tap Tell them and type:",
        (false, false) => "Press Enter and type:",
    };
    kit::put(&mut how, line);
    kit::put(&mut words, &if ear { yell.to_uppercase() } else { yell.to_string() });
    let line = match &notice.goes_to {
        Some(maker) if ear => format!("{maker} writes down what you say."),
        _ => String::new(),
    };
    kit::put(&mut note, &line);
    let beat = (time.elapsed_secs() * 4.0).sin();
    pulse.scale = Vec2::splat(1.0 + 0.045 * beat);
}
