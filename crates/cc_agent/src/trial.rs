//! Runs scripts on recorded battles and writes down everything they did, so
//! that the machine in the browser can be held against the native one. The
//! recordings and the native side are `cc_harness --bin lua_trial`, the
//! browser's side is `tools/lua_trial.mjs`.

use std::collections::{BTreeMap, HashMap};

use cc_core::map::GameMap;
use cc_core::terrain::FactionId;
use serde::{Deserialize, Serialize};

use crate::lua_runtime;
use crate::script_context::{ComputeBudget, ScriptContext};
use crate::snapshot::GameStateSnapshot;
use crate::strait_bindings::StraitSnapshot;
use crate::tool_tier::ToolTier;

/// One side's view of a battle at a few moments.
#[derive(Serialize, Deserialize)]
pub struct Recording {
    pub name: String,
    pub player_id: u8,
    pub map: GameMap,
    pub moments: Vec<Moment>,
}

#[derive(Serialize, Deserialize)]
pub struct Moment {
    pub state: GameStateSnapshot,
    pub strait: Option<StraitSnapshot>,
}

/// What one run may use up.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Allowance {
    pub budget: u32,
    pub instructions: u32,
}

/// Everything one run of a script did.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Run {
    pub error: Option<String>,
    pub orders: Vec<String>,
    pub strait_orders: Vec<String>,
    pub returned: serde_json::Value,
    pub budget_left: u32,
    pub blackboard: BTreeMap<String, String>,
    pub events: Vec<String>,
    pub squads: BTreeMap<String, Vec<u64>>,
}

/// Run `source` at every moment of the recording. What scripts keep between
/// runs (blackboard, events, squads, enemy memory) is kept, as in a battle.
pub fn run(name: &str, source: &str, recording: &Recording, allowance: Allowance) -> Vec<Run> {
    let mut runs = Vec::new();
    play(name, source, recording, allowance, |run| runs.push(run()));
    runs
}

/// The same without writing it down. Returns how many runs it were.
pub fn run_quietly(name: &str, source: &str, recording: &Recording, allowance: Allowance) -> usize {
    let mut runs = 0;
    play(name, source, recording, allowance, |_| runs += 1);
    runs
}

fn play(
    name: &str,
    source: &str,
    recording: &Recording,
    allowance: Allowance,
    mut each: impl FnMut(&mut dyn FnMut() -> Run),
) {
    let mut blackboard = HashMap::new();
    let mut memory = HashMap::new();
    let mut events = Vec::new();
    let mut squads = HashMap::new();
    for moment in &recording.moments {
        let faction = FactionId::for_player(recording.player_id);
        let kept = std::mem::take(&mut blackboard);
        let mut ctx =
            ScriptContext::new_with_blackboard(&moment.state, &recording.map, recording.player_id, faction, kept)
                .with_enemy_memory(&mut memory)
                .with_events(&mut events)
                .with_squads(&mut squads);
        ctx.strait_snapshot = moment.strait.clone();
        ctx.budget = ComputeBudget::new(allowance.budget);
        ctx.update_enemy_memory();
        let result = lua_runtime::run_script(name, source, &mut ctx, ToolTier::Advanced, allowance.instructions);
        let (error, orders, returned) = match result {
            Ok((orders, returned)) => (None, orders, returned),
            Err(e) => (Some(e.to_string()), ctx.take_commands(), serde_json::Value::Null),
        };
        let strait_orders = std::mem::take(&mut ctx.strait_commands);
        let budget_left = ctx.remaining_budget();
        blackboard = ctx.take_blackboard();
        each(&mut || Run {
            error: error.clone(),
            orders: orders.iter().map(|o| format!("{o:?}")).collect(),
            strait_orders: strait_orders.iter().map(|o| format!("{o:?}")).collect(),
            returned: returned.clone(),
            budget_left,
            blackboard: blackboard.iter().map(|(k, v)| (k.clone(), format!("{v:?}"))).collect(),
            events: events.iter().map(|e| format!("{e:?}")).collect(),
            squads: squads.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        });
    }
}

