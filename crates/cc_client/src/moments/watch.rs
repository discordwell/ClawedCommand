//! What was ordered and who fell.

use std::collections::VecDeque;

use bevy::prelude::*;

use cc_core::components::{
    Backdrop, Building, Dead, Downed, Faction, HeroIdentity, Look, Owner, Position, UnitType,
};
use cc_core::mission::Mood;
use cc_sim::campaign::air::Air;
use cc_sim::resources::{MapResource, SimClock};
use cc_voice::VoiceScene;
use cc_voice::events::{VoiceOutcome, Volume};
use cc_voice::words::act::faction_of;
use cc_voice::words::world::CLAUDE_HEARD;

use super::album::{Album, CLOSEST, Scene, WIDEST};
use super::replay::StandIn;
use crate::LOCAL_PLAYER;
use crate::renderer::ground::relief::on_ground;
use crate::who::Who;

/// Ticks in a second of the simulation.
pub const SECOND: u64 = 10;
/// What falls so long after an order is put down to it.
const ITS_DOING: u64 = 25 * SECOND;
/// Losses so far apart belong to one fight.
const ONE_FIGHT: u64 = 5 * SECOND;

/// One of a kind and many of them: "mouse", "mice".
pub type Animal = (&'static str, &'static str);

/// Who and how many, on one side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lost {
    pub many: u32,
    /// What they were, as long as they were all the same.
    animal: Option<Animal>,
    mixed: bool,
}

impl Lost {
    fn add(&mut self, animal: Option<Animal>) {
        self.mixed |= animal.is_none() || self.animal.is_some_and(|a| Some(a) != animal);
        self.animal = animal;
        self.many += 1;
    }

    pub fn animal(&self) -> Option<Animal> {
        self.animal.filter(|_| !self.mixed)
    }
}

/// An order in words, and what came of it.
#[derive(Clone, Debug)]
pub struct Order {
    pub said: String,
    pub answer: String,
    /// It was for a Claude: its next plan is the answer, when it came soon.
    pub to_claude: bool,
    pub understood: bool,
    pub volume: Volume,
    /// A microphone had written other words for it, and the answer says which.
    pub misheard: bool,
    pub tick: u64,
    pub ours: Lost,
    pub theirs: Lost,
    /// The last of them fell then.
    pub until: u64,
    /// No fighter of the player's was left.
    pub nobody_left: bool,
    /// A main house fell: the player's own?
    pub house_fell: Option<bool>,
}

/// A line of the story, for a battle in which nobody gave an order in words.
#[derive(Clone, Debug)]
pub struct Spoken {
    pub speaker: String,
    pub mood: Mood,
    pub text: String,
}

struct Fall {
    tick: u64,
    at: Vec2,
    weight: f32,
}

#[derive(Resource, Default)]
pub struct Battle {
    tick: u64,
    pub orders: Vec<Order>,
    pub spoken: Vec<Spoken>,
    pub ours: Lost,
    pub theirs: Lost,
    /// Somebody of the player's lay on the ground, and may have got up again.
    pub knocked_down: bool,
    lately: VecDeque<Fall>,
}

/// The clock begins at zero with every battle.
pub fn begin_anew(clock: Res<SimClock>, mut battle: ResMut<Battle>, mut album: ResMut<Album>) {
    if clock.tick < battle.tick {
        *battle = Battle::default();
        album.empty();
    }
    if battle.tick != clock.tick {
        battle.tick = clock.tick;
    }
}

pub fn hear_orders(
    clock: Res<SimClock>,
    scene: Res<VoiceScene>,
    mut heard: MessageReader<VoiceOutcome>,
    mut battle: ResMut<Battle>,
) {
    // Talk to people in a scene is no order.
    for order in heard.read().filter(|_| *scene == VoiceScene::Rts) {
        let (Ok(answer) | Err(answer)) = &order.result;
        let echo = &order.echo;
        let said = echo.meant.as_ref().unwrap_or(&order.text).trim();
        let said = if echo.volume == Volume::Yelled && !echo.typed {
            format!("{}!", said.trim_end_matches(['.', '!', '?']).to_uppercase())
        } else {
            said.to_string()
        };
        battle.orders.push(Order {
            said,
            volume: echo.volume,
            misheard: echo.meant.is_some(),
            answer: answer.clone(),
            to_claude: answer == CLAUDE_HEARD,
            understood: order.result.is_ok(),
            tick: clock.tick,
            ours: Lost::default(),
            theirs: Lost::default(),
            until: clock.tick,
            nobody_left: false,
            house_fell: None,
        });
    }
}

/// So long after the wish a plan of Claude's still answers it, in steps of the
/// simulation.
const AN_ANSWER: u64 = 40 * SECOND;

/// What Claude says it will do about the last thing it was told.
#[cfg(any(feature = "native", feature = "wasm-agent"))]
pub fn claude_answers(plan: Res<cc_agent::commander::session::Plan>, mut battle: ResMut<Battle>, mut read: Local<u64>) {
    if plan.number == *read {
        return;
    }
    *read = plan.number;
    let asked = battle.orders.last_mut().filter(|o| o.to_claude && o.answer == CLAUDE_HEARD);
    let soon = |o: &&mut Order| !plan.text.is_empty() && (o.tick..o.tick + AN_ANSWER).contains(&plan.tick);
    if let Some(order) = asked.filter(soon) {
        order.answer = plan.text.clone();
    }
}

