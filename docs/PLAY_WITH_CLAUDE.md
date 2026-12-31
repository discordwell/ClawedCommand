# Play with Claude

You can play ClawedCommand with the mouse, with your voice, or from your own
Claude. Claude is the commander: every few seconds it looks at the battle and
decides. Lua scripts are its lieutenants: they run inside the game every few
ticks and carry out its standing orders. You can still click, type and shout
while it plays.

```
you (voice, keys, chat) -> Claude, commander (MCP) -> Lua lieutenants (in game) -> the simulation
```

## 1. Start the game with MCP on

```bash
cargo run -p cc_client -- --demo canyon --mcp --mcp-port 7777
```

`--mcp` works with any start: `--mission prologue`, `--demo dream office`, or
no mode for the title screen. The game prints one line like this:

```
MCP (frontier profile): http://127.0.0.1:7777/mcp  token 3f9c...
```

It also writes a ready-made client config to `~/.clawed_command/mcp.json`
(mode 600). The server listens on 127.0.0.1 only and wants the bearer token on
every request. The token changes on every launch; set `CC_MCP_TOKEN` (16
characters or more) to keep one.

| Flag | Default | Meaning |
|---|---|---|
| `--mcp` | off | Serve MCP over Streamable HTTP. |
| `--mcp-port N` | a free port | Port on 127.0.0.1. |
| `--mcp-profile frontier\|local` | `frontier` | Tool set: frontier for Claude, local for small local models. |

## 2. Connect Claude

**Claude Code**, using the file the game wrote:

```bash
claude --mcp-config ~/.clawed_command/mcp.json
```

or register it once, with a fixed token:

```bash
CC_MCP_TOKEN=pick-a-long-secret-token cargo run -p cc_client -- --mcp --mcp-port 7777
claude mcp add --transport http clawed-command http://127.0.0.1:7777/mcp \
  --header "Authorization: Bearer pick-a-long-secret-token"
```

Then ask: "You command the cats in ClawedCommand. Win this battle."

**Claude Desktop** takes stdio servers in `claude_desktop_config.json`; bridge
to the game's HTTP endpoint with `mcp-remote`:

```json
{
  "mcpServers": {
    "clawed-command": {
      "command": "npx",
      "args": ["mcp-remote", "http://127.0.0.1:7777/mcp",
               "--header", "Authorization: Bearer pick-a-long-secret-token"]
    }
  }
}
```

**No window at all:** the headless sim speaks MCP on stdio, with the same
tools plus `sandbox` to set up fights:

```bash
claude mcp add clawed-sim -- cargo run -q -p cc_harness -- --skirmish
```

## 3. What the tools do (frontier profile)

| Tool | What it does |
|---|---|
| `observe` | What your side can see now: time, scene, objectives, resources, your units and buildings, visible enemies, deposits, open dialogue or choice, the explore scene. `map: true` adds a terrain map. Fog is honest: you see 8 tiles around your units and 6 around your buildings, less in a mission's dense fog. |
| `query` | Runs read-only Lua against the `ctx` API and returns what the chunk returns, as JSON. |
| `command` | A batch of orders (`move`, `attack_move`, `attack`, `stop`, `hold`, `gather`, `build`, `train`, `ability`, `research`, `rally`, `cancel`, `run_script`), or a one-shot Lua chunk. Units are ids or `"army"`, `"workers"`, `"idle"`, `"all"`, or a kind. Only your own living units take orders, and `attack` takes only an enemy you can see. |
| `install_script` | Installs a Lua lieutenant that runs every N ticks or on events. It sees what you see, not the whole map. `intents` are phrases you can say aloud to run it. The game's own starter scripts (`basic_*`, formations) see every enemy, as a player's in-game scripts always have. |
| `remove_script`, `list_scripts` | Manage lieutenants; `list_scripts {name}` shows a script's source. |
| `events` | What happened since a cursor: under attack, units lost or ready, enemy spotted or killed, objective done, mission over, dialogue, a choice, script errors, and `player_said`. Can wait for the next event. |
| `screenshot` | The screen as you see it. |
| `story` | Advances dialogue, starts a mission from its briefing, goes on from a debrief, picks a choice, starts or retries a mission. |
| `explore` | In walk-around scenes: walks the hero, walks up to a thing or person and presses F, or looks around. |
| `time` | `realtime` (the game runs on its own clock, fair against a human), `pause` (commander's pause: the sim waits until `advance`), `advance {ticks}`, `speed` (real time only; an advance in pause runs at 1x). |

Resources: `cc://lua-api` (every `ctx` function, generated from the bindings),
`cc://units` (stats and costs of every unit and building), `cc://briefing`.

The sim runs at 10 ticks a second. Lieutenants a commander installs run at the
Advanced tier with 2000 query points per run; `query` gets 5000 per call.

## 4. Talk to it

Hold `` ` `` and speak. Short unit orders ("hissers attack", "fall back") act
at once, without a model. Anything else you say reaches Claude as a
`player_said` event, and the voice panel says "told your commander". That
includes orders the grammar cannot finish, such as "claude, attack the left
flank" or "build more hissers". An order it understood but cannot carry out
("hissers attack" with no Hissers) stays refused, with the reason on the panel.
A phrase a lieutenant lists in `intents` runs that lieutenant on the spot when
you say it in words that hold no order.

## 5. The in-game AI agent on Claude

The AI AGENT panel and Construct Mode can run on Claude through the same
tools, with no outside client:

```bash
CLAWED_LLM_BACKEND=claude ANTHROPIC_API_KEY=... cargo run -p cc_client   # Messages API
CLAWED_LLM_BACKEND=claude cargo run -p cc_client                         # claude -p, your Claude Code login
```

`CLAWED_LLM_MODEL` picks the model (default `claude-opus-5-5`). Its
lieutenants unlock behaviors with the campaign, as your own scripts do.
Local models stay the offline option (`CLAWED_LLM_BACKEND=openai` with
Ollama).

## 6. Small local models

`--mcp-profile local` serves 16 narrow typed tools instead: `get_situation`,
`wait`, `get_units`, `get_visible_enemies`, `move_units`, `attack_units`,
`attack_move_group`, `focus_fire`, `kite_squad`, `retreat_wounded`, `stop`,
`hold_position`, `train_unit`, `gather_resource`, `assign_idle_workers` and
`build`. Each has a worked example, short answers, and errors that show the
call that would have worked.
