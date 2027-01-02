use bevy::prelude::*;

use cc_core::components::{
    AbilitySlots, AttackMoveTarget, AttackStats, AttackTarget, AttackTypeMarker, Births, Born, Building,
    ChasingTarget, Dead, Gathering, Health, MoveTarget, MovementSpeed, Owner, Path, Position,
    ProductionQueue, ResearchQueue, ResourceDeposit, UnderConstruction, UnitType,
};
use cc_core::status_effects::StatusEffects;
use cc_core::terrain::FactionId;
use cc_sim::resources::{CommandQueue, MapResource, PlayerResources, SimClock};

use crate::events::{self, ActivationMode, ScriptRegistration};
use crate::lua_runtime::{self, LuaScriptError, LuaState};
use crate::numbers;
use crate::script_context::{BlackboardValue, EnemyMemoryEntry, ScriptContext, ScriptEvent};
pub use crate::script_registry::ScriptRegistry;
use crate::snapshot::{self, GameStateSnapshot};
use crate::tool_tier::FactionToolStates;

use std::collections::HashMap;

/// Resource: previous tick's snapshot for event diffing, keyed by player_id.
#[derive(Resource, Default)]
pub struct PreviousSnapshots {
    pub snapshots: HashMap<u8, GameStateSnapshot>,
}

/// Resource: persistent per-player state for Phase 1-3 ScriptContext features.
/// Blackboard, enemy memory, events, and squads all persist across ticks.
#[derive(Resource, Default)]
pub struct PlayerScriptState {
    pub blackboards: HashMap<u8, HashMap<String, BlackboardValue>>,
    pub enemy_memories: HashMap<u8, HashMap<u64, EnemyMemoryEntry>>,
    pub events: HashMap<u8, Vec<ScriptEvent>>,
    pub squads: HashMap<u8, HashMap<String, Vec<u64>>>,
}

/// Resource: manual script triggers from the UI. Cleared each tick after processing.
#[derive(Resource, Default)]
pub struct ManualScriptTriggers {
    pub triggered: Vec<String>,
}

fn script_player_ids(registry: &ScriptRegistry) -> Vec<u8> {
    let mut player_ids: Vec<u8> = registry.scripts.iter().map(|s| s.player_id).collect();
    player_ids.sort_unstable();
    player_ids.dedup();
    player_ids
}

fn drain_manual_trigger_names(manual_triggers: &mut ManualScriptTriggers) -> Vec<String> {
    std::mem::take(&mut manual_triggers.triggered)
}

