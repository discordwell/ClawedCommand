//! Running Lua scripts against the state of the game.
//!
//! What a script can call is in [`crate::ctx_api`], the machine that runs it in
//! `cc_lua`. In a browser that machine is fetched with [`load`] when it is
//! first needed; until [`state`] says it is ready, scripts do not run.

use cc_core::commands::GameCommand;
use cc_core::map::GameMap;
use cc_core::terrain::FactionId;
use cc_lua::wire::{In, Value};
use cc_lua::{Failure, Job};
pub use cc_lua::{LuaState, load, state};

use crate::ctx_api::{self, Function};
use crate::script_context::ScriptContext;
use crate::snapshot::GameStateSnapshot;
use crate::tool_tier::ToolTier;

/// Maximum Lua instructions before termination (prevents infinite loops).
pub const INSTRUCTION_LIMIT: u32 = 10_000;
/// The same for a `@when` condition, which should be simple.
const CONDITION_INSTRUCTIONS: u32 = 1_001;

/// Execute a Lua script with full game state access via ScriptContext.
/// Returns the list of GameCommands the script produced.
pub fn execute_script_with_context(
    source: &str,
    ctx: &mut ScriptContext,
) -> Result<Vec<GameCommand>, LuaScriptError> {
    execute_script_with_context_tiered(source, ctx, ToolTier::Advanced)
}

/// Execute a Lua script with tier-gated behavior bindings.
pub fn execute_script_with_context_tiered(
    source: &str,
    ctx: &mut ScriptContext,
    tier: ToolTier,
) -> Result<Vec<GameCommand>, LuaScriptError> {
    run_script("script", source, ctx, tier, INSTRUCTION_LIMIT).map(|(commands, _)| commands)
}

/// Execute a Lua script with an explicit instruction limit. Returns the
/// commands it issued and what the chunk returned, as JSON (`null` when it
/// returned nothing). A value JSON cannot hold (a function) comes back as its
/// `tostring`. `name` labels the chunk in error messages ("micro:3: ...").
pub fn run_script(
    name: &str,
    source: &str,
    ctx: &mut ScriptContext,
    tier: ToolTier,
    instruction_limit: u32,
) -> Result<(Vec<GameCommand>, serde_json::Value), LuaScriptError> {
    let functions = ctx_api::functions(tier, ctx.strait_snapshot.is_some());
    let returned = run(name, source, ctx, &functions, instruction_limit)?;
    Ok((ctx.take_commands(), json(returned)))
}

/// Evaluate a `@when` condition: an expression over a few read-only queries.
/// Returns whether its value counts as true in Lua.
pub fn evaluate_condition(
    expr: &str,
    snapshot: &GameStateSnapshot,
    player_id: u8,
    map: &GameMap,
) -> Result<bool, LuaScriptError> {
    let mut ctx = ScriptContext::new(snapshot, map, player_id, FactionId::for_player(player_id));
    let source = format!("return ({expr})");
    let value = run("@when", &source, &mut ctx, &ctx_api::condition_functions(), CONDITION_INSTRUCTIONS)?;
    Ok(!matches!(value, Value::Nil | Value::Bool(false)))
}

fn run(
    name: &str,
    source: &str,
    ctx: &mut ScriptContext,
    functions: &[&Function],
    instructions: u32,
) -> Result<Value, LuaScriptError> {
    let names: Vec<String> = functions.iter().map(|f| f.name()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let job = Job { name, source, instructions, functions: &names };
    let returned = cc_lua::run(&job, &mut |function, arguments, results| match functions.get(function) {
        Some(function) => function.call(ctx, arguments, results),
        None => Err("no such function".into()),
    })
    .map_err(|failure| match failure {
        Failure::Error(e) => LuaScriptError::Lua(e),
        Failure::TookTooLong(e) => LuaScriptError::TookTooLong(e),
        Failure::NotReady(state) => LuaScriptError::NotReady(state),
    })?;
    Ok(In(returned.bytes()).value().unwrap_or(Value::Nil))
}

/// A Lua value as JSON. A table whose keys are exactly 1..n is an array; any
/// other table is an object with string keys, so a mixed table keeps every
/// entry. Whole numbers become JSON integers: Lua's numbers are floats, and an
/// id read back as `8589934592.0` is no longer the id.
fn json(value: Value) -> serde_json::Value {
    use serde_json::Value as Json;
    match value {
        Value::Nil => Json::Null,
        Value::Bool(b) => Json::Bool(b),
        Value::Number(n) if n.fract() == 0.0 && n.abs() < 9.007e15 => Json::from(n as i64),
        Value::Number(n) => Json::from(n),
        Value::Text(text) => Json::String(String::from_utf8_lossy(&text).into_owned()),
        Value::Table(pairs) => {
            let count = pairs.len();
            let place = |key: &Value| match key {
                Value::Number(n) if n.fract() == 0.0 && *n >= 1.0 && *n <= count as f64 => Some(*n as usize - 1),
                _ => None,
            };
            if pairs.iter().all(|(key, _)| place(key).is_some()) {
                let mut items = vec![Json::Null; count];
                for (key, value) in pairs {
                    items[place(&key).unwrap_or(0)] = json(value);
                }
                return Json::Array(items);
            }
            let name = |key| match json(key) {
                Json::String(name) => name,
                other => other.to_string(),
            };
            Json::Object(pairs.into_iter().map(|(key, value)| (name(key), json(value))).collect())
        }
        Value::Opaque { text, .. } => Json::String(text),
    }
}

/// Execute a Lua script in a sandboxed environment (command-only, no queries).
/// Thin wrapper around `execute_script_with_context` with an empty game state.
pub fn execute_script(source: &str, player_id: u8) -> Result<Vec<GameCommand>, LuaScriptError> {
    let empty_snap = GameStateSnapshot {
        tick: 0,
        map_width: 1,
        map_height: 1,
        player_id,
        my_units: vec![],
        enemy_units: vec![],
        my_buildings: vec![],
        enemy_buildings: vec![],
        resource_deposits: vec![],
        my_resources: Default::default(),
    };
    let map = GameMap::new(1, 1);
    let mut ctx = ScriptContext::new(&empty_snap, &map, player_id, FactionId::CatGPT);
    execute_script_with_context(source, &mut ctx)
}

/// Why a script did not run to its end.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaScriptError {
    /// What Lua says about it, with the line.
    Lua(String),
    /// It held up the game for longer than `cc_lua::MOST_TIME`.
    TookTooLong(String),
    /// There is no machine to run it yet.
    NotReady(LuaState),
}

