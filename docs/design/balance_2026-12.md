# Balance pass, December 2026

The unit balance was last tuned by evolving Lua strategies written by a weak local model (training
generations 1 to 111, see `oldpad.md`). This pass re-derives it with strong strategies, finds what
was broken or dominant, and fixes it in unit, ability and building data.

## Method

**Instrument.** The headless arena (`crates/cc_agent/src/arena.rs`) now builds its world from the
game's own `SimPlugin`, so a match runs every sim system the game runs, in the game's order.
Before this pass the arena hand-built its system list. That list had drifted: every arena match
panicked at tick 1 on a missing resource, the stationary timer never ran (so the counter-turtle
"bonus against stationary targets" never fired in any arena match), and armies spawned by the
arena had no abilities or auras. Earlier arena findings were measured on that drifted sim.

**Strong strategies.** `training/arena/strong/` holds them. Each player runs the built-in FSM as a
lieutenant for economy, buildings and production, plus three scripts:

- `micro.lua`: engaged units focus the enemy that dies in the fewest hits, faster ranged units
  step away from slower melee, and units fire combat abilities (caster-centred area spells when
  two or more enemies are close, Sonic Barrage and Death Omen on the nearest enemy, Harmonic
  Resonance on).
- `plan.lua`: units with no enemy near hold a line in front of base or gather and push in
  cohesive steps once the square-law strength ratio favours them, defend the base, toggle siege
  modes, keep the HQ training workers (the FSM stops at 6), and build and use the strategy's tech
  building.
- `<faction>/<strategy>.lua`: one-line intent, the FSM's unit mix (`@mix`), and the plan's knobs.

| strategy | intent |
|---|---|
| catgpt/hold | Total Hold, re-derived: hold a line, push only when clearly ahead or late |
| catgpt/timing | Hisser-led push behind a Chonk wall once ahead |
| catgpt/rush | Three-worker Nuisance rush |
| catgpt/siege | Counter-turtle: Catnapper siege naps outrange a held line |
| catgpt/eco | Thirteen workers into one large late push, Flying Fox and Mouser tech |
| clawed/swarm | Swarmer flood |
| clawed/ranged | Shrieker and Plaguetail ball behind Quillbacks |
| clawed/hold | Spined line, push late |
| seekers, murder, llama, croak | one timing and one hold strategy each, with their tech units |

The campaign fields catGPT on both sides in most missions and The Clawed in the rest; the other
four factions appear as single heroes or units. catGPT and The Clawed get five and three
strategies; the other factions get two each so faction win rates cover all six.

**Measurements.** `crates/cc_agent/src/bin/balance.rs` runs two modes on the arena:

- `league`: every pair of strategies plays every seed from both sides (64x64 generated maps,
  6000 ticks, a timeout counts as a draw).
- `fights`: equal-value armies with no economy meet on a 48x48 map, both driven by the same plan
  and micro. Value is food + GPU + 8 x supply. Real games starve on food and pile up GPU (by tick
  2500 an FSM player typically sits on 300+ unspent GPU with under 100 food), so 1 GPU counts as
  1 food. Fight players have no GPU, so only free abilities fire there.

`training/arena/strong/run_all.sh <binary> <tag>` reproduces every table below; the "before"
binary is this branch's tooling with the pre-pass data files. Results are in
`training/arena/strong/results/`. `compare.py` renders the before/after tables.

**Seeds.** The sim is deterministic, so a (pair, seed, side) game always ends the same way; the
only variance is the map seed and the side. Each league pair plays 10 seeds x 2 sides = 20 games.
One pair's score is noisy (standard error about 0.11 at 0.5), but a strategy's score pools about
9 opponents (180 games, standard error about 0.04) and a faction's cross-faction score pools 300
to 400 games (about 0.025). That separates a 0.5 from a 0.6, which is the resolution the fixes
need. Seeds 1 to 10 for every run.

## What was broken

1. **The Clawed beat catGPT in every game.** In the first league the Clawed won 400 of 400
   cross-faction games, and even the bare Clawed FSM beat every strong catGPT strategy. In
   equal-value fights the Swarmer had 4.6 times a Nuisance's square-law efficiency
   (HP x DPS / value^2), Shriekers and Plaguetails were better Hissers than the Hisser at half
   the price, and a free 20-damage Sonic Barrage on every Shrieker beat every army.
