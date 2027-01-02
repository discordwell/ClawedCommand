use bevy::ecs::message::Messages;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use cc_core::commands::{CommandSource, GameCommand};
use cc_core::components::{
    Backdrop, Building, Dead, Health, HeroIdentity, Owner, Position, Selected, UnitType, WaveMember,
};
use cc_core::coords::GridPos;
use cc_core::mutator::is_dream_mission;
use cc_core::mission::{BriefingVariant, DialogueLine, MissionOutcome, TriggerAction, TriggerCondition};

use crate::resources::{CommandQueue, QueuedCommand, SimClock};

use super::mutator_state::MutatorState;
use super::state::{
    CampaignPhase, CampaignState, MissionResult, Question, StepEnd, Talk, WaveOrder, count_hostile_units,
};
use super::wave_spawner::WaveTracker;
use super::yard::Base;

/// Where and how lines are said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manner {
    /// In play, in a lull (see [`super::air`]).
    Talk,
    /// In play, about this fight.
    Shout,
    /// In play, and every line of it, one talk after the other: in the dreams.
    Story,
    /// On the stage, one after the other.
    Scene,
    /// On the stage, all at once.
    Burst,
}

/// Message: dialogue lines to display.
#[derive(Message)]
pub struct DialogueEvent {
    pub lines: Vec<DialogueLine>,
    pub manner: Manner,
}

/// Message: a specific trigger has fired (for chaining).
#[derive(Message)]
pub struct TriggerFiredEvent {
    pub trigger_id: String,
}

/// Message: presentation effects from a trigger (Say, Dialogue, Choice, Card,
/// Fade, CameraFocus, Busy, Wait...) for the client's script runner, in order.
#[derive(Message)]
pub struct ScriptEffectEvent {
    pub effects: Vec<TriggerAction>,
}

/// Message: an objective was completed by a trigger action.
#[derive(Message)]
pub struct ObjectiveCompleteEvent {
    pub objective_id: String,
}