/// Calls every function a script can reach with right and wrong arguments, and
/// returns what came back.
pub const EVERY_FUNCTION: &str = r#"
local own, foes = {}, {}
for i, u in ctx:my_units() do own[i] = u.id end
for i, u in ctx:enemy_units() do foes[i] = u.id end
local house = ctx:my_buildings()[1]
local me, foe, home = own[1] or 7, foes[1] or 8, house and house.id or 9
local way = {{x = 3, y = 4}, {x = 9.5, y = "12"}, {x = 1}, 5}
local sets = {
  {}, {me}, {tostring(me)}, {me, foe}, {own}, {own, foe}, {foes, own}, {own, 10, 12}, {own, 20.7, "13"}, {own, 12, 12, 6.5},
  {20, 20}, {20, 20, 9.5}, {20, 20, 30, 31}, {20, 20, 24, 24, 3}, {-3, 500, 4}, {"Hisser"}, {"Pawdler"}, {"Food"}, {"Idle"},
  {"alpha", own}, {"alpha", foes}, {"alpha", "beta"}, {"alpha"}, {"alpha", 1.5}, {"alpha", true}, {"alpha", nil}, {1e21, 2^53},
  {0.25, {}}, {20, 20, "Food"}, {20, 20, "Nonsense"}, {me, way}, {2, way}, {me, 5}, {me, "0x10"}, {me, 1, "self"},
  {me, 0, "position", 5, 6}, {me, 0, "position", 5}, {me, 0, "entity", nil, nil, foe}, {me, 0, "entity"}, {me, 0, "nowhere"},
  {me, 300, "self"}, {home, "Hisser"}, {home, "Nonsense"}, {home, 14, 15}, {me, "LitterBox", 14, 15}, {me, "Nonsense", 1, 2}, {3, own},
  {{drone_vision = 1, satellite = 2, zero_day = -1}}, {{drone_vision = "0.5"}}, {"brick", 5, 6}, {"brick"}, {true}, {false},
  {print}, {{1, 2, nil, 4}}, {{a = 1}}, {1, 2, 3, 4, 5, 6, 7, 8}, {"\255\254"}, {coroutine.create(print)}, {{{{{}}}}}, {2^40}, {-1}, {0.9},
}
local said = {}
local function try(where, table_of, name)
  local f = table_of[name]
  if type(f) ~= "function" then return end
  for i, set in sets do
    local back = table.pack(pcall(f, table_of, unpack(set, 1, 8)))
    for k = 2, back.n do
      if type(back[k]) == "table" and #back[k] > 3 then back[k] = {n = #back[k], first = back[k][1], last = back[k][#back[k]]} end
      if back[1] == false then back[k] = tostring(back[k]) end
    end
    said[where .. name .. "/" .. i] = back
  end
end
for _, group in {{"", ctx}, {"behaviors.", ctx.behaviors}, {"strait.", ctx.strait or {}}} do
  local names = {}
  for name in group[2] do table.insert(names, name) end
  table.sort(names)
  for _, name in names do try(group[1], group[2], name) end
end
return said
"#;