2. **Dead units.** Flying Fox (0.20 in fights), Quillback (0.27), Mouser, Yowler, Whiskerwitch
   lost to everything at equal value. Catnapper and Ferret Sapper were never built in any
   league game: tech units cost more food than the FSM economy ever holds at once.
3. **Economy.** Workers carry the same load at the same rate, so a worker's walking speed is its
   faction's income. Seekers and Croak workers walked at 0.10 against the Pawdler's 0.12 (17%
   poorer); Clawed Nibblets walked at 0.15. The CoreTap cost 125 food / 100 GPU where every other
   tech building costs 100 / 75, and the Seekers AI saved for it all game. With units at parity
   in equal-value fights, the Clawed still won 78% of cross-faction league games on economy: a
   100-food barracks against everyone's 150, supply at 5 food per point against 7.5, and 30-food
   workers.
4. **Total Hold.** With strong push strategies it no longer dominated outright in the first
   league (hold 0.44, timing 0.52, the mirror drawn), but once the FSM reached its tech phase,
   hold beat every other catGPT strategy, and the counter it was supposed to have (Catnapper
   siege) did nothing: a Catnapper's range was 2, 2.86 deployed, short of a Hisser's 5.
5. **A sim bug.** The skirmish AI's wounded check computed `current_hp * 100` in fixed point,
   which overflows above 327 HP: a panic in debug builds, garbage in release.

## Data changes

Every change carries a `balance 2026-12` comment in the data file.

| unit or ability | change | reason |
|---|---|---|
| Swarmer | 70 -> 45 HP, 7 -> 4 damage, attack every 6 -> 9 ticks | 4.6x a Nuisance's efficiency; "individually pathetic" per the design |
| Shrieker | 45 -> 36 HP, 8 -> 6 damage, 55 food -> 60 food + 25 GPU | beat every army of equal value, then carried clawed/ranged to 96% of league games |
| Sonic Barrage | 20 -> 6 damage, 15 s -> 20 s cooldown (now a tuning constant) | free line damage on every cheap Shrieker |
| Sonic Spit | cooldown 8 s -> 16 s | packs of Shriekers chain-stunned whole armies once they had GPU |
| Plaguetail | 60 -> 50 HP, 10 -> 7 damage, 45 -> 70 food | the Clawed backbone in every league, a better Hisser at half price |
| Sparks | 10 -> 8 damage, 60 -> 70 food | above every catGPT unit at equal value |
| Quillback | 200 -> 250 HP, 10 -> 14 damage, 100 food + 15 GPU -> 70 + 40 | dead unit; tech cost to GPU |
| Gnawer | 55 -> 65 HP, 6 -> 7 damage | lost to every army |
| Whiskerwitch | 70 food + 30 GPU -> 50 + 40 | dead support unit; tech cost to GPU |
| Flying Fox | 80 -> 110 HP, 10 -> 12 damage, attack every 12 -> 10 ticks, 100 food + 25 GPU -> 90 + 20 | lost to every ground army |
| Chonk | 12 -> 15 damage, 25 -> 10 GPU | low damage for its price |
| Mouser | 75 food -> 70 | slightly under value |
| Yowler | 5 -> 8 damage, 100 -> 75 food | Hisser + Yowler lost to pure Hisser |
| Catnapper | range 2 -> 4, 200 food + 50 GPU -> 75 + 150 | never built (food) and outranged nothing; deployed it now outranges a Hisser |
| Ferret Sapper | 125 food + 50 GPU -> 75 + 75 | never built |
| Delver, Ponderer | speed 0.10 -> 0.12 | worker speed is income |
| Scrounger | speed 0.11 -> 0.12 | worker speed is income |
| Nibblet, Murder Scrounger | speed 0.15 / 0.14 -> 0.13 | worker speed is income; Clawed keep a small edge |
| CoreTap | 125 food / 100 GPU / 150 ticks -> 100 / 75 / 120 | tech building parity |
| Nesting Box (Clawed barracks) | 100 -> 150 food, 120 -> 150 ticks | barracks parity |
| Warren Expansion (Clawed supply) | 50 -> 75 food, 60 -> 75 ticks | supply parity (5 food per point against 7.5) |
| Nibblet | 30 -> 45 food | worker parity |

