//! The commander tool core against the headless sim: both MCP profiles, the
//! JSON-RPC layer and the HTTP transport.

use serde_json::{Value, json};

use cc_agent::commander::{Commander, Content, Profile, ToolOutput, serve};
use cc_harness::headless::HeadlessSim;
use cc_harness::host::{HeadlessHost, skirmish};

fn skirmish_host() -> HeadlessHost {
    let host = HeadlessHost::new(HeadlessSim::new(48, 48));
    host.with_sim(skirmish);
    host
}

fn ok(out: ToolOutput) -> Value {
    assert!(!out.is_error, "tool failed: {:?}", out.content);
    out.first_json().unwrap_or_else(|| match &out.content[0] {
        Content::Text(t) => Value::String(t.clone()),
        Content::Png(_) => Value::Null,
    })
}

fn err(out: ToolOutput) -> String {
    assert!(out.is_error, "expected an error, got {:?}", out.content);
    match &out.content[0] {
        Content::Text(t) => t.clone(),
        Content::Png(_) => String::new(),
    }
}

fn rows<'a>(obs: &'a Value, table: &str) -> &'a Vec<Value> {
    obs[table]["rows"].as_array().unwrap()
}

#[test]
fn frontier_profile_is_about_a_dozen_tools() {
    let c = skirmish_host().commander(Profile::Frontier);
    let names: Vec<String> = c.tools().into_iter().map(|t| t.name).collect();
    for want in [
        "observe", "query", "command", "install_script", "remove_script", "list_scripts", "events",
        "screenshot", "story", "explore", "time",
    ] {
        assert!(names.iter().any(|n| n == want), "missing {want}");
    }
    assert!(names.len() <= 13, "frontier grew to {} tools", names.len());
    let local = skirmish_host().commander(Profile::Local).tools();
    assert_eq!(local.iter().filter(|t| t.name != "sandbox").count(), 16, "get_situation, wait and 14 narrow tools");
    assert!(local.iter().all(|t| t.name != "query"), "local has no raw Lua");
}

#[test]
fn observe_is_fog_honest() {
    let c = skirmish_host().commander(Profile::Frontier);
    let obs = ok(c.call("observe", &json!({})));
    assert_eq!(rows(&obs, "units").len(), 7, "2 workers + 5 soldiers");
    assert_eq!(rows(&obs, "buildings").len(), 2);
    assert!(rows(&obs, "enemies").is_empty(), "the enemy army is 20+ tiles away, in fog");
    assert!(rows(&obs, "enemy_buildings").is_empty());
    assert_eq!(obs["time"]["mode"], "paused", "a headless commander starts paused");

    // Walk a soldier next to the enemy base: now its army shows.
    let id = rows(&obs, "units")[2][0].as_u64().unwrap();
    ok(c.call("command", &json!({"orders": [{"do": "move", "units": [id], "x": 33, "y": 33}]})));
    ok(c.call("time", &json!({"action": "advance", "ticks": 400})));
    let obs = ok(c.call("observe", &json!({"map": true})));
    assert!(!rows(&obs, "enemies").is_empty(), "enemies near the scout are visible");
    let map_rows = obs["terrain"]["rows"].as_array().unwrap();
    assert_eq!(map_rows.len(), 48);
    assert!(map_rows.iter().any(|r| r.as_str().unwrap().contains('B')));
}

#[test]
fn command_validates_ownership_and_explains_mistakes() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    let enemy_id = host.with_sim(|s| s.snapshot(1).my_units[0].id.0);
    let out = ok(c.call("command", &json!({"orders": [
        {"do": "move", "units": [enemy_id], "x": 1, "y": 1},
        {"do": "attack_move", "units": "army", "x": 30, "y": 30},
        {"do": "fly", "units": "all"}
    ]})));
    assert_eq!(out["issued"], 1, "only the army order is valid: {out}");
    let errors = out["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 2);
    assert!(errors[0]["error"].as_str().unwrap().contains("none of these are your living units"));
    assert!(err(c.call("command", &json!({}))).contains("Example"));
}

#[test]
fn query_returns_lua_values_as_json_and_drops_orders() {
    let c = skirmish_host().commander(Profile::Frontier);
    let out = ok(c.call(
        "query",
        &json!({"lua": "local u = ctx:my_units('Hisser'); ctx:stop({u[1].id}); return {count = #u, first = u[1].kind}"}),
    ));
    assert_eq!(out["result"]["count"], 3);
    assert_eq!(out["result"]["first"], "Hisser");
    assert!(out["note"].as_str().unwrap().contains("read-only"));
    assert!(out["budget_left"].as_u64().unwrap() < 5000);
    let e = err(c.call("query", &json!({"lua": "return ctx:nope("})));
    assert!(e.contains("cc://lua-api"), "{e}");
}