/// What somebody would try who wants the game to stand still or fall over.
pub const HOSTILE: &[(&str, &str)] = &[
    ("endless loop", "while true do end"),
    ("endless loop that catches", "while true do pcall(function() while true do end end) end"),
    ("endless coroutine", "coroutine.wrap(function() while true do end end)()"),
    ("coroutines without end", "local all = {} while true do all[#all + 1] = coroutine.create(function() end) end"),
    ("coroutine in coroutine", "local function f() return coroutine.wrap(f)() end f()"),
    ("huge string", "local s = string.rep('x', 2^30) return #s"),
    ("growing string", "local s = 'x' while true do s = s .. s end"),
    ("growing string that catches", "local s = 'x' while true do pcall(function() s = s .. s end) end"),
    ("huge table", "return #table.create(2^28, 1)"),
    ("growing table", "local t = {} while true do t[#t + 1] = {} end"),
    ("growing table without collecting", "collectgarbage('stop') while true do local t = {1, 2, 3, 4, 5, 6, 7, 8} end"),
    ("huge buffer", "return buffer.len(buffer.create(2^30))"),
    ("copies without end", "for i = 1, 1e6 do local s = string.rep('x', 1e7 + i) end"),
    ("deep recursion", "local function f(n) return 1 + f(n + 1) end return f(1)"),
    ("deep pcall", "local function f() return pcall(f) end return f()"),
    ("deep metamethod", "local t = setmetatable({}, {}) getmetatable(t).__index = function(t, k) return t[k .. 'x'] end return t.a"),
    ("recursion in an error handler", "local function f() xpcall(error, f) error('x') end f()"),
    ("sort that lies", "local t = {} for i = 1, 5000 do t[i] = i end table.sort(t, function() return true end)"),
    ("sort that never ends", "table.sort({3, 2, 1}, function() while true do end end)"),
    ("slow pattern", "return string.find(string.rep('a', 200), string.rep('a*', 60) .. 'b')"),
    ("slow pattern in text", "return string.gsub(string.rep('x', 1e6), '.-.-.-.-y', '')"),
    ("endless gsub", "return (string.gsub(string.rep('x', 1e6), '.', function() while true do end end))"),
    ("wide format", "return string.format('%99999d', 1)"),
    ("far move", "table.move({1}, 1, 2^31 - 10, 5, {})"),
    ("far move in place", "table.move({1}, -2^30, 2^30, 3)"),
    ("long search", "return string.find(string.rep('a', 4e6), string.rep('a', 2e6) .. 'b', 1, true)"),
    ("long split", "return #string.split(string.rep('a', 4e6), string.rep('a', 2e6) .. 'b')"),
    ("sort of long texts", "local a, b, t = string.rep('x', 2e6) .. 'a', string.rep('x', 2e6) .. 'b', {} for i = 1, 5e4 do t[i] = i % 2 == 0 and a or b end table.sort(t)"),
    ("empty text many times", "return string.rep('', 2^31 - 1)"),
    ("big concat", "local t = table.create(1e6, string.rep('x', 1e3)) return #table.concat(t)"),
    ("error that is a table", "error({code = 7})"),
    ("error that is nothing", "error(nil)"),
    ("error that cannot be read", "error(setmetatable({}, {__tostring = function() error('no') end}))"),
    ("error that never ends", "error(setmetatable({}, {__tostring = function() while true do end end}))"),
    ("error that is huge", "error(string.rep('x', 2e7))"),
    ("surroundings", "return {getfenv and type(getfenv(0)), type(os), type(debug), type(require), type(loadstring), type(io), type(package)}"),
    ("surroundings changed", "setfenv(0, {}) setfenv(1, {}) return ctx"),
    ("library changed", "string.rep = nil"),
    ("text changed", "getmetatable('').__index = nil"),
    ("ctx changed", "ctx.my_units = nil"),
    ("ctx group changed", "ctx.behaviors.kite_squad = function() return 99 end return ctx.behaviors:kite_squad({})"),
    ("bytecode", "\x06\x03\x00\x01\x01\x02\x00\x00\x01\x02\x16\x00\x01"),
    ("bytecode that ends early", "\x06"),
    ("begins with a tab", "\treturn 7"),
    ("returns itself", "local t = {} t.t = t return t"),
    ("returns too much", "local t = {} for i = 1, 40 do t = {t, t} end return t"),
    ("hands over too much", "local t = table.create(1e6, 1) for i = 1, 1e4 do ctx:stop(t) end"),
    ("keeps too much", "for i = 1, 1e5 do ctx:blackboard_set(i, string.rep('x', 1000)) end"),
    ("keeps too much without end", "while true do pcall(function() ctx:emit_event('a', string.rep('x', 1e5)) end) end"),
    ("odd numbers", "return {#ctx:enemies_in_range(0/0 > 0 and 1 or 1, 1, 0/0), #ctx:enemies_in_range(1, 1, 1/0), #ctx:allies_in_range(2^31 - 1, -2^31, -1/0), ctx:threat_level(1, 1, 2^31 - 1), ctx:terrain_at(2^31 - 1, 2^31 - 1)}"),
    ("far search", "local u = ctx:my_units()[1] for i = 1, 300 do ctx:enemies_in_range(1, 1, 1e9) if u then ctx:safe_positions(u.id, 1e9) end ctx:position_at_range(1, 1, 2, 2, 1e9) end"),
    ("long ways", "for i = 1, 1e4 do ctx:path_length(1, 1, 30 + i % 5, 30) end"),
    ("orders without end", "local u = ctx:my_units()[1] while true do ctx:move_units({u and u.id or 1}, 5, 5) end"),
    ("orders to nobody", "ctx:move_units({0, -0.5, 2^53, 1.5}, 2^31 - 1, -2^31) ctx:train(0, 'Hisser') ctx:build(2^53, 'LitterBox', -9, 1e6)"),
    ("not a ctx", "return ctx.my_units()"),
    ("another ctx", "return #ctx.my_units(setmetatable({}, {__index = error}))"),
];

