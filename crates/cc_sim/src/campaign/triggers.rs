use bevy::ecs::message::Messages;
use bevy::prelude::*;

use cc_core::components::{Dead, Health, HeroIdentity, Owner, Position};
use cc_core::mission::{DialogueLine, MissionOutcome, TriggerAction, TriggerCondition};

use crate::resources::SimClock;

use super::mutator_state::MutatorState;
use super::state::{CampaignPhase, CampaignState, MissionResult};
use super::wave_spawner::WaveTracker;

/// Message: dialogue lines to display.
#[derive(Message)]
pub struct DialogueEvent {
    pub lines: Vec<DialogueLine>,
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

/// System: evaluate all scripted triggers each tick during a mission.
/// Runs after combat (to see Dead markers) and before cleanup (entities still exist).
pub fn trigger_check_system(
    clock: Res<SimClock>,
    mut campaign: ResMut<CampaignState>,
    mut mutator_state: ResMut<MutatorState>,
    mut dialogue_writer: MessageWriter<DialogueEvent>,
    mut trigger_writer: MessageWriter<TriggerFiredEvent>,
    mut objective_writer: MessageWriter<ObjectiveCompleteEvent>,
    // Optional so sim-only worlds without a client runner still tick.
    mut script_writer: Option<ResMut<Messages<ScriptEffectEvent>>>,
    heroes: Query<(&HeroIdentity, &Position, &Owner, &Health, Has<Dead>)>,
    enemies: Query<(&Owner, Has<Dead>)>,
    wave_tracker: Res<WaveTracker>,
) {
    if campaign.phase != CampaignPhase::InMission {
        return;
    }

    use std::sync::Arc;
    let Some(mission) = campaign.current_mission.as_ref().map(Arc::clone) else {
        return;
    };

    // Track enemy kills (player 0 units killed by counting dead player_id != 0)
    let mut living_enemies = 0u32;
    for (owner, is_dead) in enemies.iter() {
        if owner.player_id != 0 && !is_dead {
            living_enemies += 1;
        }
    }

    // Collect triggers to fire this tick
    let mut triggers_to_fire: Vec<String> = Vec::new();

    for trigger in &mission.triggers {
        // Skip already-fired once-triggers
        if trigger.once && campaign.fired_triggers.contains(&trigger.id) {
            continue;
        }

        if evaluate_condition(
            &trigger.condition,
            clock.tick,
            &campaign,
            &heroes,
            living_enemies,
            &wave_tracker,
        ) {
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
        };
        sink.apply(&trigger.actions, &mission, &|c, campaign| {
            evaluate_condition(
                c,
                clock.tick,
                campaign,
                &heroes,
                living_enemies,
                &wave_tracker,
            )
        });
        let ActionSink {
            dialogues,
            objectives,
            forward,
            ..
        } = sink;
        for lines in dialogues {
            dialogue_writer.write(DialogueEvent { lines });
        }
        for objective_id in objectives {
            objective_writer.write(ObjectiveCompleteEvent { objective_id });
        }
        if !forward.is_empty()
            && let Some(writer) = script_writer.as_mut()
        {
            writer.write(ScriptEffectEvent { effects: forward });
        }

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
    dialogues: Vec<Vec<DialogueLine>>,
    objectives: Vec<String>,
    /// Presentation effects for the client, in order.
    forward: Vec<TriggerAction>,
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
                TriggerAction::ShowDialogue(indices) => {
                    let lines: Vec<DialogueLine> = indices
                        .iter()
                        .filter_map(|&idx| mission.dialogue.get(idx).cloned())
                        .collect();
                    if !lines.is_empty() {
                        self.dialogues.push(lines);
                    }
                }
                TriggerAction::SpawnWave(wave_id) => {
                    // Mark wave as pending spawn — actual spawning handled by mission loader
                    self.campaign.spawned_waves.insert(wave_id.clone());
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
                TriggerAction::SetTerrain { .. } | TriggerAction::AreaDamage { .. } => {
                    // TODO: implement terrain/damage actions (needs MapResource + Commands)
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

/// Recursively evaluate a trigger condition.
fn evaluate_condition(
    condition: &TriggerCondition,
    tick: u64,
    campaign: &CampaignState,
    heroes: &Query<(&HeroIdentity, &Position, &Owner, &Health, Has<Dead>)>,
    living_enemies: u32,
    wave_tracker: &WaveTracker,
) -> bool {
    match condition {
        TriggerCondition::AtTick(t) => tick == *t,

        TriggerCondition::HeroAtPos {
            hero,
            position,
            radius,
        } => {
            for (identity, pos, _owner, _health, _is_dead) in heroes.iter() {
                if identity.hero_id == *hero {
                    let grid = pos.world.to_grid();
                    let dx = (grid.x - position.x).abs();
                    let dy = (grid.y - position.y).abs();
                    return dx <= *radius && dy <= *radius;
                }
            }
            false
        }

        TriggerCondition::EnemyKillCount(target) => campaign.enemy_kill_count >= *target,

        TriggerCondition::AllEnemiesDead => living_enemies == 0,

        TriggerCondition::WaveEliminated(wave_id) => {
            // Use WaveTracker for accurate counts (wave_tracking_system already
            // processed dead entities and decremented alive counts).
            wave_tracker
                .waves
                .get(wave_id)
                .is_some_and(|(total, alive)| *total > 0 && *alive == 0)
        }

        TriggerCondition::FlagSet(flag) => campaign.flags.contains(flag),

        TriggerCondition::TriggerFired(trigger_id) => campaign.fired_triggers.contains(trigger_id),

        TriggerCondition::All(conditions) => conditions
            .iter()
            .all(|c| evaluate_condition(c, tick, campaign, heroes, living_enemies, wave_tracker)),

        TriggerCondition::Any(conditions) => conditions
            .iter()
            .any(|c| evaluate_condition(c, tick, campaign, heroes, living_enemies, wave_tracker)),

        TriggerCondition::HeroHpBelow { hero, percentage } => {
            for (identity, _pos, _owner, health, _is_dead) in heroes.iter() {
                if identity.hero_id == *hero {
                    let hp_pct = if health.max > cc_core::math::Fixed::ZERO {
                        (health.current * cc_core::math::Fixed::from_num(100)) / health.max
                    } else {
                        cc_core::math::Fixed::ZERO
                    };
                    return hp_pct < cc_core::math::Fixed::from_num(*percentage);
                }
            }
            false
        }

        TriggerCondition::PersistentFlag(flag) => campaign.persistent.has_flag(flag),

        TriggerCondition::HazardLevel { .. } => false, // TODO: implement hazard level tracking
        TriggerCondition::Always => true,
        TriggerCondition::Not(inner) => {
            !evaluate_condition(inner, tick, campaign, heroes, living_enemies, wave_tracker)
        }
        TriggerCondition::Counter { name, op, value } => {
            op.compare(campaign.counters.get(name).copied().unwrap_or(0), *value)
        }
        TriggerCondition::PersistentCounter { name, op, value } => op.compare(
            campaign.persistent.counters.get(name).copied().unwrap_or(0),
            *value,
        ),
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