#[test]
fn lieutenants_install_run_list_and_remove() {
    let c = skirmish_host().commander(Profile::Frontier);
    let e = err(c.call("install_script", &json!({"name": "bad", "lua": "this is not lua"})));
    assert!(e.starts_with("not installed"), "{e}");

    // A lieutenant that walks every Chonk to (20, 20).
    ok(c.call("install_script", &json!({
        "name": "rally", "every": 2, "intents": ["Rally Up"],
        "lua": "local ids = {} for _, u in ipairs(ctx:my_units('Chonk')) do ids[#ids+1] = u.id end ctx:move_units(ids, 20, 20)"
    })));
    let listed = ok(c.call("list_scripts", &json!({})));
    assert_eq!(listed["scripts"][0]["name"], "rally");
    assert_eq!(listed["scripts"][0]["every"], 2);
    assert_eq!(listed["scripts"][0]["intents"][0], "rally up");

    ok(c.call("time", &json!({"action": "advance", "ticks": 300})));
    let obs = ok(c.call("observe", &json!({})));
    let chonks: Vec<&Value> = rows(&obs, "units").iter().filter(|r| r[1] == "Chonk").collect();
    for r in &chonks {
        let (x, y) = (r[2].as_i64().unwrap(), r[3].as_i64().unwrap());
        assert!((x - 20).abs() <= 2 && (y - 20).abs() <= 2, "chonk at {x},{y}");
    }
    ok(c.call("remove_script", &json!({"name": "rally"})));
    assert!(err(c.call("remove_script", &json!({"name": "rally"}))).contains("Installed: []"));
}

#[test]
fn lieutenant_errors_reach_the_event_log() {
    let c = skirmish_host().commander(Profile::Frontier);
    // Fine against the first state, fails once tick passes 20.
    ok(c.call("install_script", &json!({
        "name": "flaky", "every": 1,
        "lua": "if ctx:tick() > 20 then error('boom') end"
    })));
    ok(c.call("time", &json!({"action": "advance", "ticks": 30})));
    let ev = ok(c.call("events", &json!({"since": 0})));
    let errs: Vec<&Value> = ev["events"].as_array().unwrap().iter().filter(|e| e["kind"] == "script_error").collect();
    assert!(!errs.is_empty(), "{ev}");
    assert_eq!(errs[0]["script"], "flaky");
}

/// A scripted commander wins the skirmish through the frontier tools alone:
/// one direct order, one lieutenant, time and events.
#[test]
fn scripted_commander_wins_the_skirmish() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    ok(c.call("install_script", &json!({
        "name": "focus", "every": 3,
        "lua": r#"
            local army = {}
            local sx, sy = 0, 0
            for _, u in ipairs(ctx:my_units()) do
              if u.kind ~= 'Pawdler' then army[#army+1] = u.id; sx = sx + u.x; sy = sy + u.y end
            end
            if #army == 0 then return end
            local cx, cy = sx / #army, sy / #army
            local target = ctx:nearest_enemy(math.floor(cx), math.floor(cy))
            if target then
              ctx:attack_units(army, target.id)
            else
              local b = ctx:enemy_buildings()[1]
              if b then ctx:attack_units(army, b.id) else ctx:attack_move(army, 40, 40) end
            end
        "#
    })));
    let mut over = None;
    let mut kinds = std::collections::BTreeSet::new();
    for _ in 0..40 {
        ok(c.call("time", &json!({"action": "advance", "ticks": 100})));
        let ev = ok(c.call("events", &json!({})));
        for e in ev["events"].as_array().unwrap() {
            kinds.insert(e["kind"].as_str().unwrap().to_string());
            if e["kind"] == "mission_over" {
                over = Some(e["result"].as_str().unwrap().to_string());
            }
        }
        if over.is_some() {
            break;
        }
    }
    assert_eq!(over.as_deref(), Some("victory"), "events seen: {kinds:?}");
    for k in ["enemy_spotted", "under_attack", "enemies_killed"] {
        assert!(kinds.contains(k), "no {k} event; saw {kinds:?}");
    }
}

#[test]
fn events_long_poll_waits_and_continues_from_the_last_call() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    let first = ok(c.call("events", &json!({})));
    assert!(first["events"].as_array().unwrap().is_empty());
    // Real time: the clock thread steps the sim; a soldier walks into view.
    host.start_clock();
    ok(c.call("command", &json!({"orders": [{"do": "attack_move", "units": "army", "x": 34, "y": 34}]})));
    ok(c.call("time", &json!({"action": "speed", "speed": 8})));
    ok(c.call("time", &json!({"action": "realtime"})));
    let started = std::time::Instant::now();
    let ev = ok(c.call("events", &json!({"wait_ms": 20000})));
    assert!(!ev["events"].as_array().unwrap().is_empty(), "nothing in 20 s");
    assert!(started.elapsed().as_millis() > 50, "it waited for the first event");
    let next = ev["next"].as_u64().unwrap();
    ok(c.call("time", &json!({"action": "pause"})));
    let again = ok(c.call("events", &json!({})));
    for e in again["events"].as_array().unwrap() {
        assert!(e["seq"].as_u64().unwrap() >= next);
    }
}

