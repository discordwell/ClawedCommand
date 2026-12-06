#!/usr/bin/env bash
# Run the December 2026 balance measurements with one balance binary.
# Usage: run_all.sh <balance-binary> <tag>   (tag: before | after | anything)
# SKIP_FIGHTS=1 runs only the leagues (fights have no economy, so building costs do not move them).
# Writes training/arena/strong/results/{fights,league_cat_clawed,league_factions}_<tag>.{md,json}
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
