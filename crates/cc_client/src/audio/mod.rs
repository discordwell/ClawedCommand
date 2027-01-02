//! What the player hears.
//!
//! Any system makes a sound with one message:
//!
//! ```ignore
//! fn my_system(mut sounds: MessageWriter<PlaySound>) {
//!     sounds.write(PlaySound::new(Sound::Understood));
//!     sounds.write(PlaySound::new(Sound::Explosion).at(world_xy)); // left, right, far
//! }
//! ```
//!
//! | For | Sound |
//! |---|---|
//! | a button | `Hover`, `Click` |
//! | a click on the ground | `Mark` |
//! | the pause menu | `Pause` |
//! | the line for typed orders | `ConsoleOpen`, then `Understood` or `NotUnderstood` |
//! | text | `Letter` (a briefing being typed), `Radio` (static before a far voice), `Talk(Talker, Vowel)` |
//! | a unit | `Select(Animal)`, `Accept(Animal)`, `Death(Animal)` |
//! | a fight | `Claw` `Spit` `Sonic` `Thump` `Laser` `Shot` `Explosion`, landing as `Hit` `Splat` `Zap` `Splash` |
//! | a trick | `Hairball` `FurGone` `Whistle` `Melon` `Tag` `Bury` `Override` `Barrage` |
//! | the base | `Placed` `Built` `Collapse` `UnitReady` `Delivered` `Researched` |
//! | news | `Alarm` `Warning` `Objective` `Victory` `Defeat` |
//!
//! Buttons, orders, fights, the base, news and dialogue already make their
//! sounds (`cues.rs`): write a message only for something the game does not know
//! of yet. Too many at once is no worry, the mixer below thins them out, and
//! the same sound twice in a moment is heard once.
//!
//! The way of a sound: `cues.rs` or anybody writes [`PlaySound`]; [`mix`] picks a
//! variant, loudness and side and lays it into the [`Outbox`]; `native.rs` (Bevy)
//! or `web.rs` (the page's `sound.js`) plays it. `music.rs` sets how loud each
//! piece of music is. The files are made by `tools/make_sounds.py`.

mod cues;
mod music;
#[cfg(not(target_arch = "wasm32"))]
mod native;
pub mod volume;
#[cfg(target_arch = "wasm32")]
mod web;

use std::collections::{HashMap, VecDeque};

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use cc_core::components::UnitKind;
use cc_core::hero::HeroId;

pub use music::{MusicLevels, Track};
pub use volume::Volume;

use crate::content;

/// Play a sound this frame.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlaySound {
    sound: Sound,
    at: Option<Vec2>,
    rate: f32,
}

impl PlaySound {
    pub fn new(sound: Sound) -> Self {
        Self { sound, at: None, rate: 1.0 }
    }

    /// Where it happens, in the coordinates of the sprites. Sets the side it
    /// comes from; out of view it is quiet, far away silent.
    pub fn at(mut self, at: Vec2) -> Self {
        self.at = Some(at);
        self
    }

    /// Faster and higher above 1, slower and lower below.
    pub fn rate(mut self, rate: f32) -> Self {
        self.rate = rate;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    Hover,
    Click,
    Mark,
    Pause,
    ConsoleOpen,
    Understood,
    NotUnderstood,
    Letter,
    Radio,
    /// Four hours at the desk are over.
    Blink,
    /// A door falls shut.
    Door,
    Talk(Talker, Vowel),
    Select(Animal),
    Accept(Animal),
    Death(Animal),
    Claw,
    Spit,
    Sonic,
    Thump,
    Laser,
    Shot,
    Explosion,
    Hit,
    Splat,
    Zap,
    Splash,
    Hairball,
    FurGone,
    /// Of a melon that falls.
    Whistle,
    Melon,
    Tag,
    Bury,
    Override,
    Barrage,
    Placed,
    Built,
    Collapse,
    UnitReady,
    Delivered,
    Researched,
    Alarm,
    Warning,
    Objective,
    Victory,
    Defeat,
}

/// Whose throat a unit has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Animal {
    Cat,
    Chonk,
    Otter,
    Ferret,
    Bird,
    Badger,
    Mouse,
    Frog,
    Raccoon,
    Monkey,
}

