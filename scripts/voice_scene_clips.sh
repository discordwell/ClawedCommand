#!/usr/bin/env bash
# Generate WAV clips (16 kHz mono) of the explore-scene and Strait phrases in
# crates/cc_voice/bench/scene_commands.tsv with macOS `say` and sox: each
# phrase in four takes, three voices at a normal rate and one shouted
# (faster, pitched up, driven into soft clipping).
#
#   scripts/voice_scene_clips.sh <out_dir> [voice,voice,voice]
#
# Clip names: <id>_<voice>_<normal|shouted>.wav. Score them with
#   cargo run -p cc_client --example scene_voice_bench -- <out_dir> assets/voice/ggml-base.en.bin
set -euo pipefail
out=${1:?usage: $0 <out_dir> [voice,voice,voice]}
repo=$(cd "$(dirname "$0")/.." && pwd)
manifest=$repo/crates/cc_voice/bench/scene_commands.tsv
command -v say >/dev/null || { echo "needs macOS say" >&2; exit 1; }
command -v sox >/dev/null || { echo "needs sox (brew install sox)" >&2; exit 1; }
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
IFS=, read -r -a voices <<< "${2:-Samantha,Daniel,Karen}"
grep -v '^#' "$manifest" | while IFS=$'\t' read -r id _scene phrase _expected; do
  for voice in "${voices[@]}"; do
    say -v "$voice" -r 185 -o "$tmp/raw.aiff" "$phrase"
    sox -V1 "$tmp/raw.aiff" -r 16000 -c 1 -b 16 "$out/${id}_${voice%% *}_normal.wav" gain -n -3 pad 0.4 0.4
  done
  # The yell: the first voice, fast, pitched up and clipped.
  say -v "${voices[0]}" -r 230 -o "$tmp/raw.aiff" "$phrase"
  sox -V1 "$tmp/raw.aiff" -r 16000 -c 1 -b 16 "$tmp/clean.wav" gain -n -3 pad 0.4 0.4
  sox -V1 "$tmp/clean.wav" "$out/${id}_${voices[0]%% *}_shouted.wav" pitch 200 overdrive 8 gain -n -1
done
ls "$out"/*.wav | wc -l | xargs echo "clips:"
