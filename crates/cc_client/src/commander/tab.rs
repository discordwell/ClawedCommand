//! A Claude that commands the battle in this tab. The page (site/play/claude.js)
//! holds the line to it and hands its messages in here; between two pictures
//! the game answers them ([`mcp::answer`]), and the page carries the answers
//! back. What comes over the line reaches nothing but that one function.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::winit::WinitSettings;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use cc_agent::commander::mcp::{self, Reply};
use cc_agent::commander::session::{CommanderSession, ScreenshotRequests, TimeMode};
use cc_agent::commander::{Profile, Seat};
use cc_sim::campaign::air::{self, Air};
use cc_sim::campaign::state::{CampaignPhase, CampaignState};
use cc_sim::campaign::triggers::Manner;
use cc_sim::resources::{GameState, SimClock};

use super::CommanderLink;
use crate::moments::album::Eye;
use crate::skirmish::{ClaudeIsHere, SkirmishMenuOpen};
use crate::ui::pause_menu::{PauseMenuOpen, close_pause_menu};
use crate::web;

/// After so much work the next call waits for the next picture, in seconds.
/// One call is never cut in two.
const WORK: f64 = 0.004;
/// So many calls wait at once. Claude Code sends ten side by side at most.
const MOST_WAITING: usize = 32;
/// What the server between the tab and Claude lets through: 3 MB with its wrapping.
const LONGEST_ANSWER: usize = 3_000_000;
/// A strong model thinks for a minute now and then. Who is silent for longer has
/// gone, and who says hello after that is somebody new.
const SILENCE: f64 = 90.0;

/// What the page and the game hand each other.
#[derive(Default)]
struct Line {
    open: bool,
    began: Began,
    heard: VecDeque<String>,
    answers: Vec<String>,
    /// A picture of the screen: is one wanted, and here it is.
    wanted: bool,
    picture: Option<Result<Vec<u8>, String>>,
}

/// What the chair has to know of the line since the last picture.
#[derive(Default, PartialEq)]
enum Began {
    #[default]
    Nothing,
    /// It was cut: who waited for an answer waits no longer.
    Again,
    /// It is another one: whoever sat there has gone.
    Anew,
}

