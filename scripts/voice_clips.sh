#!/usr/bin/env bash
# Generate the voice accuracy clip set with macOS `say` and sox:
# 24 commands x 2 clips = 48 WAVs (16 kHz mono), spread over 4 voices and
# 4 conditions (normal rate, fast rate, shouted, background noise).
#
#   scripts/voice_clips.sh <out_dir>
#
# Clip names: <id>_<voice>_<condition>.wav. The phrases and the commands they
# should become are in crates/cc_voice/bench/commands.tsv.
set -euo pipefail
out=${1:?usage: $0 <out_dir>}
repo=$(cd "$(dirname "$0")/.." && pwd)
manifest=$repo/crates/cc_voice/bench/commands.tsv
command -v say >/dev/null || { echo "needs macOS say" >&2; exit 1; }
command -v sox >/dev/null || { echo "needs sox (brew install sox)" >&2; exit 1; }
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

voices=(Samantha Daniel Karen Moira)
conditions=(normal fast shouted noisy)
p=0
grep -v '^#' "$manifest" | while IFS=$'\t' read -r id phrase _expected; do
  for variant in 0 1; do
    voice=${voices[$(( (p + variant) % 4 ))]}
    cond=${conditions[$(( (p + variant * 2) % 4 ))]}
    rate=185
    [ "$cond" = fast ] && rate=280
    [ "$cond" = shouted ] && rate=220
    say -v "$voice" -r "$rate" -o "$tmp/raw.aiff" "$phrase"
    sox -V1 "$tmp/raw.aiff" -r 16000 -c 1 -b 16 "$tmp/clean.wav" gain -n -3 pad 0.4 0.4
    dest="$out/${id}_${voice}_${cond}.wav"
    case "$cond" in
      shouted)
        # Raised pitch, louder, driven into soft clipping: a TTS stand-in for yelling.
        sox -V1 "$tmp/clean.wav" "$dest" pitch 200 overdrive 8 gain -n -1 ;;
      noisy)
        # Pink noise across the whole clip, about 11 dB under the speech (RMS).
        len=$(sox --i -D "$tmp/clean.wav")
        sox -V1 -n -r 16000 -c 1 -b 16 "$tmp/noise.wav" synth "$len" pinknoise vol 0.2
        sox -V1 -m "$tmp/clean.wav" "$tmp/noise.wav" "$dest" ;;
      *) cp "$tmp/clean.wav" "$dest" ;;
    esac
  done
  p=$((p + 1))
done
ls "$out"/*.wav | wc -l | xargs echo "clips:"