impl Animal {
    pub fn of(kind: UnitKind, hero: Option<HeroId>) -> Self {
        use UnitKind::*;
        match hero {
            Some(HeroId::Kelpie) => return Self::Otter,
            Some(HeroId::Thimble) => return Self::Mouse,
            _ => {}
        }
        match kind {
            Pawdler | Nuisance | Hisser | Yowler | Mouser | Catnapper => Self::Cat,
            Chonk | MechCommander => Self::Chonk,
            FerretSapper => Self::Ferret,
            MurderScrounger | Sentinel | Rookclaw | Magpike | Magpyre | Jaycaller | Jayflicker
            | Dusktalon | Hootseer | CorvusRex => Self::Bird,
            Delver | Ironhide | Cragback | Warden | Sapjaw | Wardenmother | SeekerTunneler
            | Embermaw | Dustclaw | Gutripper => Self::Badger,
            FlyingFox | Nibblet | Swarmer | Gnawer | Shrieker | Tunneler | Sparks | Quillback
            | Whiskerwitch | Plaguetail | WarrenMarshal => Self::Mouse,
            Ponderer | Regeneron | Broodmother | Gulper | Eftsaber | Croaker | Leapfrog
            | Shellwarden | Bogwhisper | MurkCommander => Self::Frog,
            Scrounger | Bandit | HeapTitan | GlitchRat | PatchPossum | GreaseMonkey
            | DeadDropUnit | Wrecker | DumpsterDiver | JunkyardKing => Self::Raccoon,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Cat => "cat",
            Self::Chonk => "chonk",
            Self::Otter => "otter",
            Self::Ferret => "ferret",
            Self::Bird => "bird",
            Self::Badger => "badger",
            Self::Mouse => "mouse",
            Self::Frog => "frog",
            Self::Raccoon => "raccoon",
            Self::Monkey => "monkey",
        }
    }
}

/// The timbre of a speaker's gibberish.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Talker {
    Cat,
    /// Le Chat: nasal, a shrug in every syllable.
    Chat,
    /// Kelpie.
    Otter,
    /// Deepseek: only air.
    Whisper,
    /// Grok.
    Low,
    /// Claudeus Maximus: unhurried.
    Sage,
    /// Llhama: every syllable goes up.
    Eager,
    /// Gemineye: a struck glass.
    Glass,
    Man,
    Woman,
    Badger,
    Bird,
    Raccoon,
    Mouse,
    Frog,
    Machine,
}

