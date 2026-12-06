#!/usr/bin/env bash
# Play scenario files in the real game client and report PASS/FAIL for each.
#   scripts/run_scenario.sh scenarios/smoke_canyon.ron [more.ron ...]
# Builds cc_client once, then runs each scenario in turn under scripts/with_client_lock.sh (one
# client at a time on this machine). Output per scenario: target/scenario-out/<name>/ with the
# PNGs, report.json and client.log. Exits 1 if any scenario failed, 2 if the build failed.
# Environment: CC_SCENARIO_FLAGS adds client flags (e.g. "--visible" to watch the window).
# CC_SCENARIO_NO_BUILD=1 skips the build and runs the cc_client already in target/debug (for a
# full disk, or to rerun without waiting on another agent's build).
set -u
if [ $# -eq 0 ]; then
  echo "usage: $0 scenarios/<name>.ron [...]" >&2
  exit 2
fi
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 2

mkdir -p "$root/target/scenario-out"
build_log="$root/target/scenario-out/build.log"
if [ "${CC_SCENARIO_NO_BUILD:-}" = 1 ]; then
  rm -f "$build_log"
  bin="${CARGO_TARGET_DIR:-$root/target}/debug/cc_client"
else
  bin=$(cargo build -p cc_client --bin cc_client --message-format=json-render-diagnostics \
    2>"$build_log" | sed -n 's/.*"executable":"\([^"]*\/cc_client\)".*/\1/p' | tail -1)
fi
if [ -z "$bin" ] || [ ! -x "$bin" ]; then
  [ -s "$build_log" ] && tail -30 "$build_log" >&2
  echo "run_scenario: no cc_client binary (build log: $build_log)" >&2
  exit 2
fi

failed=0
for scenario in "$@"; do
  name=$(basename "$scenario" .ron)
  out="$root/target/scenario-out/$name"
  mkdir -p "$out"
  start=$(date +%s)
  # BEVY_ASSET_ROOT: the client finds assets/ relative to its crate dir, as under `cargo run`.
  # shellcheck disable=SC2086
  BEVY_ASSET_ROOT="$root/crates/cc_client" "$root/scripts/with_client_lock.sh" \
    "$bin" --script "$scenario" --out "$out" ${CC_SCENARIO_FLAGS:-} >"$out/client.log" 2>&1
  code=$?
  secs=$(( $(date +%s) - start ))
  summary=$(sed -n 's/^  "summary": "\(.*\)",$/\1/p' "$out/report.json" 2>/dev/null | head -1 | sed 's/\\"/"/g')
  if [ "$code" -eq 0 ]; then
    echo "PASS $name (${secs}s) $out/report.json"
  else
    failed=1
    echo "FAIL $name (exit $code, ${secs}s) $out/report.json"
    echo "     ${summary:-no report; see $out/client.log}"
  fi
done
exit "$failed"
