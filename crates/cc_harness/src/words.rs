//! What Claude said in a battle, when it said it, and in a few words what its
//! calls did: for the side of the screen while the battle is shown again.

use serde_json::Value;

use cc_agent::commander::ready::READY;
use cc_core::commands::GameCommand;
use cc_sim::record::{By, Given, Line};

/// A line on the screen holds about so many letters, twice.
const LONGEST: usize = 180;

/// "claude-opus-5-6" is Claude Opus 5.6.
pub fn who(said: &[Value]) -> String {
    let model = said.iter().find_map(|m| m["model"].as_str()).unwrap_or("claude");
    let (mut name, mut version) = (Vec::new(), Vec::new());
    for part in model.split('-').filter(|p| p.len() < 8) {
        if part.chars().all(|c| c.is_ascii_digit()) {
            version.push(part.to_string());
        } else {
            name.push(part[..1].to_uppercase() + &part[1..]);
        }
    }
    if !version.is_empty() {
        name.push(version.join("."));
    }
    name.join(" ")
}

/// As many of its sentences as fit.
fn short(text: &str) -> String {
    // What comes before the first point of a list.
    let text = text.split("\n- ").next().unwrap_or(text);
    let plain: String = text.replace(['*', '#', '`'], "").split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.chars().count() <= LONGEST {
        return plain.trim_end_matches(':').into();
    }
    let cut: String = plain.chars().take(LONGEST).collect();
    match cut.rfind(['.', '!', '?']).filter(|at| *at > 30) {
        Some(end) => cut[..=end].into(),
        None => format!("{}...", cut.rsplit_once(' ').map_or(&*cut, |(words, _)| words).trim_end_matches([',', ':'])),
    }
}

/// "LaserPointer" is a Laser Pointer.
fn apart(name: &str) -> String {
    let mut out = String::new();
    for (i, letter) in name.chars().enumerate() {
        if i > 0 && letter.is_uppercase() {
            out.push(' ');
        }
        out.push(letter);
    }
    out
}

/// "3 Hissers", "1 Chonk".
fn some(many: u64, kind: &str) -> String {
    let ending = match kind {
        _ if many == 1 || kind.ends_with('s') => "",
        _ if kind.ends_with('x') => "es",
        _ => "s",
    };
    format!("{many} {kind}{ending}")
}

/// What a batch of orders does: "trains 3 Hissers, builds Laser Pointer, army attacks".
fn deed(orders: &[Value]) -> Option<String> {
    let mut trains: Vec<(String, u64)> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    let mut gather = 0;
    for order in orders {
        let text = |key: &str| order[key].as_str().map(apart);
        // Who goes, and the word for it: "5 attack", "army attacks".
        let go = |verb: &str| match &order["units"] {
            Value::Array(units) if units.len() > 1 => format!("{} {verb}", units.len()),
            Value::String(units) if matches!(units.as_str(), "army" | "workers" | "all") => {
                format!("{units} {verb}{}", if units == "army" { "s" } else { "" })
            }
            _ => format!("one {verb}s"),
        };
        let piece = match order["do"].as_str().unwrap_or("") {
            "train" => {
                let (Some(kind), many) = (text("unit"), order["count"].as_u64().unwrap_or(1)) else { continue };
                match trains.iter_mut().find(|(k, _)| *k == kind) {
                    Some((_, n)) => *n += many,
                    None => trains.push((kind, many)),
                }
                continue;
            }
            "build" => format!("builds {}", text("building")?),
            "research" => format!("researches {}", text("upgrade")?),
            "attack" | "attack_move" => go("attack"),
            // A scout that takes a step is no news.
            "move" if order["units"].as_array().is_some_and(|units| units.len() < 2) => continue,
            "move" => go("move"),
            "gather" => {
                gather += order["units"].as_array().map_or(1, Vec::len);
                continue;
            }
            "hold" => go("hold"),
            "ability" => "uses a trick".into(),
            _ => continue,
        };
        if !rest.contains(&piece) {
            rest.push(piece);
        }
    }
    if !trains.is_empty() {
        let all: Vec<String> = trains.iter().map(|(kind, n)| some(*n, kind)).collect();
        rest.insert(0, format!("trains {}", all.join(", ")));
    }
    if gather > 0 {
        rest.push(format!("{gather} gather{}", if gather == 1 { "s" } else { "" }));
    }
    rest.truncate(3);
    (!rest.is_empty()).then(|| rest.join(", "))
}

/// The tick at a time of the diary, in milliseconds.
fn tick_at(diary: &[Value], at: u64) -> u64 {
    let known = diary.iter().filter_map(|line| Some((line["at"].as_u64()?, line["tick"].as_u64()?)));
    known.take_while(|(then, _)| *then <= at).map(|(_, tick)| tick).max().unwrap_or(0)
}