Faction identities stay as GAME_DESIGN.md has them: the Clawed still field two to three bodies for
every cat at the same cost and win by numbers; cats still win by quality and abilities.

## Before and after

Scores are mean results (1 win, 0.5 draw or timeout, 0 loss) over every game an entrant played;
the faction rows count cross-faction games only. Before = pre-pass data, after = this branch, both
with the same strategies and tooling. The before binary still carried the AI overflow bug, so 81
of its 2220 league games ended in a panic and count as draws (none after). Every row of every game
is in the full JSON next to the summaries (not committed; regenerate with `run_all.sh`).

### Equal-value fights

| entrant | before | after |
|---|---|---|
| catGPT/Chonk+Hisser | 0.62 | 0.78 |
| The Clawed/Sparks | 0.70 | 0.75 |
| catGPT/Chonk | 0.48 | 0.69 |
| The Clawed/Shrieker | 0.94 | 0.68 |
| catGPT/Hisser | 0.56 | 0.65 |
| The Clawed/Plaguetail | 0.85 | 0.62 |
| catGPT/Nuisance | 0.51 | 0.58 |
| The Clawed/Gnawer | 0.39 | 0.53 |
| catGPT/FlyingFox | 0.20 | 0.53 |
| catGPT/Hisser+Yowler | 0.37 | 0.52 |
| The Clawed/Swarmer | 0.71 | 0.52 |
| The Clawed/Quillback | 0.27 | 0.40 |
| catGPT/Mouser | 0.37 | 0.39 |
| The Clawed/Quillback+Shrieker | 0.71 | 0.36 |
| The Clawed/Shrieker+Whiskerwitch | 0.71 | 0.28 |
| catGPT/Catnapper | 0.13 | 0.23 |
| catGPT/FerretSapper | 0.00 | 0.00 |

| faction (cross-faction games) | before | after |
|---|---|---|
| The Clawed | 0.78 | 0.53 |
| catGPT | 0.22 | 0.47 |

Games: 2720 before, 2720 after. Draws or timeouts: 0 before, 4 after. Player 0 won 44% / 46% of decided games.

### League: catGPT and The Clawed strategies

| entrant | before | after |
|---|---|---|
| clawed/ranged | 0.97 | 0.86 |
| catgpt/siege | 0.55 | 0.75 |
| catgpt/hold | 0.39 | 0.69 |
| clawed/hold | 0.86 | 0.69 |
| clawed/swarm | 0.84 | 0.58 |
| catgpt/eco | 0.26 | 0.50 |
| catgpt/timing | 0.29 | 0.48 |
| catgpt/rush | 0.17 | 0.28 |
| fsm/The Clawed | 0.67 | 0.14 |
| fsm/catGPT | 0.00 | 0.03 |

| faction (cross-faction games) | before | after |
|---|---|---|
| The Clawed | 1.00 | 0.60 |
| catGPT | 0.00 | 0.40 |

Games: 900 before, 900 after. Draws or timeouts: 32 before, 83 after. Player 0 won 50% / 49% of decided games.

| faction | unit | share of fielded before | after | survived before | after |
|---|---|---|---|---|---|
| The Clawed | Gnawer | 0.1% | 0.4% | 0% | 9% |
| The Clawed | Nibblet | 22.3% | 23.0% | 82% | 59% |
| The Clawed | Plaguetail | 44.7% | 23.0% | 75% | 42% |
| The Clawed | Quillback | 1.2% | 4.4% | 78% | 57% |
| The Clawed | Shrieker | 3.1% | 9.7% | 22% | 29% |
| The Clawed | Sparks | 0.0% | 0.3% | 0% | 11% |
| The Clawed | Swarmer | 28.4% | 37.4% | 48% | 15% |
| The Clawed | Whiskerwitch | 0.1% | 1.8% | 100% | 49% |
| catGPT | Chonk | 2.4% | 2.3% | 28% | 45% |
| catGPT | FerretSapper | 0.0% | 0.6% | 100% | 6% |
| catGPT | FlyingFox | 2.5% | 3.9% | 12% | 25% |
| catGPT | Hisser | 24.4% | 25.4% | 29% | 36% |
| catGPT | Mouser | 3.3% | 4.2% | 12% | 23% |
| catGPT | Nuisance | 15.3% | 13.8% | 8% | 10% |
| catGPT | Pawdler | 52.1% | 49.7% | 29% | 42% |