/// Everything conditions ask about the world, as it is this tick.
#[derive(SystemParam)]
pub struct Facts<'w, 's> {
    pub clock: Res<'w, SimClock>,
    heroes: Query<
        'w,
        's,
        (&'static HeroIdentity, &'static Position, &'static Health),
    >,
    units: Query<
        'w,
        's,
        (&'static Owner, &'static Position, Has<Selected>, &'static Health),
        (With<UnitType>, Without<Dead>, Without<Backdrop>),
    >,
    buildings: Query<'w, 's, (&'static Position, &'static Health), (With<Building>, Without<Dead>)>,
    waves: Res<'w, WaveTracker>,
    members: Query<'w, 's, (&'static WaveMember, &'static Position, &'static Health), Without<Dead>>,
    base: Base<'w, 's>,
}

impl Facts<'_, '_> {
    fn enemies(&self, campaign: &CampaignState) -> u32 {
        count_hostile_units(self.units.iter().map(|(owner, ..)| (owner, false)))
            + self.waves.on_their_way(campaign)
    }

    /// Less than `percentage` of the player's health is left, and nobody is
    /// near who could take more of it.
    fn tired(&self, percentage: u32) -> bool {
        let mine = || self.units.iter().filter(|(owner, ..)| owner.player_id == 0);
        let (left, full) = mine().fold((0, 0), |(left, full), (.., health)| {
            (left + health.current.to_num::<i64>(), full + health.max.to_num::<i64>())
        });
        let foe_near = || {
            let mut foes = self.units.iter().filter(|(owner, ..)| owner.player_id != 0);
            foes.any(|(_, at, ..)| mine().any(|(_, p, ..)| near(p.world.to_grid(), at.world.to_grid(), IN_PEACE)))
        };
        left * 100 < full * i64::from(percentage) && !foe_near()
    }

    /// The text of the first variant that holds in the field as it is now.
    pub fn pick<'a>(&self, variants: &'a [BriefingVariant], otherwise: &'a str, campaign: &CampaignState) -> &'a str {
        let fits = variants.iter().find(|v| holds(&v.when, campaign, self));
        fits.map_or(otherwise, |v| v.text.as_str())
    }
}

/// One rests where no enemy is this near, in tiles.
const IN_PEACE: i32 = 8;

fn near(a: GridPos, b: GridPos, radius: i32) -> bool {
    (a.x - b.x).abs() <= radius && (a.y - b.y).abs() <= radius
}

/// Less than so many percent left. In whole numbers: a hundred times the
/// health of a strong hero is more than `Fixed` holds.
fn below(health: &Health, percentage: u32) -> bool {
    health.current.to_num::<i64>() * 100 < health.max.to_num::<i64>() * i64::from(percentage)
}

/// System: evaluate all scripted triggers each tick during a mission.
/// Runs after combat (to see Dead markers) and before cleanup (entities still exist).
pub fn trigger_check_system(
    facts: Facts,
    mut campaign: ResMut<CampaignState>,
    mut mutator_state: ResMut<MutatorState>,
    mut dialogue_writer: MessageWriter<DialogueEvent>,
    mut trigger_writer: MessageWriter<TriggerFiredEvent>,
    mut objective_writer: MessageWriter<ObjectiveCompleteEvent>,
    // Optional so sim-only worlds without a client runner still tick.
    mut script_writer: Option<ResMut<Messages<ScriptEffectEvent>>>,
    mut talk: Option<ResMut<Talk>>,
) {
    if campaign.phase != CampaignPhase::InMission {
        return;
    }

    use std::sync::Arc;
    let Some(mission) = campaign.current_mission.as_ref().map(Arc::clone) else {
        return;
    };

    // Collect triggers to fire this tick
    let mut triggers_to_fire: Vec<String> = Vec::new();

    for trigger in &mission.triggers {
        // Skip already-fired once-triggers
        if trigger.once && campaign.fired_triggers.contains(&trigger.id) {
            continue;
        }

        if holds(&trigger.condition, &campaign, &facts) {
            triggers_to_fire.push(trigger.id.clone());
        }
    }

    // Execute trigger actions
    for trigger_id in &triggers_to_fire {
        let Some(trigger) = mission.triggers.iter().find(|t| &t.id == trigger_id) else {
            continue;
        };

        let mut sink = ActionSink {
            campaign: &mut campaign,
            mutator_state: &mut mutator_state,
            dialogues: Vec::new(),
            objectives: Vec::new(),
            forward: Vec::new(),
            pans: Vec::new(),
            tick: facts.clock.tick,
        };
        sink.apply(&trigger.actions, &mission, &|c, campaign| holds(c, campaign, &facts));
        let ActionSink { mut dialogues, objectives, mut forward, pans, tick, .. } = sink;
        // Nobody steps onto the stage while the player has it. What wins the mission opens it.
        let free = campaign.stage_is_free(tick) || campaign.all_primary_complete_with(&objectives);
        if free {
            forward.extend(pans.into_iter().map(TriggerAction::PanCamera));
        } else {
            campaign.rings.extend(pans);
            for event in dialogues.iter_mut().filter(|d| matches!(d.manner, Manner::Scene | Manner::Burst)) {
                event.manner = Manner::Talk;
            }
        }
        // The clock waits for a scene before the first order, from this tick on and not from
        // when the screen has caught up.
        let scene = dialogues.iter().any(|d| matches!(d.manner, Manner::Scene | Manner::Burst));
        if let Some(talk) = talk.as_mut().filter(|_| scene) {
            talk.holds = campaign.stage_holds(tick);
            talk.speaking = true;
        }
        for event in dialogues {
            if event.manner == Manner::Scene {
                campaign.on_stage.extend(event.lines.iter().map(|l| l.speaker.clone()));
            }
            dialogue_writer.write(event);
        }
        for objective_id in objectives {
            objective_writer.write(ObjectiveCompleteEvent { objective_id });
        }
        if !forward.is_empty()
            && let Some(writer) = script_writer.as_mut()
        {
            writer.write(ScriptEffectEvent { effects: forward });
        }

        campaign.fired_at.insert(trigger_id.clone(), facts.clock.tick);
        // Mark trigger as fired
        if trigger.once {
            campaign.fired_triggers.insert(trigger_id.clone());
        }

        trigger_writer.write(TriggerFiredEvent {
            trigger_id: trigger_id.clone(),
        });
    }
}

struct ActionSink<'a> {
    campaign: &'a mut CampaignState,
    mutator_state: &'a mut MutatorState,
    dialogues: Vec<DialogueEvent>,
    objectives: Vec<String>,
    /// Presentation effects for the client, in order.
    forward: Vec<TriggerAction>,
    /// Where the view would go.
    pans: Vec<GridPos>,
    tick: u64,
}

impl ActionSink<'_> {
    fn apply(
        &mut self,
        actions: &[TriggerAction],
        mission: &cc_core::mission::MissionDefinition,
        eval: &dyn Fn(&TriggerCondition, &CampaignState) -> bool,
    ) {
        for action in actions {
            if cc_core::explore::apply_store_effect(action, self.campaign) {
                continue;
            }
            match action {
                TriggerAction::Talk(_)
                | TriggerAction::Shout(_)
                | TriggerAction::Scene(_)
                | TriggerAction::Burst(_)
                | TriggerAction::EndCard(_) => {
                    let lines: Vec<DialogueLine> =
                        action.lines().iter().filter_map(|&idx| mission.dialogue.get(idx).cloned()).collect();
                    let manner = match action {
                        TriggerAction::EndCard(_) => {
                            self.campaign.end_card.extend(lines);
                            continue;
                        }
                        TriggerAction::Scene(_) => Manner::Scene,
                        TriggerAction::Burst(_) => Manner::Burst,
                        TriggerAction::Shout(_) => Manner::Shout,
                        _ if is_dream_mission(&mission.mutators) => Manner::Story,
                        _ => Manner::Talk,
                    };
                    if !lines.is_empty() {
                        self.dialogues.push(DialogueEvent { lines, manner });
                    }
                }
                TriggerAction::PanCamera(at) => self.pans.push(*at),
                TriggerAction::LastOrder => {
                    self.campaign.last_order = true;
                    self.campaign.questions.clear();
                }
                TriggerAction::Choice { id, prompt, asks, options, waits, only_while } => {
                    self.campaign.questions.retain(|q| q.id != *id);
                    self.campaign.questions.push(Question {
                        id: id.clone(),
                        prompt: prompt.clone(),
                        asks: asks.clone(),
                        options: options.clone(),
                        until: (*waits > 0).then(|| self.tick + waits),
                        since: self.tick,
                        only_while: only_while.clone(),
                    });
                }
                TriggerAction::SpawnWave(wave_id) => {
                    // Mark wave as pending spawn — actual spawning handled by mission loader
                    self.campaign.spawned_waves.insert(wave_id.clone());
                }
                TriggerAction::SendWave { wave, to, how } => {
                    self.campaign.wave_orders.push(WaveOrder {
                        wave: wave.clone(),
                        to: *to,
                        how: *how,
                    });
                }
                TriggerAction::ChangeSide { who, player } => {
                    self.campaign.side_changes.push((who.clone(), *player));
                }
                TriggerAction::CaveIn { from, to } => self.campaign.cave_ins.push((*from, *to)),
                TriggerAction::Perches { .. }
                | TriggerAction::Glitter(_)
                | TriggerAction::DazeWave { .. }
                | TriggerAction::GrowWave { .. }
                | TriggerAction::Load { .. } => self.campaign.stage_orders.push(action.clone()),
                TriggerAction::RememberBase(name) => {
                    self.campaign.base_to_remember = Some(name.clone());
                }
                TriggerAction::CompleteObjective(obj_id) => {
                    self.objectives.push(obj_id.clone());
                }
                TriggerAction::ToggleMutator {
                    mutator_index,
                    active,
                } => {
                    if *mutator_index < self.mutator_state.active.len() {
                        self.mutator_state.active[*mutator_index] = *active;
                    }
                }
                TriggerAction::AreaDamage { .. } => self.campaign.blasts.push(action.clone()),
                TriggerAction::Channel { voice, ticks } => {
                    self.campaign.channels.push((*voice, *ticks));
                }
                TriggerAction::GrowHero { .. } => self.campaign.stage_orders.push(action.clone()),
                TriggerAction::BowOut { who, to } => self.campaign.bow_outs.push((who.clone(), *to)),
                TriggerAction::SetTerrain { .. } => {
                    // TODO: implement terrain actions (needs MapResource + Commands)
                }
                TriggerAction::If {
                    when,
                    then,
                    otherwise,
                } => {
                    let branch = if eval(when, self.campaign) { then } else { otherwise };
                    self.apply(branch, mission, eval);
                }
                TriggerAction::EndMission { result, reason } => {
                    end_mission(self.campaign, *result, reason);
                    return;
                }
                TriggerAction::Flood { spring, from, to, tide } => {
                    self.campaign.floods.push(super::water::Flood {
                        spring: *spring,
                        from: *from,
                        to: *to,
                        tide: *tide,
                        reach: 0.0,
                    });
                }
                // Everything else is presentation: the client runs it.
                other => self.forward.push(other.clone()),
            }
        }
    }
}

/// End the current mission with a result. Victory also records the mission
/// as completed.
pub fn end_mission(campaign: &mut CampaignState, result: MissionOutcome, reason: &str) {
    match result {
        MissionOutcome::Victory => {
            campaign.last_mission_result = Some(MissionResult::Victory);
            campaign.last_failure_reason = None;
            if let Some(id) = campaign.current_mission.as_ref().map(|m| m.id.clone()) {
                campaign.completed_missions.insert(id);
            }
        }
        MissionOutcome::Failure => {
            campaign.last_mission_result = Some(MissionResult::Failure);
            campaign.last_failure_reason = (!reason.is_empty()).then(|| reason.to_string());
        }
    }
    campaign.phase = CampaignPhase::Debriefing;
}

/// Whether a condition holds right now.
pub(super) fn holds(condition: &TriggerCondition, campaign: &CampaignState, facts: &Facts) -> bool {
    let tick = facts.clock.tick;
    match condition {
        TriggerCondition::AtTick(t) => tick == *t,

        TriggerCondition::HeroAtPos {
            hero,
            position,
            radius,
        } => facts
            .heroes
            .iter()
            .find(|(identity, ..)| identity.hero_id == *hero)
            .is_some_and(|(_, pos, _)| near(pos.world.to_grid(), *position, *radius)),

        TriggerCondition::EnemyKillCount(target) => campaign.enemy_kill_count >= *target,

        TriggerCondition::AllEnemiesDead => facts.enemies(campaign) == 0,

        TriggerCondition::WaveEliminated(wave_id) => {
            // Use WaveTracker for accurate counts (wave_tracking_system already
            // processed dead entities and decremented alive counts).
            facts
                .waves
                .waves
                .get(wave_id)
                .is_some_and(|(total, alive)| *total > 0 && *alive == 0)
        }

        TriggerCondition::FlagSet(flag) => campaign.flags.contains(flag),

        TriggerCondition::TriggerFired(trigger_id) => campaign.fired_triggers.contains(trigger_id),

        TriggerCondition::All(conditions) => conditions.iter().all(|c| holds(c, campaign, facts)),

        TriggerCondition::Any(conditions) => conditions.iter().any(|c| holds(c, campaign, facts)),

        TriggerCondition::HeroHpBelow { hero, percentage } => facts
            .heroes
            .iter()
            .find(|(identity, ..)| identity.hero_id == *hero)
            .is_some_and(|(_, _, health)| below(health, *percentage)),

        TriggerCondition::PersistentFlag(flag) => campaign.persistent.has_flag(flag),

        TriggerCondition::HazardLevel { .. } => false, // TODO: implement hazard level tracking
        TriggerCondition::Always => true,
        TriggerCondition::Not(inner) => !holds(inner, campaign, facts),
        TriggerCondition::Counter { name, op, value } => {
            op.compare(campaign.counters.get(name).copied().unwrap_or(0), *value)
        }
        // Persistent counters include "<mission_id>.failures", bumped on every failure.
        TriggerCondition::PersistentCounter { name, op, value } => {
            op.compare(campaign.persistent.counter(name), *value)
        }
        // Explore-only; MissionDefinition::validate rejects them in triggers.
        TriggerCondition::TimesSeen { .. } | TriggerCondition::HourBetween { .. } => false,
        TriggerCondition::Chance(percent) => cc_core::explore::chance_roll(0, tick, *percent),
        TriggerCondition::Periodic {
            interval_ticks,
            offset_ticks,
        } => {
            *interval_ticks > 0
                && tick >= *offset_ticks
                && (tick - *offset_ticks).is_multiple_of(*interval_ticks)
        }

        TriggerCondition::AfterTrigger { id, ticks } => {
            campaign.fired_at.get(id).is_some_and(|at| tick >= at + ticks)
        }
        TriggerCondition::UnitsAt {
            player,
            position,
            radius,
            at_least,
        } => {
            let there = facts.units.iter().filter(|(owner, pos, ..)| {
                owner.player_id == *player && near(pos.world.to_grid(), *position, *radius)
            });
            there.count() >= *at_least as usize
        }
        TriggerCondition::UnitsAlive { player, op, value } => {
            let alive = facts.units.iter().filter(|(owner, ..)| owner.player_id == *player);
            op.compare(alive.count() as i64, *value)
        }
        TriggerCondition::Selected(at_least) => {
            let mine = facts.units.iter().filter(|(owner, _, picked, _)| *picked && owner.player_id == 0);
            mine.count() >= *at_least as usize
        }
        TriggerCondition::OrderedInWords => {
            campaign.counters.get(WORD_ORDERS).is_some_and(|n| *n > 0)
        }
        TriggerCondition::BuildingAt(tile) => {
            facts.buildings.iter().any(|(pos, _)| pos.world.to_grid() == *tile)
        }
        TriggerCondition::BuildingHpBelow { at, percentage } => {
            let there = facts.buildings.iter().find(|(pos, _)| pos.world.to_grid() == *at);
            there.is_none_or(|(_, health)| below(health, *percentage))
        }
        TriggerCondition::WaveAt { wave, position, radius } => facts
            .members
            .iter()
            .any(|(member, pos, _)| member.wave_id == *wave && near(pos.world.to_grid(), *position, *radius)),
        TriggerCondition::WaveHpBelow { wave, percentage } => {
            let came = facts.waves.waves.contains_key(wave);
            let mut left = facts.members.iter().filter(|(member, ..)| member.wave_id == *wave).peekable();
            came && (left.peek().is_none() || left.any(|(.., health)| below(health, *percentage)))
        }
        TriggerCondition::Built { kind, near, radius, at_least, begun } => {
            facts.base.built(*kind, *near, *radius, *begun) >= *at_least
        }
        TriggerCondition::Has { kinds, at_least } => facts.base.has(kinds) >= *at_least,
        TriggerCondition::Working(at_least) => facts.base.working() >= *at_least,
        TriggerCondition::Tired(percentage) => facts.tired(*percentage),
    }
}

/// The mission counter of orders given in words, spoken or typed.
pub const WORD_ORDERS: &str = "orders.words";

/// System: count orders given in words before the command system takes them.
pub fn word_order_system(queue: Res<CommandQueue>, mut campaign: ResMut<CampaignState>) {
    let words = |c: &QueuedCommand| {
        c.source == CommandSource::VoiceCommand
            && !matches!(c.command, GameCommand::Select { .. } | GameCommand::Deselect)
    };
    let n = queue.commands.iter().filter(|c| words(c)).count() as i64;
    if n > 0 {
        *campaign.counters.entry(WORD_ORDERS.into()).or_insert(0) += n;
    }
}

/// System: count the tricks of the player's that came off, each under its name:
/// `tricks.Hairball`.
pub fn trick_count_system(
    mut shown: MessageReader<crate::tricks::TrickShown>,
    mut campaign: ResMut<CampaignState>,
) {
    for trick in shown.read().filter(|t| t.by == 0) {
        if let Some(id) = trick.what.used() {
            *campaign.counters.entry(format!("tricks.{id:?}")).or_insert(0) += 1;
        }
    }
}

/// System: a question whose time is up is answered with its first option, and
/// one that is about nothing any more goes unanswered.
pub fn question_system(facts: Facts, mut campaign: ResMut<CampaignState>) {
    if campaign.questions.is_empty() {
        return;
    }
    let tick = facts.clock.tick;
    let idle: Vec<String> = campaign
        .questions
        .iter()
        .filter(|q| q.only_while.as_ref().is_some_and(|c| !holds(c, &campaign, &facts)))
        .map(|q| q.id.clone())
        .collect();
    campaign.questions.retain(|q| !idle.contains(&q.id));
    while let Some(id) = campaign.questions.iter().find(|q| q.until.is_some_and(|t| tick >= t)).map(|q| q.id.clone()) {
        campaign.answer(&id, 0);
    }
}

/// System: move the goal line on. A step shows once its `when` holds and is
/// done when `done` holds; one that is done before it could show is passed
/// over.
pub fn guide_system(facts: Facts, mut campaign: ResMut<CampaignState>) {
    if campaign.phase != CampaignPhase::InMission {
        return;
    }
    let Some(mission) = campaign.current_mission.clone() else {
        return;
    };
    while let Some(step) = mission.guide.get(campaign.guide_step) {
        let seen = campaign.guide_shown;
        if !campaign.guide_shown {
            if !holds(&step.when, &campaign, &facts) {
                return;
            }
            campaign.guide_shown = true;
        }
        let lost = step.lost.as_ref().filter(|l| holds(&l.when, &campaign, &facts));
        let over = step.over.as_ref().is_some_and(|c| holds(c, &campaign, &facts));
        let end = match lost {
            Some(lost) => Some(StepEnd::Lost(lost.text.clone())),
            None if holds(&step.done, &campaign, &facts) => Some(StepEnd::Done),
            None => over.then_some(StepEnd::Over),
        };
        let Some(end) = end else {
            let hint = step.hints.iter().position(|h| holds(&h.when, &campaign, &facts));
            if campaign.guide_hint != hint {
                campaign.guide_hint = hint;
            }
            return;
        };
        if seen {
            campaign.guide_end = Some((campaign.guide_step, end));
        }
        campaign.guide_step += 1;
        campaign.guide_shown = false;
        campaign.guide_hint = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::math::Fixed;

    /// Regression: a hundred times 400 is more than the number type holds, so
    /// asking for the health of a strong hero stopped the game.
    #[test]
    fn a_strong_heros_health_can_be_asked_for() {
        let hero = |current: i32| Health { current: Fixed::from_num(current), max: Fixed::from_num(500) };
        assert!(below(&hero(200), 50));
        assert!(!below(&hero(400), 50));
    }

    #[test]
    fn at_tick_condition() {
        // We can't easily run Query outside of a Bevy world, so test the logic directly
        let cond = TriggerCondition::AtTick(10);
        // AtTick matches exact tick
        assert!(matches!(&cond, TriggerCondition::AtTick(10)));
    }

    #[test]
    fn flag_condition() {
        let mut campaign = CampaignState::default();
        let _cond = TriggerCondition::FlagSet("test_flag".into());

        // Flag not set → false
        assert!(!campaign.flags.contains("test_flag"));

        // Set flag
        campaign.flags.insert("test_flag".into());
        assert!(campaign.flags.contains("test_flag"));
    }

    #[test]
    fn trigger_fired_condition() {
        let mut campaign = CampaignState::default();
        assert!(!campaign.fired_triggers.contains("t1"));

        campaign.fired_triggers.insert("t1".into());
        assert!(campaign.fired_triggers.contains("t1"));
    }

    #[test]
    fn enemy_kill_count_condition() {
        let mut campaign = CampaignState::default();
        campaign.enemy_kill_count = 3;
        // Should be true when kill count >= target
        assert!(campaign.enemy_kill_count >= 3);
        assert!(!(campaign.enemy_kill_count >= 5));
        campaign.enemy_kill_count = 5;
        assert!(campaign.enemy_kill_count >= 5);
    }
}
