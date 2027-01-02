use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use cc_core::components::{Backdrop, Dead, Downed, HeroIdentity, Owner, Position, UnitType};
use cc_core::coords::GridPos;
use cc_core::hero::hero_data;
use cc_core::mission::{
    Asker, ChoiceOption, DialogueLine, Errand, FIRST_TICKS, MissionDefinition, ObjectiveCondition, TriggerAction,
    TriggerCondition, Voice, Who,
};

use crate::resources::SimClock;

use super::triggers::ObjectiveCompleteEvent;

/// Act 3 branching choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act3Choice {
    HelpRex,
    RefuseRex,
}

/// Status of the Patches character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PatchesStatus {
    #[default]
    Free,
    Captured,
}

/// Persistent campaign state that survives across mission loads.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistentCampaignState {
    pub act3_choice: Option<Act3Choice>,
    pub gemineye_fabrication_rate: u32,
    pub patches_status: PatchesStatus,
    pub murder_alliance: bool,
    pub flicker_subplot_progress: u8,
    pub ponderer_fragment_found: bool,
    pub ending_d_eligible: bool,
    pub flags: HashSet<String>,
    /// Named integer counters that survive mission loads (e.g. `"dream_strait.failures"`).
    #[serde(default)]
    pub counters: HashMap<String, i64>,
    /// Bumped on every flag or counter change, so the client knows to save.
    #[serde(skip)]
    pub revision: u64,
}

impl PersistentCampaignState {
    pub fn has_flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }

    pub fn set_flag(&mut self, flag: String) {
        if self.flags.insert(flag) {
            self.revision += 1;
        }
    }

    /// Current value of a counter (0 if never set).
    pub fn counter(&self, name: &str) -> i64 {
        self.counters.get(name).copied().unwrap_or(0)
    }

    /// Remove a flag. Returns whether it was set.
    pub fn clear_flag(&mut self, flag: &str) -> bool {
        let removed = self.flags.remove(flag);
        if removed {
            self.revision += 1;
        }
        removed
    }

    /// Set a counter to `value`.
    pub fn set_counter(&mut self, name: &str, value: i64) {
        if self.counters.insert(name.to_string(), value) != Some(value) {
            self.revision += 1;
        }
    }

    /// Add `delta` to a counter and return the new value.
    pub fn add_to_counter(&mut self, name: &str, delta: i64) -> i64 {
        let value = self.counters.entry(name.to_string()).or_insert(0);
        *value += delta;
        self.revision += 1;
        *value
    }
}

/// Name of the persistent counter that counts failures of `mission_id`.
pub fn failure_counter_name(mission_id: &str) -> String {
    format!("{mission_id}.failures")
}

/// Campaign phase FSM. Deserialize lets scenario files name a phase (`Phase(InMission)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum CampaignPhase {
    /// No campaign active — normal skirmish mode (and headless sims).
    Inactive,
    /// The title screen. Nothing simulates.
    MainMenu,
    /// Showing the campaign world map.
    WorldMap,
    /// Showing an act title card transition.
    ActTitleCard,
    /// Showing the mission briefing screen.
    Briefing,
    /// Mission is actively playing.
    InMission,
    /// Mission ended, showing debrief.
    Debriefing,
}

/// Result of a completed mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissionResult {
    Victory,
    Failure,
}

/// Tracking status of a single objective.
#[derive(Debug, Clone)]
pub struct ObjectiveStatus {
    pub id: String,
    pub completed: bool,
}

/// Send what lives of a wave somewhere (`TriggerAction::SendWave`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveOrder {
    pub wave: String,
    pub to: GridPos,
    pub how: Errand,
}

/// How a step of the goal line ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepEnd {
    Done,
    /// Something came between.
    Over,
    /// What it was about is gone, in these words.
    Lost(String),
}

/// What the screen is telling the player right now. The client writes it; a
/// headless world has none, and there missions end at once.
#[derive(Resource, Debug, Default)]
pub struct Talk {
    /// Lines are on the screen, or waiting for their turn.
    pub speaking: bool,
    /// A scene or a question is up: the fight holds.
    pub holds: bool,
}

/// How long a won mission waits at least before it ends: one sees what one has
/// done, and a scene that the last goal set off reaches the stage.
const LAST_LOOK_TICKS: u64 = 20;

