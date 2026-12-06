#!/usr/bin/env bash
# Run a command while holding one of the machine-wide game-client slots, so at
# most CC_CLIENT_SLOTS (default 2) ClawedCommand clients run at once across every
# worktree and agent.
#   scripts/with_client_lock.sh cargo run -p cc_client -- --demo canyon
# Waits for a free slot (up to CC_LOCK_WAIT seconds, default 1800) and frees it
# on exit. A slot whose owner process is gone is taken over.
#
# No focus stealing (macOS): the command runs with CC_BACKGROUND=1, so a game built
# from this branch never activates, never shows a window and stays out of the Dock
# (crates/cc_client/src/background.rs). As a fallback for binaries built before
# that, if a cc_client process still becomes the frontmost app, focus is handed
# straight back to the app that was frontmost when the command started.
# CC_ALLOW_FOCUS=1 turns both off, to watch the game in a normal window.
set -u
SLOTS=${CC_CLIENT_SLOTS:-2}
WAIT=${CC_LOCK_WAIT:-1800}
start=$(date +%s)
LOCK=""
while [ -z "$LOCK" ]; do
  for i in $(seq 1 "$SLOTS"); do
    try=/tmp/clawed-command-client.lock.$i
    if mkdir "$try" 2>/dev/null; then LOCK=$try; break; fi
    owner=$(cat "$try/pid" 2>/dev/null || true)
    if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then rm -rf "$try"; fi
  done
  [ -n "$LOCK" ] && break
  if [ $(( $(date +%s) - start )) -ge "$WAIT" ]; then
    echo "with_client_lock: gave up after ${WAIT}s; all $SLOTS slots busy" >&2; exit 75
  fi
  sleep 2
done
echo $$ > "$LOCK/pid"

guard_pid=""
[ "${CC_ALLOW_FOCUS:-0}" != 1 ] && export CC_BACKGROUND=1
if [ "$(uname)" = Darwin ] && [ "${CC_ALLOW_FOCUS:-0}" != 1 ] && command -v lsappinfo >/dev/null; then
  front_bundle() { lsappinfo info -only bundleid "$(lsappinfo front)" 2>/dev/null | sed -n 's/.*="\(.*\)"/\1/p'; }
  front_name() { lsappinfo info -only name "$(lsappinfo front)" 2>/dev/null | sed -n 's/.*="\(.*\)"/\1/p'; }
  home=$(front_bundle)
  case "$home" in ""|*cc_client*) home="" ;; esac
  if [ -n "$home" ]; then
    (
      while kill -0 $$ 2>/dev/null; do
        case "$(front_name)" in
          cc_client*|prelude_harness*) open -b "$home" 2>/dev/null ;;
        esac
        sleep 0.2
      done
    ) &
    guard_pid=$!
  fi
fi

cleanup() { [ -n "$guard_pid" ] && kill "$guard_pid" 2>/dev/null; rm -rf "$LOCK"; }
trap cleanup EXIT INT TERM
"$@"
