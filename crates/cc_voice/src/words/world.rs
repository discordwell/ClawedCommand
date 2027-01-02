//! The words in the running game: the picture of the field is taken from the
//! world here, and what the words come to goes back into it.

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::abilities::AbilityId;
use cc_core::building_stats::building_stats;
use cc_core::commands::{CommandSource, EntityId};
use cc_core::components::{
    AbilitySlots, AttackMoveTarget, AttackTarget, Backdrop, BuildOrder, Building, ChasingTarget, CursorGridPos, Dead,
    Downed, Faction, Gathering, Health, HeroIdentity, Look, MoveTarget, Owner, Path, Position, ProductionQueue,
    Berries, ResourceDeposit, Selected, UnderConstruction, UnitKind, UnitType,
    WaveMember,
};
use cc_core::coords::GridPos;
use cc_core::mission::{GuideMark, ObjectiveCondition};
use cc_core::status_effects::StatusEffects;
use cc_sim::ai::fsm::faction_map;
use cc_sim::campaign::air::{Air, Chatter};
use cc_sim::campaign::barriers::Bars;
use cc_sim::campaign::junk::Load;
use cc_sim::campaign::mutator_state::ControlRestrictions;
use cc_sim::campaign::state::CampaignState;
use cc_sim::campaign::thief::Glitter;
use cc_sim::campaign::triggers::WORD_ORDERS;
use cc_sim::resources::{
    CommandQueue, ControlGroups, GameState, MapResource, PlayerResources, SimClock, VoiceOverride,
};
use cc_sim::systems::parcel_system::Parcel;

use super::act::{Listening, Memory, Outcome, carry_out};
use super::answer::{self, Answer, Moment, Wit};
use super::duties::{Duties, waiting};
use super::field::{Deposit, Field, House, Purse, Unit, center};
use super::places::{NamedSpot, find_places};
use super::read::{Said, read, tokens};
use super::{act, careful};
use super::read::{Act, Clause};
use super::talk::Talk;
use crate::events::{Antic, Echo, Heard, VoiceCommandEvent, VoiceOutcome, VoicePingRequest, Volume};
use crate::grammar::VoiceScene;
use crate::status::VoiceStatus;
use crate::intent::{apply_voice_buff_to_entities, infer_faction_from_hq, parse_voice_command};

/// The words are the local player's.
const ME: u8 = 0;

/// What the player can see and where the camera looks; the client keeps it
/// up to date. Without it everything counts as seen.
#[derive(Resource, Debug, Default, Clone)]
pub struct Sight {
    pub width: u32,
    /// Tile by tile; empty means no fog.
    pub visible: Vec<bool>,
    /// The tile in the middle of the view.
    pub view: Option<GridPos>,
    /// The mouse is over the map, not over a button.
    pub pointing: bool,
}

impl Sight {
    fn sees(&self, at: GridPos) -> bool {
        if self.visible.is_empty() || at.x < 0 || at.y < 0 || at.x >= self.width as i32 {
            return self.visible.is_empty();
        }
        self.visible.get(at.y as usize * self.width as usize + at.x as usize).copied().unwrap_or(false)
    }
}

/// Le Chat between two sentences: what he remembers, what he keeps doing,
/// and the last thing he said.
#[derive(Resource, Debug, Default)]
pub struct LeChat {
    pub memory: Memory,
    pub duties: Duties,
    pub wit: Wit,
    pub line: Option<Line>,
    /// What was ordered and is not there yet, and what it waits for.
    pub waiting: String,
    /// Who of them was ever in sight and has not fallen since.
    met: BTreeMap<u64, UnitKind>,
    /// When the last one was in sight.
    last_look: Option<u64>,
    /// When the word about the beds was said last.
    beds: Option<u64>,
    /// Where my side stood when the mission began.
    start: Option<GridPos>,
    /// To notice that another mission began.
    tick: u64,
    lines: u64,
}