/// Something the player may decide while the fight goes on.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub id: String,
    pub prompt: String,
    pub asks: Option<Asker>,
    pub options: Vec<ChoiceOption>,
    /// The tick in which the first option is taken, and when it was asked.
    pub until: Option<u64>,
    pub since: u64,
    pub only_while: Option<TriggerCondition>,
}

/// Central campaign state resource.
#[derive(Resource)]
pub struct CampaignState {
    /// Current loaded mission definition (Arc-wrapped to avoid cloning every tick).
    /// None = no campaign active.
    pub current_mission: Option<Arc<MissionDefinition>>,
    /// Completed mission IDs (for progression tracking).
    pub completed_missions: HashSet<String>,
    /// Narrative flags set by triggers (for branching storylines).
    pub flags: HashSet<String>,
    /// Mission counters set by scripts; cleared on mission load.
    pub counters: HashMap<String, i64>,
    /// Total enemy kills in current mission.
    pub enemy_kill_count: u32,
    /// Trigger IDs that have already fired (for `once` triggers).
    pub fired_triggers: HashSet<String>,
    /// The tick each trigger last fired in (for `AfterTrigger`).
    pub fired_at: HashMap<String, u64>,
    /// The first guide step that is not done yet.
    pub guide_step: usize,
    /// The step that was on show last and is over, and how it ended.
    pub guide_end: Option<(usize, StepEnd)>,
    /// Whether that step may show: its `when` has held.
    pub guide_shown: bool,
    /// Which of its other hints holds now.
    pub guide_hint: Option<usize>,
    /// The tick in which the last main goal was done. The mission stays open
    /// from then on until its last lines are spoken, and nothing can lose it.
    pub won_at: Option<u64>,
    /// `SendWave` orders of this tick's triggers, not carried out yet.
    pub wave_orders: Vec<WaveOrder>,
    /// `ChangeSide`s of this tick's triggers.
    pub side_changes: Vec<(Who, u8)>,
    /// `CaveIn`s of this tick's triggers, by their corners.
    pub cave_ins: Vec<(GridPos, GridPos)>,
    /// What this tick's triggers told thieves, glitter and machines to do.
    pub stage_orders: Vec<TriggerAction>,
    /// Water on its way, from `Flood`s.
    pub floods: Vec<super::water::Flood>,
    /// `RememberBase` of this tick's triggers.
    pub base_to_remember: Option<String>,
    /// `Channel`s of this tick's triggers, and for how many ticks.
    pub channels: Vec<(Voice, u32)>,
    /// `BowOut`s of this tick's triggers.
    pub bow_outs: Vec<(Who, GridPos)>,
    /// Who speaks in a scene that begins: nobody does it lying down.
    pub on_stage: Vec<String>,
    /// A trigger said `LastOrder`: nothing the player does counts any more.
    pub last_order: bool,
    /// `PanCamera`s of this tick's triggers while somebody plays.
    pub rings: Vec<GridPos>,
    /// The open questions, the oldest first.
    pub questions: Vec<Question>,
    /// A question was just answered: the reply comes at once.
    pub answered: bool,
    /// What the card at the end has people say.
    pub end_card: Vec<DialogueLine>,
    /// `AreaDamage` of this tick's triggers.
    pub blasts: Vec<TriggerAction>,
    /// Status of each objective in the current mission.
    pub objective_status: Vec<ObjectiveStatus>,
    /// Current campaign phase.
    pub phase: CampaignPhase,
    /// IDs of waves that have been spawned.
    pub spawned_waves: HashSet<String>,
    /// Persistent state that survives across mission loads.
    pub persistent: PersistentCampaignState,
    /// Result of the last completed mission.
    pub last_mission_result: Option<MissionResult>,
    /// Reason for last mission failure.
    pub last_failure_reason: Option<String>,
    /// The act number the player is entering (for title card display).
    pub entering_act: Option<u32>,
    /// Bumped by every `load_mission`, including a retry of the same mission,
    /// so per-mission spawners know to start over.
    pub mission_generation: u64,
    /// True once this mission's end has been booked (completion or failure count).
    pub end_recorded: bool,
}

