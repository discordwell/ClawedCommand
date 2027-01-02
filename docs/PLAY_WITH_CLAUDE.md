# Play with Claude

You can play ClawedCommand with the mouse, with your voice, or from your own
Claude. Claude is the commander: every few seconds it looks at the battle and
decides. Lua scripts are its lieutenants: they run inside the game every few
ticks and carry out its standing orders. You can still click, type and shout
while it plays.

```
you (voice, keys, chat) -> Claude, commander (MCP) -> Lua lieutenants (in game) -> the simulation
```

## On the website

Press LET YOUR CLAUDE COMMAND on the title or in the pause. The dialog has
what to paste, and each of these comes to the same battle in your tab:

- **Claude Code:** one line for a terminal (bash, zsh, PowerShell or cmd).
- **Claude Code, a session that is already open:** "Already open", a sentence
  with the address. That Claude talks to the game with `curl`, and asks you
  whether it may.
- **claude.ai:** the address, as a custom connector without sign-in.

Who knows the address can command your battle, so it is made of a long random
key that stays in your browser. It is the same for the next battle and after a
reload. NEW ADDRESS makes another one and END closes the line. The battle goes
on at its real speed while the tab is hidden behind your terminal. A phone puts
such a page to sleep: leave it in front there, and have Claude on another
device.

The rest of this page is about the native game.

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

**No window at all:** the headless game speaks MCP on stdio and runs in real
time from the first call on. `--skirmish [ford|terraces|woods] --as cats
--against mice --level hard`, `--mission ID` or `--strait`. Without any of
these it is an empty field with one more tool, `sandbox`, to set up fights.

```bash
claude mcp add clawed-sim -- cargo run -q -p cc_harness -- --skirmish --level hard
```

## 3. What the tools do (frontier profile)

| Tool | What it does |
|---|---|
| `observe` | Everything your side can see and has to know, and `new`: what happened since the last look. `{wait: 10}` first waits until something happens, up to so many seconds: that is how one watches a battle. `next_step` is the goal line of a mission and where its arrow points, `enemy_base` where the enemy lives, `over` how it ended. The first look also lists what everything costs. `{map: true}` adds the terrain. |
| `command` | Orders, as many as you like in one call: `move`, `attack_move`, `attack`, `stop`, `hold`, `gather`, `build`, `train`, `research`, `ability`, `rally`, `cancel`, `squad`, `run_script`. What cannot be paid yet waits its turn. Units are ids, `"army"`, `"workers"`, `"idle"`, `"all"`, a kind or a squad's name. `plan` is one line for the person who watches. `lua` is a one-shot chunk. |
| `install_script` | A Lua lieutenant that runs every N ticks or on events. `{ready: "quartermaster"}` and `{ready: "captain"}` stand ready: one runs the base, one leads the fighters. |
| `remove_script`, `list_scripts` | Lieutenants: dismiss one, see all, read one's text. |
| `query` | Read-only Lua against the `ctx` API; what the chunk returns comes back as JSON. |
| `events` | The log by itself, from a cursor. |
| `screenshot` | The screen as you see it. |
| `story` | Moves the talk on, starts a mission from its briefing, picks a choice, starts or retries a mission. |
| `explore` | In walk-around scenes: walks the hero, walks up to a thing or person and presses F, or looks around. |
| `time` | `realtime`, `pause` (the commander's pause: the sim waits until `advance`), `advance`, `speed`. A battle that somebody watches runs in real time only. |

Resources: `cc://lua-api` (every `ctx` function), `cc://units` (every unit and building), `cc://briefing`.

Claude sees what you see: 8 tiles around your units and 6 around your buildings, less in a mission's dense fog.
Its lieutenants see no more than that. Who touched a unit last has it for a while: your orders stand for
15 seconds against Claude and its lieutenants, Claude's for 5 seconds against its lieutenants.

In the Strait the same tools show the board and give its orders (`launch`, `drone_bomb`, `airstrike`,
`satellite`, ...); the first `observe` there lists them.

## 4. Talk to it

Type (Enter) or hold `` ` `` and speak. Orders the game understands ("hissers
attack", "fall back") act at once, without a model. Anything else reaches
Claude as a `player_said` event, and the line at the foot says "Claude heard
you". A sentence that begins with its name ("Claude, hold the left flank")
always goes to Claude. An order the game understood but cannot carry out
("hissers attack" with no Hissers) stays refused, with the reason in the line.
A phrase a lieutenant lists in `intents` runs that lieutenant on the spot when
you say it in words that hold no order.

Clicks count too: what you order with the mouse reaches Claude as
`player_order` (what, whom, where), and the units you touched are yours for 15
seconds. A white dot at their ring says so.

## What you see of it

| On the screen | What it says |
|---|---|
| Violet marks, and a line to them | Where Claude sends whom |
| A small violet paw at a unit's ring | A lieutenant leads it |
| The line under the goal | What Claude is up to (`plan`) |
| "Lieutenants", top right | What each is doing now. The switch turns it off. Press a name to read and change its text, "New" to write one yourself |

The view goes along with the battle until you move it, click on the map or pick
somebody. "Follow" brings it back.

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