impl LeChat {
    /// Who of them is in sight now is known from now on, until it falls.
    fn take_note(&mut self, eyes: &Eyes, tick: u64) {
        let sees = |at: GridPos| eyes.sight.as_ref().is_none_or(|s| s.sees(at));
        let theirs = || eyes.units.iter().filter(|u| u.3.player_id != ME && !u.9.1);
        self.met.retain(|id, _| Entity::try_from_bits(*id).is_some_and(|e| eyes.units.contains(e)));
        for (entity, kind, .., look, _, _) in theirs().filter(|u| sees(u.2.world.to_grid())) {
            let kind = if let Some(Look::As(kind)) = look { *kind } else { kind.kind };
            self.met.insert(entity.to_bits(), kind);
            self.last_look = Some(tick);
        }
    }

    fn recall(&self, mut field: Field) -> Field {
        field.met = self.met.values().copied().collect();
        field.last_look = self.last_look.map(|at| self.tick.saturating_sub(at) / 10);
        field
    }
}

/// One thing Le Chat said.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub answer: Answer,
    /// The words he answers; `None` when he speaks up by himself.
    pub said: Option<String>,
    /// Counts up, so a line said twice is still a new one.
    pub number: u64,
    tick: u64,
}

/// A line may not have been read when the next one comes so soon, in ticks.
const UNREAD: u64 = 40;
/// So long the word about the beds rests, in ticks.
const BEDS_AGAIN: u64 = 900;

impl LeChat {
    fn say(&mut self, mut answer: Answer, said: Option<&str>) {
        // Who types two orders in a row misses it when the first one failed.
        let lost = self.line.as_ref().filter(|l| !l.answer.ok && self.tick < l.tick + UNREAD);
        if let (Some(lost), Some(said), true) = (lost.and_then(|l| l.said.as_ref()), said, answer.ok)
            && lost != said
        {
            answer.text += &format!(" But \"{}\" didn't work.", lost.trim());
        }
        self.lines += 1;
        self.line = Some(Line { answer, said: said.map(str::to_string), number: self.lines, tick: self.tick });
    }

    /// Another mission: everything is forgotten, but not which jokes were told.
    fn begin_anew(&mut self) {
        *self = LeChat { wit: std::mem::take(&mut self.wit), lines: self.lines, ..LeChat::default() };
    }
}

type UnitRow = (
    Entity,
    &'static UnitType,
    &'static Position,
    &'static Owner,
    Option<&'static Health>,
    Option<&'static HeroIdentity>,
    Option<&'static AbilitySlots>,
    Option<&'static Look>,
    Has<Selected>,
    (Has<Downed>, Has<Backdrop>, Has<Load>),
);
type Busy = Or<(
    With<MoveTarget>,
    With<Path>,
    With<AttackTarget>,
    With<AttackMoveTarget>,
    With<Gathering>,
    With<ChasingTarget>,
    With<BuildOrder>,
)>;
type HouseRow = (
    Entity,
    &'static Building,
    &'static Position,
    &'static Owner,
    Option<&'static ProductionQueue>,
    Has<UnderConstruction>,
    Has<Bars>,
);

/// What a skirmish would have a newcomer do next: the client writes it, for
/// "what should I do now?".
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct NextStep(pub String);

