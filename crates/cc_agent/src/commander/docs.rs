//! Reference documents served as MCP resources.

use std::collections::BTreeSet;
use std::fmt::Write;

use bevy::prelude::*;

use cc_core::building_stats::building_stats;
use cc_core::components::{BuildingKind, Faction, UnitKind};
use cc_core::unit_stats::base_stats;
use cc_sim::ai::fsm::faction_map;
use cc_sim::campaign::state::CampaignState;

use super::ResourceSpec;
use super::session::{CommanderSession, ensure_resources};
use crate::ctx_api::ctx_functions;
use crate::snapshot::visible_snapshot;

const LUA_PROMPT: &str = include_str!("../../../../training/data/system_prompt_v2.txt");
/// What the six armies can build and train, so that the table covers enemies a
/// player has not met yet.
fn all_kinds() -> (Vec<UnitKind>, Vec<BuildingKind>) {
    let armies = [
        Faction::CatGpt, Faction::TheClawed, Faction::SeekersOfTheDeep, Faction::TheMurder, Faction::Llama, Faction::Croak,
    ];
    let houses: Vec<BuildingKind> = armies
        .into_iter()
        .map(faction_map)
        .flat_map(|s| [s.hq, s.barracks, s.supply, s.resource_depot, s.tech, s.research, s.defense_tower, s.garrison])
        .collect();
    let trained = houses.iter().flat_map(|house| building_stats(*house).can_produce).copied().collect();
    (trained, houses)
}

pub fn resources() -> Vec<ResourceSpec> {
    vec![
        ResourceSpec {
            uri: "cc://lua-api",
            name: "Lua ctx API",
            description: "Every ctx query, order and behavior a Lua chunk or lieutenant can call, with the table fields they return.",
            mime_type: "text/markdown",
        },
        ResourceSpec {
            uri: "cc://units",
            name: "Unit and building stats",
            description: "HP, damage, range, speed, cost and train time of the units and buildings in this game.",
            mime_type: "text/markdown",
        },
        ResourceSpec {
            uri: "cc://briefing",
            name: "Mission briefing",
            description: "The current mission's name, briefing text and objectives.",
            mime_type: "text/markdown",
        },
    ]
}

pub fn read(w: &mut World, uri: &str) -> Result<String, String> {
    match uri {
        "cc://lua-api" => Ok(lua_api()),
        "cc://units" => {
            ensure_resources(w);
            let player = w.resource::<CommanderSession>().player_id;
            let snap = visible_snapshot(w, player);
            // Yours and what you have seen first, then every other kind.
            let mut units: Vec<String> = Vec::new();
            let mut buildings: Vec<String> = Vec::new();
            for u in snap.my_units.iter().chain(&snap.enemy_units) {
                units.push(u.kind.to_string());
            }
            for b in snap.my_buildings.iter().chain(&snap.enemy_buildings) {
                buildings.push(b.kind.to_string());
                for k in building_stats(b.kind).can_produce {
                    units.push(k.to_string());
                }
            }
            let (trained, houses) = all_kinds();
            units.extend(trained.iter().map(|k| k.to_string()));
            buildings.extend(houses.iter().map(|k| k.to_string()));
            let mut seen = BTreeSet::new();
            units.retain(|k| seen.insert(k.clone()));
            let mut seen = BTreeSet::new();
            buildings.retain(|k| seen.insert(k.clone()));
            Ok(unit_table(&units, &buildings))
        }
        "cc://briefing" => Ok(match w.get_resource::<CampaignState>() {
            Some(c) => match &c.current_mission {
                Some(m) => {
                    let mut s = format!("# {}\n\n{}\n\n## Objectives\n", m.name, m.briefing_text);
                    for o in &m.objectives {
                        let _ = writeln!(
                            s,
                            "- {} ({}){}",
                            o.description,
                            if o.primary { "required" } else { "optional" },
                            if c.objective_status.iter().any(|st| st.id == o.id && st.completed) {
                                " - done"
                            } else {
                                ""
                            }
                        );
                    }
                    s
                }
                None => "No mission is loaded: this is a skirmish. Destroy the enemy base.".into(),
            },
            None => "No mission is loaded: this is a skirmish. Destroy the enemy base.".into(),
        }),
        other => Err(format!(
            "no resource '{other}'. Resources: cc://lua-api, cc://units, cc://briefing"
        )),
    }
}