### League: all six factions

| entrant | before | after |
|---|---|---|
| clawed/ranged | 1.00 | 0.80 |
| clawed/swarm | 0.91 | 0.79 |
| murder/hold | 0.61 | 0.61 |
| catgpt/hold | 0.53 | 0.59 |
| llama/timing | 0.52 | 0.55 |
| seekers/hold | 0.34 | 0.51 |
| murder/timing | 0.47 | 0.49 |
| catgpt/timing | 0.52 | 0.46 |
| llama/hold | 0.40 | 0.40 |
| seekers/timing | 0.27 | 0.31 |
| croak/hold | 0.28 | 0.25 |
| croak/timing | 0.15 | 0.25 |

| faction (cross-faction games) | before | after |
|---|---|---|
| Croak | 0.19 | 0.23 |
| LLAMA | 0.46 | 0.47 |
| Seekers of the Deep | 0.28 | 0.40 |
| The Clawed | 1.00 | 0.82 |
| The Murder | 0.55 | 0.56 |
| catGPT | 0.53 | 0.53 |

Games: 1320 before, 1320 after. Draws or timeouts: 291 before, 301 after. Player 0 won 50% / 48% of decided games.

| faction | unit | share of fielded before | after | survived before | after |
|---|---|---|---|---|---|
| Croak | Bogwhisper | 0% | 0.0% | - | 0% |
| Croak | Broodmother | 0.0% | 0% | 0% | - |
| Croak | Croaker | 17.3% | 20.5% | 19% | 13% |
| Croak | Eftsaber | 0.2% | 0.4% | 0% | 0% |
| Croak | Gulper | 0% | 0.7% | - | 4% |
| Croak | Leapfrog | 6.4% | 7.0% | 7% | 14% |
| Croak | Ponderer | 47.9% | 45.5% | 19% | 18% |
| Croak | Regeneron | 28.2% | 25.9% | 8% | 17% |
| LLAMA | Bandit | 32.3% | 24.0% | 18% | 15% |
| LLAMA | GlitchRat | 4.8% | 5.5% | 20% | 5% |
| LLAMA | GreaseMonkey | 17.0% | 21.7% | 37% | 29% |
| LLAMA | HeapTitan | 3.0% | 1.9% | 26% | 19% |
| LLAMA | PatchPossum | 0.7% | 0.4% | 26% | 6% |
| LLAMA | Scrounger | 40.0% | 41.9% | 45% | 38% |
| LLAMA | Wrecker | 2.1% | 4.6% | 32% | 20% |
| Seekers of the Deep | Delver | 52.0% | 44.4% | 27% | 33% |
| Seekers of the Deep | Embermaw | 0.1% | 0.4% | 100% | 30% |
| Seekers of the Deep | Ironhide | 8.2% | 11.6% | 7% | 11% |
| Seekers of the Deep | Sapjaw | 14.0% | 16.1% | 18% | 11% |
| Seekers of the Deep | SeekerTunneler | 1.9% | 4.2% | 67% | 11% |
| Seekers of the Deep | Warden | 23.9% | 23.3% | 29% | 34% |
| The Clawed | Nibblet | 23.4% | 23.5% | 96% | 73% |
| The Clawed | Plaguetail | 38.2% | 21.3% | 87% | 43% |
| The Clawed | Quillback | 0.7% | 4.0% | 100% | 64% |
| The Clawed | Shrieker | 5.1% | 11.7% | 33% | 24% |
| The Clawed | Swarmer | 32.7% | 39.6% | 76% | 34% |
| The Murder | Dusktalon | 0% | 0.4% | - | 2% |
| The Murder | Hootseer | 0% | 0.4% | - | 76% |
| The Murder | Magpike | 2.4% | 3.0% | 19% | 25% |
| The Murder | Magpyre | 0.1% | 0.2% | 50% | 86% |
| The Murder | MurderScrounger | 43.7% | 44.0% | 48% | 37% |
| The Murder | Rookclaw | 22.6% | 22.9% | 22% | 19% |
| The Murder | Sentinel | 31.0% | 29.1% | 45% | 39% |
| catGPT | Chonk | 4.2% | 3.3% | 46% | 44% |
| catGPT | FerretSapper | 0.2% | 2.0% | 46% | 12% |
| catGPT | FlyingFox | 1.4% | 1.2% | 48% | 24% |
| catGPT | Hisser | 33.3% | 33.8% | 37% | 33% |
| catGPT | Mouser | 4.4% | 5.2% | 36% | 10% |
| catGPT | Nuisance | 7.3% | 6.4% | 36% | 33% |
| catGPT | Pawdler | 49.2% | 48.1% | 43% | 41% |

