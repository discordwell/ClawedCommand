//! What is said while somebody plays: one short line at a time at the edge of
//! the screen. It holds nothing, moves nothing and takes no key, and it goes by
//! itself. All that was to be said stands in the log, heard or not.
//!
//! A shout is about this fight and comes in it. A talk waits for a lull. After
//! each there is silence for a while, and who finds none in time is left out.
//! Nothing is said twice in a mission. In the dreams the talk is the story: it
//! waits for its turn, and none of it is left out.
//!
//! This runs with the simulation and without a screen too, so that
//! `mission_walk --talk` can count what a player would hear.

use std::collections::{HashSet, VecDeque};

use bevy::prelude::*;

use cc_core::components::{AttackTarget, Backdrop, Dead, Downed, HeroIdentity, Owner, Position};
use cc_core::hero::hero_name;
use cc_core::mission::{DialogueLine, VoiceStyle};

use super::state::{CampaignPhase, CampaignState};
use super::triggers::{DialogueEvent, Manner};
use crate::resources::SimClock;

/// How much the player wants to hear. `None` is for who wants to play only: the
/// stage and the cards stay empty too.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Chatter {
    All,
    #[default]
    Some,
    None,
}

/// In ticks, ten a second.
struct Manners {
    /// Silence after somebody spoke, before a talk and before a shout.
    before_talk: u32,
    before_shout: u32,
    /// How long each waits for its moment.
    talk_waits: u32,
    shout_waits: u32,
}

impl Chatter {
    fn manners(self) -> Manners {
        match self {
            Chatter::All => Manners { before_talk: 20, before_shout: 30, talk_waits: 250, shout_waits: 40 },
            _ => Manners { before_talk: 90, before_shout: 120, talk_waits: 100, shout_waits: 20 },
        }
    }
}

/// Between two talks of a story.
const A_BREATH: u32 = 10;
/// So long nobody has struck: a lull.
const LULL_TICKS: u32 = 20;
/// An enemy this near who has chosen one of ours is a fight, in tiles.
const IN_IT: i32 = 9;
/// After an order was answered nobody talks into it.
const AFTER_AN_ANSWER: u32 = 40;
/// The log keeps so many lines.
const LOG: usize = 300;

/// A mission begins with this much of the silence behind it.
const AT_THE_START: u32 = 60;
/// A last line this short is the point of a joke, and is said though a fight
/// has begun meanwhile. In letters.
const A_POINT: usize = 32;

/// How long a line stands: to notice it, and to read it.
pub fn ticks_to_read(text: &str) -> u32 {
    15 + text.chars().count() as u32 / 2
}

/// A line in the log.
#[derive(Debug, Clone)]
pub struct Said {
    pub line: DialogueLine,
    pub tick: u64,
    /// It was on the air. The others only stand here.
    pub heard: bool,
    /// The player's own words, and what was answered to them.
    pub order: bool,
}

struct Waits {
    lines: VecDeque<DialogueLine>,
    manner: Manner,
    since: u32,
}

#[derive(Resource)]
pub struct Air {
    /// The line on the air, and how long it has been and will be there.
    on: Option<(DialogueLine, u32, u32)>,
    /// What belongs to it and follows.
    rest: VecDeque<DialogueLine>,
    story: bool,
    waiting: Vec<Waits>,
    silence: u32,
    /// For how long nobody has fought.
    calm: u32,
    told: HashSet<String>,
    pub log: Vec<Said>,
    /// Goes up with every line that goes on the air.
    pub number: u64,
}

impl Default for Air {
    fn default() -> Self {
        Self {
            on: None,
            rest: VecDeque::new(),
            story: false,
            waiting: Vec::new(),
            silence: AT_THE_START,
            calm: LULL_TICKS,
            told: HashSet::new(),
            log: Vec::new(),
            number: 0,
        }
    }
}

impl Air {
    /// The line on the air now.
    pub fn line(&self) -> Option<&DialogueLine> {
        self.on.as_ref().map(|(line, ..)| line)
    }

    /// A story is being told, or waits for its turn: a mission ends after it.
    pub fn tells(&self) -> bool {
        self.story && self.on.is_some() || self.waiting.iter().any(|w| w.manner == Manner::Story)
    }

    /// How long it has been there, in ticks.
    pub fn since(&self) -> u32 {
        self.on.as_ref().map_or(0, |(_, since, _)| *since)
    }

    pub fn fighting(&self) -> bool {
        self.calm < LULL_TICKS
    }

    /// A mission begins, and with `again` the same one: what was said in the last
    /// try was said.
    pub fn begin_anew(&mut self, again: bool) {
        let told = std::mem::take(&mut self.told);
        *self = Air { number: self.number, ..default() };
        if again {
            self.told = told;
        }
    }