/// Everything there is to read beside the battle, in the order in which it came.
pub fn lines(diary: &[Value], said: &[Value]) -> Vec<(u64, Line)> {
    let mut out: Vec<(u64, Line)> = Vec::new();
    let calls: Vec<&Value> = diary.iter().filter(|line| line["what"] == "call").collect();
    for call in &calls {
        let (tick, args) = (call["tick"].as_u64().unwrap_or(0), &call["args"]);
        let text = |key: &str| args[key].as_str().map(str::trim).filter(|t| !t.is_empty());
        if call["error"] == true {
            continue;
        }
        if let Some(plan) = text("plan") {
            out.push((tick, Line::Plans(short(plan))));
        }
        match call["tool"].as_str().unwrap_or("") {
            "command" => {
                let orders = args["orders"].as_array().map_or(&[][..], Vec::as_slice);
                out.extend(deed(orders).map(|deed| (tick, Line::Does(deed))));
            }
            "install_script" => {
                let Some(name) = text("name").or(text("ready")) else { continue };
                let ready = READY.iter().find(|(n, ..)| Some(*n) == text("ready")).map(|(.., lua)| *lua);
                let lua = text("lua").or(ready).unwrap_or("").to_string();
                out.push((tick, Line::Installs { name: name.into(), lua }));
            }
            "remove_script" => {
                let Some(name) = text("name") else { continue };
                out.push((tick, Line::Removes { name: name.into() }));
            }
            _ => {}
        }
    }

    // What it wrote stands just before the call that came after it.
    let end = diary.iter().filter_map(|line| line["tick"].as_u64()).max().unwrap_or(0);
    let mut open = calls.clone();
    let mut wrote: Vec<String> = Vec::new();
    let mut begun = false;
    for piece in said.iter().filter(|m| m["type"] == "assistant").filter_map(|m| m["message"]["content"].as_array()).flatten() {
        match piece["type"].as_str().unwrap_or("") {
            kind @ ("text" | "thinking") => {
                wrote.extend(piece[kind].as_str().map(short).filter(|t| !t.is_empty()));
            }
            "tool_use" => {
                // Calls it makes side by side may be answered in another order.
                let name = piece["name"].as_str().unwrap_or("");
                let is_it = |call: &&Value| call["args"] == piece["input"] && call["tool"].as_str().is_some_and(|t| name.ends_with(t));
                let Some(call) = open.iter().position(is_it).map(|at| open.remove(at)) else { continue };
                let made = call["at"].as_u64().unwrap_or(0).saturating_sub(call["took"].as_u64().unwrap_or(0));
                let tick = tick_at(diary, made);
                // Before the battle it only looks for its tools.
                out.extend(wrote.drain(..).filter(|_| begun).map(|text| (tick, Line::Says(text))));
                begun = true;
            }
            _ => {}
        }
    }
    out.extend(wrote.into_iter().map(|text| (end, Line::Says(text))));
    out.sort_by_key(|(tick, line)| (*tick, !matches!(line, Line::Says(_))));
    out
}

/// The line that has these words, or else its last plan. `None`: no line has them.
pub fn line_with(lines: &[(u64, Line)], words: Option<&str>) -> Option<String> {
    let mut all = lines.iter().rev().filter_map(|(_, line)| match line {
        Line::Plans(text) => Some((true, text)),
        Line::Says(text) => Some((false, text)),
        _ => None,
    });
    match words {
        Some(words) => all.find(|(_, text)| text.contains(words)).map(|(_, text)| text.clone()),
        None => Some(all.find(|(plan, _)| *plan).map(|(_, text)| text.clone()).unwrap_or_default()),
    }
}

/// The first hosts wrote that a lieutenant gave an order, and not which one. It
/// was whoever stood there and has such an order in its text.
pub fn name_lieutenants(orders: &mut [Given], lines: &[(u64, Line)]) {
    for Given(tick, by, order) in orders {
        if *by != By::Lieutenant("lieutenant".into()) {
            continue;
        }
        let call = match order {
            GameCommand::Move { .. } => "ctx:move_units",
            GameCommand::Attack { .. } => "ctx:attack_units",
            GameCommand::AttackMove { .. } => "ctx:attack_move",
            GameCommand::GatherResource { .. } => "ctx:gather",
            GameCommand::Build { .. } => "ctx:build",
            GameCommand::TrainUnit { .. } => "ctx:train",
            GameCommand::Research { .. } => "ctx:research",
            GameCommand::ActivateAbility { .. } => "ctx:ability",
            GameCommand::SetRallyPoint { .. } => "ctx:rally",
            GameCommand::HoldPosition { .. } => "ctx:hold",
            _ => "ctx:stop",
        };
        let mut there: Vec<(&str, &str)> = Vec::new();
        for (_, line) in lines.iter().take_while(|(then, _)| then <= tick) {
            match line {
                Line::Installs { name, lua } => {
                    there.retain(|(n, _)| n != name);
                    there.push((name, lua));
                }
                Line::Removes { name } => there.retain(|(n, _)| n != name),
                _ => {}
            }
        }
        if let Some((name, _)) = there.iter().rev().find(|(_, lua)| lua.contains(call)) {
            *by = By::Lieutenant(name.to_string());
        }
    }
}
