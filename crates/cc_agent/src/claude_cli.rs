//! Claude Code CLI backend — invokes `claude -p` as a subprocess.
//!
//! This runs on the LLM runner's background thread (blocking is fine).

use std::process::Command;
use std::time::Duration;

/// Errors from invoking the Claude Code CLI.
#[derive(Debug, thiserror::Error)]
pub enum ClaudeCliError {
    #[error("Claude Code CLI not found. Install with: npm install -g @anthropic-ai/claude-code")]
    NotInstalled,
    #[error("Claude CLI failed to start: {0}")]
    SpawnFailed(std::io::Error),
    #[error("Claude CLI timed out after {0}s")]
    Timeout(u64),
    #[error("Claude CLI exited with status {status}: {stderr}")]
    NonZeroExit { status: i32, stderr: String },
    #[error("Claude CLI produced no output")]
    EmptyOutput,
}

const TIMEOUT_SECS: u64 = 120;

/// Check whether the `claude` binary is available on PATH.
pub fn is_claude_installed() -> bool {
    Command::new("which")
        .arg("claude")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Invoke `claude -p` with the given prompt and system prompt.
/// Blocks until the subprocess completes (run on background thread).
pub fn invoke_claude_cli(prompt: &str, system_prompt: &str) -> Result<String, ClaudeCliError> {
    run_claude(claude_args(prompt, system_prompt, None))
}

/// Invoke `claude -p` with one MCP server (JSON in `--mcp-config` form) as
/// its only tools: the in-game assistant driving the game's own tool core.
pub fn invoke_claude_cli_with_mcp(
    prompt: &str,
    system_prompt: &str,
    mcp_config: &str,
) -> Result<String, ClaudeCliError> {
    run_claude(claude_args(prompt, system_prompt, Some(mcp_config)))
}

/// The arguments for one `claude -p` run.
pub fn claude_args(prompt: &str, system_prompt: &str, mcp_config: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-p".into(),
        prompt.into(),
        "--system-prompt".into(),
        system_prompt.into(),
        "--output-format".into(),
        "text".into(),
    ];
    if let Some(config) = mcp_config {
        args.extend([
            "--mcp-config".into(),
            config.into(),
            "--strict-mcp-config".into(),
            "--allowedTools".into(),
            "mcp__clawed-command".into(),
        ]);
    }
    args
}

fn run_claude(args: Vec<String>) -> Result<String, ClaudeCliError> {
    if !is_claude_installed() {
        return Err(ClaudeCliError::NotInstalled);
    }
    let mut cmd = Command::new("claude");
    cmd.args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        // A game started from a Claude Code session must not look like a
        // nested session to the child (CLAUDECODE is the marker it checks);
        // the account variables stay so the child can sign in.
        .env_remove("CLAUDECODE");

    let mut child = cmd.spawn().map_err(ClaudeCliError::SpawnFailed)?;

    // Poll child with timeout using try_wait loop
    let start = std::time::Instant::now();
    let timeout = Duration::from_secs(TIMEOUT_SECS);

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // Child exited — collect output
                let mut stdout_buf = Vec::new();
                let mut stderr_buf = Vec::new();
                if let Some(mut out) = child.stdout.take() {
                    use std::io::Read;
                    let _ = out.read_to_end(&mut stdout_buf);
                }
                if let Some(mut err) = child.stderr.take() {
                    use std::io::Read;
                    let _ = err.read_to_end(&mut stderr_buf);
                }

                if !status.success() {
                    let stderr = String::from_utf8_lossy(&stderr_buf).to_string();
                    return Err(ClaudeCliError::NonZeroExit {
                        status: status.code().unwrap_or(-1),
                        stderr,
                    });
                }

                let stdout = String::from_utf8_lossy(&stdout_buf).trim().to_string();
                if stdout.is_empty() {
                    return Err(ClaudeCliError::EmptyOutput);
                }

                return Ok(stdout);
            }
            Ok(None) => {
                // Still running — check timeout
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait(); // Reap zombie
                    return Err(ClaudeCliError::Timeout(TIMEOUT_SECS));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                return Err(ClaudeCliError::SpawnFailed(e));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_runs_get_only_the_game_tools() {
        let args = claude_args("attack", "sys", Some("{\"mcpServers\":{}}"));
        let at = |flag: &str| args.iter().position(|a| a == flag).unwrap();
        assert_eq!(args[at("-p") + 1], "attack");
        assert_eq!(args[at("--mcp-config") + 1], "{\"mcpServers\":{}}");
        assert!(args.contains(&"--strict-mcp-config".to_string()));
        assert_eq!(args[at("--allowedTools") + 1], "mcp__clawed-command");
        assert!(!claude_args("x", "y", None).contains(&"--mcp-config".to_string()));
    }
}
