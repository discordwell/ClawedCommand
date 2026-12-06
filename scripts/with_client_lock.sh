#!/usr/bin/env bash
# Run a command while holding the machine-wide game-client lock, so at most one
# ClawedCommand client runs at a time across every worktree and agent.
#   scripts/with_client_lock.sh cargo run -p cc_client -- --demo canyon
# Waits for the lock (up to CC_LOCK_WAIT seconds, default 1800) and frees it on
# exit. A lock whose owner process is gone is taken over.
set -u
LOCK=/tmp/clawed-command-client.lock
WAIT=${CC_LOCK_WAIT:-1800}
start=$(date +%s)
while ! mkdir "$LOCK" 2>/dev/null; do
  owner=$(cat "$LOCK/pid" 2>/dev/null || true)
  if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then
    rm -rf "$LOCK"; continue
  fi
  if [ $(( $(date +%s) - start )) -ge "$WAIT" ]; then
    echo "with_client_lock: gave up after ${WAIT}s; held by pid ${owner:-?}" >&2; exit 75
  fi
  sleep 2
done
echo $$ > "$LOCK/pid"
trap 'rm -rf "$LOCK"' EXIT INT TERM
"$@"