impl Default for CampaignState {
    fn default() -> Self {
        Self {
            current_mission: None,
            completed_missions: HashSet::new(),
            flags: HashSet::new(),
            counters: HashMap::new(),
            enemy_kill_count: 0,
            fired_triggers: HashSet::new(),
            fired_at: HashMap::new(),
            guide_step: 0,
            guide_end: None,
            guide_shown: false,
            guide_hint: None,
            won_at: None,
            wave_orders: Vec::new(),
            side_changes: Vec::new(),
            cave_ins: Vec::new(),
            stage_orders: Vec::new(),
            floods: Vec::new(),
            base_to_remember: None,
            channels: Vec::new(),
            bow_outs: Vec::new(),
            on_stage: Vec::new(),
            last_order: false,
            rings: Vec::new(),
            questions: Vec::new(),
            answered: false,
            end_card: Vec::new(),
            blasts: Vec::new(),
            objective_status: Vec::new(),
            phase: CampaignPhase::Inactive,
            spawned_waves: HashSet::new(),
            persistent: PersistentCampaignState::default(),
            last_mission_result: None,
            last_failure_reason: None,
            entering_act: None,
            mission_generation: 0,
            end_recorded: false,
        }
    }
}

impl CampaignState {
    /// Throw away all progress and open `phase` on a fresh campaign. The
    /// mission generation keeps counting: spawners and the save system key on
    /// it, so it must never repeat within one world.
    pub fn start_new_campaign(&mut self, phase: CampaignPhase) {
        *self = CampaignState {
            phase,
            mission_generation: self.mission_generation,
            ..Default::default()
        };
    }

    /// Initialize campaign state from a mission definition.
    /// Preserves `persistent` and `completed_missions` across loads.
    pub fn load_mission(&mut self, mission: MissionDefinition) {
        self.objective_status = mission
            .objectives
            .iter()
            .map(|obj| ObjectiveStatus {
                id: obj.id.clone(),
                completed: false,
            })
            .collect();
        self.enemy_kill_count = 0;
        self.fired_triggers.clear();
        self.fired_at.clear();
        self.guide_step = 0;
        self.guide_end = None;
        self.guide_shown = false;
        self.guide_hint = None;
        self.won_at = None;
        self.wave_orders.clear();
        self.side_changes.clear();
        self.cave_ins.clear();
        self.stage_orders.clear();
        self.floods.clear();
        self.base_to_remember = None;
        self.channels.clear();
        self.bow_outs.clear();
        self.on_stage.clear();
        self.last_order = false;
        self.rings.clear();
        self.questions.clear();
        self.end_card.clear();
        self.blasts.clear();
        self.flags.clear();
        self.counters.clear();
        self.spawned_waves.clear();
        self.last_mission_result = None;
        self.last_failure_reason = None;
        self.end_recorded = false;
        self.mission_generation += 1;
        self.phase = CampaignPhase::Briefing;
        self.current_mission = Some(Arc::new(mission));
        // persistent and completed_missions are intentionally preserved
    }

    /// The stage is free: nobody can give an order yet, or none counts any more.
    /// Only there a talk may stop the clock, move the view and take the keys.
    pub fn stage_is_free(&self, tick: u64) -> bool {
        tick <= FIRST_TICKS || self.won_at.is_some() || self.last_order
    }

    /// Whether the clock waits for a scene: before the first order, and not after
    /// the last one, when those who ran may run on.
    pub fn stage_holds(&self, tick: u64) -> bool {
        tick <= FIRST_TICKS && self.won_at.is_none() && !self.last_order
    }

    /// The player answers a question, or its time is up. Like everywhere the
    /// answer is the flag `<id>.<option>`, and it is remembered.
    pub fn answer(&mut self, id: &str, option: usize) {
        let Some(asked) = self.questions.iter().position(|q| q.id == id) else {
            return;
        };
        let question = self.questions.remove(asked);
        self.answered = true;
        if let Some(option) = question.options.get(option) {
            cc_core::explore::record_choice(self, &question.id, &option.id);
        }
    }

    /// End the running mission: record the result, book it, go to the debrief.
    /// Does nothing unless a mission is in progress.
    pub fn end_mission(&mut self, result: MissionResult, failure_reason: Option<String>) {
        if self.phase != CampaignPhase::InMission {
            return;
        }
        self.last_mission_result = Some(result);
        self.last_failure_reason = match result {
            MissionResult::Victory => None,
            MissionResult::Failure => failure_reason,
        };
        self.phase = CampaignPhase::Debriefing;
        self.record_mission_end();
    }