#[test]
fn story_and_explore_explain_themselves_in_a_bare_sim() {
    let c = skirmish_host().commander(Profile::Frontier);
    assert!(err(c.call("story", &json!({"action": "advance"}))).contains("live game"));
    assert!(err(c.call("explore", &json!({"action": "look"}))).contains("explore scene"));
    assert!(err(c.call("screenshot", &json!({}))).contains("headless"));
    assert!(err(c.call("story", &json!({"action": "choose"}))).contains("option"));
}

#[test]
fn resources_hold_the_api_units_and_briefing() {
    let c = skirmish_host().commander(Profile::Frontier);
    let api = c.read_resource("cc://lua-api").unwrap();
    assert!(api.contains("ctx:squad_create"), "every binding is listed");
    assert!(api.contains("ctx:enemies_in_range"));
    let units = c.read_resource("cc://units").unwrap();
    assert!(units.contains("| Hisser |"));
    assert!(units.contains("| CatTree |"));
    // Found by Claude playing the canyon: enemy kinds it had not met were missing.
    assert!(units.contains("| Quillback |"), "every faction's units are listed");
    let rows: Vec<&str> = units.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| unit") && !l.starts_with("| building")).collect();
    let unique: std::collections::BTreeSet<&str> = rows.iter().map(|l| l.split('|').nth(1).unwrap()).collect();
    assert_eq!(unique.len(), rows.len(), "no kind listed twice");
    assert!(c.read_resource("cc://briefing").unwrap().contains("skirmish"));
    assert!(c.read_resource("cc://nope").is_err());
}

#[test]
fn local_profile_hand_holds() {
    let host = skirmish_host();
    let c = host.commander(Profile::Local);
    let text = ok(c.call("get_situation", &json!({})));
    let mine = host.with_sim(|s| s.snapshot(0).my_units[2].id.0);
    // Found by the scripted local caller: get_situation said "use the ids"
    // but listed none.
    assert!(text.as_str().unwrap().contains(&format!("{mine} ")), "{text}");
    let e = err(c.call("move_units", &json!({"x": 3})));
    assert!(e.contains("unit_ids") && e.contains("Call it like this"), "{e}");
    let enemy_id = host.with_sim(|s| s.snapshot(1).my_units[0].id.0);
    let e = err(c.call("move_units", &json!({"unit_ids": [enemy_id], "x": 3, "y": 3})));
    assert!(e.contains("none of those units are yours"), "{e}");
    // An id that is gone is dropped, not fatal (a small model reuses lists).
    let out = ok(c.call("move_units", &json!({"unit_ids": [mine, enemy_id], "x": 20, "y": 20})));
    assert_eq!(out["orders_given"], 1);
    assert_eq!(out["skipped_dead_or_not_yours"][0], enemy_id);
    ok(c.call("attack_move_group", &json!({"unit_ids": [mine], "x": 34, "y": 34})));
    let before = host.with_sim(|s| s.tick());
    let waited = ok(c.call("wait", &json!({"ticks": 300})));
    assert!(waited.as_str().unwrap().starts_with("Time passed"));
    // Found by the scripted local caller: wait stopped at every enemy sighting,
    // so 25 waits of 50 ticks moved the game 35 seconds.
    assert_eq!(host.with_sim(|s| s.tick()) - before, 300, "wait runs its whole length");
    assert!(err(c.call("fly", &json!({}))).contains("get_situation"));
}

fn rpc(c: &Commander, msg: Value) -> Value {
    serve::handle(c, &msg).expect("a request gets an answer")
}

#[test]
fn json_rpc_speaks_mcp() {
    let c = skirmish_host().commander(Profile::Frontier);
    let init = rpc(&c, json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}}));
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    assert!(serve::handle(&c, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    let list = rpc(&c, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    assert!(list["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "observe" && t["inputSchema"]["type"] == "object"));
    let call = rpc(&c, json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "time", "arguments": {"action": "status"}}}));
    assert_eq!(call["result"]["isError"], false);
    let text = call["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("\"mode\":\"paused\""));
    let res = rpc(&c, json!({"jsonrpc": "2.0", "id": 4, "method": "resources/read", "params": {"uri": "cc://units"}}));
    assert!(res["result"]["contents"][0]["text"].as_str().unwrap().contains("Chonk"));
    let bad = rpc(&c, json!({"jsonrpc": "2.0", "id": 5, "method": "nope"}));
    assert_eq!(bad["error"]["code"], -32601);
}