    /// Somebody has something to say.
    pub fn hear(&mut self, lines: &[DialogueLine], manner: Manner) {
        let new: VecDeque<_> = lines.iter().filter(|l| !self.told.contains(&l.text)).cloned().collect();
        if !new.is_empty() {
            self.waiting.push(Waits { lines: new, manner, since: 0 });
        }
    }

    /// What the player ordered was answered, in the same place: that goes first.
    pub fn make_room(&mut self) {
        self.on = None;
        self.rest.clear();
        self.silence = self.silence.max(AFTER_AN_ANSWER);
    }

    /// For the log only: spoken elsewhere, on the stage or to an order.
    pub fn note(&mut self, line: DialogueLine, tick: u64, heard: bool, order: bool) {
        if !order {
            self.told.insert(line.text.clone());
        }
        self.log.push(Said { line, tick, heard, order });
        self.cut_log();
    }

    /// For the log only, and once: lines one reads where nobody plays meanwhile, in the box and
    /// over heads, which are said again to whoever asks again.
    pub fn keep(&mut self, line: &DialogueLine, tick: u64) {
        if !self.log.iter().rev().any(|said| said.line.text == line.text && said.line.speaker == line.speaker) {
            self.log.push(Said { line: line.clone(), tick, heard: true, order: false });
            self.cut_log();
        }
    }

    fn cut_log(&mut self) {
        if self.log.len() > LOG {
            self.log.remove(0);
        }
    }

    pub fn told(&self, text: &str) -> bool {
        self.told.contains(text)
    }

    fn say(&mut self, line: DialogueLine, tick: u64) {
        self.number += 1;
        let stands = ticks_to_read(&line.text);
        self.on = Some((line.clone(), 0, stands));
        self.note(line, tick, true, false);
    }

    fn leave_out(&mut self, lines: impl IntoIterator<Item = DialogueLine>, tick: u64) {
        for line in lines {
            self.note(line, tick, false, false);
        }
    }

    /// One tick goes by. `lies`: who of this name cannot speak just now.
    pub fn pass(&mut self, fights: bool, chatter: Chatter, tick: u64, lies: impl Fn(&str) -> bool) {
        self.calm = if fights { 0 } else { self.calm.saturating_add(1) };
        if chatter == Chatter::None {
            self.on = None;
            let mut left: Vec<_> = self.rest.drain(..).collect();
            left.extend(self.waiting.drain(..).flat_map(|w| w.lines));
            self.leave_out(left, tick);
            return;
        }
        let manners = chatter.manners();
        if let Some((_, since, stands)) = &mut self.on {
            *since += 1;
            if *since < *stands {
                return;
            }
            self.on = None;
            // Nobody tells a story into a fight.
            let fighting = self.fighting();
            let last = self.rest.len() == 1;
            let story = self.story;
            let fits = |l: &DialogueLine| !fighting || story || last && l.text.chars().count() <= A_POINT;
            match self.rest.pop_front() {
                Some(next) if fits(&next) && !lies(&next.speaker) => self.say(next, tick),
                Some(next) => {
                    let left: Vec<_> = std::iter::once(next).chain(self.rest.drain(..)).collect();
                    self.leave_out(left, tick);
                    self.silence = 0;
                }
                None => self.silence = 0,
            }
            return;
        }
        self.silence += 1;
        for waits in &mut self.waiting {
            waits.since += 1;
        }
        let fighting = self.fighting();
        let may = |w: &Waits| {
            let speaks = w.lines.front().is_some_and(|l| !lies(&l.speaker));
            speaks
                && match w.manner {
                    Manner::Shout => self.silence >= manners.before_shout || w.since == 1 && self.number == 0,
                    Manner::Story => self.silence >= A_BREATH,
                    _ => !fighting && self.silence >= manners.before_talk,
                }
        };
        // The newest is about now, and a shout goes before a talk. A story goes in its order.
        let next = (0..self.waiting.len()).rev().filter(|i| may(&self.waiting[*i])).min_by_key(|i| {
            match self.waiting[*i].manner {
                Manner::Story => (0, *i),
                Manner::Shout => (1, 0),
                _ => (2, 0),
            }
        });
        if let Some(mut waits) = next.map(|i| self.waiting.remove(i)) {
            let first = waits.lines.pop_front().expect("has a line");
            self.rest = waits.lines;
            self.story = waits.manner == Manner::Story;
            self.say(first, tick);
        }
        let over = |w: &Waits| match w.manner {
            Manner::Story => false,
            Manner::Shout => w.since > manners.shout_waits,
            _ => w.since > manners.talk_waits,
        };
        let (gone, waiting) = std::mem::take(&mut self.waiting).into_iter().partition(over);
        self.waiting = waiting;
        self.leave_out(gone.into_iter().flat_map(|w: Waits| w.lines), tick);
    }
}

/// A line of somebody who has no file to write it in.
pub fn line(speaker: &str, text: impl Into<String>) -> DialogueLine {
    DialogueLine {
        speaker: speaker.into(),
        text: text.into(),
        voice_style: VoiceStyle::AiVoice,
        ..default()
    }
}

