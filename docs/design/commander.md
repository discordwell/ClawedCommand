# The commander tool core

How an outside model plays the game, and why it is built this way. How to
connect is in [../PLAY_WITH_CLAUDE.md](../PLAY_WITH_CLAUDE.md).

## Shape

```
who brings messages         who answers                      the game
the page (WebSocket) --\                                     between two pictures
stdio, HTTP (serve.rs) --> mcp::answer -> Seat::call -->     host.rs: jobs to the game's own thread
                                          frontier.rs (11 tools), local.rs (16 tools), docs.rs (resources)
```

- `crates/cc_agent/src/commander/` holds all of it. A tool is a plain function over `&mut World` that never
  blocks (`call.rs`): it answers at once, or it is asked again after every picture until it has its answer.
  The page has only one thread, and so the same code runs there, in the native game and without a screen.
- `look.rs` is `observe`: everything one side may know, what happened since the last look, and it can wait
  first. `orders.rs` is `command`: what each order becomes and what is said about it. `strait.rs` is both for
  the Strait. `ready.rs` has the lieutenants that stand ready. `events.rs` watches the battle.
- The live client (`crates/cc_client/src/commander.rs`) mirrors what the screen shows (scene, dialogue,
  choices, the explore scene) into `CommanderView` and carries out the commander's `story` and `explore`
  requests from `CommanderInbox`.
- MCP is spoken in both its ages (`mcp.rs`): with `initialize`, and since 2026-07-28 without.
- Who touched a unit last has it for a while (`cc_sim::resources::Holds`): a person 15 seconds against
  everybody else, the commander 5 seconds against its lieutenants.

## Time

`CommanderSession.mode` is `Realtime` (the game's clock; fair against a
human) or `Paused` (the sim runs only up to `run_until`). A battle that
`waits_for_nobody` (somebody watches it, or plays too) cannot be paused or
sped up by the commander. The client turns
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

## What Claude taught these tools

On 2 January 2027 Claude played 24 battles in real time, as it comes out of the box: nothing but the
connection and one sentence. `cargo run -p cc_harness -- --skirmish ford --level hard --port 7777 --log diary.jsonl`
runs such a battle and writes down each call, order and event.

What came of it. "Act" is the middle time from something that happens (an enemy in sight, a blow, a house
finished) to Claude's next order or lieutenant; the lieutenants act within half a second all the time.

| | Before | Act | With these tools | Act |
|---|---|---|---|---|
| Opus (high), easy and normal skirmish | won 2 of 2 | 10 to 15 s | not played again | |
| Opus, hard, six army and map pairs | won 1 of 1 | 6 s | won 5 of 7 | 3.5 to 9 s |
| Haiku, easy and normal | won 2 of 2 | 6 to 8 s | won 2 of 2 | 2 to 6 s |
| Haiku, hard | lost 1 of 1 | 5 s | won 4 of 7 | 3 to 5.5 s |
| A mission without a base (Counter-raid) | both won | | | |
| A mission with a base (Iron Tide) | neither could end it | | both won, 4:29 and 5:13 | 2 to 4 s |
| The Strait | nobody could give an order | | Opus 2 of 2, all twelve tankers; Haiku 0 of 4, it sails at once | |

Of the five hard battles that were lost, four were against the crows in the woods, who come with twenty at 2:30.
Out of the box Haiku used lieutenants in one of five battles; now everybody has two within ten seconds.

| What went wrong | What is there now |
|---|---|
| Training orders without food said "issued" and came to nothing. This lost Haiku the hard skirmish: half its army was never trained. | What is too dear waits its turn and is carried out as soon as there is food or room (`Wishes`). One call orders a whole opening. What never can be says why. |
| One fallen unit in a list of ten refused the whole order, in the middle of a fight. | The order goes to those who live. Who was sent at an enemy that is gone attack-moves to where it was last seen. |
| The mission with the yards never ended: nobody had told the commander what the goal line tells a player. | `next_step` in `observe`: the line, how, and where the arrow points. |
| After its main house had fallen it went on giving orders. | `over` in `observe`. |
| `time(advance)`, `observe`, `events`: three calls for one look, all fight long. | `observe {wait}` waits, tells what happened in one row for each kind, and shows everything. |
| A minute of reading and writing Lua before the first fighter. | The first `observe` lists what everything costs, and two lieutenants stand ready. |
| Claude Code hid the tools behind a search. | `anthropic/alwaysLoad`. |