pub fn hear_talk(air: Res<Air>, mut battle: ResMut<Battle>, mut read: Local<usize>) {
    *read = (*read).min(air.log.len());
    for said in air.log[*read..].iter().filter(|s| s.heard && !s.order) {
        battle.spoken.push(Spoken {
            speaker: said.line.speaker.clone(),
            mood: said.line.look(),
            text: said.line.text.clone(),
        });
    }
    *read = air.log.len();
}

fn animal(faction: Faction) -> Option<Animal> {
    Some(match faction {
        Faction::CatGpt => ("cat", "cats"),
        Faction::TheClawed => ("mouse", "mice"),
        Faction::SeekersOfTheDeep => ("badger", "badgers"),
        Faction::TheMurder => ("crow", "crows"),
        Faction::Llama => ("raccoon", "raccoons"),
        Faction::Croak => ("frog", "frogs"),
        Faction::Neutral => return None,
    })
}

/// How much a picture is worth for somebody who falls in it.
fn weight(who: Option<Who>, house: Option<&Building>) -> f32 {
    match (who, house) {
        (Some(who), _) if who.is_leader() => 5.0,
        (_, Some(house)) if house.kind.is_hq() => 9.0,
        (_, Some(_)) => 2.5,
        _ => 1.0,
    }
}

type Somebody<'a> = (
    &'a Position,
    &'a Owner,
    Option<&'a UnitType>,
    Option<&'a Building>,
    Option<&'a HeroIdentity>,
    Option<&'a Look>,
);

pub fn see_them_lie(down: Query<&Owner, (Added<Downed>, Without<StandIn>)>, mut battle: ResMut<Battle>) {
    if down.iter().any(|owner| owner.player_id == LOCAL_PLAYER) {
        battle.knocked_down = true;
    }
}

/// Count who falls, and ask for a picture where it happens.
pub fn see_them_fall(
    clock: Res<SimClock>,
    map: Res<MapResource>,
    fallen: Query<Somebody, (Added<Dead>, Without<Backdrop>, Without<StandIn>)>,
    living: Query<(&Position, &Owner, &UnitType, Option<&HeroIdentity>, Option<&Look>), (Without<Dead>, Without<Backdrop>)>,
    mut battle: ResMut<Battle>,
    mut album: ResMut<Album>,
) {
    let now = clock.tick;
    let mut last = None;
    for (at, owner, unit, house, hero, look) in &fallen {
        let who = unit.map(|u| Who::new(u.kind, hero, look));
        if who.is_none() && house.is_none() {
            continue;
        }
        let at = on_ground(&map.map, at.world);
        let mine = owner.player_id == LOCAL_PLAYER;
        battle.lately.push_back(Fall { tick: now, at, weight: weight(who, house) });
        last = Some(at);
        let kind = unit.and_then(|u| match who {
            Some(Who::Feral(_)) => Some(("monkey", "monkeys")),
            _ => animal(faction_of(u.kind)?),
        });
        let battle = &mut *battle;
        if unit.is_some() {
            if mine { &mut battle.ours } else { &mut battle.theirs }.add(kind);
        }
        for order in battle.orders.iter_mut().filter(|o| now - o.tick <= ITS_DOING) {
            if unit.is_some() {
                if mine { &mut order.ours } else { &mut order.theirs }.add(kind);
            }
            if house.is_some_and(|h| h.kind.is_hq()) {
                order.house_fell = Some(mine);
            }
            order.until = now;
        }
    }
    let Some(at) = last else { return };
    while battle.lately.front().is_some_and(|f| now - f.tick > ONE_FIGHT) {
        battle.lately.pop_front();
    }

    // The middle of the fight, and who is in the picture.
    let mut heat = 0.0;
    let mut there: Vec<(Vec2, f32)> = Vec::new();
    for fall in battle.lately.iter().filter(|f| f.at.distance(at) < WIDEST * 0.5) {
        heat += fall.weight * (1.0 - 0.1 * (now - fall.tick) as f32 / SECOND as f32);
        there.push((fall.at, fall.weight));
    }
    let (mut ours, mut theirs, mut fighters) = (0, 0, 0);
    let mut alone = None;
    for (place, owner, unit, hero, look) in &living {
        let mine = owner.player_id == LOCAL_PLAYER;
        fighters += u32::from(mine && !unit.kind.is_worker());
        let place = on_ground(&map.map, place.world);
        let near = 1.0 - place.distance(at) / (WIDEST * 0.5);
        if near <= 0.0 {
            continue;
        }
        // Who stands by is in the picture when there is room.
        there.push((place, 0.5 * near * near));
        if mine {
            ours += 1;
            alone = Some(Who::new(unit.kind, hero, look));
        } else {
            theirs += 1;
        }
    }
    let parts: f32 = there.iter().map(|(_, w)| w).sum();
    let middle = there.iter().map(|(at, w)| at * w).sum::<Vec2>() / parts;
    let far = (there.iter().map(|(at, w)| at.distance_squared(middle) * w).sum::<f32>() / parts).sqrt();
    if fighters == 0 {
        for order in battle.orders.iter_mut().filter(|o| now - o.tick <= ITS_DOING && o.ours.many > 0) {
            order.nobody_left = true;
        }
    }
    let alone = alone.filter(|who| ours == 1 && theirs >= 4 && !who.is_person());
    let crowd = (ours + theirs).min(16) as f32 * if ours > 0 && theirs > 0 { 0.35 } else { 0.12 };
    album.wish(Scene {
        tick: now,
        // Figures stand on their places and reach above them.
        at: middle + Vec2::Y * 16.0,
        across: (far * 3.2 + 160.0).clamp(CLOSEST, WIDEST),
        worth: heat + crowd + if alone.is_some() { 5.0 } else { 0.0 },
        alone: alone.map(|who| (who.name(), theirs)),
    });
}