type Fighters<'w, 's> = Query<
    'w,
    's,
    (&'static Owner, &'static Position, Option<&'static AttackTarget>),
    (Without<Dead>, Without<Backdrop>),
>;

/// Whether one of the player's strikes at somebody, or is about to be struck.
fn fights(units: &Fighters) -> bool {
    units.iter().any(|(owner, at, target)| {
        let Some(whom) = target.and_then(|t| Entity::try_from_bits(t.target.0)).and_then(|e| units.get(e).ok()) else {
            return false;
        };
        let (at, there) = (at.world.to_grid(), whom.1.world.to_grid());
        owner.player_id == 0
            || whom.0.player_id == 0 && (at.x - there.x).abs() < IN_IT && (at.y - there.y).abs() < IN_IT
    })
}

pub fn air_system(
    clock: Res<SimClock>,
    mut campaign: ResMut<CampaignState>,
    chatter: Res<Chatter>,
    mut events: MessageReader<DialogueEvent>,
    mut air: ResMut<Air>,
    units: Fighters,
    fallen: Query<&HeroIdentity, With<Downed>>,
) {
    if campaign.answered {
        campaign.answered = false;
        air.silence = u32::MAX / 2;
    }
    for event in events.read() {
        match event.manner {
            Manner::Talk | Manner::Shout | Manner::Story => air.hear(&event.lines, event.manner),
            Manner::Scene | Manner::Burst => {}
        }
    }
    if !matches!(campaign.phase, CampaignPhase::InMission | CampaignPhase::Inactive) {
        return;
    }
    let fights = fights(&units);
    let lies = |name: &str| fallen.iter().any(|hero| hero_name(hero.hero_id) == name);
    air.pass(fights, *chatter, clock.tick, lies);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEACE: bool = false;
    const WAR: bool = true;

    /// What is heard in so many ticks.
    fn listen(air: &mut Air, fights: bool, ticks: u64) -> Vec<String> {
        let before = air.log.len();
        for tick in 0..ticks {
            air.pass(fights, Chatter::Some, tick, |_| false);
        }
        air.log[before..].iter().filter(|s| s.heard).map(|s| s.line.text.clone()).collect()
    }

    fn quiet_air() -> Air {
        Air { calm: 1000, silence: 1000, number: 1, ..default() }
    }

    #[test]
    fn a_talk_waits_for_a_lull_and_is_left_out_when_none_comes() {
        let mut air = quiet_air();
        air.hear(&[line("Grok", "one")], Manner::Talk);
        assert!(listen(&mut air, WAR, 50).is_empty());
        assert_eq!(listen(&mut air, PEACE, 40), ["one"]);
        listen(&mut air, PEACE, 200);
        air.hear(&[line("Grok", "two")], Manner::Talk);
        assert!(listen(&mut air, WAR, 200).is_empty());
        assert!(listen(&mut air, PEACE, 200).is_empty());
        assert!(air.log.iter().any(|s| s.line.text == "two" && !s.heard), "it stands in the log");
    }

    #[test]
    fn a_shout_comes_in_the_fight_and_the_next_one_waits_for_silence() {
        let mut air = quiet_air();
        air.hear(&[line("Patches", "Behind us!")], Manner::Shout);
        assert_eq!(listen(&mut air, WAR, 3), ["Behind us!"]);
        air.hear(&[line("Patches", "Again!")], Manner::Shout);
        assert!(listen(&mut air, WAR, 100).is_empty());
    }

    #[test]
    fn in_a_dream_every_line_has_its_turn() {
        let mut air = quiet_air();
        for text in ["one", "two", "three"] {
            air.hear(&[line("Rex", text), line("Kell", format!("{text}, and more"))], Manner::Story);
        }
        let heard = listen(&mut air, WAR, 400);
        assert_eq!(heard, ["one", "one, and more", "two", "two, and more", "three", "three, and more"]);
    }

    #[test]
    fn a_talk_stops_where_a_fight_begins_and_nothing_is_said_twice() {
        let mut air = quiet_air();
        let two = [line("Le Chat", "a"), line("Kelpie", "and this is how it went on, for a long while")];
        air.hear(&two, Manner::Talk);
        assert_eq!(listen(&mut air, PEACE, 2), ["a"]);
        assert!(listen(&mut air, WAR, 60).is_empty());
        air.hear(&two, Manner::Talk);
        assert!(listen(&mut air, PEACE, 400).is_empty());
        air.hear(&[line("Grok", "c"), line("Kelpie", "Is this really the time?")], Manner::Talk);
        assert_eq!(listen(&mut air, PEACE, 2), ["c"]);
        assert_eq!(listen(&mut air, WAR, 60), ["Is this really the time?"], "the point of a joke");
    }
}