/// What each trick does: the client says it on its buttons, and Le Chat when
/// he is asked.
#[derive(Resource, Clone, Copy)]
pub struct TrickLines(pub fn(AbilityId) -> Option<&'static str>);

/// Everything a [`Field`] is made of.
#[derive(SystemParam)]
pub struct Eyes<'w, 's> {
    units: Query<'w, 's, UnitRow, (Without<Dead>, Without<Building>)>,
    busy: Query<'w, 's, (), Busy>,
    builders: Query<'w, 's, (&'static BuildOrder, &'static Owner)>,
    fights: Query<'w, 's, (), With<AttackTarget>>,
    houses: Query<'w, 's, HouseRow, Without<Dead>>,
    deposits: Query<'w, 's, (Entity, &'static Position, &'static ResourceDeposit, Has<Berries>)>,
    glitter: Query<'w, 's, (&'static Position, &'static Glitter)>,
    parcels: Query<'w, 's, &'static Position, With<Parcel>>,
    waves: Query<'w, 's, (&'static WaveMember, &'static Position, &'static Owner, Has<Backdrop>), Without<Dead>>,
    map: Res<'w, MapResource>,
    groups: Res<'w, ControlGroups>,
    cursor: Option<Res<'w, CursorGridPos>>,
    sight: Option<Res<'w, Sight>>,
    purses: Option<Res<'w, PlayerResources>>,
    campaign: Option<Res<'w, CampaignState>>,
    restrictions: Option<Res<'w, ControlRestrictions>>,
    next: Option<Res<'w, NextStep>>,
    tricks: Option<Res<'w, TrickLines>>,
    air: Option<Res<'w, Air>>,
    chatter: Option<Res<'w, Chatter>>,
}

impl Eyes<'_, '_> {
    fn moment(&self, tick: u64) -> Moment {
        Moment {
            tick,
            fights: self.air.as_ref().is_some_and(|air| air.fighting()),
            chatter: self.chatter.as_ref().map_or_else(Chatter::default, |c| **c),
        }
    }

    /// The field as it is now. `typing`: the pointer rests on the line and
    /// not on the map, so "here" is the middle of the view.
    pub fn field(&self, typing: bool, start: Option<GridPos>) -> Field {
        let sees = |at: GridPos| self.sight.as_ref().is_none_or(|s| s.sees(at));
        let mut field = Field::new(self.map.map.clone());
        for (entity, kind, pos, owner, health, hero, slots, look, selected, (down, watches, carries)) in &self.units {
            let at = pos.world.to_grid();
            let unit = Unit {
                id: EntityId(entity.to_bits()),
                // The name the player sees is the one that counts.
                kind: match look {
                    Some(Look::As(kind)) => *kind,
                    _ => kind.kind,
                },
                hero: hero.map(|h| h.hero_id),
                look: look.copied(),
                at,
                hp: health.map_or(1.0, |h| h.current.to_num()),
                max_hp: health.map_or(1.0, |h| h.max.to_num()),
                seen: owner.player_id == ME || sees(at),
                selected,
                busy: self.busy.contains(entity),
                fights: self.fights.contains(entity),
                builds: self.builders.contains(entity),
                abilities: slots.map_or_else(Vec::new, |s| {
                    s.slots
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| {
                            use cc_core::abilities::{AbilityActivation, ability_def};
                            ability_def(a.id).activation != AbilityActivation::Passive
                        })
                        .map(|(i, a)| (i as u8, a.id, a.is_ready()))
                        .collect()
                }),
            };
            match owner.player_id == ME {
                _ if watches => field.others.push(unit),
                // Zip with the prototype walks as the story says.
                true if carries => field.others.push(unit),
                true if down => field.down.push(unit),
                true => field.mine.push(unit),
                false => field.foes.push(unit),
            }
        }
        for (entity, building, pos, owner, queue, unfinished, bars) in &self.houses {
            let at = pos.world.to_grid();
            let mine = owner.player_id == ME;
            field.houses.push(House {
                id: EntityId(entity.to_bits()),
                kind: building.kind,
                bars,
                at,
                mine,
                ready: !unfinished,
                seen: mine || sees(at),
                queued: queue.map_or(0, |q| q.queue.len()),
            });
        }
        field.plans = self.builders.iter().filter(|(_, o)| o.player_id == ME).map(|(b, _)| b.building_kind).collect();
        for (entity, pos, deposit, berries) in &self.deposits {
            if deposit.remaining > 0 {
                let id = EntityId(entity.to_bits());
                field.deposits.push(Deposit { id, what: deposit.resource_type, berries, at: pos.world.to_grid() });
            }
        }
        field.glitter =
            self.glitter.iter().filter(|(_, g)| g.by != ME).map(|(at, _)| at.world.to_grid()).collect();
        field.groups = self.groups.groups.to_vec();
        field.start = start;
        let view = self.sight.as_ref().and_then(|s| s.view);
        let pointing = self.sight.as_ref().is_none_or(|s| s.pointing);
        let cursor = self.cursor.as_ref().filter(|_| pointing).and_then(|c| c.pos);
        field.here = if typing { view.or(cursor) } else { cursor.or(view) };
        field.faction = self.my_faction(&field);
        // A world without an economy counts no costs.
        field.purse = Purse { food: 100_000, gpu: 100_000, supply: 0, cap: 1000 };
        if let Some(mine) = self.purses.as_ref().and_then(|p| p.players.get(ME as usize)) {
            field.purse = Purse {
                food: mine.food,
                gpu: mine.gpu_cores,
                supply: mine.supply,
                cap: mine.supply_cap,
            };
            field.done = mine.completed_upgrades.clone();
        }
        if let Some(rules) = &self.restrictions {
            field.can_build = rules.building_enabled;
            field.trainable = rules.allowed_unit_kinds.clone();
        }
        // "Get the parcel".
        let parcels = self.parcels.iter().map(|at| NamedSpot {
            name: "the parcel".into(),
            also: ["package", "crate", "supplies", "box in the middle"].map(String::from).into(),
            at: at.world.to_grid(),
        });
        let mut named: Vec<NamedSpot> = parcels.collect();
        if let Some(campaign) = &self.campaign
            && let Some(mission) = &campaign.current_mission
        {
            field.sneaks = mission.sneaks;
            let open = |id: &str| !campaign.objective_status.iter().any(|o| o.id == id && o.completed);
            let mut goals: Vec<_> = mission.objectives.iter().filter(|o| open(&o.id)).collect();
            // "Kelpie must survive" is a rule, not something to go and do.
            goals.sort_by_key(|o| (matches!(o.condition, ObjectiveCondition::HeroDied(_)), !o.primary));
            field.goals = goals.into_iter().map(|o| o.description.clone()).collect();
            // A guided mission says what comes next.
            let step = mission.guide.get(campaign.guide_step).map(|s| s.as_shown(campaign.guide_hint));
            if let Some(step) = step {
                field.goals.insert(0, step.text.clone());
                field.goal = step.marks().into_iter().find_map(|mark| match mark {
                    GuideMark::Pos(at) => Some(at),
                    GuideMark::Wave(wave) => {
                        self.waves.iter().find(|(w, ..)| w.wave_id == wave).map(|(_, p, ..)| p.world.to_grid())
                    }
                    GuideMark::House(kind) => {
                        field.houses.iter().find(|h| h.mine && h.kind == kind).map(|h| h.at)
                    }
                    GuideMark::Nowhere => None,
                });
            }
            named.extend(
                mission.places.iter().map(|p| NamedSpot { name: p.name.clone(), also: p.also.clone(), at: p.at }),
            );
            // "Go to Zip": friends the mission calls by a name of their own.
            for (wave, at, owner, watches) in &self.waves {
                let id = &wave.wave_id;
                // Somebody who speaks, and no "first" or "rescue".
                let speaks = |l: &cc_core::mission::DialogueLine| l.speaker.to_lowercase().split(' ').any(|w| w == id);
                let plain = !super::read::known(id) && mission.dialogue.iter().any(speaks);
                let met = named.iter().any(|n: &NamedSpot| n.also.contains(id));
                if plain && !met && (owner.player_id == ME || watches) {
                    let name = id[..1].to_uppercase() + &id[1..];
                    let mut also = vec![id.clone()];
                    also.extend(WITH.iter().filter(|(who, _)| who == id).map(|(_, what)| (*what).to_string()));
                    named.push(NamedSpot { name, also, at: at.world.to_grid() });
                }
            }
            // "Down to the next hall": what the goal line calls the place is a
            // name for it, unless the mission has one. What lies where an earlier
            // line said goes on lying there.
            for (i, step) in mission.guide.iter().enumerate().take(campaign.guide_step + 1).rev() {
                let on_the_ground = step.marks().into_iter().find_map(|m| if let GuideMark::Pos(at) = m { Some(at) } else { None });
                let at = if i == campaign.guide_step { field.goal } else { on_the_ground };
                let (Some(at), Some(name)) = (at, named_in(&step.text, on_the_ground.is_some())) else { continue };
                if i < campaign.guide_step && name.contains("next") {
                    continue;
                }
                let known = |n: &NamedSpot| {
                    n.name.to_lowercase().ends_with(&name) || n.also.iter().any(|a| *a == name)
                };
                if !named.iter().any(known) {
                    let last = name.rsplit(' ').next().unwrap_or(&name);
                    let called = THINGS.iter().filter(|(thing, _)| *thing == last).flat_map(|(_, called)| *called);
                    let also = std::iter::once(name.clone()).chain(called.map(|c| (*c).to_string())).collect();
                    named.push(NamedSpot { name: format!("the {name}"), also, at });
                }
            }
        }
        field.explain = self.tricks.as_ref().map(|t| t.0);
        field.advice = self.next.as_ref().map(|n| n.0.clone()).filter(|n| !n.is_empty());
        field.places = find_places(&field.map, &named);
        field
    }

    /// Whose buildings I build: by my headquarters, else by whoever trains
    /// things here, else by my workers.
    fn my_faction(&self, field: &Field) -> Faction {
        let mine = || field.houses.iter().filter(|h| h.mine);
        if let Some(hq) = mine().find(|h| h.kind.is_hq()) {
            return infer_faction_from_hq(hq.kind);
        }
        let made = mine().flat_map(|h| building_stats(h.kind).can_produce).copied();
        let workers = field.mine.iter().filter(|u| u.is_worker()).map(|u| u.kind);
        made.chain(workers).find_map(act::faction_of).unwrap_or(Faction::CatGpt)
    }
}

/// Where the words of a sentence go.
#[derive(SystemParam)]
pub struct Hands<'w, 's> {
    commands: Commands<'w, 's>,
    queue: ResMut<'w, CommandQueue>,
    spoken_for: ResMut<'w, VoiceOverride>,
    pings: MessageWriter<'w, VoicePingRequest>,
    effects: Query<'w, 's, Option<&'static StatusEffects>, Without<Dead>>,
}

impl Hands<'_, '_> {
    fn apply(&mut self, outcome: &Outcome, field: &Field) {
        for command in &outcome.commands {
            self.queue.push_sourced(Some(ME), CommandSource::VoiceCommand, command.clone());
        }
        // Scripts leave these units alone for a while.
        self.spoken_for.set(&outcome.ordered);
        // Commands with a place or a foe are marked by the renderer, as clicks
        // are; the rest gets a ring around those who heard it.
        for at in &outcome.rings {
            self.pings.write(VoicePingRequest { target: *at, elevation: field.map.elevation_at(*at) });
        }
        let fired_up: Vec<Entity> =
            outcome.fired_up.iter().filter_map(|id| Entity::try_from_bits(id.0)).collect();
        apply_voice_buff_to_entities(&mut self.commands, &fired_up, &self.effects);
    }
}

/// A Claude commands beside the player. What the game cannot carry out goes to
/// it, and whatever is said to it by name.
#[derive(Resource, Default)]
pub struct ClaudeListens(pub bool);

pub const CLAUDE_HEARD: &str = "Claude heard you.";

/// Whether somebody speaks to Claude: "Claude, hold the ford", "hey claude". The
/// microphone writes the name in ways of its own.
fn to_claude(event: &VoiceCommandEvent) -> bool {
    let text = event.text.to_lowercase();
    let mut words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let first = words.next();
    let name = if matches!(first, Some("hey" | "ok" | "okay" | "hello" | "hi")) { words.next() } else { first };
    matches!(name, Some("claude")) || !event.typed && matches!(name, Some("claud" | "cloud" | "clawd"))
}

/// Read what was typed or said and do it, while an RTS mission listens.
pub fn hear_words(
    mut events: MessageReader<VoiceCommandEvent>,
    scene: Res<VoiceScene>,
    eyes: Eyes,
    mut hands: Hands,
    clock: Option<Res<SimClock>>,
    mut le_chat: ResMut<LeChat>,
    claude: Option<Res<ClaudeListens>>,
    mut outcomes: MessageWriter<VoiceOutcome>,
    mut late: Local<Option<(u64, VoiceCommandEvent)>>,
) {
    let claude = claude.is_some_and(|c| c.0);
    let now = clock.as_ref().map_or(0, |c| c.tick);
    // Enter was pressed in the moment a scene began: the order waits for its end,
    // but not for another mission.
    let waited = late.take_if(|_| *scene == VoiceScene::Rts).filter(|(tick, _)| *tick <= now).map(|(_, event)| event);
    for event in waited.iter().chain(events.read()) {
        if *scene != VoiceScene::Rts {
            if *scene == VoiceScene::Off && event.typed {
                *late = Some((now, event.clone()));
            }
            continue;
        }
        if claude && to_claude(event) {
            le_chat.say(Answer::new(true, CLAUDE_HEARD), Some(&event.text));
            let (text, result) = (event.text.clone(), Ok(CLAUDE_HEARD.into()));
            let echo = Echo { volume: event.volume, typed: event.typed, ..Echo::default() };
            outcomes.write(VoiceOutcome { text, result, heard: Heard::Unparsed, echo, told: true });
            continue;
        }
        if eyes.restrictions.as_ref().is_some_and(|r| !r.voice_enabled) {
            let reason = "Nobody listens to words on this one. Mouse and keys only.";
            le_chat.say(Answer::new(false, reason), Some(&event.text));
            outcomes.write(VoiceOutcome::refused(&event.text, reason));
            continue;
        }
        let field = le_chat.recall(eyes.field(event.typed, le_chat.start));
        let (caught, listening) = if event.typed {
            (careful::Caught { reading: read(&event.text, &field), meant: None }, Listening::Selected)
        } else {
            let heard: Vec<String> = std::iter::once(&event.text).chain(&event.or).cloned().collect();
            (careful::catch(&heard, &field), Listening::All)
        };
        let careful::Caught { mut reading, meant } = caught;
        let meant = if event.typed { meant } else { names_right(meant.as_deref().unwrap_or(&event.text)).or(meant) };
        // An open ear hears the whole room.
        if event.overheard && matches!(reading.said, Said::Lost { word: None } | Said::Ask(super::talk::Question::Dunno)) {
            continue;
        }
        if let Said::Orders(clauses) = &mut reading.said {
            as_it_was_said(clauses, event, &field);
        }
        let mut echo = Echo { meant, volume: event.volume, typed: event.typed, ..Echo::default() };
        let le_chat = &mut *le_chat;
        if le_chat.line.is_none() {
            // Nobody gives the first order at the same moment twice.
            le_chat.wit.begin_anew(now);
        }
        let (answer, heard) = match &reading.said {
            Said::Orders(clauses) => {
                let mut outcome = carry_out(clauses, &field, &mut le_chat.memory, listening);
                match event.volume {
                    Volume::Yelled => outcome.fired_up.clone_from(&outcome.ordered),
                    Volume::Whispered => outcome.fired_up.clear(),
                    Volume::Said => {}
                }
                hands.apply(&outcome, &field);
                echo.who = outcome.results.iter().flatten().flat_map(|did| did.who.ids.iter().copied()).collect();
                // The mission counts orders in words by their commands
                // (`word_order_system`). "Protect Kelpie" may have none yet.
                if outcome.commands.is_empty() && outcome.results.iter().any(Result::is_ok) {
                    hands.commands.queue(|world: &mut World| {
                        if let Some(mut campaign) = world.get_resource_mut::<CampaignState>() {
                            *campaign.counters.entry(WORD_ORDERS.into()).or_insert(0) += 1;
                        }
                    });
                }
                le_chat.duties.take_in(&outcome, now);
                (answer::to_orders(&outcome, &reading, &field, eyes.moment(now), &mut le_chat.wit), Heard::Order)
            }
            said => {
                echo.antic = antic(said);
                if echo.antic.is_some() {
                    echo.who = field.mine.iter().map(|u| u.id).collect();
                }
                let (duties, wit) = (&le_chat.duties, &mut le_chat.wit);
                let answer = answer::to_words(said, &event.text, &field, duties, eyes.moment(now), wit);
                // An order verb in words that made no order: a connected
                // commander may understand it (see `Heard`).
                let verb = matches!(said, Said::Lost { .. })
                    && parse_voice_command(&event.text, &careful::roster(&field)).action.is_some();
                (answer, if verb { Heard::Unparsed } else { Heard::Talk })
            }
        };
        let told = claude && heard != Heard::Order && !answer.ok;
        let answer = if told {
            Answer::new(true, CLAUDE_HEARD)
        } else {
            answer.in_words_of(field.faction).after(event, &echo)
        };
        info!("Words: \"{}\" -> {}", event.text, answer.text);
        let result = if answer.ok { Ok(answer.text.clone()) } else { Err(answer.text.clone()) };
        outcomes.write(VoiceOutcome { text: event.text.clone(), result, heard, echo, told });
        le_chat.say(answer, Some(&event.text));
    }
}

/// The same words mean something else when they are whispered, or yelled in a fight.
fn as_it_was_said(clauses: &mut [Clause], event: &VoiceCommandEvent, field: &Field) {
    // "RUN!" in the middle of it is not for more of it.
    let run = tokens(&event.text).iter().filter(|w| *w != "." && *w != ",").all(|w| w == "run");
    for clause in clauses {
        match &mut clause.act {
            act @ Act::Go(None) if run && field.mine.iter().any(|u| u.fights) => *act = Act::Retreat,
            act @ Act::Go(Some(_)) if event.volume == Volume::Whispered => {
                let Act::Go(spot) = std::mem::replace(act, Act::Stop) else { unreachable!() };
                *act = Act::Sneak(spot);
            }
            _ => {}
        }
    }
}

/// What they do about words that are no order.
fn antic(said: &Said) -> Option<Antic> {
    match said {
        Said::Lost { .. } => Some(Antic::Puzzled),
        Said::Talk(Talk::Jump) => Some(Antic::Jump),
        Said::Talk(Talk::Dance | Talk::Sing | Talk::Win) => Some(Antic::Dance),
        Said::Talk(Talk::GoodKitty | Talk::Pet | Talk::Treat | Talk::Love | Talk::Praise) => Some(Antic::Purr),
        Said::Talk(Talk::PlayDead) => Some(Antic::PlayDead),
        Said::Talk(Talk::Meow) => Some(Antic::Meow),
        _ => None,
    }
}

/// The sentence with the names of the units as they are, if they were not.
fn names_right(text: &str) -> Option<String> {
    let mut changed = false;
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| {
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            match super::read::name_right(&bare) {
                Some(right) => {
                    changed = true;
                    word.to_lowercase().replace(&bare, &right)
                }
                None => word.to_string(),
            }
        })
        .collect();
    changed.then(|| words.join(" "))
}

