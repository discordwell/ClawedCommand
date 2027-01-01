//! The words in the running game: the picture of the field is taken from the
//! world here, and what the words come to goes back into it.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::commands::{CommandSource, EntityId};
use cc_core::components::{
    AbilitySlots, AttackMoveTarget, AttackTarget, Backdrop, BuildOrder, Building, ChasingTarget, CursorGridPos, Dead,
    Downed, Faction, Gathering, Health, HeroIdentity, Look, MoveTarget, Owner, Path, Position, ProductionQueue,
    Berries, ResourceDeposit, Selected, UnderConstruction, UnitType,
    WaveMember,
};
use cc_core::coords::GridPos;
use cc_core::mission::{GuideMark, ObjectiveCondition};
use cc_core::status_effects::StatusEffects;
use cc_sim::campaign::barriers::Bars;
use cc_sim::campaign::junk::Load;
use cc_sim::campaign::mutator_state::ControlRestrictions;
use cc_sim::campaign::state::CampaignState;
use cc_sim::campaign::thief::Glitter;
use cc_sim::campaign::triggers::WORD_ORDERS;
use cc_sim::resources::{
    CommandQueue, ControlGroups, GameState, MapResource, PlayerResources, SimClock, VoiceOverride,
};

use super::act::{Listening, Memory, Outcome, carry_out};
use super::answer::{self, Answer, Wit};
use super::duties::{Duties, Duty, Gate, Job, describe};
use super::field::{Deposit, Field, House, Purse, Unit, center};
use super::places::{NamedSpot, find_places};
use super::read::{Said, read};
use super::{act, careful};
use crate::events::{Heard, VoiceCommandEvent, VoiceOutcome, VoicePingRequest};
use crate::grammar::VoiceScene;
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
    /// What was ordered and waits for food or for its turn, in a few words.
    pub waiting: String,
    /// Where my side stood when the mission began.
    start: Option<GridPos>,
    /// To notice that another mission began.
    tick: u64,
    lines: u64,
}

/// One thing Le Chat said.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub answer: Answer,
    /// The words he answers; `None` when he speaks up by himself.
    pub said: Option<String>,
    /// Counts up, so a line said twice is still a new one.
    pub number: u64,
}