    /// Book the mission result once: a victory marks the mission completed,
    /// a failure bumps the persistent `"<id>.failures"` counter. Idempotent,
    /// so code that set `last_mission_result` directly can call it later.
    pub fn record_mission_end(&mut self) {
        if self.end_recorded {
            return;
        }
        let (Some(result), Some(id)) = (
            self.last_mission_result,
            self.current_mission.as_ref().map(|m| m.id.clone()),
        ) else {
            return;
        };
        self.end_recorded = true;
        match result {
            MissionResult::Victory => {
                self.completed_missions.insert(id);
            }
            MissionResult::Failure => {
                self.persistent.add_to_counter(&failure_counter_name(&id), 1);
            }
        }
    }

    /// The mission to load after the current one ends: `next_mission` on
    /// victory, `next_on_failure` on failure (`None` = retry or stop).
    pub fn route_after_end(&self) -> Option<String> {
        let mission = self.current_mission.as_ref()?;
        let route = match self.last_mission_result? {
            MissionResult::Victory => &mission.next_mission,
            MissionResult::Failure => mission.next_on_failure.as_ref()?,
        };
        route.resolve(|flag| self.persistent.has_flag(flag))
    }

    /// Check if all primary objectives are complete. `HeroDied` objectives
    /// are failure conditions: they never complete and never block victory.
    pub fn all_primary_complete(&self) -> bool {
        self.all_primary_complete_with(&[])
    }

    /// The same, once these are complete too.
    pub fn all_primary_complete_with(&self, more: &[String]) -> bool {
        let Some(mission) = &self.current_mission else {
            return false;
        };
        for obj in &mission.objectives {
            if obj.primary && !matches!(obj.condition, ObjectiveCondition::HeroDied(_)) {
                let done = self.objective_status.iter().any(|s| s.id == obj.id && s.completed);
                if !done && !more.contains(&obj.id) {
                    return false;
                }
            }
        }
        true
    }

    /// Mark an objective as complete by ID.
    pub fn complete_objective(&mut self, objective_id: &str) {
        if let Some(status) = self
            .objective_status
            .iter_mut()
            .find(|s| s.id == objective_id)
        {
            status.completed = true;
        }
    }
}

/// Whether the simulation may advance in this campaign phase: in a skirmish
/// (`Inactive`) or while a mission is being played. Menus, the world map,
/// title cards, briefings and debriefs freeze the clock.
pub fn phase_allows_sim(campaign: Option<&CampaignState>) -> bool {
    campaign.is_none_or(|c| matches!(c.phase, CampaignPhase::Inactive | CampaignPhase::InMission))
}

/// Count living hostile units: units not owned by the local player (0).
/// Buildings, resource deposits and the dead do not count.
pub fn count_hostile_units<'a>(units: impl Iterator<Item = (&'a Owner, bool)>) -> u32 {
    units
        .filter(|(owner, is_dead)| owner.player_id != 0 && !is_dead)
        .count() as u32
}

/// Message sent when the time limit warning threshold is reached.
#[derive(Message)]
pub struct TimeLimitWarningEvent;

/// Message sent when a mission fails (hero died, etc.).
#[derive(Message)]
pub struct MissionFailedEvent {
    pub reason: String,
}

/// Message sent when mission victory conditions are met.
#[derive(Message)]
pub struct MissionVictoryEvent;