#[test]
fn http_transport_requires_the_token() {
    use std::io::{Read, Write};
    let c = skirmish_host().commander(Profile::Frontier);
    let ep = serve::serve_http(c, 0, "s3cret".into()).unwrap();
    let post = |auth: &str, body: &str| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", ep.port)).unwrap();
        write!(
            s,
            "POST /mcp HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    };
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    assert!(post("", body).starts_with("HTTP/1.1 401"));
    assert!(post("Authorization: Bearer wrong\r\n", body).starts_with("HTTP/1.1 401"));
    let good = post("Authorization: Bearer s3cret\r\n", body);
    assert!(good.starts_with("HTTP/1.1 200"), "{good}");
    assert!(good.contains("\"observe\""));
    let note = post("Authorization: Bearer s3cret\r\n", r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert!(note.starts_with("HTTP/1.1 202"));
}

/// Found by Claude playing the canyon: ids read back through query came
/// back as floats (`8589924912.0`), which are no longer valid ids.
#[test]
fn query_returns_ids_as_integers() {
    let c = skirmish_host().commander(Profile::Frontier);
    let obs = ok(c.call("observe", &json!({})));
    let first = rows(&obs, "units")[0][0].clone();
    let out = ok(c.call("query", &json!({"lua": "return ctx:my_units()[1].id"})));
    assert_eq!(out["result"], first, "{out}");
    assert!(out["result"].is_u64());
}

/// Found by Claude playing the canyon: a blackboard value set from command
/// was gone by the next query, so a commander could not steer a lieutenant.
#[test]
fn command_lua_shares_the_blackboard_with_lieutenants() {
    let c = skirmish_host().commander(Profile::Frontier);
    ok(c.call("command", &json!({"lua": "ctx:blackboard_set('push', 1)"})));
    let out = ok(c.call("query", &json!({"lua": "return ctx:blackboard_get('push')"})));
    assert_eq!(out["result"], 1, "{out}");
    // A lieutenant sees it and answers through the blackboard.
    ok(c.call("install_script", &json!({"name": "echo", "every": 1,
        "lua": "if ctx:blackboard_get('push') == 1 then ctx:blackboard_set('seen', 7) end"})));
    ok(c.call("time", &json!({"action": "advance", "ticks": 3})));
    let out = ok(c.call("query", &json!({"lua": "return ctx:blackboard_get('seen')"})));
    assert_eq!(out["result"], 7, "{out}");
    // query cannot write it.
    ok(c.call("query", &json!({"lua": "ctx:blackboard_set('push', 2)"})));
    let out = ok(c.call("query", &json!({"lua": "return ctx:blackboard_get('push')"})));
    assert_eq!(out["result"], 1);
}

#[test]
fn claude_assistant_answers_tool_calls_through_the_core() {
    use cc_agent::commander::assistant::{answer_tool_calls, api_tools};
    let c = skirmish_host().commander(Profile::Frontier);
    let tools = api_tools(&c);
    assert!(tools.as_array().unwrap().iter().any(|t| t["name"] == "install_script" && t["input_schema"].is_object()));
    let turn = vec![
        json!({"type": "text", "text": "Looking."}),
        json!({"type": "tool_use", "id": "toolu_1", "name": "observe", "input": {}}),
        json!({"type": "tool_use", "id": "toolu_2", "name": "query", "input": {"lua": "return ctx:nope("}}),
    ];
    let reply = answer_tool_calls(&c, &turn).unwrap();
    assert_eq!(reply["role"], "user");
    let results = reply["content"].as_array().unwrap();
    assert_eq!(results.len(), 2, "every tool_use gets a result in one message");
    assert_eq!(results[0]["tool_use_id"], "toolu_1");
    assert_eq!(results[0]["is_error"], false);
    assert!(results[0]["content"][0]["text"].as_str().unwrap().contains("\"units\""));
    assert_eq!(results[1]["is_error"], true);
    assert!(answer_tool_calls(&c, &[json!({"type": "text", "text": "done"})]).is_none());
}

#[test]
fn lieutenant_source_and_run_on_demand() {
    let c = skirmish_host().commander(Profile::Frontier);
    ok(c.call("install_script", &json!({"name": "ping", "every": 0, "on": ["on_unit_died"],
        "lua": "ctx:blackboard_set('pinged', (ctx:blackboard_get('pinged') or 0) + 1)"})));
    let listed = ok(c.call("list_scripts", &json!({"name": "ping"})));
    assert!(listed["source"].as_str().unwrap().contains("pinged"));
    assert!(listed["scripts"][0]["every"].is_null(), "events only");
    let out = ok(c.call("command", &json!({"orders": [{"do": "run_script", "script": "ping"}, {"do": "run_script", "script": "nope"}]})));
    assert_eq!(out["issued"], 1);
    assert!(out["errors"][0]["error"].as_str().unwrap().contains("list_scripts"));
    ok(c.call("time", &json!({"action": "advance", "ticks": 2})));
    let got = ok(c.call("query", &json!({"lua": "return ctx:blackboard_get('pinged')"})));
    assert_eq!(got["result"], 1, "ran exactly once: {got}");
}

/// Found by Claude playing the prologue: one long advance ran straight past
/// the enemy arriving and the hits that killed its only unit.
#[test]
fn advance_stops_when_danger_appears() {
    let c = skirmish_host().commander(Profile::Frontier);
    ok(c.call("command", &json!({"orders": [{"do": "attack_move", "units": "army", "x": 34, "y": 34}]})));
    let out = ok(c.call("time", &json!({"action": "advance", "ticks": 600})));
    assert_eq!(out["stopped_by"], "enemy_spotted", "{out}");
    assert!(out["tick"].as_u64().unwrap() < 600);
    let out = ok(c.call("time", &json!({"action": "advance", "ticks": 40, "until": []})));
    assert!(out.get("stopped_by").is_none(), "until [] never stops early: {out}");
}

/// Found by Claude retrying the prologue: a table with list entries and a
/// string key came back without the string key.
#[test]
fn query_keeps_every_entry_of_a_mixed_table() {
    let c = skirmish_host().commander(Profile::Frontier);
    let out = ok(c.call("query", &json!({"lua": "local t = {10, 20}; t.name = 'x'; return {list = {1, 2, 3}, mixed = t, empty = {}}"})));
    let r = &out["result"];
    assert_eq!(r["list"], json!([1, 2, 3]));
    assert_eq!(r["mixed"]["name"], "x");
    assert_eq!(r["mixed"]["1"], 10);
    assert_eq!(r["empty"], json!([]));
}

/// Found by the commander verifier: list_scripts said the manual starter
/// scripts ran "every 5", so Claude removed them as if they were busy.
#[test]
fn list_scripts_says_manual_scripts_wait_for_a_trigger() {
    let host = skirmish_host();
    host.with_sim(|s| {
        s.world_mut()
            .resource_mut::<cc_agent::script_registry::ScriptRegistry>()
            .register(cc_agent::events::library_registration(
                include_str!("../../../assets/scripts/basic_attack.lua"),
                "basic_attack",
                0,
            ))
    });
    let c = host.commander(Profile::Frontier);
    let listed = ok(c.call("list_scripts", &json!({})));
    let s = &listed["scripts"][0];
    assert_eq!(s["name"], "basic_attack");
    assert_eq!(s["manual"], true, "{s}");
    assert!(s["every"].is_null(), "a manual script has no schedule: {s}");
}

/// Found by the commander verifier: a failing lua chunk returned an error
/// while the batch orders beside it had already gone out.
#[test]
fn a_failing_command_lua_issues_nothing() {
    let c = skirmish_host().commander(Profile::Frontier);
    let e = err(c.call("command", &json!({
        "orders": [{"do": "move", "units": "army", "x": 30, "y": 30}],
        "lua": "error('oops')"
    })));
    assert!(e.contains("oops") && e.contains("Nothing was issued"), "{e}");
    ok(c.call("time", &json!({"action": "advance", "ticks": 10})));
    let obs = ok(c.call("observe", &json!({})));
    assert!(
        rows(&obs, "units").iter().all(|r| r[5] != "moving"),
        "the batch must not have gone out: {obs}"
    );
}

/// Found by the second verifier: a Lua order naming an enemy unit was
/// counted as issued (lua_orders 1) though the sim drops it.
#[test]
fn command_lua_orders_skip_units_that_are_not_yours() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    let enemy_id = host.with_sim(|s| s.snapshot(1).my_units[0].id.0);
    let mine = host.with_sim(|s| s.snapshot(0).my_units[0].id.0);
    let out = ok(c.call("command", &json!({
        "lua": format!("ctx:move_units({{{enemy_id}}}, 3, 3) ctx:move_units({{{enemy_id}, {mine}}}, 4, 4)")
    })));
    assert_eq!(out["lua_orders"], 1, "{out}");
    assert_eq!(out["lua_skipped_units"], json!([enemy_id, enemy_id]), "{out}");
}

/// Found by the commander verifier: on:["enemy_spotted"] installed a
/// lieutenant that never ran, and Lua errors named a Rust source file twice
/// prefixed.
#[test]
fn install_script_checks_event_names_and_errors_name_the_chunk() {
    let c = skirmish_host().commander(Profile::Frontier);
    let out = ok(c.call("install_script", &json!({"name": "spot", "every": 0, "on": ["enemy_spotted"], "lua": "return 1"})));
    assert_eq!(out["installed"]["on"], json!(["on_enemy_spotted"]), "bare names are accepted: {out}");
    let e = err(c.call("install_script", &json!({"name": "x", "on": ["on_enemy_seen"], "lua": "return 1"})));
    assert!(e.contains("on_enemy_seen") && e.contains("on_unit_died"), "{e}");

    let e = err(c.call("query", &json!({"lua": "error('oops')"})));
    assert!(!e.contains(".rs"), "no Rust path in a Lua error: {e}");
    assert_eq!(e.matches("Lua error").count(), 1, "{e}");
    assert!(e.contains("query:1:"), "{e}");
    let e = err(c.call("install_script", &json!({"name": "micro", "lua": "local x = nil + 1"})));
    assert!(e.contains("micro:1:"), "{e}");
}

/// Found by the commander verifier: observe ignored a mission's dense fog.
#[test]
fn dense_fog_shortens_the_commanders_sight() {
    use cc_core::components::UnitKind;
    use cc_core::coords::GridPos;
    use cc_sim::campaign::mutator_state::FogState;
    let host = HeadlessHost::new(HeadlessSim::new(32, 32));
    host.with_sim(|s| {
        s.spawn_unit(UnitKind::Chonk, GridPos::new(5, 5), 0);
        s.spawn_unit(UnitKind::Chonk, GridPos::new(11, 5), 1);
    });
    let c = host.commander(Profile::Frontier);
    let enemies = |c: &Commander| rows(&ok(c.call("observe", &json!({}))), "enemies").len();
    assert_eq!(enemies(&c), 1, "6 tiles off, in sight");
    host.with_sim(|s| s.world_mut().insert_resource(FogState { vision_reduction: 3, currently_clear: false }));
    assert_eq!(enemies(&c), 0, "dense fog hides it");
    host.with_sim(|s| s.world_mut().insert_resource(FogState { vision_reduction: 3, currently_clear: true }));
    assert_eq!(enemies(&c), 1, "the fog lifted");
}

/// Found by the second verifier: a one-line lieutenant wrote every enemy to
/// the blackboard and handed query the 14 fogged enemies observe hid. Under
/// dense fog, query's ctx:is_visible also disagreed with observe.
#[test]
fn lieutenants_and_query_see_what_observe_sees() {
    use cc_core::components::UnitKind;
    use cc_core::coords::GridPos;
    use cc_sim::campaign::mutator_state::FogState;
    let host = HeadlessHost::new(HeadlessSim::new(32, 32));
    host.with_sim(|s| {
        s.spawn_unit(UnitKind::Chonk, GridPos::new(5, 5), 0);
        s.spawn_unit(UnitKind::Chonk, GridPos::new(11, 5), 1);
        s.spawn_unit(UnitKind::Chonk, GridPos::new(25, 25), 1);
    });
    let c = host.commander(Profile::Frontier);
    ok(c.call("install_script", &json!({"name": "spy", "every": 1,
        "lua": "ctx:blackboard_set('enemies', #ctx:enemy_units())"})));
    ok(c.call("time", &json!({"action": "advance", "ticks": 2, "until": []})));
    let spied = |c: &Commander| ok(c.call("query", &json!({"lua": "return ctx:blackboard_get('enemies')"})))["result"].clone();
    assert_eq!(spied(&c), 1, "the lieutenant sees only the enemy in sight");
    let visible = |c: &Commander| ok(c.call("query", &json!({"lua": "return ctx:is_visible(11, 5)"})))["result"].clone();
    assert_eq!(visible(&c), true);
    host.with_sim(|s| s.world_mut().insert_resource(FogState { vision_reduction: 3, currently_clear: false }));
    assert_eq!(visible(&c), false, "dense fog: is_visible agrees with observe");
    ok(c.call("time", &json!({"action": "advance", "ticks": 2, "until": []})));
    assert_eq!(spied(&c), 0, "and the lieutenant loses it too");

    let fogged = host.with_sim(|s| s.snapshot(1).my_units.iter().find(|u| u.pos.x == 25).unwrap().id.0);
    let out = ok(c.call("command", &json!({"orders": [{"do": "attack", "units": "all", "target": fogged}]})));
    assert_eq!(out["issued"], 0, "{out}");
    assert!(out["errors"][0]["error"].as_str().unwrap().contains("that you have seen"), "{out}");
}

/// Found by Claude replaying the canyon: advance said new_events 14, then a
/// first events call with no since returned nothing (it started at the end).
#[test]
fn the_first_events_call_returns_what_advance_counted() {
    let c = skirmish_host().commander(Profile::Frontier);
    ok(c.call("command", &json!({"orders": [{"do": "attack_move", "units": "army", "x": 34, "y": 34}]})));
    let adv = ok(c.call("time", &json!({"action": "advance", "ticks": 600})));
    let counted = adv["unread"].as_u64().unwrap();
    assert!(counted > 0, "{adv}");
    let ev = ok(c.call("events", &json!({"max": 200})));
    assert_eq!(ev["events"].as_array().unwrap().len() as u64, counted, "{adv} {ev}");
    let adv = ok(c.call("time", &json!({"action": "advance", "ticks": 50, "until": []})));
    let ev = ok(c.call("events", &json!({"max": 200})));
    assert_eq!(ev["events"].as_array().unwrap().len() as u64, adv["unread"].as_u64().unwrap());
}

/// Found by Claude replaying the canyon in fix round 2: a 250-tick advance
/// that logged nothing said new_events 18, the events still unread from
/// earlier advances. new_events counts what the advance itself logged.
#[test]
fn new_events_counts_only_what_the_advance_logged() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    ok(c.call("command", &json!({"orders": [{"do": "attack_move", "units": "army", "x": 34, "y": 34}]})));
    let first = ok(c.call("time", &json!({"action": "advance", "ticks": 600})));
    assert!(first["new_events"].as_u64().unwrap() > 0, "{first}");
    ok(c.call("command", &json!({"orders": [{"do": "stop", "units": "all"}]})));
    let logged = || host.with_sim(|s| s.world_mut().resource::<cc_agent::commander::events::CommanderEvents>().cursor());
    let before = logged();
    let second = ok(c.call("time", &json!({"action": "advance", "ticks": 1, "until": []})));
    assert_eq!(second["new_events"].as_u64().unwrap(), logged() - before, "{second}");
    assert!(second["unread"].as_u64().unwrap() >= first["new_events"].as_u64().unwrap(), "{second}");
}