/// The hostile scripts, and some whose source is the trouble.
pub fn hostile() -> Vec<(String, String)> {
    let nest = |open: &str, middle: &str, close: &str, times: usize| {
        [open.repeat(times), middle.into(), close.repeat(times)].concat()
    };
    let mut all: Vec<(String, String)> = HOSTILE.iter().map(|(n, s)| (n.to_string(), s.to_string())).collect();
    for (name, source) in [
        ("deep brackets", format!("return {}", nest("(", "1", ")", 100_000))),
        ("brackets as deep as they may be", format!("return {}", nest("(", "1", ")", 900))),
        ("deep tables", format!("return {}", nest("{", "", "}", 900))),
        ("deep functions", nest("return function() ", "", " end", 190)),
        ("deep blocks", nest("do ", "", " end", 900)),
        ("long sum", format!("return 1{}", " + 1".repeat(100_000))),
        ("long chain of text", format!("return 'x'{}", " .. 'x'".repeat(200))),
        ("long chain of elses", format!("local x = 5 if x == 0 then {} end", "elseif x == 1 then ".repeat(900))),
        ("no source at all", String::new()),
        ("long name", format!("local {} = 1", "x".repeat(1_000_000))),
        ("many locals", "local x = 1 ".repeat(300)),
    ] {
        all.push((name.into(), source));
    }
    all
}

/// What the page calls.
#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use wasm_bindgen::prelude::*;

    use super::*;

    thread_local! {
        static RECORDINGS: RefCell<Vec<Recording>> = const { RefCell::new(Vec::new()) };
    }

    /// The recordings, as `lua_trial record` wrote them.
    #[wasm_bindgen]
    pub fn trial_open(recordings: &str) -> usize {
        let recordings: Vec<Recording> = serde_json::from_str(recordings).unwrap();
        let count = recordings.len();
        RECORDINGS.set(recordings);
        count
    }

    #[wasm_bindgen]
    pub fn trial_load() {
        lua_runtime::load();
    }

    #[wasm_bindgen]
    pub fn trial_state() -> String {
        format!("{:?}", lua_runtime::state())
    }

    /// Run a script on one recording; every [`Run`] as JSON.
    #[wasm_bindgen]
    pub fn trial_run(recording: usize, name: &str, source: &str, budget: u32, instructions: u32) -> String {
        RECORDINGS.with_borrow(|r| {
            let runs = run(name, source, &r[recording], Allowance { budget, instructions });
            serde_json::to_string(&runs).unwrap()
        })
    }

    /// The [`hostile`] scripts, as JSON.
    #[wasm_bindgen]
    pub fn trial_hostile() -> String {
        serde_json::to_string(&hostile()).unwrap()
    }

    /// Run a script `times` times and write down nothing, for a clock outside.
    /// Returns how many runs that were.
    #[wasm_bindgen]
    pub fn trial_repeat(recording: usize, name: &str, source: &str, times: usize) -> usize {
        RECORDINGS.with_borrow(|r| {
            let allowance = Allowance { budget: 2_000, instructions: 100_000 };
            (0..times).map(|_| run_quietly(name, source, &r[recording], allowance)).sum()
        })
    }
}