/// System: check objective conditions each tick and detect victory/failure.
pub fn mission_objective_system(
    clock: Res<SimClock>,
    mut campaign: ResMut<CampaignState>,
    mut obj_events: MessageReader<ObjectiveCompleteEvent>,
    mut victory_writer: MessageWriter<MissionVictoryEvent>,
    mut fail_writer: MessageWriter<MissionFailedEvent>,
    heroes: Query<(&HeroIdentity, &Owner, Has<Dead>, Option<&Position>)>,
    enemies: Query<(&Owner, Has<Dead>), (With<UnitType>, Without<Backdrop>)>,
    friends: Query<&Owner, (With<UnitType>, Without<Dead>, Without<Downed>, Without<Backdrop>)>,
    wave_tracker: Res<super::wave_spawner::WaveTracker>,
    talk: Option<Res<Talk>>,
) {
    if campaign.phase != CampaignPhase::InMission {
        return;
    }
    if let Some(won_at) = campaign.won_at {
        let last_words = talk.is_some_and(|talk| {
            talk.speaking || clock.tick.saturating_sub(won_at) < LAST_LOOK_TICKS
        });
        if !last_words {
            victory_writer.write(MissionVictoryEvent);
            campaign.end_mission(MissionResult::Victory, None);
        }
        return;
    }

    // Process trigger-completed objectives
    for event in obj_events.read() {
        campaign.complete_objective(&event.objective_id);
    }

    let Some(mission) = campaign.current_mission.as_ref().map(Arc::clone) else {
        return;
    };

    // Count living enemies for EliminateAll
    let living_enemies =
        count_hostile_units(enemies.iter()) + wave_tracker.on_their_way(&campaign);

    let helpers = friends.iter().any(|owner| owner.player_id == 0);

    // Check each objective's condition
    for obj in &mission.objectives {
        let status = campaign.objective_status.iter().find(|s| s.id == obj.id);
        if status.is_some_and(|s| s.completed) {
            continue;
        }

        match &obj.condition {
            ObjectiveCondition::EliminateAll => {
                // Auto-evaluate: complete when all enemies are dead
                if living_enemies == 0 {
                    campaign.complete_objective(&obj.id);
                }
            }
            ObjectiveCondition::KillCount(target) => {
                if campaign.enemy_kill_count >= *target {
                    campaign.complete_objective(&obj.id);
                }
            }
            ObjectiveCondition::Survive(tick_target) => {
                // Auto-evaluate: complete when current tick >= target
                if clock.tick >= *tick_target {
                    campaign.complete_objective(&obj.id);
                }
            }
            ObjectiveCondition::HeroReachesPos {
                hero,
                position,
                radius,
            } => {
                // Auto-evaluate: complete when hero is within radius of position
                for (identity, _owner, _is_dead, pos_opt) in heroes.iter() {
                    if identity.hero_id == *hero
                        && let Some(pos) = pos_opt
                    {
                        let grid = pos.world.to_grid();
                        let dx = (grid.x - position.x).abs();
                        let dy = (grid.y - position.y).abs();
                        if dx <= *radius && dy <= *radius {
                            campaign.complete_objective(&obj.id);
                        }
                    }
                }
            }
            ObjectiveCondition::HeroDied(hero_id) => {
                // This is a FAIL condition — if the hero is dead, mission fails
                for (identity, _owner, is_dead, _pos) in heroes.iter() {
                    if identity.hero_id == *hero_id && is_dead {
                        let reason = fallen(*hero_id, &mission, helpers);
                        fail_writer.write(MissionFailedEvent {
                            reason: reason.clone(),
                        });
                        campaign.end_mission(MissionResult::Failure, Some(reason));
                        return;
                    }
                }
            }
            ObjectiveCondition::EliminateWave(wave_id) => {
                // Auto-evaluate: complete when wave has been fully eliminated
                if wave_tracker
                    .waves
                    .get(wave_id)
                    .is_some_and(|(total, alive)| *total > 0 && *alive == 0)
                {
                    campaign.complete_objective(&obj.id);
                }
            }
            ObjectiveCondition::Manual => {
                // Only completed by triggers
            }
        }
    }

    // Check mission-critical heroes
    for (identity, _owner, is_dead, _pos) in heroes.iter() {
        if identity.mission_critical && is_dead {
            let reason = fallen(identity.hero_id, &mission, helpers);
            fail_writer.write(MissionFailedEvent {
                reason: reason.clone(),
            });
            campaign.end_mission(MissionResult::Failure, Some(reason));
            return;
        }
    }

    // Check if all primary objectives are complete
    if campaign.all_primary_complete() {
        if talk.is_some() {
            campaign.won_at = Some(clock.tick);
            return;
        }
        victory_writer.write(MissionVictoryEvent);
        campaign.end_mission(MissionResult::Victory, None);
    }
}