/// Who is meant by what somebody is saying, while it is still being said.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Meant {
    pub who: Vec<EntityId>,
    /// The words so far, with the names they stand for.
    pub words: String,
}

/// Look up who the words so far are for.
pub fn listen_in(
    scene: Res<VoiceScene>,
    status: Res<VoiceStatus>,
    eyes: Eyes,
    le_chat: Res<LeChat>,
    mut meant: ResMut<Meant>,
    mut read_last: Local<String>,
) {
    let partial = status.partial.as_deref().filter(|_| *scene == VoiceScene::Rts).unwrap_or_default();
    if *read_last == partial {
        return;
    }
    partial.clone_into(&mut read_last);
    let field = eyes.field(false, le_chat.start);
    let words: Vec<&str> = partial.split_whitespace().collect();
    // "Hissers hold the" says already whom it is for.
    let who = (0..words.len().min(3)).find_map(|less| {
        let (part, rest) = words.split_at(words.len() - less);
        let caught = careful::catch(&[part.join(" ")], &field);
        let who: Vec<EntityId> = match caught.reading.said {
            Said::Orders(clauses) => {
                let outcome = carry_out(&clauses, &field, &mut le_chat.memory.clone(), Listening::All);
                outcome.results.iter().flatten().flat_map(|did| did.who.ids.iter().copied()).collect()
            }
            Said::Called(who) => act::members(&who, &field).iter().map(|u| u.id).collect(),
            _ => return None,
        };
        let said = caught.meant.into_iter().chain(rest.iter().map(|w| (*w).to_string())).collect::<Vec<_>>();
        let said = if said.len() > rest.len() { said.join(" ") } else { partial.to_string() };
        Some((who, said))
    });
    let (who, said) = who.unwrap_or_else(|| (Vec::new(), partial.to_string()));
    let said = names_right(&said).unwrap_or(said);
    meant.set_if_neq(Meant { who, words: said });
}