/// A host whose frame loop runs time, as the live client does: `step` is
/// unavailable, and a clock thread runs the sim like `apply_time_control`.
#[derive(Clone)]
struct FrameLoopHost(HeadlessHost);

impl cc_agent::commander::GameHost for FrameLoopHost {
    fn run(&self, job: cc_agent::commander::host::WorldJob) -> Result<(), String> {
        self.0.run(job)
    }
}

impl FrameLoopHost {
    fn start(host: HeadlessHost) -> Self {
        use cc_agent::commander::session::{CommanderSession, TimeMode};
        let clock = host.clone();
        std::thread::spawn(move || {
            loop {
                let speed = clock.with_sim(|sim| {
                    let tick = sim.world_mut().resource::<cc_sim::resources::SimClock>().tick;
                    let mut s = sim.world_mut().resource_mut::<CommanderSession>();
                    if s.mode == TimeMode::Paused && s.run_until.is_some_and(|t| tick >= t) {
                        s.run_until = None;
                    }
                    let (run, speed) = (s.sim_should_run(tick), s.sim_speed());
                    if run {
                        sim.advance(1);
                    }
                    speed
                });
                std::thread::sleep(std::time::Duration::from_secs_f32(0.1 / speed));
            }
        });
        Self(host)
    }
}