/// The ctx API reference: the reference section of the Lua system prompt,
/// with what a commander needs to know about lieutenants on top.
pub fn lua_api() -> String {
    let api = LUA_PROMPT
        .split_once("## ctx API Reference")
        .map(|(_, rest)| rest)
        .and_then(|rest| rest.split_once("## Output Format").map(|(api, _)| api))
        .unwrap_or(LUA_PROMPT);
    let findings = LUA_PROMPT
        .split_once("### PROVEN PATTERNS")
        .and_then(|(_, rest)| rest.split_once("### KEY RULES").map(|(p, _)| p))
        .unwrap_or("");
    let all: String = ctx_functions().iter().map(|f| format!("- `{}`\n", f.signature)).collect();
    format!(
        "# ctx API for query, command(lua) and lieutenants\n\n\
         A chunk sees `ctx`. Queries cost budget points (query: 5000 per call; a commander's lieutenant: 2000 per run). \
         Orders are free. `return` a value from a query chunk to get it back as JSON. \
         Lieutenants keep state between runs with `ctx:blackboard_get(key)` / `ctx:blackboard_set(key, value)`. \
         The blackboard and named squads (`ctx:squad_create`) are shared: your lieutenants, `command` lua and `query` \
         all see the same ones, and `command` lua can write them, so a flag set from command steers a lieutenant. \
         Enemy memory (`ctx:last_seen_enemies`) fills only inside lieutenants. \
         `ctx:units_by_state` takes Idle, Moving, Attacking or Gathering; observe's attack_moving and fighting are both Attacking. \
         The sim runs 10 ticks per second; a lieutenant with every=5 runs twice a second. \
         The last order a unit gets wins: a lieutenant that re-orders every unit every run overrides your direct commands.\n\n\
         ## Every ctx function\n{all}\n\
         ## Reference\n{api}\n\
         ## Arena findings (from self-play of an older, weaker author; test them, do not trust them)\n{findings}"
    )
}

fn unit_table(units: &[String], buildings: &[String]) -> String {
    let mut s = String::from(
        "# Units\n\nRange and speed in tiles (speed per tick); attack interval in ticks (10 per second).\n\n\
         | unit | hp | damage | range | attack every | speed | food | gpu | supply | train ticks |\n|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for name in units {
        let Ok(kind) = name.parse::<UnitKind>() else { continue };
        let st = base_stats(kind);
        let _ = writeln!(
            s,
            "| {name} | {} | {} | {} | {} | {:.2} | {} | {} | {} | {} |",
            st.health.to_num::<f64>(),
            st.damage.to_num::<f64>(),
            st.range.to_num::<f64>(),
            st.attack_speed,
            st.speed.to_num::<f64>(),
            st.food_cost,
            st.gpu_cost,
            st.supply_cost,
            st.train_time
        );
    }
    s.push_str("\n# Buildings\n\n| building | hp | food | gpu | build ticks | supply | trains |\n|---|---|---|---|---|---|---|\n");
    for name in buildings {
        let Ok(kind) = name.parse::<BuildingKind>() else { continue };
        let st = building_stats(kind);
        let _ = writeln!(
            s,
            "| {name} | {} | {} | {} | {} | {} | {} |",
            st.health.to_num::<f64>(),
            st.food_cost,
            st.gpu_cost,
            st.build_time,
            st.supply_provided,
            st.can_produce
                .iter()
                .map(|k| k.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    s
}
