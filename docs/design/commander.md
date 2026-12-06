# The commander tool core

How an outside model plays the game, and why it is built this way. How to
connect is in [../PLAY_WITH_CLAUDE.md](../PLAY_WITH_CLAUDE.md).

## Shape

```
transport            dispatcher           tool core                     host
stdio  ----\                          frontier.rs (11 tools)      HeadlessHost: Mutex<HeadlessSim>
            >-- mcp.rs (JSON-RPC) --> local.rs (16 tools)    -->  ChannelHost: jobs to the frame loop
HTTP   ----/                          docs.rs (resources)
```

- `crates/cc_agent/src/commander/` holds everything except the hosts.
  `GameHost::run` runs a closure on the game's `World`; every tool is a
  plain function over `&mut World`, so the headless sim and the live client
  run the same code.
- The live client (`crates/cc_client/src/commander.rs`) sends jobs over a
  crossbeam channel to an exclusive system in `First`; the frame never waits
  for a model. It also mirrors what the screen shows (scene, dialogue,
  choices, the explore scene) into `CommanderView` and carries out the
  commander's `story` and `explore` requests from `CommanderInbox`.
- One JSON-RPC dispatcher serves both transports. HTTP answers each POST
  with one JSON body (Streamable HTTP allows it), binds 127.0.0.1, and wants
  a bearer token. No SSE, no sessions.
- Events: `commander_watch_system` compares fog-filtered snapshots every 5
  ticks and checks objectives and the mission end on every call. The client
  adds dialogue, choices, scenes, speech and interactions.

## Time

`CommanderSession.mode` is `Realtime` (the game's clock; fair against a
human) or `Paused` (the sim runs only up to `run_until`). The client turns
that into `Time<Virtual>` pause and speed; the headless host steps its
schedule directly. `time(advance)` stops early on events the commander
names (danger by default).

## Retuned for strong models

The agent layer was tuned for a weak local model. What changed:

| Before | Now | Why |
|---|---|---|
| Harness tools saw every enemy | `observe`, `query`, `command` and the event log use a fog-filtered snapshot: the script API's sight (8 tiles around units, 6 around buildings, square), shortened by a mission's dense fog | A commander should see what a player sees. It uses the script API's rule rather than the drawn fog (a radius-5 circle around units) so that `observe` and `ctx:is_visible` agree; dense fog shortens both. Lieutenants installed through `install_script` get the same fog-filtered view, so they cannot pass fogged enemies to the commander through the blackboard; `attack` takes only a visible target. The game's own scripts still see every enemy, as the player's in-game scripts always have. |
| 61 one-call-per-fact tools | 11 broad tools (12 with the headless-only `sandbox`): `observe` returns the whole visible state in compact rows; `query` runs Lua for anything else | A strong model reads one dense answer faster than it makes twenty calls. |
| Lua budget 500, 10k instructions, Basic tier until ServerRacks | A commander's lieutenants: 2000 points, 100k instructions, Advanced tier; `query`: 5000 points | The budget kept a weak model's scripts from running away; it also stopped a strong author's scripts from finishing a loop over the army. |
| Tiers gate everything | Tiers still gate the in-game assistant's lieutenants (`Commander::with_campaign_tiers`) and the player's own scripts | Tiers are a campaign progression mechanic, not a cap on an outside commander. |
| Arena "proven patterns" presented as rules | Served in `cc://lua-api` as findings to test | They came from a weaker author's self-play. |
| Starter library scripts ran every 5 ticks for the player | They wait for a spoken intent or the script panel unless they name a schedule | `basic_retreat` walked Kelpie away from every order in the prologue. |

The local profile keeps the hand-holding a small model needs: 14 narrow
tools plus `get_situation` and `wait`, a worked example in each
description, short text answers, and errors that show the call that would
have worked. It starts in the commander's pause, since a small model takes
seconds per call and has no time tool.