/// How often the standing orders look around, in ticks.
const LOOK_EVERY: u64 = 3;

/// Keep the standing orders going, and forget everything when another
/// mission begins.
pub fn keep_duties(
    scene: Res<VoiceScene>,
    state: Option<Res<GameState>>,
    clock: Res<SimClock>,
    eyes: Eyes,
    mut hands: Hands,
    mut le_chat: ResMut<LeChat>,
) {
    if clock.tick < le_chat.tick {
        le_chat.begin_anew();
    }
    if *scene != VoiceScene::Rts || clock.tick == le_chat.tick && le_chat.start.is_some() {
        return;
    }
    if le_chat.start.is_none() {
        let mine = eyes.units.iter().filter(|u| u.3.player_id == ME).map(|u| u.2.world.to_grid());
        le_chat.start = center(mine);
    }
    le_chat.tick = clock.tick;
    if clock.tick % LOOK_EVERY == 0 {
        le_chat.take_note(&eyes, clock.tick);
    }
    let playing = state.is_none_or(|s| *s == GameState::Playing);
    if playing && clock.tick % LOOK_EVERY != 0 {
        return;
    }
    if !playing || le_chat.duties.is_empty() {
        le_chat.waiting.clear();
        return;
    }
    let field = le_chat.recall(eyes.field(true, le_chat.start));
    let le_chat = &mut *le_chat;
    for due in le_chat.duties.step(&field, clock.tick, &mut le_chat.memory) {
        hands.apply(&due.outcome, &field);
        if let Some(news) = &due.news {
            let answer = answer::to_news(news, eyes.moment(clock.tick), &mut le_chat.wit).in_words_of(field.faction);
            le_chat.say(answer, None);
        }
    }
    le_chat.waiting = Answer::new(true, waiting(le_chat.duties.list(), &field)).in_words_of(field.faction).text;
    // The bar says it all the time in small letters; once it is worth a word.
    let told = le_chat.beds.is_some_and(|at| clock.tick < at + BEDS_AGAIN);
    if !told && le_chat.waiting.contains("Waiting for beds") && le_chat.waiting.contains("Build a") {
        le_chat.beds = Some(clock.tick);
        let supply = act::building_name(faction_map(field.faction).supply);
        let text = format!("No bed left for the next one: {} of {} taken. Try \"build a {supply}\".", field.purse.supply, field.purse.cap);
        le_chat.say(Answer::new(true, text), None);
    }
}