/// Bevy system: runs registered scripts in response to detected events.
/// Executes after all simulation systems in FixedUpdate.
pub fn script_runner_system(
    sim_clock: Res<SimClock>,
    map_res: Res<MapResource>,
    player_resources: Res<PlayerResources>,
    mut cmd_queue: ResMut<CommandQueue>,
    mut registry: ResMut<ScriptRegistry>,
    mut prev_snapshots: ResMut<PreviousSnapshots>,
    mut script_state: ResMut<PlayerScriptState>,
    mut manual_triggers: ResMut<ManualScriptTriggers>,
    tool_states: Res<FactionToolStates>,
    mut commander_events: Option<ResMut<crate::commander::events::CommanderEvents>>,
    fog: Option<Res<cc_sim::campaign::mutator_state::FogState>>,
    #[cfg(feature = "harness")] mut arena_stats: Option<ResMut<crate::arena::ArenaStats>>,
    units: Query<
        (
            Entity,
            &Position,
            &Owner,
            &UnitType,
            &Health,
            &MovementSpeed,
            Option<&AttackStats>,
            Option<&AttackTypeMarker>,
            Option<&MoveTarget>,
            Option<&AttackTarget>,
            Option<&Path>,
            Option<&Gathering>,
            (
                Option<&ChasingTarget>,
                Option<&AttackMoveTarget>,
                Option<&Dead>,
                Option<&StatusEffects>,
                Option<&AbilitySlots>,
            ),
        ),
        With<UnitType>,
    >,
    buildings: Query<
        (
            Entity,
            &Position,
            &Owner,
            &Building,
            &Health,
            Option<&UnderConstruction>,
            Option<&ProductionQueue>,
            Option<&ResearchQueue>,
        ),
        With<Building>,
    >,
    deposits: Query<(Entity, &Position, &ResourceDeposit)>,
    (born, births): (Query<&Born>, Res<Births>),
) {
    // In a browser Lua is fetched for the first script that wants to run. Until it is there the scripts
    // wait, and so do the triggers.
    if lua_runtime::state() != LuaState::Ready {
        let scheduled = |s: &ScriptRegistration| s.enabled && s.activation_mode != ActivationMode::Manual;
        if !manual_triggers.triggered.is_empty() || registry.scripts.iter().any(scheduled) {
            lua_runtime::load();
        }
        return;
    }

    // Collect query results into vecs for snapshot building
    let unit_data: Vec<_> = units
        .iter()
        .map(
            |(
                e,
                pos,
                own,
                ut,
                hp,
                spd,
                atk,
                atk_type,
                mt,
                at,
                path,
                gath,
                (chase, amove, dead, se, abs),
            )| {
                (
                    e, pos, own, ut, hp, spd, atk, atk_type, mt, at, path, gath, chase, amove,
                    dead, se, abs,
                )
            },
        )
        .collect();

    let building_data: Vec<_> = buildings.iter().collect();

    let deposit_data: Vec<_> = deposits.iter().collect();

    // Determine which players have scripts registered
    let player_ids = script_player_ids(&registry);
    let manual_names = drain_manual_trigger_names(&mut manual_triggers);
    let sight_loss = snapshot::fog_sight_loss(fog.as_deref());

    for player_id in player_ids {
        // Build snapshot for this player
        let mut current_snapshot = snapshot::build_snapshot(
            sim_clock.tick,
            map_res.map.width,
            map_res.map.height,
            player_id,
            &player_resources,
            &unit_data,
            &building_data,
            &deposit_data,
        );

        numbers::give_numbers(&mut current_snapshot, |e| born.get(e).ok());

        // Detect events by diffing with this player's previous snapshot
        let fired_events =
            events::detect_events(&current_snapshot, prev_snapshots.snapshots.get(&player_id));

        let faction = FactionId::for_player(player_id);

        // Run scripts that match fired events
        for script in registry.scripts.iter_mut() {
            if script.player_id != player_id {
                continue;
            }

            // --- Filter 1: Enabled check ---
            if !script.enabled {
                continue;
            }

            // --- Filter 2: a manual trigger (a button, a spoken intent) runs
            // any script now; a manual-only script runs on nothing else ---
            if manual_names.iter().any(|n| n == &script.name) {
                // Triggered: bypass tick/event checks — run immediately
            } else if script.activation_mode == ActivationMode::Manual {
                continue;
            } else {
                // --- Normal tick/event scheduling ---
                // Check tick interval for on_tick events
                let should_run_tick = if script.listens_for("on_tick") {
                    script.ticks_since_last_run += 1;
                    if script.ticks_since_last_run >= script.tick_interval {
                        script.ticks_since_last_run = 0;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };

                // Check if any non-tick event matches
                let has_matching_event = fired_events.iter().any(|event| {
                    let name = events::event_name(event);
                    if name == "on_tick" {
                        return false; // Handled separately above
                    }
                    script.listens_for(name)
                });

                if !should_run_tick && !has_matching_event {
                    continue;
                }
            }

            // --- Filter 3: @when condition ---
            if let Some(ref condition) = script.when_condition {
                match lua_runtime::evaluate_condition(
                    condition,
                    &current_snapshot,
                    player_id,
                    &map_res.map,
                ) {
                    Ok(true) => {} // condition met, proceed
                    Ok(false) => continue,
                    Err(e) => {
                        log::warn!("Script '{}' @when condition error: {}", script.name, e);
                        continue;
                    }
                }
            }

            // --- Filter 4: fog, and unit/squad snapshot filtering ---
            let filtered_snapshot = if script.honest_fog
                || script.unit_filter.is_some()
                || script.squad_filter.is_some()
            {
                let mut snap = current_snapshot.clone();
                if script.honest_fog {
                    snap = snap.fog_filtered(sight_loss);
                }

                if let Some(ref kinds) = script.unit_filter {
                    snap.my_units.retain(|u| kinds.contains(&u.kind));
                }

                if let Some(ref squad_name) = script.squad_filter {
                    let squad_ids: Vec<u64> = script_state
                        .squads
                        .get(&player_id)
                        .and_then(|sq| sq.get(squad_name))
                        .cloned()
                        .unwrap_or_default();
                    if !squad_ids.is_empty() {
                        snap.my_units.retain(|u| squad_ids.contains(&u.id.0));
                    }
                }

                Some(snap)
            } else {
                None
            };

            let snapshot_ref = filtered_snapshot.as_ref().unwrap_or(&current_snapshot);

            // Get persistent per-player state for this script invocation.
            // We destructure script_state to get independent mutable borrows.
            let PlayerScriptState {
                blackboards,
                enemy_memories,
                events: event_buses,
                squads: squad_maps,
            } = &mut *script_state;

            let blackboard = blackboards.entry(player_id).or_default().clone();
            let enemy_mem = enemy_memories.entry(player_id).or_default();
            let events = event_buses.entry(player_id).or_default();
            let squads = squad_maps.entry(player_id).or_default();

            // Create ScriptContext with all optional features wired
            let mut ctx = ScriptContext::new_with_blackboard(
                snapshot_ref,
                &map_res.map,
                player_id,
                faction,
                blackboard,
            )
            .with_enemy_memory(enemy_mem)
            .with_events(events)
            .with_squads(squads);
            ctx.sight_loss = sight_loss;

            // Update enemy memory from current snapshot visibility
            ctx.update_enemy_memory();
            if let Some(budget) = script.budget {
                ctx.budget = crate::script_context::ComputeBudget::new(budget);
            }

            let tier = script.tier.unwrap_or_else(|| tool_states.tier_for(player_id));
            let instructions = script.instruction_limit.unwrap_or(lua_runtime::INSTRUCTION_LIMIT);
            match lua_runtime::run_script(&script.name, &script.source, &mut ctx, tier, instructions) {
                Ok((mut commands, _)) => {
                    numbers::to_entities(&births, &mut commands);
                    let name = script.name.as_str().into();
                    for cmd in commands {
                        cmd_queue.push_by(player_id, &name, cmd);
                    }
                }
                Err(e) => {
                    log::warn!("Script '{}' error: {}", script.name, e);
                    // It would hold up the game again at every run.
                    if matches!(e, LuaScriptError::TookTooLong(_)) {
                        script.enabled = false;
                    }
                    if let Some(log) = commander_events.as_deref_mut() {
                        log.push(
                            sim_clock.tick,
                            "script_error",
                            serde_json::json!({
                                "script": script.name,
                                "error": e.to_string(),
                                "switched_off": !script.enabled,
                            }),
                        );
                    }
                    // Capture error for arena reporting if ArenaStats resource exists
                    #[cfg(feature = "harness")]
                    if let Some(ref mut stats) = arena_stats {
                        stats.script_errors.push(crate::arena::ArenaScriptError {
                            tick: sim_clock.tick,
                            script_name: script.name.clone(),
                            message: format!("{}", e),
                        });
                    }
                }
            }

            // Persist blackboard changes back to resource
            let bb = ctx.take_blackboard();
            blackboards.insert(player_id, bb);
        }

        // Store snapshot for next tick's diffing (per-player)
        prev_snapshots.snapshots.insert(player_id, current_snapshot);
    }
}

/// Plugin that adds the script runner to the Bevy app.
/// Scripts run in FixedUpdate after sim systems. Commands they emit
/// are pushed to CommandQueue and processed on the NEXT sim tick.
pub struct ScriptRunnerPlugin;

impl Plugin for ScriptRunnerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ScriptRegistry>()
            .init_resource::<PreviousSnapshots>()
            .init_resource::<PlayerScriptState>()
            .init_resource::<ManualScriptTriggers>()
            .add_systems(
                FixedUpdate,
                // After the FSM and the workers' habits too: for the same unit
                // the later command wins, so a script always overrides them.
                script_runner_system
                    .after(cc_sim::systems::victory_system::victory_system)
                    .after(cc_sim::ai::fsm::ai_decision_system)
                    .after(cc_sim::ai::fsm::multi_ai_decision_system)
                    .after(cc_sim::campaign::chores::where_needed_system)
                    .run_if(cc_sim::systems::sim_advances)
                    // The Strait has its own (`commander::strait`).
                    .run_if(not(resource_exists::<cc_sim::strait_sim::StraitState>)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_registry_add_remove() {
        let mut registry = ScriptRegistry::default();

        registry.register(ScriptRegistration::new(
            "test_script".into(),
            "ctx:move_units({1}, 10, 10)".into(),
            vec!["on_tick".into()],
            0,
        ));
        assert_eq!(registry.scripts.len(), 1);

        registry.unregister("test_script");
        assert_eq!(registry.scripts.len(), 0);
    }

    #[test]
    fn script_registry_unregister_by_name() {
        let mut registry = ScriptRegistry::default();

        registry.register(ScriptRegistration::new("a".into(), "".into(), vec![], 0));
        registry.register(ScriptRegistration::new("b".into(), "".into(), vec![], 0));
        registry.register(ScriptRegistration::new("c".into(), "".into(), vec![], 0));

        registry.unregister("b");
        assert_eq!(registry.scripts.len(), 2);
        assert!(registry.scripts.iter().all(|s| s.name != "b"));
    }

    #[test]
    fn script_player_ids_are_sorted_and_deduped() {
        let mut registry = ScriptRegistry::default();
        registry.register(ScriptRegistration::new("p2_a".into(), "".into(), vec![], 2));
        registry.register(ScriptRegistration::new("p0".into(), "".into(), vec![], 0));
        registry.register(ScriptRegistration::new("p2_b".into(), "".into(), vec![], 2));
        registry.register(ScriptRegistration::new("p1".into(), "".into(), vec![], 1));

        assert_eq!(script_player_ids(&registry), vec![0, 1, 2]);
    }

    #[test]
    fn manual_triggers_drain_once_per_tick() {
        let mut triggers = ManualScriptTriggers {
            triggered: vec!["alpha".into(), "beta".into()],
        };

        let drained = drain_manual_trigger_names(&mut triggers);

        assert_eq!(drained, vec!["alpha", "beta"]);
        assert!(triggers.triggered.is_empty());
    }

    #[test]
    fn register_lua_script_replaces_existing() {
        let mut registry = ScriptRegistry::default();

        registry.register_lua_script("kite", "local x = ctx:my_units()", 0);
        assert_eq!(registry.scripts.len(), 1);
        assert_eq!(registry.scripts[0].tick_interval, 3);
        assert_eq!(registry.scripts[0].events, vec!["on_tick"]);

        // Re-register with different source — should replace
        registry.register_lua_script("kite", "local y = ctx:enemy_units()", 0);
        assert_eq!(registry.scripts.len(), 1);
        assert!(registry.scripts[0].source.contains("enemy_units"));
    }
}