impl Talker {
    /// Whose voice it is, and how much higher (above 1) than that timbre's own.
    pub fn of(speaker: &str) -> (Self, f32) {
        match speaker {
            "Le Chat" => (Self::Chat, 1.0),
            "Kelpie" => (Self::Otter, 1.0),
            "Deepseek" => (Self::Whisper, 1.0),
            "Grok" => (Self::Low, 1.0),
            "Claudeus Maximus" => (Self::Sage, 1.0),
            "Claude of the Lake" => (Self::Sage, 0.88),
            "Llhama" => (Self::Eager, 1.0),
            "Gemineye" => (Self::Glass, 1.0),
            "Felix" => (Self::Cat, 1.0),
            "Felix Nine" => (Self::Cat, 0.8),
            "Patches" => (Self::Cat, 1.18),
            "Mother Granite" => (Self::Badger, 1.15),
            "Ironjaw" => (Self::Badger, 0.9),
            "Guard" => (Self::Badger, 1.05),
            "Rex Solstice" => (Self::Bird, 0.82),
            "Jinx" => (Self::Bird, 1.3),
            "King Ringtail" => (Self::Raccoon, 0.95),
            "Zip" => (Self::Raccoon, 1.35),
            "Thimble" => (Self::Mouse, 1.0),
            "The Eternal" => (Self::Frog, 0.85),
            "The Ponderer" => (Self::Frog, 1.15),
            "Lorraine" => (Self::Woman, 1.0),
            "Marguerite" => (Self::Woman, 0.88),
            "Lt. Park" => (Self::Woman, 1.12),
            "Lt. Vance" => (Self::Woman, 0.94),
            "The Colonel" => (Self::Man, 0.8),
            "TV" | "Server Rack" | "Internal-chat-7" | "Model" | "CLAUDE.EXE" => (Self::Machine, 1.0),
            // Anybody else is a person with a pitch of their own.
            other => {
                let sum: u32 = other.bytes().map(u32::from).sum();
                (Self::Man, 0.88 + (sum % 8) as f32 * 0.045)
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Cat => "cat",
            Self::Chat => "chat",
            Self::Otter => "otter",
            Self::Whisper => "whisper",
            Self::Low => "low",
            Self::Sage => "sage",
            Self::Eager => "eager",
            Self::Glass => "glass",
            Self::Man => "man",
            Self::Woman => "woman",
            Self::Badger => "badger",
            Self::Bird => "bird",
            Self::Raccoon => "raccoon",
            Self::Mouse => "mouse",
            Self::Frog => "frog",
            Self::Machine => "machine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Vowel {
    A,
    E,
    I,
    O,
    U,
}

impl Vowel {
    pub fn of(letter: char) -> Option<Self> {
        Some(match letter.to_ascii_lowercase() {
            'a' => Self::A,
            'e' => Self::E,
            'i' | 'y' => Self::I,
            'o' => Self::O,
            'u' => Self::U,
            _ => return None,
        })
    }
}

/// Sounds that share a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Bus {
    /// Buttons and news.
    Interface,
    /// Units answering.
    Answer,
    Fight,
    Talk,
}

impl Bus {
    /// How many may begin within [`WINDOW`].
    fn most(self) -> usize {
        match self {
            Self::Interface => 4,
            Self::Answer => 2,
            Self::Fight => 6,
            Self::Talk => 4,
        }
    }
}

const WINDOW: f32 = 0.3;

/// How a sound is mixed. All files are equally loud to the ear.
struct Mix {
    bus: Bus,
    gain: f32,
    /// Seconds until the same sound may be heard again.
    gap: f32,
}

impl Sound {
    /// What a scene asks for by name (`TriggerAction::Sound`).
    pub fn named(name: &str) -> Option<Self> {
        [Self::Blink, Self::Door, Self::Radio, Self::Alarm].into_iter().find(|s| s.file() == name)
    }

    fn mix(self) -> Mix {
        use Bus::*;
        let (bus, gain, gap) = match self {
            Self::Hover => (Interface, 0.14, 0.04),
            Self::Click => (Interface, 0.5, 0.05),
            Self::Mark => (Interface, 0.32, 0.08),
            Self::Pause => (Interface, 0.45, 0.1),
            Self::ConsoleOpen => (Interface, 0.45, 0.2),
            Self::Understood => (Interface, 0.55, 0.3),
            Self::NotUnderstood => (Interface, 0.45, 0.3),
            Self::Letter => (Talk, 0.1, 0.045),
            Self::Radio => (Interface, 0.3, 1.0),
            Self::Blink => (Interface, 0.5, 0.2),
            Self::Door => (Interface, 0.6, 0.3),
            Self::Talk(..) => (Talk, 0.34, 0.05),
            Self::Select(_) => (Answer, 0.6, 0.22),
            Self::Accept(_) => (Answer, 0.5, 0.22),
            Self::Death(_) => (Fight, 0.55, 0.12),
            Self::Claw => (Fight, 0.42, 0.06),
            Self::Spit => (Fight, 0.4, 0.06),
            Self::Sonic => (Fight, 0.3, 0.12),
            Self::Thump => (Fight, 0.5, 0.06),
            Self::Laser => (Fight, 0.3, 0.06),
            Self::Shot => (Fight, 0.44, 0.06),
            Self::Explosion => (Fight, 0.75, 0.1),
            Self::Hit => (Fight, 0.44, 0.05),
            Self::Splat => (Fight, 0.32, 0.06),
            Self::Zap => (Fight, 0.26, 0.06),
            Self::Splash => (Fight, 0.4, 0.1),
            Self::Hairball => (Fight, 0.75, 0.3),
            Self::FurGone => (Fight, 0.4, 0.2),
            Self::Whistle => (Fight, 0.4, 0.25),
            Self::Melon => (Fight, 0.8, 0.1),
            Self::Tag => (Fight, 0.6, 0.15),
            Self::Bury => (Fight, 0.55, 0.15),
            Self::Override => (Fight, 0.6, 0.2),
            Self::Barrage => (Fight, 0.75, 0.2),
            Self::Placed => (Interface, 0.55, 0.1),
            Self::Built => (Interface, 0.6, 0.3),
            Self::Collapse => (Fight, 0.8, 0.2),
            Self::UnitReady => (Interface, 0.5, 0.3),
            Self::Delivered => (Answer, 0.22, 0.5),
            Self::Researched => (Interface, 0.6, 0.5),
            Self::Alarm => (Interface, 0.6, 2.0),
            Self::Warning => (Interface, 0.5, 1.0),
            Self::Objective => (Interface, 0.65, 0.3),
            Self::Victory => (Interface, 0.85, 3.0),
            Self::Defeat => (Interface, 0.8, 3.0),
        };
        Mix { bus, gain, gap }
    }

    /// The file it is in, without its number.
    fn file(self) -> String {
        let name = match self {
            Self::Hover => "hover",
            Self::Click => "click",
            Self::Mark => "mark",
            Self::Pause => "pause",
            Self::ConsoleOpen => "console",
            Self::Understood => "understood",
            Self::NotUnderstood => "not_understood",
            Self::Letter => "text",
            Self::Radio => "radio",
            Self::Blink => "blink",
            Self::Door => "door",
            Self::Talk(who, _) => return format!("talk_{}", who.name()),
            Self::Select(animal) => return format!("select_{}", animal.name()),
            Self::Accept(animal) => return format!("accept_{}", animal.name()),
            Self::Death(animal) => return format!("death_{}", animal.name()),
            Self::Claw => "claw",
            Self::Spit => "spit",
            Self::Sonic => "sonic",
            Self::Thump => "thump",
            Self::Laser => "laser",
            Self::Shot => "shot",
            Self::Explosion => "explosion",
            Self::Hit => "hit",
            Self::Splat => "splat",
            Self::Zap => "zap",
            Self::Splash => "splash",
            Self::Hairball => "hairball",
            Self::FurGone => "fur_gone",
            Self::Whistle => "whistle",
            Self::Melon => "melon",
            Self::Tag => "tag",
            Self::Bury => "bury",
            Self::Override => "override",
            Self::Barrage => "barrage",
            Self::Placed => "place",
            Self::Built => "built",
            Self::Collapse => "collapse",
            Self::UnitReady => "ready",
            Self::Delivered => "deliver",
            Self::Researched => "research",
            Self::Alarm => "alarm",
            Self::Warning => "warning",
            Self::Objective => "objective",
            Self::Victory => "victory",
            Self::Defeat => "defeat",
        };
        name.to_string()
    }
}

/// One sound, ready for a loudspeaker.
#[derive(Debug, Clone, PartialEq)]
pub struct Playing {
    /// File name in `assets/audio/`, without `.mp3`.
    pub file: String,
    pub gain: f32,
    pub rate: f32,
    /// -1 left to 1 right.
    pub pan: f32,
}

/// What the back end plays next. Emptied by it every frame.
#[derive(Resource, Default)]
pub struct Outbox(pub Vec<Playing>);

/// What the mixer remembers from one frame to the next.
#[derive(Resource, Default)]
struct Mixer {
    /// How many numbered files a name has, and the one played last.
    files: HashMap<String, (u32, u32)>,
    last: HashMap<Sound, f32>,
    begun: VecDeque<(f32, Bus)>,
    seed: u32,
}

impl Mixer {
    /// A number from 0 to 1.
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    /// One of the numbered files of `name`, not the one before. `None` if there is none.
    fn pick(&mut self, name: &str) -> Option<String> {
        let random = self.random();
        let (count, last) = self.files.entry(name.to_string()).or_insert_with(|| {
            let exists = |n: &u32| content::asset_exists(&format!("audio/{name}_{n}.mp3"));
            ((1..).take_while(exists).count() as u32, 0)
        });
        if *count == 0 {
            return None;
        }
        let mut n = 1 + (random * *count as f32) as u32;
        if n == *last {
            n = n % *count + 1;
        }
        *last = n;
        Some(format!("{name}_{n}"))
    }
}

/// Where the view is, to place sounds in it.
#[derive(Clone, Copy)]
struct View {
    centre: Vec2,
    half: Vec2,
    zoom: f32,
}

impl View {
    /// Loudness and side of something at `at`; `None` when too far off to hear.
    fn place(&self, at: Vec2) -> Option<(f32, f32)> {
        let from = (at - self.centre) / self.half;
        // Screen halves beyond the edge.
        let beyond = (from.x.abs().max(from.y.abs()) - 1.0).max(0.0);
        if beyond > 1.5 {
            return None;
        }
        let near = (1.0 / self.zoom.max(0.5)).sqrt().clamp(0.55, 1.15);
        Some((near / (1.0 + 4.0 * beyond), (from.x * 0.7).clamp(-0.8, 0.8)))
    }
}

/// Turn this frame's messages into at most a few sounds.
fn mix(
    mut wanted: MessageReader<PlaySound>,
    time: Res<Time<Real>>,
    volume: Res<Volume>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Transform, &Projection), With<Camera2d>>,
    mut mixer: ResMut<Mixer>,
    mut out: ResMut<Outbox>,
) {
    let now = time.elapsed_secs();
    while mixer.begun.front().is_some_and(|(at, _)| now - at > WINDOW) {
        mixer.begun.pop_front();
    }
    let view = view_of(&window, &camera);
    for play in wanted.read() {
        let mix = play.sound.mix();
        let (near, pan) = match (play.at, view) {
            (Some(at), Some(view)) => match view.place(at) {
                Some(placed) => placed,
                None => continue,
            },
            _ => (1.0, 0.0),
        };
        let gain = mix.gain * near * volume.sound_gain();
        let since = mixer.last.get(&play.sound).map_or(f32::MAX, |at| now - at);
        let crowd = mixer.begun.iter().filter(|(_, bus)| *bus == mix.bus).count();
        if gain < 0.004 || since < mix.gap || crowd >= mix.bus.most() {
            continue;
        }
        let file = match play.sound {
            Sound::Talk(_, vowel) => Some(format!("{}_{}", play.sound.file(), vowel as u8 + 1)),
            _ => mixer.pick(&play.sound.file()),
        };
        let Some(file) = file else { continue };
        mixer.last.insert(play.sound, now);
        mixer.begun.push_back((now, mix.bus));
        // Ten at once must not be ten times as loud as one.
        let thinned = if mix.bus == Bus::Fight { 0.86f32.powi(crowd as i32) } else { 1.0 };
        let louder = 0.9 + 0.2 * mixer.random();
        let spread = if mix.bus == Bus::Interface { 0.0 } else { 0.07 };
        let bend = 1.0 + spread * (2.0 * mixer.random() - 1.0);
        out.0.push(Playing { file, gain: gain * thinned * louder, rate: play.rate * bend, pan });
    }
}

fn view_of(
    window: &Query<&Window, With<PrimaryWindow>>,
    camera: &Query<(&Transform, &Projection), With<Camera2d>>,
) -> Option<View> {
    let window = window.single().ok()?;
    let (transform, projection) = camera.iter().next()?;
    let Projection::Orthographic(ortho) = projection else { return None };
    Some(View {
        centre: transform.translation.truncate(),
        half: (Vec2::new(window.width(), window.height()) * ortho.scale / 2.0).max(Vec2::ONE),
        zoom: ortho.scale,
    })
}

/// Deciding what is heard. Ordered after the game has moved and before a back
/// end plays, so a click is heard in the frame it happens.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
enum Hear {
    Cues,
    Mix,
    Play,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlaySound>()
            .init_resource::<Mixer>()
            .init_resource::<Outbox>()
            .configure_sets(PostUpdate, (Hear::Cues, Hear::Mix, Hear::Play).chain())
            .add_systems(PostUpdate, mix.in_set(Hear::Mix));
        cues::register(app);
        music::register(app);
        volume::register(app);
        #[cfg(not(target_arch = "wasm32"))]
        native::register(app);
        #[cfg(target_arch = "wasm32")]
        web::register(app);
    }
}