### Reading the results

- **The Clawed no longer win every game.** Against catGPT they went from 400 of 400 to 60%, and
  catGPT's strongest strategies now beat or split with two of the three Clawed strategies.
  clawed/ranged (Plaguetails, Swarmers and Shriekers behind Quillbacks) is still the best single
  strategy at 0.86, and the Clawed still beat Seekers and Croak almost every game. See Undone.
- **No combat unit is dead in fights.** Equal-value fight scores for single-kind armies (siege
  units aside) now run 0.39 to 0.75; they ran 0.20 to 0.94. Flying Fox went from 0.20 to 0.53,
  Shrieker from 0.94 to 0.68. Support mixes still trail (Shrieker + Whiskerwitch 0.28, Hisser +
  Yowler 0.52): fights give no GPU and the micro does not cast their buffs.
  Catnapper and Ferret Sapper still lose straight fights, which is their design (siege and
  demolition), but no league game fields a Catnapper: the FSM lieutenant spends food the tick it
  has it, and a strategy's tech unit only appears when it is cheap in food.
- **Total Hold does not dominate.** In the catGPT mirror the held line beats the timing push
  (0.90), the rush and the eco build, and loses every game to catgpt/siege, which never fields a
  Catnapper either: it wins by committing at tick 3500 whatever the strength ratio says. A
  deadline push beats a turtle. The counter-turtle abilities run in the arena now (the stationary
  timer had never run there), but none of these strategies leans on them.
- **Faction spread.** Seekers rose from 0.28 to 0.40 on worker speed and the CoreTap. Croak stays
  weakest at 0.23: its Ponderers walk as fast as anyone's now, but its army (Regenerons, Croakers)
  loses to everything except Seekers. Murder, LLAMA and catGPT sit at 0.47 to 0.56.


## Guards

Each fails on the pre-pass data:

- `crates/cc_sim/tests/balance.rs`: equal-value army fights on the game sim with attack-move
  orders. Swarmers, Shriekers and Plaguetails must not crush their catGPT counterparts (margin of
  value left under 0.5); Flying Foxes and Quillbacks must hold their own (over -0.5).
- `crates/cc_core/src/unit_stats.rs` `economy_balance_tests`: every worker within 10% of the
  Pawdler's speed; no tech building more than 10% over the Server Rack's cost.
- `crates/cc_sim/tests/wet_test.rs` `wet_faction_vs_catgpt_basic_tier` (FSM against FSM, every
  faction must win a game) runs in `cargo test --workspace` now and passes on the game-faithful
  harness.
- `crates/cc_sim/src/ai/fsm.rs` `wounded_check_handles_high_hp_units`.

## Undone

- clawed/ranged still wins 86% of its games and the Clawed 82% of cross-faction games against the
  other five factions. Next steps: Plaguetail Contagion Cloud damage, Quillback Spine Wall, and the
  Nibblet's 40 HP worker at 45 food against a 60 HP Pawdler at 50.
- Croak needs a unit pass (Regeneron, Croaker, Gulper); it was out of this pass's scope beyond
  the worker fix.
- Catnapper and Ferret Sapper are never fielded under the FSM lieutenant. Either the FSM should
  save for a strategy's tech (AI work, not data) or their food cost goes lower still.

## Known limits

- The FSM lieutenant spends food the moment it has it, so a strategy's tech units only appear
  when they are cheap in food. A human or Claude commander macroing by hand will see more tech.
- Fights give no GPU, so GPU abilities (Sonic Spit, Disgust Mortar, Dissonant Screech) are
  untested there; leagues do use them.
- FSM-against-FSM games barely depend on the map seed, so the wet test's ten games per faction
  are closer to two. Read it as a smoke test; the league is the measurement.
