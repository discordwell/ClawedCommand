#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
SSH_HOST="${DEPLOY_SSH_HOST:-ovh2}"
REMOTE_PATH="${DEPLOY_PATH:-/opt/clawed/site/}"
REBOOT_SCRIPT="${HOME}/Projects/shared/reboot-vps.sh"

# SSH kicker: test connectivity, reboot via OVH API if unreachable
ensure_ssh() {
  if ssh -o ConnectTimeout=10 -o BatchMode=yes "$SSH_HOST" "true" 2>/dev/null; then
    return 0
  fi
  echo "SSH unreachable — kicking server via OVH API..."
  if [[ -x "$REBOOT_SCRIPT" ]]; then
    "$REBOOT_SCRIPT" ovh2 --wait
  else
    echo "ERROR: reboot script not found: $REBOOT_SCRIPT" >&2
    exit 1
  fi
}

echo "=== ClawedCommand Deploy ==="
ensure_ssh
echo ""

"$SCRIPT_DIR/build.sh"
echo ""

# The downloads folder on the server is filled by hand; leave it alone.
echo ">> Deploying to ${SSH_HOST}:${REMOTE_PATH}"
rsync -avz --delete \
  --exclude='downloads/' \
  -e "ssh" \
  "$PROJECT_ROOT/dist/" \
  "${SSH_HOST}:${REMOTE_PATH}"

echo ""
echo "=== Deploy complete ==="
echo "Site: https://clawedcommand.com"
echo "Play: https://clawedcommand.com/play"