impl std::fmt::Display for LuaScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LuaScriptError::Lua(e) | LuaScriptError::TookTooLong(e) => write!(f, "Lua error: {e}"),
            LuaScriptError::NotReady(LuaState::Failed(e)) => write!(f, "Lua did not load: {e}"),
            LuaScriptError::NotReady(_) => write!(f, "Lua is still loading"),
        }
    }
}

impl std::error::Error for LuaScriptError {}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::commands::EntityId;
    use cc_core::components::{BuildingKind, ResourceType, UnitKind};
    use cc_core::coords::GridPos;
    use cc_sim::resources::PlayerResourceState;

    use crate::test_fixtures::make_unit;

    // Keep original tests working with execute_script (no context)
    #[test]
    fn simple_move_script() {
        let script = r#"ctx:move_units({1, 2, 3}, 10, 15)"#;
        let cmds = execute_script(script, 0).unwrap();
        assert_eq!(cmds.len(), 1);
        match &cmds[0] {
            GameCommand::Move { unit_ids, target } => {
                assert_eq!(unit_ids.len(), 3);
                assert_eq!(target.x, 10);
                assert_eq!(target.y, 15);
            }
            _ => panic!("Expected Move command"),
        }
    }

    #[test]
    fn script_produces_multiple_commands() {
        let script = r#"
            ctx:move_units({1}, 5, 5)
            ctx:attack_move({2, 3}, 20, 20)
            ctx:stop({4})
        "#;
        let cmds = execute_script(script, 0).unwrap();
        assert_eq!(cmds.len(), 3);
    }

    #[test]
    fn infinite_loop_terminates() {
        let script = r#"while true do end"#;
        let result = execute_script(script, 0);
        assert!(result.is_err(), "Infinite loop should be caught");
    }

    #[test]
    fn no_os_access() {
        let script = r#"
            if os then
                error("os should not be available")
            end
        "#;
        let result = execute_script(script, 0);
        assert!(result.is_ok(), "os should not exist in sandbox");
    }

    #[test]
    fn empty_script_produces_no_commands() {
        let cmds = execute_script("", 0).unwrap();
        assert!(cmds.is_empty());
    }

    // -------------------------------------------------------------------
    // New tests for execute_script_with_context
    // -------------------------------------------------------------------

    fn make_test_snapshot() -> GameStateSnapshot {
        GameStateSnapshot {
            tick: 42,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![
                make_unit(1, UnitKind::Hisser, 5, 5, 0),
                make_unit(2, UnitKind::Chonk, 10, 10, 0),
                make_unit(3, UnitKind::Hisser, 15, 15, 0),
            ],
            enemy_units: vec![
                make_unit(10, UnitKind::Nuisance, 7, 5, 1),
                make_unit(11, UnitKind::Chonk, 50, 50, 1),
            ],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![crate::snapshot::ResourceSnapshot {
                id: EntityId(100),
                resource_type: ResourceType::Food,
                pos: GridPos::new(3, 3),
                remaining: 200,
            }],
            my_resources: PlayerResourceState::default(),
        }
    }

    #[test]
    fn evaluate_condition_uses_per_call_instruction_budget() {
        // Each call must get its OWN instruction budget. A regression to a shared
        // process-global counter accumulates across calls and, once the cumulative
        // count crosses the limit, spuriously fails an otherwise-trivial condition.
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);

        // A small loop wrapped in an immediately-invoked function (so it is a
        // valid expression). ~30 iterations is far below the per-call limit, but
        // 100 calls would overflow a shared counter many times over.
        let expr = "(function() local s = 0 for i = 1, 30 do s = s + i end return s > 0 end)()";

        for call in 0..100 {
            let result = evaluate_condition(expr, &snap, 0, &map);
            assert!(
                matches!(result, Ok(true)),
                "condition should evaluate true on every call \
                 (failed on call {call}: {result:?})"
            );
        }
    }

    #[test]
    fn ctx_my_units_returns_all() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local units = ctx:my_units()
            -- Should have 3 units
            if #units ~= 3 then
                error("Expected 3 units, got " .. #units)
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn ctx_my_units_filters_by_kind() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local hissers = ctx:my_units("Hisser")
            if #hissers ~= 2 then
                error("Expected 2 Hissers, got " .. #hissers)
            end
            -- Verify unit data fields
            local h = hissers[1]
            if h.kind ~= "Hisser" then error("Wrong kind: " .. h.kind) end
            if h.hp ~= 100 then error("Wrong hp: " .. h.hp) end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn ctx_enemies_in_range() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            -- Enemy at (7,5) is 2 tiles from (5,5), range 5 should find it
            local enemies = ctx:enemies_in_range(5, 5, 5)
            if #enemies ~= 1 then
                error("Expected 1 enemy, got " .. #enemies)
            end
            -- Attack it
            ctx:attack_units({1}, enemies[1].id)
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert_eq!(cmds.len(), 1);
        match &cmds[0] {
            GameCommand::Attack { unit_ids, target } => {
                assert_eq!(unit_ids[0], EntityId(1));
                assert_eq!(*target, EntityId(10));
            }
            _ => panic!("Expected Attack command"),
        }
    }

    #[test]
    fn ctx_resources() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local res = ctx:resources()
            if res.food ~= 300 then error("Wrong food: " .. res.food) end
            if res.gpu_cores ~= 50 then error("Wrong gpu: " .. res.gpu_cores) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_tick_and_map_size() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local t = ctx:tick()
            if t ~= 42 then error("Wrong tick: " .. t) end
            local w, h = ctx:map_size()
            if w ~= 64 or h ~= 64 then error("Wrong map size") end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_my_faction() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);

        // Test catGPT
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);
        let script = r#"
            local f = ctx:my_faction()
            if f ~= "catGPT" then error("Wrong faction: " .. f) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();

        // Test Croak
        let mut ctx2 = ScriptContext::new(&snap, &map, 0, FactionId::Croak);
        let script2 = r#"
            local f = ctx:my_faction()
            if f ~= "Croak" then error("Wrong faction: " .. f) end
        "#;
        execute_script_with_context(script2, &mut ctx2).unwrap();
    }

    #[test]
    fn ctx_nearest_deposit() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local dep = ctx:nearest_deposit(0, 0, "Food")
            if dep == nil then error("No deposit found") end
            if dep.kind ~= "Food" then error("Wrong type: " .. dep.kind) end
            if dep.remaining ~= 200 then error("Wrong remaining") end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_commands_through_context() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            ctx:move_units({1, 2}, 20, 20)
            ctx:stop({3})
            ctx:hold({1})
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert_eq!(cmds.len(), 3);
    }

    #[test]
    fn ctx_movement_cost() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        // Default map tiles are Grass (cost 1.0), should return a number
        let script = r#"
            local cost = ctx:movement_cost(5, 5)
            if cost == nil then
                error("Expected number, got nil")
            end
            if cost <= 0 then
                error("Expected positive cost, got " .. cost)
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn ctx_kiting_script() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        // Kiting script: find Hissers, check for enemies in range, kite
        let script = r#"
            local units = ctx:my_units("Hisser")
            for _, unit in ipairs(units) do
                local enemies = ctx:enemies_in_range(unit.x, unit.y, unit.atk_range + 2)
                if #enemies > 0 then
                    -- Sort by HP (highest first = "highest value")
                    table.sort(enemies, function(a, b) return a.hp > b.hp end)
                    local target = enemies[1]
                    local kx, ky = ctx:position_at_range(unit.x, unit.y, target.x, target.y, math.floor(unit.atk_range))
                    if kx then
                        ctx:move_units({unit.id}, kx, ky)
                        ctx:attack_units({unit.id}, target.id)
                    end
                end
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        // Unit 1 (Hisser at 5,5) should find enemy at (7,5) within range 7
        // and issue move + attack commands
        assert!(
            cmds.len() >= 2,
            "Expected at least 2 commands (move+attack), got {}",
            cmds.len()
        );
    }

    #[test]
    fn formation_orient_script_runs() {
        use cc_core::math::fixed_from_i32;

        // Build a mixed army: 1 tank, 2 melee, 2 ranged (all idle, not attacking)
        let mut chonk = make_unit(1, UnitKind::Chonk, 10, 10, 0);
        chonk.health_max = fixed_from_i32(300);
        chonk.health_current = fixed_from_i32(300);

        let nuisance1 = make_unit(2, UnitKind::Nuisance, 11, 10, 0);
        let nuisance2 = make_unit(3, UnitKind::Nuisance, 10, 11, 0);

        let hisser1 = make_unit(4, UnitKind::Hisser, 9, 10, 0);
        let hisser2 = make_unit(5, UnitKind::Hisser, 10, 9, 0);

        // Enemy far away so formation triggers (dist > 4)
        let enemy = make_unit(10, UnitKind::Nuisance, 30, 30, 1);

        let snap = GameStateSnapshot {
            tick: 10,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![chonk, nuisance1, nuisance2, hisser1, hisser2],
            enemy_units: vec![enemy],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![],
            my_resources: PlayerResourceState::default(),
        };
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = include_str!("../../../training/agent/baselines_clean/formation_orient.lua");
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();

        // Should produce commands: 1 for tank (front), 2 for melee (mid), 2 for ranged (back)
        assert_eq!(
            cmds.len(),
            5,
            "Expected 5 commands (1 tank + 2 melee + 2 ranged), got {}",
            cmds.len()
        );

        // Verify tank goes forward (toward enemy at 30,30) and ranged goes back
        // Tank command should be attack_move with target > army centroid (10,10)
        match &cmds[0] {
            GameCommand::AttackMove { target, .. } => {
                assert!(
                    target.x > 10 && target.y > 10,
                    "Tank should move toward enemy, got ({}, {})",
                    target.x,
                    target.y
                );
            }
            other => panic!("Expected AttackMove for tank, got {:?}", other),
        }

        // Last commands are ranged (move_units, not attack_move) behind centroid
        for cmd in &cmds[3..5] {
            match cmd {
                GameCommand::Move { target, .. } => {
                    assert!(
                        target.x < 10 || target.y < 10,
                        "Ranged should stay behind centroid, got ({}, {})",
                        target.x,
                        target.y
                    );
                }
                other => panic!("Expected Move for ranged, got {:?}", other),
            }
        }
    }

    // -------------------------------------------------------------------
    // Phase 1: Blackboard, budget, economy, composition, worker saturation
    // -------------------------------------------------------------------

    #[test]
    fn ctx_blackboard_set_and_get() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            ctx:blackboard_set("phase", "attack")
            ctx:blackboard_set("count", 42)
            ctx:blackboard_set("ready", true)
            local phase = ctx:blackboard_get("phase")
            if phase ~= "attack" then error("Expected 'attack', got: " .. tostring(phase)) end
            local count = ctx:blackboard_get("count")
            if count ~= 42 then error("Expected 42, got: " .. tostring(count)) end
            local ready = ctx:blackboard_get("ready")
            if ready ~= true then error("Expected true, got: " .. tostring(ready)) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_blackboard_get_nil_for_missing() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local val = ctx:blackboard_get("nonexistent")
            if val ~= nil then error("Expected nil, got: " .. tostring(val)) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_blackboard_set_nil_removes_key() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            ctx:blackboard_set("temp", "value")
            local v1 = ctx:blackboard_get("temp")
            if v1 ~= "value" then error("Expected 'value'") end
            ctx:blackboard_set("temp", nil)
            local v2 = ctx:blackboard_get("temp")
            if v2 ~= nil then error("Expected nil after delete, got: " .. tostring(v2)) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_blackboard_keys() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            ctx:blackboard_set("alpha", 1)
            ctx:blackboard_set("beta", 2)
            local keys = ctx:blackboard_keys()
            if #keys ~= 2 then error("Expected 2 keys, got: " .. #keys) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_remaining_budget() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local b = ctx:remaining_budget()
            if b ~= 500 then error("Expected 500, got: " .. b) end
            -- Spend some budget with a query
            ctx:my_units()
            local b2 = ctx:remaining_budget()
            if b2 ~= 499 then error("Expected 499 after query, got: " .. b2) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_income_rate() {
        // Create a snapshot with a gathering worker near a food deposit
        let mut worker = make_unit(1, UnitKind::Pawdler, 3, 3, 0);
        worker.is_gathering = true;
        worker.is_idle = false;

        let snap = GameStateSnapshot {
            tick: 10,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![worker],
            enemy_units: vec![],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![crate::snapshot::ResourceSnapshot {
                id: EntityId(100),
                resource_type: ResourceType::Food,
                pos: GridPos::new(3, 4),
                remaining: 200,
            }],
            my_resources: PlayerResourceState::default(),
        };
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local inc = ctx:income_rate()
            if inc.food_per_tick <= 0 then error("Expected positive food income, got: " .. inc.food_per_tick) end
            if inc.gpu_per_tick ~= 0 then error("Expected 0 gpu income, got: " .. inc.gpu_per_tick) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_can_afford() {
        // Default resources: food=300, gpu=50
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            -- Pawdler costs 50 food, 0 gpu — should be affordable
            local can = ctx:can_afford("Pawdler")
            if not can then error("Should afford Pawdler") end

            -- MechCommander costs 400 food, 200 gpu — should NOT be affordable
            local cant = ctx:can_afford("MechCommander")
            if cant then error("Should not afford MechCommander") end

            -- Building: LitterBox costs 75 food, 0 gpu — should be affordable
            local can_build = ctx:can_afford("LitterBox")
            if not can_build then error("Should afford LitterBox") end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_time_until_afford_already_affordable() {
        // Create a snapshot with a gathering worker so income_rate > 0
        let mut worker = make_unit(1, UnitKind::Pawdler, 3, 3, 0);
        worker.is_gathering = true;
        worker.is_idle = false;

        let snap = GameStateSnapshot {
            tick: 10,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![worker],
            enemy_units: vec![],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![crate::snapshot::ResourceSnapshot {
                id: EntityId(100),
                resource_type: ResourceType::Food,
                pos: GridPos::new(3, 4),
                remaining: 200,
            }],
            my_resources: PlayerResourceState::default(),
        };
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            -- Pawdler costs 50 food — we have 300 — should return 0
            local t = ctx:time_until_afford("Pawdler")
            if t ~= 0 then error("Expected 0 ticks, got: " .. tostring(t)) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_army_composition() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local comp = ctx:army_composition()
            -- Test snapshot has 2 Hissers and 1 Chonk
            if comp.Hisser ~= 2 then error("Expected 2 Hissers, got: " .. tostring(comp.Hisser)) end
            if comp.Chonk ~= 1 then error("Expected 1 Chonk, got: " .. tostring(comp.Chonk)) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_enemy_composition() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local comp = ctx:enemy_composition()
            -- Test snapshot has 1 Nuisance and 1 Chonk as enemies
            if comp.Nuisance ~= 1 then error("Expected 1 Nuisance, got: " .. tostring(comp.Nuisance)) end
            if comp.Chonk ~= 1 then error("Expected 1 Chonk, got: " .. tostring(comp.Chonk)) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_worker_saturation() {
        // Create snapshot with workers in different states
        let mut gathering_worker = make_unit(1, UnitKind::Pawdler, 3, 3, 0);
        gathering_worker.is_gathering = true;
        gathering_worker.is_idle = false;

        let idle_worker = make_unit(2, UnitKind::Pawdler, 5, 5, 0);
        // default is_idle = true from make_unit

        let combat_unit = make_unit(3, UnitKind::Hisser, 10, 10, 0);

        let snap = GameStateSnapshot {
            tick: 10,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![gathering_worker, idle_worker, combat_unit],
            enemy_units: vec![],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![],
            my_resources: PlayerResourceState::default(),
        };
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local sat = ctx:worker_saturation()
            if sat.total ~= 2 then error("Expected 2 total workers, got: " .. sat.total) end
            if sat.gathering ~= 1 then error("Expected 1 gathering, got: " .. sat.gathering) end
            if sat.idle ~= 1 then error("Expected 1 idle, got: " .. sat.idle) end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn ctx_blackboard_persists_via_take() {
        // Test that blackboard can be taken and re-injected for persistence
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);

        // First script invocation: set a value
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);
        let script1 = r#"ctx:blackboard_set("wave", 3)"#;
        execute_script_with_context(script1, &mut ctx).unwrap();
        let bb = ctx.take_blackboard();

        // Second invocation: inject the blackboard back, verify value persisted
        let mut ctx2 = ScriptContext::new_with_blackboard(&snap, &map, 0, FactionId::CatGPT, bb);
        let script2 = r#"
            local w = ctx:blackboard_get("wave")
            if w ~= 3 then error("Expected 3, got: " .. tostring(w)) end
        "#;
        execute_script_with_context(script2, &mut ctx2).unwrap();
    }

    // -------------------------------------------------------------------
    // Phase 2: Vision, Memory, Threats, Events — Lua integration tests
    // -------------------------------------------------------------------

    #[test]
    fn lua_is_visible_and_fog_state() {
        let snap = make_test_snapshot(); // unit at (5,5), (10,10), (15,15)
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            -- Unit at (5,5) has sight range 8, so (5,5) is visible
            if not ctx:is_visible(5, 5) then
                error("Expected (5,5) to be visible")
            end
            if ctx:fog_state(5, 5) ~= "visible" then
                error("Expected fog_state 'visible' at (5,5)")
            end
            -- Far tile should be in fog
            if ctx:is_visible(60, 60) then
                error("Expected (60,60) to be in fog")
            end
            if ctx:fog_state(60, 60) ~= "fog" then
                error("Expected fog_state 'fog' at (60,60)")
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn lua_threat_level() {
        let snap = make_test_snapshot(); // enemies at (7,5) and (50,50)
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            -- Enemy at (7,5) has damage=10, within Chebyshev radius 5 from (5,5)
            local threat = ctx:threat_level(5, 5, 5)
            if threat < 9 or threat > 11 then
                error("Expected threat ~10 near enemy, got " .. threat)
            end

            -- Far from enemies
            local far_threat = ctx:threat_level(60, 60, 3)
            if far_threat ~= 0 then
                error("Expected 0 threat far from enemies, got " .. far_threat)
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn lua_army_strength() {
        let snap = make_test_snapshot(); // 3 own units
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local str = ctx:army_strength()
            if str.unit_count ~= 3 then
                error("Expected 3 units, got " .. str.unit_count)
            end
            if str.total_hp < 299 then
                error("Expected ~300 total HP, got " .. str.total_hp)
            end
            if str.total_dps < 29 then
                error("Expected ~30 total DPS, got " .. str.total_dps)
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn lua_last_seen_enemies_with_memory() {
        use std::collections::HashMap;

        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut memory = HashMap::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_enemy_memory(&mut memory);
        ctx.update_enemy_memory();

        let script = r#"
            local enemies = ctx:last_seen_enemies()
            if #enemies ~= 2 then
                error("Expected 2 remembered enemies, got " .. #enemies)
            end
            -- Check fields on first entry
            local e = enemies[1]
            if e.id == nil then error("Missing id") end
            if e.kind == nil then error("Missing kind") end
            if e.x == nil then error("Missing x") end
            if e.y == nil then error("Missing y") end
            if e.hp_pct == nil then error("Missing hp_pct") end
            if e.tick_last_seen == nil then error("Missing tick_last_seen") end
            if e.confirmed_dead ~= false then error("Should not be dead") end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn lua_last_seen_at_specific_enemy() {
        use std::collections::HashMap;

        let snap = make_test_snapshot(); // enemies: id=10 at (7,5), id=11 at (50,50)
        let map = GameMap::new(64, 64);
        let mut memory = HashMap::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_enemy_memory(&mut memory);
        ctx.update_enemy_memory();

        let script = r#"
            local e = ctx:last_seen_at(10)
            if e == nil then
                error("Expected to find enemy 10")
            end
            if e.x ~= 7 then
                error("Expected x=7 got " .. e.x)
            end
            if e.y ~= 5 then
                error("Expected y=5 got " .. e.y)
            end
            -- Nonexistent enemy
            local missing = ctx:last_seen_at(999)
            if missing ~= nil then
                error("Expected nil for missing enemy")
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn lua_emit_and_poll_events() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut event_bus = Vec::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_events(&mut event_bus);

        let script = r#"
            -- Emit events
            ctx:emit_event("attack", "go_north")
            ctx:emit_event("retreat", "fallback")
            ctx:emit_event("attack", "charge")

            -- Poll attack events (should not remove)
            local attacks = ctx:poll_events("attack")
            if #attacks ~= 2 then
                error("Expected 2 attack events, got " .. #attacks)
            end
            if attacks[1].name ~= "attack" then
                error("Wrong name: " .. attacks[1].name)
            end
            if attacks[1].data ~= "go_north" then
                error("Wrong data: " .. attacks[1].data)
            end

            -- Poll again — still there
            local still = ctx:poll_events("attack")
            if #still ~= 2 then
                error("Events should not be consumed by poll, got " .. #still)
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    #[test]
    fn lua_drain_events_removes() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut event_bus = Vec::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_events(&mut event_bus);

        let script = r#"
            ctx:emit_event("attack", "go")
            ctx:emit_event("retreat", "now")
            ctx:emit_event("attack", "charge")

            -- Drain attack events
            local attacks = ctx:drain_events("attack")
            if #attacks ~= 2 then
                error("Expected 2 drained attack events, got " .. #attacks)
            end

            -- Attack events should be gone
            local empty = ctx:poll_events("attack")
            if #empty ~= 0 then
                error("Expected 0 attack events after drain, got " .. #empty)
            end

            -- Retreat event should remain
            local retreats = ctx:poll_events("retreat")
            if #retreats ~= 1 then
                error("Expected 1 retreat event, got " .. #retreats)
            end
        "#;
        let cmds = execute_script_with_context(script, &mut ctx).unwrap();
        assert!(cmds.is_empty());
    }

    // -----------------------------------------------------------------------
    // Phase 3 Lua integration tests
    // -----------------------------------------------------------------------

    #[test]
    fn lua_game_phase_returns_early() {
        let snap = make_test_snapshot(); // tick=42, small army, no buildings
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local phase = ctx:game_phase()
            if phase ~= "early" then
                error("Expected 'early', got '" .. phase .. "'")
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_expansion_sites_returns_table() {
        use crate::snapshot::{BuildingSnapshot, ResourceSnapshot};
        use cc_core::math::fixed_from_i32;

        let snap = GameStateSnapshot {
            tick: 0,
            map_width: 64,
            map_height: 64,
            player_id: 0,
            my_units: vec![],
            enemy_units: vec![],
            my_buildings: vec![BuildingSnapshot {
                id: EntityId(100),
                kind: BuildingKind::TheBox,
                pos: GridPos::new(10, 10),
                owner: 0,
                health_current: fixed_from_i32(500),
                health_max: fixed_from_i32(500),
                under_construction: false,
                construction_progress: 1.0,
                production_queue: vec![],
                research_queue: vec![],
            }],
            enemy_buildings: vec![],
            resource_deposits: vec![ResourceSnapshot {
                id: EntityId(200),
                resource_type: ResourceType::Food,
                pos: GridPos::new(40, 40),
                remaining: 200,
            }],
            my_resources: PlayerResourceState::default(),
        };
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local sites = ctx:expansion_sites()
            if #sites ~= 1 then
                error("Expected 1 site, got " .. #sites)
            end
            local s = sites[1]
            if s.deposit_id ~= 200 then
                error("Wrong deposit_id: " .. s.deposit_id)
            end
            if s.x ~= 40 or s.y ~= 40 then
                error("Wrong position")
            end
            if s.remaining ~= 200 then
                error("Wrong remaining: " .. s.remaining)
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_predict_engagement_returns_result() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        // My units: ids 1, 2, 3. Enemy: ids 10, 11.
        // My: 3 units (100hp each, 10dmg/10ticks = 1 DPS each) = 300hp, 3 DPS
        // Enemy: 2 units (100hp each, 10dmg/10ticks = 1 DPS each) = 200hp, 2 DPS
        // I should win
        let script = r#"
            local result = ctx:predict_engagement({1, 2, 3}, {10, 11})
            if result.winner ~= "self" then
                error("Expected 'self', got '" .. result.winner .. "'")
            end
            if result.confidence <= 0 then
                error("Expected positive confidence")
            end
            if result.my_survivors <= 0 then
                error("Expected some survivors")
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_squad_create_and_units() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut squads = std::collections::HashMap::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_squads(&mut squads);

        let script = r#"
            ctx:squad_create("alpha", {1, 2})
            local units = ctx:squad_units("alpha")
            if #units ~= 2 then
                error("Expected 2 units, got " .. #units)
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_squad_centroid_returns_coords() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut squads = std::collections::HashMap::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_squads(&mut squads);

        // Units 1 at (5,5) and 2 at (10,10). Centroid = (7, 7)
        let script = r#"
            ctx:squad_create("alpha", {1, 2})
            local x, y = ctx:squad_centroid("alpha")
            if x == nil then
                error("Expected centroid, got nil")
            end
            if x ~= 7 or y ~= 7 then
                error("Expected (7, 7), got (" .. x .. ", " .. y .. ")")
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_squad_disband_removes_squad() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut squads = std::collections::HashMap::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_squads(&mut squads);

        let script = r#"
            ctx:squad_create("alpha", {1, 2})
            ctx:squad_disband("alpha")
            local units = ctx:squad_units("alpha")
            if #units ~= 0 then
                error("Expected 0 units after disband, got " .. #units)
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_squad_list_returns_names() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut squads = std::collections::HashMap::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_squads(&mut squads);

        let script = r#"
            ctx:squad_create("alpha", {1})
            ctx:squad_create("bravo", {2})
            local names = ctx:squad_list()
            if #names ~= 2 then
                error("Expected 2 squads, got " .. #names)
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_squad_add_and_remove() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut squads = std::collections::HashMap::new();
        let mut ctx =
            ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_squads(&mut squads);

        let script = r#"
            ctx:squad_create("alpha", {1})
            ctx:squad_add("alpha", {2, 3})
            local units = ctx:squad_units("alpha")
            if #units ~= 3 then
                error("Expected 3 after add, got " .. #units)
            end
            ctx:squad_remove("alpha", {2})
            local units2 = ctx:squad_units("alpha")
            if #units2 ~= 2 then
                error("Expected 2 after remove, got " .. #units2)
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    #[test]
    fn lua_game_score_returns_number() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);

        let script = r#"
            local score = ctx:game_score()
            -- Should be a number (positive since we have more army)
            if type(score) ~= "number" then
                error("Expected number, got " .. type(score))
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }

    // -----------------------------------------------------------------------
    // evaluate_condition tests
    // -----------------------------------------------------------------------

    fn empty_snapshot_for_condition() -> GameStateSnapshot {
        GameStateSnapshot {
            tick: 100,
            map_width: 32,
            map_height: 32,
            player_id: 0,
            my_units: vec![],
            enemy_units: vec![],
            my_buildings: vec![],
            enemy_buildings: vec![],
            resource_deposits: vec![],
            my_resources: PlayerResourceState::default(),
        }
    }

    #[test]
    fn evaluate_condition_simple_true() {
        let snap = empty_snapshot_for_condition();
        let map = GameMap::new(32, 32);
        assert!(evaluate_condition("true", &snap, 0, &map).unwrap());
    }

    #[test]
    fn evaluate_condition_simple_false() {
        let snap = empty_snapshot_for_condition();
        let map = GameMap::new(32, 32);
        assert!(!evaluate_condition("false", &snap, 0, &map).unwrap());
    }

    #[test]
    fn evaluate_condition_enemy_count() {
        let mut snap = empty_snapshot_for_condition();
        snap.enemy_units
            .push(make_unit(10, UnitKind::Nuisance, 5, 5, 1));
        let map = GameMap::new(32, 32);
        // Should be true: 1 enemy > 0
        assert!(evaluate_condition("#ctx:enemy_units() > 0", &snap, 0, &map).unwrap());
    }

    #[test]
    fn evaluate_condition_no_enemies() {
        let snap = empty_snapshot_for_condition();
        let map = GameMap::new(32, 32);
        // Should be false: 0 enemies > 0
        assert!(!evaluate_condition("#ctx:enemy_units() > 0", &snap, 0, &map).unwrap());
    }

    #[test]
    fn evaluate_condition_tick_check() {
        let mut snap = empty_snapshot_for_condition();
        snap.tick = 5000;
        let map = GameMap::new(32, 32);
        assert!(evaluate_condition("ctx:tick() >= 4000", &snap, 0, &map).unwrap());
        snap.tick = 100;
        assert!(!evaluate_condition("ctx:tick() >= 4000", &snap, 0, &map).unwrap());
    }

    #[test]
    fn evaluate_condition_count_units() {
        let mut snap = empty_snapshot_for_condition();
        snap.my_units.push(make_unit(1, UnitKind::Hisser, 5, 5, 0));
        snap.my_units.push(make_unit(2, UnitKind::Hisser, 6, 6, 0));
        let map = GameMap::new(32, 32);
        assert!(evaluate_condition("ctx:count_units('Hisser') >= 2", &snap, 0, &map).unwrap());
        assert!(!evaluate_condition("ctx:count_units('Hisser') >= 3", &snap, 0, &map).unwrap());
    }

    #[test]
    fn evaluate_condition_nil_is_falsy() {
        let snap = empty_snapshot_for_condition();
        let map = GameMap::new(32, 32);
        assert!(!evaluate_condition("nil", &snap, 0, &map).unwrap());
    }

    /// A source that began with a tab was once taken for bytecode.
    #[test]
    fn script_may_begin_with_a_tab() {
        assert_eq!(execute_script("\tctx:stop({1})", 0).unwrap().len(), 1);
    }

    /// These numbers once ran over in the game's arithmetic, which ends the
    /// program in a browser.
    #[test]
    fn numbers_off_every_map_are_harmless() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);
        let script = r#"
            for _, n in {0/0, 1/0, -1/0, 1e300, 2^31 - 1, -2^31, 40000, -1} do
                pcall(ctx.enemies_in_range, ctx, 5, 5, n)
                pcall(ctx.nearest_enemy, ctx, n, n)
                pcall(ctx.nearest_deposit, ctx, n, n)
                pcall(ctx.threat_level, ctx, n, n, n)
                pcall(ctx.position_at_range, ctx, n, n, n, n, n)
                pcall(ctx.safe_positions, ctx, 1, n)
                pcall(ctx.behaviors.defend_area, ctx, {1}, n, n, n)
            end
            return #ctx:enemies_in_range(5, 5, 1e300)
        "#;
        let (_, found) = run_script("t", script, &mut ctx, ToolTier::Advanced, INSTRUCTION_LIMIT).unwrap();
        assert_eq!(found, 2);
    }

    /// Lua's own library once kept the game waiting for minutes: nothing stops
    /// a script inside these.
    #[test]
    fn long_work_in_the_library_is_refused() {
        for script in [
            "table.move({1}, 1, 2^31 - 10, 5, {})",
            "string.find(string.rep('a', 4e6), string.rep('a', 2e6) .. 'b', 1, true)",
            "string.split(string.rep('a', 4e6), string.rep('a', 2e6) .. 'b')",
        ] {
            let error = execute_script(script, 0).unwrap_err().to_string();
            assert!(error.contains("script:1: t"), "{error}");
        }
        let found = "local t = {3, 1, 2} table.sort(t) table.move(t, 1, 3, 2) ctx:stop(t) ctx:stop({('a,b'):find(',')})";
        let orders = execute_script(found, 0).unwrap();
        assert_eq!(format!("{orders:?}").matches("EntityId(1), EntityId(1), EntityId(2), EntityId(3)").count(), 1);
        assert_eq!(format!("{orders:?}").matches("[EntityId(2), EntityId(2)]").count(), 1);
    }

    /// 40,000 moves of one unit once took the next tick two seconds.
    #[test]
    fn orders_have_an_end() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let give = |script: &str| {
            let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);
            run_script("t", script, &mut ctx, ToolTier::Advanced, 100_000).map(|(orders, _)| orders.len())
        };
        let moves = |n: u32| format!("for i = 1, {n} do ctx:move_units({{1}}, i % 40, 5) end");
        assert_eq!(give(&moves(5_000)), Ok(5_000));
        assert!(give(&moves(5_001)).unwrap_err().to_string().contains("too many orders"));
        assert!(give("ctx:stop(table.create(5001, 1))").is_err());
    }

    #[test]
    fn scripts_cannot_keep_without_end() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut events = Vec::new();
        for _ in 0..50 {
            let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT).with_events(&mut events);
            let _ = execute_script_with_context("while true do ctx:emit_event('a', ('x'):rep(1e5)) end", &mut ctx);
        }
        assert!(events.iter().map(|e| e.data.len()).sum::<usize>() <= 1 << 20);
    }

    /// A number that is used as text reads the same as in Lua.
    #[test]
    fn numbers_as_text_read_as_in_lua() {
        let snap = make_test_snapshot();
        let map = GameMap::new(64, 64);
        let mut ctx = ScriptContext::new(&snap, &map, 0, FactionId::CatGPT);
        let script = r#"
            local numbers = {0, -0, 7, -3.5, 0.1, 1/3, 2^53, 4294967281, 1e20, 1e21, 1.5e21, 1e22, 1e100, 1.25e-5, 1e-6,
                1.5e-6, 9.9e-7, 1e-7, 1e-10, 1.5e-123, 2^-1074, 1.7976931348623157e308, 1/0, -1/0}
            for _, n in numbers do
                ctx:blackboard_set(n, true)
                if ctx:blackboard_keys()[1] ~= tostring(n) then
                    error(ctx:blackboard_keys()[1] .. " is " .. tostring(n))
                end
                ctx:blackboard_set(tostring(n), nil)
            end
        "#;
        execute_script_with_context(script, &mut ctx).unwrap();
    }
}
