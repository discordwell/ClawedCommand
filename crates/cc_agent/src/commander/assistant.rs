//! The in-game assistant on Claude, through the same tool core an outside
//! commander uses: the Messages API with an API key, or `claude -p` pointed
//! at the game's own MCP endpoint.

use base64::Engine;
use serde_json::{Value, json};

use super::{Commander, Content, ToolOutput};

/// The model the assistant asks for unless `CLAWED_LLM_MODEL` names another.
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
const API_URL: &str = "https://api.anthropic.com/v1/messages";
const MAX_ROUNDS: usize = 16;

pub const SYSTEM_PROMPT: &str = "You are Le Chat, the in-game AI agent of the catGPT army in ClawedCommand, \
a real-time strategy game. The player talks to you in plain words. Act through your tools: observe first, \
then give orders with command, or install a Lua lieutenant with install_script when the player wants a \
standing behavior (read cc://lua-api first). Do not paste Lua into your reply. Reply in one to three short \
sentences saying what you did.";

/// How the assistant reaches Claude.
#[derive(Clone)]
pub enum AssistantLink {
    /// The Messages API with this key, calling tools in-process.
    Api { api_key: String, model: String },
    /// `claude -p` with the game's MCP server as its only tool source.
    Cli { mcp_config: String },
}

/// The game's commander plus how to reach Claude: everything the LLM runner
/// thread needs to run the assistant on Claude.
#[derive(Clone, bevy::prelude::Resource)]
pub struct ClaudeAssistant {
    pub commander: Commander,
    pub link: AssistantLink,
}

impl ClaudeAssistant {
    /// Run one player request to the end; returns the assistant's reply.
    pub async fn run(&self, prompt: &str) -> Result<String, String> {
        match &self.link {
            AssistantLink::Api { api_key, model } => {
                run_api(&self.commander, api_key, model, prompt).await
            }
            AssistantLink::Cli { mcp_config } => {
                let mcp_config = mcp_config.clone();
                let prompt = prompt.to_string();
                crate::claude_cli::invoke_claude_cli_with_mcp(&prompt, SYSTEM_PROMPT, &mcp_config)
                    .map_err(|e| e.to_string())
            }
        }
    }
}

/// A tool result as Messages API content blocks.
pub fn tool_result_content(out: &ToolOutput) -> Value {
    Value::Array(
        out.content
            .iter()
            .map(|c| match c {
                Content::Text(t) => json!({"type": "text", "text": t}),
                Content::Png(bytes) => json!({"type": "image", "source": {
                    "type": "base64",
                    "media_type": "image/png",
                    "data": base64::engine::general_purpose::STANDARD.encode(bytes),
                }}),
            })
            .collect(),
    )
}

/// The tool list as the Messages API takes it.
pub fn api_tools(commander: &Commander) -> Value {
    Value::Array(
        commander
            .tools()
            .into_iter()
            .map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.input_schema}))
            .collect(),
    )
}

/// One assistant turn's tool calls, run against the game; the user message
/// that answers them. `None` when the turn called no tools.
pub fn answer_tool_calls(commander: &Commander, content: &[Value]) -> Option<Value> {
    let results: Vec<Value> = content
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .map(|b| {
            let out = commander.call(b["name"].as_str().unwrap_or(""), &b["input"]);
            json!({
                "type": "tool_result",
                "tool_use_id": b["id"],
                "content": tool_result_content(&out),
                "is_error": out.is_error,
            })
        })
        .collect();
    (!results.is_empty()).then(|| json!({"role": "user", "content": results}))
}

async fn run_api(
    commander: &Commander,
    api_key: &str,
    model: &str,
    prompt: &str,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let tools = api_tools(commander);
    let mut messages = vec![json!({"role": "user", "content": prompt})];
    for _ in 0..MAX_ROUNDS {
        let body = json!({
            "model": model,
            "max_tokens": 16000,
            "system": SYSTEM_PROMPT,
            "tools": tools,
            "messages": messages,
            "output_config": {"effort": "medium"},
            "fallbacks": "default",
        });
        let resp: Value = client
            .post(API_URL)
            .header("x-api-key", api_key)
            .header("anthropic-version", "2026-10-21")
            .header("anthropic-beta", "server-side-fallback-2026-07-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Claude API: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Claude API reply: {e}"))?;
        if let Some(err) = resp.get("error") {
            return Err(format!("Claude API: {}", err["message"].as_str().unwrap_or("error")));
        }
        let content = resp["content"].as_array().cloned().unwrap_or_default();
        let stop = resp["stop_reason"].as_str().unwrap_or("");
        if stop == "refusal" {
            return Err("Claude declined that request".into());
        }
        // Keep the whole turn (thinking blocks included) so the history stays append-only.
        messages.push(json!({"role": "assistant", "content": content}));
        match answer_tool_calls(commander, &content) {
            Some(results) if stop == "tool_use" => messages.push(results),
            _ => {
                return Ok(content
                    .iter()
                    .filter(|b| b["type"] == "text")
                    .filter_map(|b| b["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n"));
            }
        }
    }
    Err(format!("stopped after {MAX_ROUNDS} rounds of tool calls"))
}