impl LeChat {
    fn say(&mut self, answer: Answer, said: Option<&str>) {
        self.lines += 1;
        self.line = Some(Line { answer, said: said.map(str::to_string), number: self.lines });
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

/// Everything a [`Field`] is made of.
#[derive(SystemParam)]
pub struct Eyes<'w, 's> {
    units: Query<'w, 's, UnitRow, (Without<Dead>, Without<Building>)>,
    busy: Query<'w, 's, (), Busy>,
    builders: Query<'w, 's, (), With<BuildOrder>>,
    houses: Query<'w, 's, HouseRow, Without<Dead>>,
    deposits: Query<'w, 's, (Entity, &'static Position, &'static ResourceDeposit, Has<Berries>)>,
    glitter: Query<'w, 's, (&'static Position, &'static Glitter)>,
    waves: Query<'w, 's, (&'static WaveMember, &'static Position, &'static Owner, Has<Backdrop>), Without<Dead>>,
    map: Res<'w, MapResource>,
    groups: Res<'w, ControlGroups>,
    cursor: Option<Res<'w, CursorGridPos>>,
    sight: Option<Res<'w, Sight>>,
    purses: Option<Res<'w, PlayerResources>>,
    campaign: Option<Res<'w, CampaignState>>,
    restrictions: Option<Res<'w, ControlRestrictions>>,
    next: Option<Res<'w, NextStep>>,
}

impl Eyes<'_, '_> {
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
                builds: self.builders.contains(entity),
                abilities: slots.map_or_else(Vec::new, |s| {
                    s.slots
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| {
                            use cc_core::abilities::{AbilityActivation, ability_def};
                            ability_def(a.id).activation != AbilityActivation::Passive
                        })
                        .map(|(i, a)| (i as u8, a.id, a.cooldown_remaining == 0 && !a.active))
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
        let mut named = Vec::new();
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
            named = mission
                .places
                .iter()
                .map(|p| NamedSpot { name: p.name.clone(), also: p.also.clone(), at: p.at })
                .collect();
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
            // name for it, unless the mission has one.
            let step = mission.guide.get(campaign.guide_step);
            let on_the_ground = |s: &&cc_core::mission::GuideStep| s.marks().iter().any(|m| matches!(m, GuideMark::Pos(_)));
            let name = step.and_then(|s| named_in(&s.text, step.filter(on_the_ground).is_some()));
            if let (Some(at), Some(name)) = (field.goal, name) {
                let known = |n: &NamedSpot| {
                    n.name.to_lowercase().ends_with(&name) || n.also.iter().any(|a| *a == name)
                };
                if !named.iter().any(known) {
                    named.push(NamedSpot { name: format!("the {name}"), also: vec![name], at });
                }
            }
        }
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

/// Read what was typed or said and do it, while an RTS mission listens.
pub fn hear_words(
    mut events: MessageReader<VoiceCommandEvent>,
    scene: Res<VoiceScene>,
    eyes: Eyes,
    mut hands: Hands,
    clock: Option<Res<SimClock>>,
    mut le_chat: ResMut<LeChat>,
    mut outcomes: MessageWriter<VoiceOutcome>,
) {
    for event in events.read() {
        if *scene != VoiceScene::Rts {
            continue;
        }
        if eyes.restrictions.as_ref().is_some_and(|r| !r.voice_enabled) {
            let reason = "Nobody listens to words on this one. Mouse and keys only.";
            le_chat.say(Answer::new(false, reason), Some(&event.text));
            outcomes.write(VoiceOutcome::refused(&event.text, reason));
            continue;
        }
        let field = eyes.field(event.typed, le_chat.start);
        let (reading, listening) = if event.typed {
            (read(&event.text, &field), Listening::Selected)
        } else {
            (careful::read_heard(&event.text, &field), Listening::All)
        };
        let le_chat = &mut *le_chat;
        let (answer, heard) = match &reading.said {
            Said::Orders(clauses) => {
                let outcome = carry_out(clauses, &field, &mut le_chat.memory, listening);
                hands.apply(&outcome, &field);
                // The mission counts orders in words by their commands
                // (`word_order_system`). "Protect Kelpie" may have none yet.
                if outcome.commands.is_empty() && outcome.results.iter().any(Result::is_ok) {
                    hands.commands.queue(|world: &mut World| {
                        if let Some(mut campaign) = world.get_resource_mut::<CampaignState>() {
                            *campaign.counters.entry(WORD_ORDERS.into()).or_insert(0) += 1;
                        }
                    });
                }
                le_chat.duties.take_in(&outcome, clock.as_ref().map_or(0, |c| c.tick));
                (answer::to_orders(&outcome, &reading, &field, &mut le_chat.wit), Heard::Order)
            }
            said => {
                let answer =
                    answer::to_words(said, &event.text, &field, &le_chat.duties, &mut le_chat.wit);
                // An order verb in words that made no order: a connected
                // commander may understand it (see `Heard`).
                let verb = matches!(said, Said::Lost { .. })
                    && parse_voice_command(&event.text, &careful::roster(&field)).action.is_some();
                (answer, if verb { Heard::Unparsed } else { Heard::Talk })
            }
        };
        let answer = answer.in_words_of(field.faction);
        info!("Words: \"{}\" -> {}", event.text, answer.text);
        let result = if answer.ok { Ok(answer.text.clone()) } else { Err(answer.text.clone()) };
        outcomes.write(VoiceOutcome { text: event.text.clone(), result, heard });
        le_chat.say(answer, Some(&event.text));
    }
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
        *le_chat = LeChat::default();
    }
    if *scene != VoiceScene::Rts || clock.tick == le_chat.tick && le_chat.start.is_some() {
        return;
    }
    if le_chat.start.is_none() {
        let mine = eyes.units.iter().filter(|u| u.3.player_id == ME).map(|u| u.2.world.to_grid());
        le_chat.start = center(mine);
    }
    le_chat.tick = clock.tick;
    let playing = state.is_none_or(|s| *s == GameState::Playing);
    if playing && clock.tick % LOOK_EVERY != 0 {
        return;
    }
    if !playing || le_chat.duties.is_empty() {
        le_chat.waiting.clear();
        return;
    }
    let field = eyes.field(true, le_chat.start);
    let le_chat = &mut *le_chat;
    for due in le_chat.duties.step(&field, clock.tick, &mut le_chat.memory) {
        hands.apply(&due.outcome, &field);
        if let Some(news) = &due.news {
            let answer = answer::to_news(news, &mut le_chat.wit).in_words_of(field.faction);
            le_chat.say(answer, None);
        }
    }
    let waits = |d: &&Duty| matches!(d.job, Job::Then { gate: Gate::Purse { .. }, .. } | Job::KeepTraining { .. });
    let all: Vec<String> = le_chat.duties.list().filter(waits).map(|d| describe(d, &field)).collect();
    let more = if all.len() > 3 { format!(" and {} more", all.len() - 3) } else { String::new() };
    let text = format!("{}{more}", all[..all.len().min(3)].join(", "));
    le_chat.waiting = Answer::new(true, text).in_words_of(field.faction).text;
}

/// A click is an order too: it ends what the same units were told in words.
pub fn mouse_overrules(queue: Res<CommandQueue>, mut le_chat: ResMut<LeChat>) {
    if le_chat.duties.is_empty() {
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
    }
}

/// What is always where that one is.
const WITH: &[(&str, &str)] = &[("zip", "prototype"), ("zip", "bench")];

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
    (plain && name.split(' ').count() <= 3).then(|| name.to_string())
}