thread_local! {
    static LINE: RefCell<Line> = RefCell::new(Line::default());
    static HERE: Cell<Here> = const { Cell::new(Here::Nobody) };
    static WATCHES: Cell<bool> = const { Cell::new(false) };
    static ASKED: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Here {
    /// Nobody has come since the line is open.
    Nobody = 0,
    Claude = 1,
    /// Claude was here, and has been silent for long.
    Silent = 2,
}

/// For the page: the player wants a Claude, or does not want one any more.
#[wasm_bindgen]
pub fn cc_claude_line(open: bool) {
    LINE.with_borrow_mut(|line| *line = Line { open, began: Began::Anew, ..default() });
    HERE.set(Here::Nobody);
}

/// For the page: the line was cut. The server numbers its calls anew after
/// that, so an answer to an old one would go to the wrong call.
#[wasm_bindgen]
pub fn cc_claude_cut() {
    LINE.with_borrow_mut(|line| {
        line.heard.clear();
        line.answers.clear();
        if line.began == Began::Nothing {
            line.began = Began::Again;
        }
    });
}

/// For the page: this came over the line.
#[wasm_bindgen]
pub fn cc_claude_hear(text: String) {
    LINE.with_borrow_mut(|line| {
        if line.open && line.heard.len() < MOST_WAITING {
            line.heard.push_back(text);
        }
    });
}

/// For the page: what has to go back over the line.
#[wasm_bindgen]
pub fn cc_claude_answers() -> Vec<String> {
    LINE.with_borrow_mut(|line| std::mem::take(&mut line.answers))
}

/// For the page: 0 nobody has come yet, 1 Claude is here, 2 it was.
#[wasm_bindgen]
pub fn cc_claude_here() -> u8 {
    HERE.get() as u8
}

/// For the page: Claude waits for an answer of ours, so it watches. Otherwise it
/// thinks.
#[wasm_bindgen]
pub fn cc_claude_watches() -> bool {
    WATCHES.get()
}

/// For the page: take a picture of the screen now. Says so once for each.
#[wasm_bindgen]
pub fn cc_claude_wants_picture() -> bool {
    LINE.with_borrow_mut(|line| std::mem::take(&mut line.wanted))
}

/// For the page: the picture as PNG; nothing when there is none.
#[wasm_bindgen]
pub fn cc_claude_picture(png: Option<Vec<u8>>) {
    let picture = png.ok_or_else(|| "the browser gave no picture".to_string());
    LINE.with_borrow_mut(|line| line.picture = Some(picture));
}

/// For the page: a button of the game asked for the dialog. Says so once.
#[wasm_bindgen]
pub fn cc_claude_asked() -> bool {
    ASKED.take()
}

/// Open the page's dialog with the line to copy.
pub fn open_dialog() {
    ASKED.set(true);
}

/// A message from the server between the tab and Claude.
#[derive(Deserialize)]
struct Heard {
    /// The server's own number for this call.
    id: u64,
    msg: Option<Value>,
    /// Claude hung up before the answer.
    #[serde(default)]
    gone: bool,
}

/// One JSON-RPC request, and nothing that is almost one.
fn is_request(msg: &Value) -> bool {
    let id = &msg["id"];
    msg["jsonrpc"] == "2.0"
        && msg["method"].is_string()
        && (id.is_string() || id.is_i64() || id.is_u64())
        && msg.get("params").is_none_or(Value::is_object)
}

/// The commander's chair in this tab.
struct Chair {
    seat: Seat,
    waiting: VecDeque<(u64, Box<dyn FnMut(&mut World, f64) -> Option<Value> + Send>)>,
    last_heard: Option<f64>,
}

impl Default for Chair {
    fn default() -> Self {
        Self { seat: Seat::new(Profile::Frontier), waiting: VecDeque::new(), last_heard: None }
    }
}

impl Chair {
    fn hear(&mut self, world: &mut World, now: f64, text: &str) {
        let Ok(Heard { id, msg, gone }) = serde_json::from_str(text) else { return };
        if gone {
            self.waiting.retain(|(waits, _)| *waits != id);
            return;
        }
        let Some(msg) = msg.filter(is_request) else { return };
        let hello = msg["method"] == "initialize" || msg["method"] == "server/discover";
        if hello && self.waiting.is_empty() && self.last_heard.is_some_and(|at| now - at > SILENCE) {
            self.seat = Seat::new(Profile::Frontier);
        }
        self.last_heard = Some(now);
        match mcp::answer(&self.seat, self.seat.tools(), world, now, &msg) {
            Reply::Nothing => {}
            Reply::Now(answer) => say(id, answer),
            Reply::Later(look) => self.waiting.push_back((id, look)),
        }
    }

    /// Ask the call that has waited longest whether it has its answer.
    fn look(&mut self, world: &mut World, now: f64) {
        let Some((id, mut look)) = self.waiting.pop_front() else { return };
        match look(world, now) {
            Some(answer) => {
                self.last_heard = Some(now);
                say(id, answer);
            }
            None => self.waiting.push_back((id, look)),
        }
    }

    fn here(&self, now: f64) -> Here {
        match self.last_heard {
            None => Here::Nobody,
            Some(at) if self.waiting.is_empty() && now - at > SILENCE => Here::Silent,
            Some(_) => Here::Claude,
        }
    }
}

fn say(id: u64, answer: Value) {
    let text = fitting(answer);
    LINE.with_borrow_mut(|line| line.answers.push(format!("{{\"id\":{id},\"msg\":{text}}}")));
}

/// The answer as text, or why there is none when it is too long for the line.
fn fitting(mut answer: Value) -> String {
    let text = answer.to_string();
    if text.len() <= LONGEST_ANSWER {
        return text;
    }
    let why = format!("the answer has {} MB, and 3 go over the line: ask for less", text.len() / 1_000_000);
    if answer["result"]["content"].is_array() {
        answer["result"]["content"] = json!([{"type": "text", "text": why}]);
        answer["result"]["isError"] = json!(true);
        answer.to_string()
    } else {
        mcp::rpc_error(answer["id"].take(), -32603, &why).to_string()
    }
}

/// Answer what has come, for [`WORK`] seconds at most. New calls go first, an
/// order waits for nobody.
fn answer_claude(world: &mut World) {
    let (open, began) = LINE.with_borrow_mut(|line| (line.open, std::mem::take(&mut line.began)));
    if began == Began::Anew {
        world.insert_resource(CommanderLink { serving: open, here: false });
        world.insert_non_send_resource(Chair::default());
        // Nobody is left who could let a paused battle go on.
        let mut session = world.resource_mut::<CommanderSession>();
        (session.mode, session.speed, session.run_until) = (TimeMode::Realtime, 1.0, None);
        // Without the keys the game's loop waits for a timer, and browsers slow
        // those down in a hidden tab. With a Claude it goes on with the pictures,
        // which site/play/beat.js sees to.
        world.insert_resource(if open { WinitSettings::continuous() } else { WinitSettings::game() });
    }
    if !open {
        return;
    }
    let Some(mut chair) = world.remove_non_send_resource::<Chair>() else { return };
    if began == Began::Again {
        chair.waiting.clear();
    }
    let (now, began) = (world.resource::<Time<Real>>().elapsed_secs_f64(), Instant::now());
    let tired = || began.elapsed().as_secs_f64() > WORK;
    let old = chair.waiting.len();
    while !tired()
        && chair.waiting.len() < MOST_WAITING
        && let Some(text) = LINE.with_borrow_mut(|line| line.heard.pop_front())
    {
        chair.hear(world, now, &text);
    }
    for _ in 0..old.min(chair.waiting.len()) {
        chair.look(world, now);
        if tired() {
            break;
        }
    }
    HERE.set(chair.here(now));
    WATCHES.set(!chair.waiting.is_empty());
    let here = HERE.get() == Here::Claude;
    if here && !world.resource::<CommanderLink>().here {
        // It will have lieutenants in a moment.
        cc_agent::lua_runtime::load();
    }
    world.resource_mut::<CommanderLink>().here = here;
    world.insert_non_send_resource(chair);
}

/// How far a picture of the screen for Claude is.
#[derive(Default, Clone, Copy, PartialEq)]
enum Shot {
    #[default]
    Nobody,
    /// A hidden tab draws one picture first: after a pause the first may lack something.
    Warm,
    Asked,
}

/// The browser takes the picture and packs it beside the game's thread. Everybody
/// who waits for one gets the same.
fn take_picture(
    mut requests: ResMut<ScreenshotRequests>,
    mut shot: Local<Shot>,
    mut cameras: Query<&mut Camera, (With<Camera2d>, Without<Eye>)>,
) {
    *shot = match *shot {
        _ if requests.0.is_empty() => Shot::Nobody,
        Shot::Nobody if web::hidden() => Shot::Warm,
        Shot::Nobody | Shot::Warm => {
            LINE.with_borrow_mut(|line| (line.wanted, line.picture) = (true, None));
            Shot::Asked
        }
        Shot::Asked => match LINE.with_borrow_mut(|line| line.picture.take()) {
            Some(picture) => {
                for who in requests.0.drain(..) {
                    let _ = who.send(picture.clone());
                }
                Shot::Nobody
            }
            None => Shot::Asked,
        },
    };
    // Nobody sees what a hidden tab draws, and nothing slows it down there: a weak
    // graphics card would fall behind further and further. So only Claude's own
    // pictures are drawn.
    let draw = !web::hidden() || *shot != Shot::Nobody;
    for mut camera in &mut cameras {
        if camera.is_active != draw {
            camera.is_active = draw;
        }
    }
}

/// Claude commands in this tab now.
#[derive(Resource, Default, PartialEq)]
pub struct Joined(pub bool);

/// In the story a Claude was asked for help, and explained.
const AT_LAST: &str = "This Claude said yes. In under seventeen paragraphs.";

/// On the picker for a skirmish: "Claude has joined".
fn say_so_on_the_picker(joined: Res<Joined>, mut words: Query<&mut Node, With<ClaudeIsHere>>) {
    if joined.is_changed() {
        for mut node in &mut words {
            node.display = if joined.0 { Display::Flex } else { Display::None };
        }
    }
}

/// What happens when it joins: a battle that stood still for the dialog goes on,
/// and where there is none the player picks one.
fn join(
    mut joined: ResMut<Joined>,
    mut session: ResMut<CommanderSession>,
    campaign: Res<CampaignState>,
    mut picker: ResMut<SkirmishMenuOpen>,
    (mut pause, mut game): (ResMut<PauseMenuOpen>, ResMut<GameState>),
) {
    let now = HERE.get() != Here::Nobody;
    if joined.0 == now {
        return;
    }
    joined.0 = now;
    session.waits_for_nobody = now;
    if now {
        close_pause_menu(&mut pause, &mut game);
        if campaign.phase == CampaignPhase::MainMenu {
            picker.0 = true;
        }
    }
}

/// Le Chat has a word about it, once, in the first battle.
fn greet(
    joined: Res<Joined>,
    campaign: Res<CampaignState>,
    clock: Res<SimClock>,
    mut air: ResMut<Air>,
    mut said: Local<bool>,
) {
    let plays = matches!(campaign.phase, CampaignPhase::InMission | CampaignPhase::Inactive) && clock.tick > 10;
    if joined.0 && plays && !air.fighting() && !*said {
        *said = true;
        air.hear(&[air::line("Le Chat", AT_LAST)], Manner::Talk);
    }
}

pub struct TabPlugin;

impl Plugin for TabPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Joined>()
            .add_systems(First, answer_claude.after(bevy::time::TimeSystems))
            .add_systems(Update, ((join, say_so_on_the_picker).chain(), greet, take_picture));
    }
}
