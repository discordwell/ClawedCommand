//! The commander tool core: one set of game tools over any game `World`,
//! served as MCP to an outside model.
//!
//! The chain it serves: the player (voice, keys or chat) -> a model as
//! commander (strategy, every few seconds, through these tools) -> Lua scripts
//! as lieutenants (tactics, every tick, inside the game) -> the simulation.
//!
//! - [`Seat`] is who commands: its tools, as plain functions over `&mut World`
//!   that never block ([`call::Call`]). The page has one and looks at its calls
//!   between two pictures.
//! - [`frontier`] is the tight profile for strong models; [`local`] is the
//!   narrow, hand-holding profile for small local models.
//! - [`mcp`] answers MCP messages. Natively [`serve`] brings them, over stdio or
//!   Streamable HTTP, and [`host::GameHost`] is the way to the game's thread.

#[cfg(not(target_arch = "wasm32"))]
pub mod assistant;
pub mod call;
pub mod docs;
pub mod events;
pub mod frontier;
#[cfg(not(target_arch = "wasm32"))]
pub mod host;
pub mod local;
pub mod look;
pub mod mcp;
pub mod orders;
pub mod ready;
#[cfg(not(target_arch = "wasm32"))]
pub mod serve;
pub mod session;
pub mod strait;

use bevy::prelude::World;
use serde_json::Value;

use call::Call;
#[cfg(not(target_arch = "wasm32"))]
pub use host::{Commander, GameHost};

/// Strip every unit that is not one of the snapshot's own living units from
/// `cmds`, drop orders left with no unit, and return the ids stripped. The sim
/// drops such orders silently, so a caller reports them instead.
pub(crate) fn keep_own_units(
    snap: &crate::snapshot::GameStateSnapshot,
    cmds: &mut Vec<cc_core::commands::GameCommand>,
) -> Vec<u64> {
    use cc_core::commands::GameCommand;
    let mine = |id: &cc_core::commands::EntityId| snap.my_units.iter().any(|u| u.id == *id && !u.is_dead);
    let mut skipped = Vec::new();
    cmds.retain_mut(|cmd| match cmd {
        GameCommand::ActivateAbility { unit_id, .. } | GameCommand::Build { builder: unit_id, .. }
            if !mine(unit_id) =>
        {
            skipped.push(unit_id.0);
            false
        }
        _ => match cmd.unit_ids_mut() {
            Some(ids) => {
                skipped.extend(ids.iter().filter(|id| !mine(id)).map(|id| id.0));
                ids.retain(|id| mine(id));
                !ids.is_empty()
            }
            None => true,
        },
    });
    skipped
}

/// Which tool set a session gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// About a dozen broad tools for a strong model (Claude).
    Frontier,
    /// Narrow typed tools with worked examples, for small local models.
    Local,
}

impl std::str::FromStr for Profile {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "frontier" => Ok(Self::Frontier),
            "local" => Ok(Self::Local),
            other => Err(format!(
                "unknown MCP profile '{other}': use 'frontier' or 'local'"
            )),
        }
    }
}

impl Profile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Frontier => "frontier",
            Self::Local => "local",
        }
    }
}

/// A tool as MCP lists it.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

impl ToolSpec {
    pub fn new(name: &str, description: &str, input_schema: Value) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            input_schema,
        }
    }
}

/// One block of a tool result.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(String),
    Png(Vec<u8>),
}

/// What a tool call returns.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub content: Vec<Content>,
    pub is_error: bool,
}

impl ToolOutput {
    /// A JSON result, compact.
    pub fn json(value: Value) -> Self {
        Self {
            content: vec![Content::Text(value.to_string())],
            is_error: false,
        }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self {
            content: vec![Content::Text(text.into())],
            is_error: false,
        }
    }

    /// A failed call. Say what to do instead, not only what went wrong.
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            content: vec![Content::Text(message.into())],
            is_error: true,
        }
    }

    pub fn png(bytes: Vec<u8>) -> Self {
        Self {
            content: vec![Content::Png(bytes)],
            is_error: false,
        }
    }

    /// The first text block parsed as JSON (tests and the in-game assistant).
    pub fn first_json(&self) -> Option<Value> {
        self.content.iter().find_map(|c| match c {
            Content::Text(t) => serde_json::from_str(t).ok(),
            Content::Png(_) => None,
        })
    }
}

/// A readable reference document (MCP resource).
#[derive(Debug, Clone)]
pub struct ResourceSpec {
    pub uri: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub mime_type: &'static str,
}

/// Who commands: which tools it has, and how far it has read the log.
#[derive(Clone)]
pub struct Seat {
    pub profile: Profile,
    /// Lieutenants this commander installs follow the player's campaign
    /// tool tier (the in-game assistant) instead of running at Advanced
    /// (an outside commander).
    pub campaign_tiers: bool,
    cursor: frontier::EventCursor,
}

impl Seat {
    pub fn new(profile: Profile) -> Self {
        Self { profile, campaign_tiers: false, cursor: Default::default() }
    }

    pub fn tools(&self) -> Vec<ToolSpec> {
        match self.profile {
            Profile::Frontier => frontier::tools(),
            Profile::Local => local::tools(),
        }
    }

    /// Begin a tool call. `now` in real seconds, from whatever clock.
    pub fn call(&self, world: &mut World, now: f64, name: &str, args: &Value) -> Call {
        match self.profile {
            Profile::Frontier => frontier::call(world, now, &self.cursor, self.campaign_tiers, name, args),
            Profile::Local => local::call(world, now, &self.cursor, name, args),
        }
    }

    /// What the server tells a client about itself. Claude Code cuts it at
    /// 4,096 characters.
    pub fn instructions(&self) -> &'static str {
        match self.profile {
            Profile::Frontier => frontier::INSTRUCTIONS,
            Profile::Local => local::INSTRUCTIONS,
        }
    }
}

/// What is wrong with a text, for whoever wrote it: the line, and the reason
/// without where it came from. "line 3: attempt to index nil with 'x'".
pub fn what_is_wrong(error: &str) -> String {
    let first = error.lines().next().unwrap_or_default();
    // What only Claude can look up.
    let first = first.split(". The ctx API is in resource").next().unwrap_or(first);
    let after = |text: &str, mark: &str| text.rfind(mark).map(|at| text[at + mark.len()..].to_string());
    let bare = after(first, "error: ").unwrap_or_else(|| first.to_string());
    // `[string "captain"]:3: ...` or `captain:3: ...`
    let parts: Vec<&str> = bare.splitn(3, ':').collect();
    match parts[..] {
        [_, line, why] if line.trim().parse::<u32>().is_ok() => format!("line {}: {}", line.trim(), why.trim()),
        _ => bare.trim().to_string(),
    }
}

/// Read a required field, or explain the call that would work.
pub(crate) fn require<'a>(args: &'a Value, key: &str, example: &str) -> Result<&'a Value, String> {
    args.get(key)
        .filter(|v| !v.is_null())
        .ok_or_else(|| format!("missing '{key}'. Example: {example}"))
}