/// A click is an order too: it ends what the same units were told in words.
pub fn mouse_overrules(queue: Res<CommandQueue>, mut le_chat: ResMut<LeChat>) {
    if le_chat.duties.is_empty() && le_chat.memory.tasks.is_empty() {
        return;
    }
    let moved = |c: &cc_sim::resources::QueuedCommand| {
        use cc_core::commands::GameCommand as G;
        c.source == CommandSource::PlayerInput && !matches!(c.command, G::Select { .. } | G::SetControlGroup { .. })
    };
    let ids: Vec<EntityId> =
        queue.commands.iter().filter(|c| moved(c)).filter_map(|c| c.command.unit_ids()).flatten().copied().collect();
    if !ids.is_empty() {
        le_chat.duties.release(&ids);
        le_chat.memory.tasks.retain(|id| !ids.contains(id));
    }
}

/// What is always where that one is.
const WITH: &[(&str, &str)] = &[("zip", "prototype"), ("zip", "bench")];

/// What people call a thing that lies there, besides what the goal line does.
const THINGS: &[(&str, &[&str])] = &[("rod", &["rod", "stick", "taser", "pole", "taser stick", "that thing", "weapon", "zapper"])];

/// The place a goal line names: "the next hall" in "Down to the next hall",
/// and "the ridge" in "Climb the ridge", if it is a spot `on_the_ground`.
fn named_in(goal: &str, on_the_ground: bool) -> Option<String> {
    // "Kelpie to Zip: it goes twice as fast"
    let goal = goal.split([':', ',']).next()?.trim_end_matches(['!', '.']).to_lowercase();
    let way = goal.rsplit_once(" to the ").or_else(|| goal.rsplit_once(" into the "));
    // "Look at the red marks" too, but not "Kill the big one": that is somebody.
    let own = |(_, name): &(&str, &str)| on_the_ground || !name.split(' ').next_back().is_some_and(super::read::known);
    // "Kelpie to Zip", who is nobody's unit.
    let one = |(_, name): &(&str, &str)| !name.contains(' ');
    let (_, name) = way
        .or_else(|| goal.rsplit_once(" the ").filter(own))
        .or_else(|| goal.rsplit_once(" to ").filter(one))?;
    let plain = name.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-')
        && !name.split(' ').any(super::read::is_somebody);
    // "Past the patrol" must not take the word away from who is told to patrol.
    (plain && name.split(' ').count() <= 3 && !super::read::is_order(name)).then(|| name.to_string())
}
