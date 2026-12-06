#!/usr/bin/env bash
# Run the December 2026 balance measurements with one balance binary.
# Usage: run_all.sh <balance-binary> <tag>   (tag: before | after | anything)
# SKIP_FIGHTS=1 runs only the leagues (fights have no economy, so building costs do not move them).
# SKIP_TURTLE=1 skips the held-line runs.
# Writes training/arena/strong/results/{fights,league_cat_clawed,league_factions,turtle_held,turtle_open}_<tag>.{md,json}
set -euo pipefail
BIN="$1"; TAG="$2"
cd "$(dirname "$0")/../../.."
S=training/arena/strong
R=$S/results
mkdir -p "$R"
THREADS="${THREADS:-8}"

[ "${SKIP_FIGHTS:-0}" = 1 ] || "$BIN" fights --seeds 1-10 --threads "$THREADS" --out "$R/fights_$TAG.json" --armies \
"catGPT/Nuisance,catGPT/Chonk,catGPT/FlyingFox,catGPT/Hisser,catGPT/Mouser,catGPT/Catnapper,catGPT/FerretSapper,catGPT/Chonk+Hisser,catGPT/Hisser+Yowler,The Clawed/Swarmer,The Clawed/Gnawer,The Clawed/Shrieker,The Clawed/Sparks,The Clawed/Quillback,The Clawed/Plaguetail,The Clawed/Quillback+Shrieker,The Clawed/Shrieker+Whiskerwitch" \
  > "$R/fights_$TAG.md"

"$BIN" league --seeds 1-10 --threads "$THREADS" --out "$R/league_cat_clawed_$TAG.json" --strategies \
"$S/catgpt/hold.lua,$S/catgpt/timing.lua,$S/catgpt/rush.lua,$S/catgpt/siege.lua,$S/catgpt/eco.lua,fsm:catGPT,$S/clawed/swarm.lua,$S/clawed/ranged.lua,$S/clawed/hold.lua,fsm:The Clawed" \
  > "$R/league_cat_clawed_$TAG.md"

"$BIN" league --seeds 1-10 --threads "$THREADS" --out "$R/league_factions_$TAG.json" --strategies \
"$S/catgpt/timing.lua,$S/catgpt/hold.lua,$S/clawed/ranged.lua,$S/clawed/swarm.lua,$S/seekers/timing.lua,$S/seekers/hold.lua,$S/murder/timing.lua,$S/murder/hold.lua,$S/llama/timing.lua,$S/llama/hold.lua,$S/croak/timing.lua,$S/croak/hold.lua" \
  > "$R/league_factions_$TAG.md"

# Counter-turtle check: each faction's line army, then the same army with its
# counter-turtle unit, against held lines and (control) the same lines pushing.
# turtle.py turns the pair of runs into the table.
TURTLE_ARMIES="catGPT/Chonk+Hisser,catGPT/Chonk+Hisser+Catnapper,The Clawed/Swarmer+Plaguetail,The Clawed/Swarmer+Plaguetail+Shrieker,Seekers of the Deep/Ironhide+Warden,Seekers of the Deep/Ironhide+Warden+Cragback,The Murder/Rookclaw+Sentinel,The Murder/Rookclaw+Sentinel+Hootseer,LLAMA/Bandit+HeapTitan,LLAMA/Bandit+HeapTitan+GreaseMonkey,Croak/Regeneron+Gulper,Croak/Regeneron+Gulper+Croaker"
TURTLE_LINES="catGPT/Chonk+Hisser,Seekers of the Deep/Ironhide+Warden"
if [ "${SKIP_TURTLE:-0}" != 1 ]; then
  "$BIN" fights --seeds 1-10 --threads "$THREADS" --out "$R/turtle_held_$TAG.json" \
    --armies "$TURTLE_ARMIES" --defenders "$TURTLE_LINES" > "$R/turtle_held_$TAG.md"
  "$BIN" fights --open --seeds 1-10 --threads "$THREADS" --out "$R/turtle_open_$TAG.json" \
    --armies "$TURTLE_ARMIES" --defenders "$TURTLE_LINES" > "$R/turtle_open_$TAG.md"
  python3 "$S/turtle.py" "$R/turtle_held_$TAG.json" "$R/turtle_open_$TAG.json" > "$R/turtle_$TAG.md"
fi