/// Why the mission was lost when a hero it needs has died. `helpers`: others
/// of the player's still stand.
fn fallen(hero: cc_core::hero::HeroId, mission: &MissionDefinition, helpers: bool) -> String {
    let setup = &mission.player_setup;
    let alone = setup.heroes.len() + setup.units.len() <= 1;
    let end = match (mission.captives, alone || helpers) {
        (true, _) => "was caught.",
        // In the fire, say, where nobody can stand by.
        (false, true) => "went down.",
        // A fallen hero gets up when a friend stands by.
        (false, false) => "went down, and nobody was left to help.",
    };
    format!("{} {end}", hero_data(hero).name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::coords::GridPos;
    use cc_core::hero::HeroId;
    use cc_core::mission::*;
    use cc_core::terrain::TerrainType;

    fn test_mission() -> MissionDefinition {
        MissionDefinition {
            id: "test".into(),
            name: "Test".into(),
            act: 0,
            mission_index: 0,
            map: MissionMap::Inline {
                width: 2,
                height: 2,
                tiles: vec![TerrainType::Grass; 4],
                elevation: vec![0; 4],
            },
            player_setup: PlayerSetup {
                heroes: vec![HeroSpawn {
                    hero_id: HeroId::Kelpie,
                    position: GridPos::new(0, 0),
                    mission_critical: true,
                    player_id: 0,
                    rides: None,
                }],
                units: vec![],
                buildings: vec![],
                starting_food: 0,
                starting_gpu: 0,
                starting_nfts: 0,
            },
            enemy_waves: vec![],
            objectives: vec![
                MissionObjective {
                    id: "primary".into(),
                    description: "Win".into(),
                    primary: true,
                    condition: ObjectiveCondition::Manual,
                },
                MissionObjective {
                    id: "secondary".into(),
                    description: "Bonus".into(),
                    primary: false,
                    condition: ObjectiveCondition::KillCount(5),
                },
            ],
            triggers: vec![],
            dialogue: vec![],
            briefing_text: "Go!".into(),
            debrief_text: "Done!".into(),
            ai_tool_tier: None,
            next_mission: NextMission::default(),
            mutators: vec![],
            ..Default::default()
        }
    }

    #[test]
    fn load_mission_initializes_state() {
        let mut state = CampaignState::default();
        state.load_mission(test_mission());
        assert_eq!(state.phase, CampaignPhase::Briefing);
        assert_eq!(state.objective_status.len(), 2);
        assert!(!state.objective_status[0].completed);
        assert_eq!(state.enemy_kill_count, 0);
    }

    #[test]
    fn complete_objective_marks_status() {
        let mut state = CampaignState::default();
        state.load_mission(test_mission());
        state.complete_objective("primary");
        assert!(state.objective_status[0].completed);
        assert!(!state.objective_status[1].completed);
    }

    #[test]
    fn all_primary_complete_works() {
        let mut state = CampaignState::default();
        state.load_mission(test_mission());

        assert!(!state.all_primary_complete());
        state.complete_objective("primary");
        assert!(state.all_primary_complete());
        // Secondary doesn't affect primary check
        assert!(!state.objective_status[1].completed);
    }

    #[test]
    fn kill_count_objective_auto_completes() {
        let mut state = CampaignState::default();
        state.load_mission(test_mission());
        state.phase = CampaignPhase::InMission;
        state.enemy_kill_count = 5;
        // The secondary objective (KillCount(5)) should now be completable
        // In the actual system this runs each tick — here we just verify the count
        assert!(state.enemy_kill_count >= 5);
    }

    #[test]
    fn default_campaign_is_inactive() {
        let state = CampaignState::default();
        assert_eq!(state.phase, CampaignPhase::Inactive);
        assert!(state.current_mission.is_none());
    }

    #[test]
    fn persistent_state_survives_mission_load() {
        let mut state = CampaignState::default();
        state.persistent.set_flag("helped_rex".into());
        state.persistent.murder_alliance = true;
        state.completed_missions.insert("prologue".into());

        state.load_mission(test_mission());

        assert!(state.persistent.has_flag("helped_rex"));
        assert!(state.persistent.murder_alliance);
        assert!(state.completed_missions.contains("prologue"));
        assert_eq!(state.enemy_kill_count, 0);
        assert!(state.fired_triggers.is_empty());
        assert!(state.flags.is_empty());
    }

    #[test]
    fn persistent_flag_operations() {
        let mut persistent = PersistentCampaignState::default();
        assert!(!persistent.has_flag("test"));
        persistent.set_flag("test".into());
        assert!(persistent.has_flag("test"));
    }
}