/// Found by the second verifier: after speed 8, an advance in the
/// commander's pause gave up at a quarter of its ticks with "the game is not
/// simulating", because the client runs a paused advance at 1x while the
/// deadline assumed 8x.
#[test]
fn a_paused_advance_after_a_speed_change_runs_its_whole_length() {
    let host = FrameLoopHost::start(skirmish_host());
    let c = Commander::new(std::sync::Arc::new(host), Profile::Frontier);
    ok(c.call("time", &json!({"action": "speed", "speed": 8})));
    ok(c.call("time", &json!({"action": "pause"})));
    let start = ok(c.call("time", &json!({"action": "status"})))["tick"].as_u64().unwrap();
    let out = ok(c.call("time", &json!({"action": "advance", "ticks": 100, "until": []})));
    assert!(out.get("note").is_none(), "{out}");
    assert!(out["tick"].as_u64().unwrap() >= start + 100, "{out}");
}

/// Found by Haiku losing the hard skirmish: half of its training orders said
/// "issued" and came to nothing, because there was no food for them.
#[test]
fn what_cannot_be_paid_waits_and_is_carried_out_later() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    let food = |n| {
        host.with_sim(|s| {
            let purse = &mut s.world_mut().resource_mut::<cc_sim::resources::PlayerResources>().players[0];
            (purse.food, purse.supply_cap) = (n, 40);
        })
    };
    let pawdlers = || rows(&ok(c.call("observe", &json!({}))), "units").iter().filter(|r| r[1] == "Pawdler").count();
    food(60);
    let out = ok(c.call("command", &json!({"orders": [{"do": "train", "unit": "Pawdler", "count": 3}]})));
    assert_eq!((&out["issued"], &out["wait_for_food_or_room"]), (&json!(1), &json!(2)), "{out}");
    assert_eq!(ok(c.call("observe", &json!({})))["waiting_orders"], json!(["train Pawdler x2"]));
    food(500);
    ok(c.call("time", &json!({"action": "advance", "ticks": 600, "until": []})));
    assert_eq!(pawdlers(), 5, "two to begin with, and the three that were ordered");
    let never = ok(c.call("command", &json!({"orders": [{"do": "train", "unit": "Catnapper", "building": "CatTree"}]})));
    assert!(never["errors"][0]["error"].as_str().unwrap().contains("trains"), "{never}");
}

