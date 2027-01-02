# ClawedCommand

A strategy game of cats and other animals in which you command your army with the mouse, or by telling it what to do. It runs in the browser and natively. Built in Rust with [Bevy 0.18](https://bevyengine.org/).

![Cats and an otter hold a pond against mice, and an order is being typed](site/assets/screenshots/pond.jpg)

## The Premise

After the singularity, humanity uploaded themselves, chose animal forms, and promptly forgot why. Now six factions of cute-but-deadly critters wage war across a post-digital landscape, each guided by a rival AI. In the campaign you are **Kelpie**, an otter who hears all six of them and fights beside each army in turn. In the skirmish you are whoever you like, pursuing world domination one laser pointer at a time.

Light comedic tone. Mechanically serious.

## What Makes This Different

**Say it in plain words.** Click your army like in any strategy game, or press Enter and tell it: "hissers hold the bridge, everybody else attack", "protect Kelpie", "where are they?". The game understands ordinary sentences by itself, no language model involved, and Le Chat answers what it did or what it did not catch. [What sentences become](docs/design/words.md).

**Or say it out loud.** Hold Space and yell: the words stand over the army while you yell, and the louder, the larger. A browser with speech recognition does it, and the native build listens with Whisper on your own machine. See [VOICE.md](VOICE.md).

**Let your own Claude command.** Press one button, paste one line into Claude Code, and your Claude commands the battle in your browser tab: it builds, fights, says what it is up to, and hears what you shout at it. Lua scripts are its lieutenants and fight while it thinks; you can read them, change them and switch them off. Or watch battles that Claude really played. [How it works](docs/PLAY_WITH_CLAUDE.md).

**AI that learns.** 49 generations of automated arena matches evolved the combat scripts from 0% to 95% win rate. The best strategies (centroid focus fire, conditional kiting, terrain-aware retreat) are baked into starter scripts that ship with the game.

## Factions

| Faction | Animals | AI Agent | Playstyle |
|---|---|---|---|
| **catGPT** | Cats, bats, ferrets | Le Chat | Balanced, stealth ops, strong individuals |
| **The Clawed** | Mice, shrews, voles | Claudeus Maximus | Swarm tactics, cheap units, guerrilla warfare |
| **Seekers of the Deep** | Badgers, moles, wolverines | Deepseek | Defensive fortresses, heavy armor |
| **The Murder** | Corvids (crows, ravens, magpies) | Gemineye | Intel/espionage, aerial dominance, astrology-themed abilities |
| **LLAMA** | Raccoons, possums, rats | Llhama | Scavengers, salvage wrecks for parts, jury-rigged tech |
| **Croak** | Axolotls, frogs, newts, turtles | Grok | Regeneration, water advantage, extremely hard to kill |

## Architecture

A Cargo workspace with six crates:

```
crates/
├── cc_core      Engine-agnostic types: components, commands, coords, map, terrain, fixed-point math
├── cc_sim       Bevy ECS simulation: 18-system FixedUpdate chain at 10Hz, deterministic lockstep
├── cc_client    Bevy app: isometric renderer, input handling, full HUD, camera, VFX
├── cc_voice     On-device voice commands: mic or WAV input, energy endpointing, Whisper, command parser
├── cc_agent     AI layer: Lua runtime (mlua), ScriptContext API, LLM client, MCP tools, arena trainer
└── cc_harness   Headless sim + MCP server (the commander tool core over stdio) for testing and AI training
```

### Simulation

The simulation runs in `FixedUpdate` at 10 ticks/second with a strict system ordering:

```
tick → commands → abilities → status_effects → auras → stat_modifiers → production →
research → gathering → target_acquisition → combat → tower_combat → projectiles →
movement → builder → grid_sync → cleanup → victory
```

All math uses `FixedI32<U16>` for deterministic replay. Faction-aware A\* pathfinding with terrain costs and elevation modifiers.

### Rendering

Full isometric 2D renderer with:
- **Zoom LOD**: Tactical view (< 2.0x) shows full sprites, health bars, VFX. Strategic view (>= 2.0x) switches to colored-dot icons with inverse-scaled labels.
- **Animation**: every unit is a puppet: one picture bent at its joints, for as many pictures a second as the screen has (`crates/cc_puppet`, `assets/puppets/`)
- **VFX**: Lightweight particle system (200 cap) with trail + impact bursts
- **Fog of War**: One soft sheet over the map; what was seen before is dimmed, enemies out of sight are hidden
- **Minimap**: The map as the camera shows it, with unit dots, the view frame and alarm rings; click to jump
- **Autotile terrain**: Borders, water animation, terrain atlas

### AI Agent

The AI operates as a **code generator above the runtime**, not an in-loop decision maker:

1. Player describes intent in natural language
2. Local LLM (Qwen3-Coder-30B-A3B via Ollama) generates a Lua script
3. Script executes via `ScriptContext` with a 500-point compute budget
4. Available primitives: 25+ query methods, 15+ command methods, 20 composable behaviors
5. Scripts persist in a library; speech the unit-order grammar does not take runs any script whose `-- Intents:` phrase it contains

### Voice Pipeline

Entirely on-device, off the main thread: microphone (cpal) → energy-gate endpointing
(push-to-talk or open mic) → Whisper base.en via whisper.cpp, prompted with the active
scene's vocabulary → a command parser that forgives plurals, digits, synonyms and misheard
unit names → game commands. A panel above the minimap shows what it heard and what it did.
Details, measurements and the test hooks are in [VOICE.md](VOICE.md).

## Campaign and skirmish

A story in a prologue and five acts with four endings. Every mission has a map and a problem of its own: a raid to beat, a wood to sneak through, contacts that may not exist, a thief to catch, a base to build and then to hold.

The **skirmish** is a base each: any of the six armies against any other, on three maps, easy to hard. A line at the top says what to do next. Parcels fall in the middle for whoever is there first, small raids come before the army does, and Le Chat hears an army coming.

In the browser every battle ends with a poster and a short film to save or share: the funniest order, the answer to it, and what came of it. They are made on the player's own machine.

**Protagonist**: Kelpie, a young otter who can simultaneously interface with all 6 faction AIs — making them the most dangerous individual alive.

**Named heroes**: Commander Felix Nine (catGPT), Marshal Thimble (The Clawed), Mother Granite (Seekers), Rex Solstice (The Murder), King Ringtail (LLAMA), The Eternal (Croak).

Mission definitions are RON files in `assets/campaign/` with inline maps, hero spawns, wave definitions, objectives, and mutators (LavaRise, ToxicTide, VoiceOnlyControl, etc.).

## Economy

| Resource | Source | Use |
|---|---|---|
| **Food** | Fish ponds, berry bushes | Unit training, building construction |
| **GPU Cores** | Tech ruins | AI actions, research, advanced units |
| **NFTs** | Monkey Mines (neutral objectives) | Victory points, special upgrades |

Server Racks increase your AI action rate cap. Destroying enemy racks degrades their AI.

## Running

**In a browser:** clawedcommand.com/play, or your own build:

```bash
site/build.sh --fast            # needs the wasm32 target and wasm-bindgen, see site/README.md
python3 -m http.server -d dist  # http://localhost:8000/play/
```

**On your machine:**

```bash
cargo run -p cc_client                            # the title screen
cargo run -p cc_client -- --mission act1_m1_pond_defense
cargo run -p cc_client -- --demo canyon           # also: showcase, cutscene, voice, match
```

Voice control in the native build needs a speech model once per checkout (148 MB, gitignored):
`scripts/fetch_voice_model.sh`. Without it the game runs normally. Typed orders need no model.

`cargo run --example mission_walk --features cc_sim/harness` plays every mission without a screen
and says how each one ended; `skirmish_walk` does the same for every skirmish.

### Controls

| Input | Action |
|---|---|
| Left click, drag | Select one, select many (double-click: all of a kind) |
| Right click | Go there, attack, gather |
| Enter | Tell them what to do |
| V | Pick everybody |
| G, then click | Attack-move. Six or more gather before the fight and go in as a front; the same order again sends them at once |
| H, Shift+H | Stop, hold position |
| Shift+1 to 9, then 1 to 9 | Keep a group, call it |
| Q W E R | Train units (building selected), abilities (units selected); some then want a click on a place or an enemy |
| B | Build (finds a worker by itself) |
| WASD, arrows, screen edge | Move the map |
| Wheel, + and - | Zoom |
| F | Go to what the note at the edge tells of |
| N | Mute |
| Esc | Deselect, pause |

On a phone or tablet: a tap picks your own and sends them anywhere else, a finger drawn over the ground picks several, two fingers move and zoom the map, and "Tell them" opens the keyboard. A tap on a house opens it when there is something to order in it, and the next tap beside it gives back who was picked; a finger that rests on a house always opens it.

### AI Arena (training)

```bash
cargo run -p cc_agent --bin arena --features harness -- \
  --seeds 1,2,3 \
  --p0-scripts training/arena/gen_042/player_0/ \
  --shared-scripts training/arena/gen_042/player_1/
```

### Play from your own Claude (MCP)

In the browser: LET YOUR CLAUDE COMMAND on the title or in the pause. A small program on the server passes the
messages between the tab and Claude ([server/README.md](server/README.md)). Or here:

```bash
cargo run -p cc_client -- --demo canyon --mcp --mcp-port 7777                # the live game, Streamable HTTP
cargo run -p cc_harness -- --skirmish ford --against mice --level hard       # a battle without a screen, stdio
```

Claude commands; Lua lieutenants it installs carry out its orders every tick.
Two tool profiles over one core: `frontier` (about a dozen tools, for Claude)
and `local` (narrow typed tools for small local models). How to connect and
what each tool does: [docs/PLAY_WITH_CLAUDE.md](docs/PLAY_WITH_CLAUDE.md).

## Test Suite

```bash
cargo test --workspace                       # about 1,450 tests, a few minutes
cargo run --example mission_walk --features cc_sim/harness   # plays every mission without a screen
scripts/run_scenario.sh scenarios/*.ron      # plays the real game and takes pictures
```

## Training

### Lua Script Evolution

The `training/arena/` directory contains 49 generations of AI script evolution. Key discoveries:

- **Group focus fire** (centroid-based, all attackers target same enemy) is the single most impactful behavior
- **Conditional kiting** for ranged units when outnumbered prevents army loss without causing stalemates
- **Terrain-aware retreat** checks `movement_cost` and tries perpendicular escape routes when the flee path is blocked
- **Closest-to-centroid targeting is critical** — switching to weakest/lowest-HP targeting is catastrophic (20% win rate)

### LLM Fine-Tuning

Previous fine-tuning was done on Devstral Small 2 (24B) with LoRA. Now using Qwen3-Coder-30B-A3B (MoE, 3B active params) via Ollama for faster inference. Historical adapter in `training/lora_checkpoints/`.

### Voice Model

No training: voice uses the stock Whisper base.en model plus a per-scene vocabulary prompt.
`scripts/voice_clips.sh` and the `voice_bench` example score models and prompts on a 48-clip
TTS set (results in [VOICE.md](VOICE.md)).

## Asset Pipeline

`tools/asset_pipeline/` — a Python pipeline that orchestrates sprite generation, post-processing (background removal, palette normalization, sheet slicing), and atlas manifest generation. Art style: *Into the Breach* meets *Redwall* — clean, minimal, readable, cute animals with tactical clarity.

## Project Documentation

| File | Contents |
|---|---|
| `ARCHITECTURE.md` | Full system architecture (7 layers) |
| `GAME_DESIGN.md` | Complete game design document |
| `STORYLINE.md` | 23-mission campaign narrative |
| `PLAN.md` | Phase 1-3 implementation roadmap |
| `CAMPAIGN_GAPS.md` | Remaining campaign work |
| `ASSET_PIPELINE.md` | Asset pipeline documentation |
| `TDL.md` | To-do-later backlog |

## Tech Stack

- **Engine**: Bevy 0.18 (Rust)
- **Fixed-point math**: `fixed` crate (`FixedI32<U16>`)
- **Scripting**: mlua (Luau sandbox)
- **AI inference**: Qwen3-Coder-30B-A3B via Ollama (OpenAI-compatible API)
- **Voice**: whisper.cpp via whisper-rs (Metal on macOS)
- **Audio capture**: cpal
- **MCP server**: rmcp 0.17
- **Map format**: RON
- **Asset processing**: Python (Pillow, rembg, NumPy)
