//! MCP messages and their answers, for both ages of the protocol: with
//! `initialize` (until 2025-11-25) and without (2026-07-28, where each message
//! says for itself what it speaks). Nothing here knows how they come.

use base64::Engine;
use bevy::prelude::World;
use serde_json::{Value, json};

use super::call::{Call, Waiting};
use super::{Content, Seat, ToolOutput, ToolSpec, docs};

/// What a client may ask for with `initialize`, the one we offer first.
const WITH_HANDSHAKE: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const WITHOUT: &str = "2026-07-28";
const SPEAKS: &str = "io.modelcontextprotocol/protocolVersion";
/// How long a client may keep the lists, in milliseconds. They are the same as
/// long as the program is.
const KEEP_MS: u64 = 300_000;

/// What a message has come to.
pub enum Reply {
    /// A notification: there is nothing to say.
    Nothing,
    Now(Value),
    /// Ask again after every picture, until it has one.
    Later(Box<dyn FnMut(&mut World, f64) -> Option<Value> + Send>),
}

pub fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn about_us() -> Value {
    json!({"name": "clawed-command", "title": "ClawedCommand", "version": env!("CARGO_PKG_VERSION")})
}

/// A message's id and which age it is of.
struct Asked {
    id: Value,
    modern: bool,
}

impl Asked {
    fn of(msg: &Value) -> Self {
        Self { id: msg["id"].clone(), modern: msg["params"]["_meta"][SPEAKS].is_string() }
    }

    fn ok(&self, mut result: Value) -> Value {
        if self.modern {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({"io.modelcontextprotocol/serverInfo": about_us()});
        }
        json!({"jsonrpc": "2.0", "id": self.id, "result": result})
    }

    /// A list or a document that the client may keep for a while.
    fn lasting(&self, mut result: Value, keep_ms: u64) -> Value {
        if self.modern {
            result["ttlMs"] = json!(keep_ms);
            result["cacheScope"] = json!("private");
        }
        self.ok(result)
    }

    fn tool_result(&self, out: ToolOutput) -> Value {
        let content: Vec<Value> = out
            .content
            .into_iter()
            .map(|c| match c {
                Content::Text(text) => json!({"type": "text", "text": text}),
                Content::Png(bytes) => json!({
                    "type": "image",
                    "mimeType": "image/png",
                    "data": base64::engine::general_purpose::STANDARD.encode(bytes),
                }),
            })
            .collect();
        self.ok(json!({"content": content, "isError": out.is_error}))
    }
}

/// The answer to a `tools/call` that was carried out elsewhere.
pub fn tool_result(msg: &Value, out: ToolOutput) -> Value {
    Asked::of(msg).tool_result(out)
}

/// A tool as MCP lists it. `alwaysLoad`: Claude Code otherwise hides tools
/// behind a search, and a battle does not wait for that.
fn listed(tool: ToolSpec) -> Value {
    let reads = ["observe", "query", "events", "list_scripts", "screenshot", "get_situation", "get_units", "get_visible_enemies"]
        .contains(&tool.name.as_str());
    json!({
        "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema,
        "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false},
        "_meta": {"anthropic/alwaysLoad": true},
    })
}

/// Answer one message. `tools` is what the seat has, and what its host adds.
pub fn answer(seat: &Seat, tools: Vec<ToolSpec>, world: &mut World, now: f64, msg: &Value) -> Reply {
    // No id: a notification, or an answer. Nothing to say.
    let Some(id) = msg.get("id").cloned() else { return Reply::Nothing };
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    let asked = Asked::of(msg);
    if let Some(version) = params["_meta"][SPEAKS].as_str().filter(|v| *v != WITHOUT) {
        let mut wrong = rpc_error(id, -32022, "Unsupported protocol version");
        wrong["error"]["data"] = json!({"supported": [WITHOUT], "requested": version});
        return Reply::Now(wrong);
    }
    let can = json!({"tools": {"listChanged": false}, "resources": {"listChanged": false}});
    Reply::Now(match method {
        "initialize" => {
            let wanted = params["protocolVersion"].as_str().unwrap_or("");
            let version = WITH_HANDSHAKE.iter().find(|v| **v == wanted).unwrap_or(&WITH_HANDSHAKE[0]);
            asked.ok(json!({
                "protocolVersion": version, "capabilities": can, "serverInfo": about_us(),
                "instructions": seat.instructions(),
            }))
        }
        "server/discover" => asked.lasting(
            json!({"supportedVersions": [WITHOUT], "capabilities": can, "instructions": seat.instructions()}),
            KEEP_MS,
        ),
        "ping" => asked.ok(json!({})),
        "tools/list" => {
            asked.lasting(json!({"tools": tools.into_iter().map(listed).collect::<Vec<_>>()}), KEEP_MS)
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Reply::Now(rpc_error(id, -32602, "tools/call needs params.name"));
            };
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match seat.call(world, now, name, &args) {
                Call::Done(out) => asked.tool_result(out),
                Call::Waits(look) => return later(asked, look),
            }
        }
        "resources/list" => asked.lasting(
            json!({"resources": docs::resources().into_iter().map(|r| json!({
                "uri": r.uri, "name": r.name, "description": r.description, "mimeType": r.mime_type,
            })).collect::<Vec<_>>()}),
            KEEP_MS,
        ),
        "resources/read" => {
            let uri = params["uri"].as_str().unwrap_or("");
            match docs::read(world, uri) {
                Ok(text) => asked.lasting(
                    json!({"contents": [{"uri": uri, "mimeType": "text/markdown", "text": text}]}),
                    0,
                ),
                Err(e) => rpc_error(id, -32002, &e),
            }
        }
        "prompts/list" => asked.lasting(json!({"prompts": []}), KEEP_MS),
        "resources/templates/list" => asked.lasting(json!({"resourceTemplates": []}), KEEP_MS),
        other => rpc_error(id, -32601, &format!("method not found: {other}")),
    })
}

fn later(asked: Asked, mut look: Waiting) -> Reply {
    Reply::Later(Box::new(move |world, now| Some(asked.tool_result(look(world, now)?))))
}