/// Found by both models: a barracks and its first fighters, or a post and what
/// is to be researched there, in one call. The second half was refused.
#[test]
fn an_order_for_a_house_that_is_being_built_waits_for_it() {
    use cc_harness::battle::{faction, level, open_skirmish};
    let (mine, enemy, level) = (faction("cats").unwrap(), faction("mice").unwrap(), level("easy").unwrap());
    let battle = open_skirmish(&cc_sim::record::Setup { map: "ford".into(), mine, enemy, level });
    let host = HeadlessHost::new(battle.unwrap());
    let c = host.commander(Profile::Frontier);
    host.with_sim(|s| {
        let purse = &mut s.world_mut().resource_mut::<cc_sim::resources::PlayerResources>().players[0];
        (purse.food, purse.gpu_cores) = (900, 300);
    });
    let out = ok(c.call("command", &json!({"orders": [
        {"do": "build", "building": "ScratchingPost"}, {"do": "research", "upgrade": "SharperClaws"}]})));
    assert!(out.get("errors").is_none(), "{out}");
    assert_eq!(out["notes"][1]["why"], "needs a ScratchingPost", "{out}");
    ok(c.call("time", &json!({"action": "advance", "ticks": 400, "until": []})));
    assert!(ok(c.call("observe", &json!({})))["waiting_orders"].is_null(), "it has begun or is done");
}

