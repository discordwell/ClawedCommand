//! The local profile: narrow typed tools for small local models. Short
//! outputs, a worked example in every description, prepackaged behaviors,
//! and errors that show the call that would have worked.

use bevy::prelude::*;
use serde_json::{Value, json};

use cc_core::commands::CommandSource;
use cc_sim::resources::{CommandQueue, MapResource};

use super::frontier::{self, EventCursor};
use super::host::{GameHost, with_world};
use super::session::{CommanderSession, ensure_resources};
use super::{ToolOutput, ToolSpec};
use crate::mcp_tools;
use crate::snapshot::{snapshot_from_world, summarize_snapshot};
use crate::tool_tier::{ToolRegistry, ToolTier};

pub const INSTRUCTIONS: &str = "You control the cat army in ClawedCommand. \
Call get_situation first. Use the ids it gives. Give one order at a time. \
Then call wait to let the game run, and get_situation again.";

/// The registry tools a small model gets: few enough to choose between, each
/// one order or one prepackaged behavior. (An 8B model with all 33 spent
/// minutes reading the tool list before its first call.)
pub const LOCAL_TOOLS: [&str; 14] = [
    "get_units",
    "get_visible_enemies",
    "move_units",
    "attack_units",
    "attack_move_group",
    "focus_fire",
    "kite_squad",
    "retreat_wounded",
    "stop",
    "hold_position",
    "train_unit",
    "gather_resource",
    "assign_idle_workers",
    "build",
];

/// A worked example call for each tool a small model uses most.
fn example(name: &str) -> Option<&'static str> {
    Some(match name {
        "get_units" => r#"{"kind": "Hisser"}"#,
        "move_units" => r#"{"unit_ids": [101, 102], "x": 20, "y": 14}"#,
        "attack_units" => r#"{"unit_ids": [101, 102], "target_id": 230}"#,
        "build" => r#"{"builder_id": 101, "building_type": "CatTree", "x": 12, "y": 9}"#,
        "train_unit" => r#"{"building_id": 90, "unit_type": "Hisser"}"#,
        "gather_resource" => r#"{"unit_ids": [101], "deposit_id": 77}"#,
        "set_rally_point" => r#"{"building_id": 90, "x": 15, "y": 12}"#,
        "patrol" => r#"{"unit_ids": [101, 102], "x": 30, "y": 20}"#,
        "stop" | "hold_position" | "kite_squad" | "split_squads" => r#"{"unit_ids": [101, 102]}"#,
        "attack_move_group" | "coordinate_assault" => r#"{"unit_ids": [101, 102, 103], "x": 40, "y": 30}"#,
        "focus_fire" => r#"{"attacker_ids": [101, 102], "target_id": 230}"#,
        "focus_weakest" => r#"{"unit_ids": [101, 102], "range": 8}"#,
        "retreat_wounded" => r#"{"threshold": 0.3}"#,
        "defend_area" | "adaptive_defense" => r#"{"unit_ids": [101, 102], "x": 15, "y": 15, "radius": 6}"#,
        "wait" => r#"{"ticks": 30}"#,
        _ => return None,
    })
}

fn describe(name: &str, description: &str) -> String {
    match example(name) {
        Some(ex) => format!("{description}. Example: {ex}"),
        None => description.to_string(),
    }
}

pub fn tools() -> Vec<ToolSpec> {
    let mut tools = vec![
        ToolSpec::new(
            "get_situation",
            "Start here. A short summary: your resources, units with ids, buildings, visible enemies, deposits. Example: {}",
            json!({"type": "object", "properties": {}}),
        ),
        ToolSpec::new(
            "wait",
            &describe("wait", "Let the game run for some ticks (10 ticks = 1 second), then tell you what happened"),
            json!({"type": "object", "properties": {"ticks": {"type": "integer", "description": "1 to 300, default 30"}}}),
        ),
    ];
    tools.extend(
        ToolRegistry::build_default()
            .tool_definitions_for_tier(ToolTier::Advanced)
            .into_iter()
            .filter(|d| LOCAL_TOOLS.contains(&d.name.as_str()))
            .map(|d| ToolSpec {
                description: describe(&d.name, &d.description),
                name: d.name,
                input_schema: d.parameters,
            }),
    );
    tools
}