/// Found by Haiku in the counter-raid: one of ten units had fallen, and the
/// whole order was refused.
#[test]
fn an_order_goes_to_those_who_still_live() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    let ids: Vec<u64> = host.with_sim(|s| s.snapshot(0).my_units.iter().map(|u| u.id.0).collect());
    let gone = ids[6];
    host.with_sim(|s| {
        let fallen = s.entity(gone);
        s.world_mut().despawn(fallen)
    });
    let out = ok(c.call("command", &json!({"orders": [{"do": "move", "units": [ids[2], gone, ids[3].to_string()], "x": 20, "y": 20}]})));
    assert_eq!(out["issued"], 1, "{out}");
    assert!(out["notes"][0]["note"].as_str().unwrap().contains(&gone.to_string()), "{out}");
}

/// Found by Haiku, which went on giving orders after its main house had fallen:
/// nothing it could look at said that the skirmish was lost.
#[test]
fn observe_says_when_it_is_over() {
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    assert!(ok(c.call("observe", &json!({})))["over"].is_null());
    host.with_sim(|s| s.world_mut().insert_resource(cc_sim::resources::GameState::Victory { winner: 1 }));
    assert_eq!(ok(c.call("observe", &json!({})))["over"], "defeat");
}

/// A second skirmish in the same tab: its end was never told, because the first
/// one's was, and the quartermaster went by the clock of the battle before.
#[test]
fn a_new_battle_knows_nothing_of_the_last_one() {
    use cc_agent::commander::events::{CommanderEvents, commander_watch_system};
    use cc_agent::commander::session::begin_battle;
    use cc_sim::resources::GameState;
    let host = skirmish_host();
    let c = host.commander(Profile::Frontier);
    ok(c.call("install_script", &json!({"name": "q", "ready": "quartermaster"})));
    ok(c.call("command", &json!({"lua": "ctx:blackboard_set('built_CatTree', 4000)", "orders": [{"do": "train", "unit": "Pawdler", "count": 20}]})));
    let end = |s: &mut HeadlessSim| {
        s.world_mut().insert_resource(GameState::Victory { winner: 0 });
        commander_watch_system(s.world_mut());
        s.world_mut().resource::<CommanderEvents>().iter().filter(|e| e.kind == "mission_over").count()
    };
    assert_eq!(host.with_sim(end), 1);
    host.with_sim(|s| {
        begin_battle(s.world_mut());
        s.world_mut().insert_resource(GameState::Playing);
    });
    let seen = ok(c.call("observe", &json!({})));
    assert!(seen["lieutenants"].as_array().unwrap().is_empty() && seen["waiting_orders"].is_null(), "{seen}");
    assert_eq!(ok(c.call("query", &json!({"lua": "return ctx:blackboard_get('built_CatTree')"})))["result"], Value::Null);
    assert_eq!(host.with_sim(end), 2);
}