/// Check the required fields before running; a small model learns from the
/// example in the error.
fn check_args(spec: &ToolSpec, args: &Value) -> Result<(), String> {
    let required = spec.input_schema["required"].as_array().cloned().unwrap_or_default();
    let missing: Vec<String> = required
        .iter()
        .filter_map(Value::as_str)
        .filter(|k| args.get(*k).is_none_or(Value::is_null))
        .map(String::from)
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let ex = example(&spec.name).unwrap_or("see the tool description");
    Err(format!(
        "{} is missing {}. Call it like this: {ex}",
        spec.name,
        missing.join(", ")
    ))
}

pub fn call(host: &dyn GameHost, cursor: &EventCursor, name: &str, args: &Value) -> ToolOutput {
    match name {
        "get_situation" => {
            return match with_world(host, |w| {
                ensure_resources(w);
                let player = w.resource::<CommanderSession>().player_id;
                summarize_snapshot(&snapshot_from_world(w, player).fog_filtered())
            }) {
                Ok(text) => ToolOutput::text(text),
                Err(e) => ToolOutput::error(e),
            };
        }
        "wait" => {
            let ticks = args.get("ticks").and_then(Value::as_u64).unwrap_or(30).clamp(1, 300);
            let advanced = frontier::call(host, cursor, false, "time", &json!({"action": "advance", "ticks": ticks}));
            if advanced.is_error {
                return advanced;
            }
            let events = frontier::call(host, cursor, false, "events", &json!({"max": 10}));
            return match events.first_json() {
                Some(v) => {
                    let lines: Vec<String> = v["events"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|e| e["kind"].as_str().unwrap_or("?").replace('_', " "))
                        .collect();
                    if lines.is_empty() {
                        ToolOutput::text("Time passed. Nothing new happened.")
                    } else {
                        ToolOutput::text(format!("Time passed. Happened: {}.", lines.join(", ")))
                    }
                }
                None => events,
            };
        }
        _ => {}
    }
    let Some(spec) = tools().into_iter().find(|t| t.name == name) else {
        return ToolOutput::error(format!(
            "there is no tool '{name}'. Start with get_situation."
        ));
    };
    if let Err(e) = check_args(&spec, args) {
        return ToolOutput::error(e);
    }
    let name = name.to_string();
    let args = args.clone();
    match with_world(host, move |w| run_registry_tool(w, &name, &args)) {
        Ok(Ok(v)) => ToolOutput::json(v),
        Ok(Err(e)) | Err(e) => ToolOutput::error(e),
    }
}

fn run_registry_tool(world: &mut World, name: &str, args: &Value) -> Result<Value, String> {
    ensure_resources(world);
    let player = world.resource::<CommanderSession>().player_id;
    let snap = snapshot_from_world(world, player).fog_filtered();
    let map = &world.resource::<MapResource>().map;
    let (result, cmds) =
        mcp_tools::execute_tool_on_map(name, args, player, Some(&snap), Some(map), ToolTier::Advanced);
    if let Some(err) = result.get("error").and_then(Value::as_str) {
        return Err(err.to_string());
    }
    // Only your own living units take orders.
    for cmd in &cmds {
        if let Some(ids) = cmd.unit_ids() {
            for id in ids {
                if !snap.my_units.iter().any(|u| u.id == *id && !u.is_dead) {
                    return Err(format!(
                        "unit {} is not one of your units. Call get_situation for your unit ids.",
                        id.0
                    ));
                }
            }
        }
    }
    let n = cmds.len();
    let mut queue = world.resource_mut::<CommandQueue>();
    for cmd in cmds {
        queue.push_sourced(Some(player), CommandSource::AiAgent, cmd);
    }
    Ok(match result {
        Value::Object(_) if n > 0 => {
            let mut r = result;
            r["orders_given"] = json!(n);
            r
        }
        other => other,
    })
}
