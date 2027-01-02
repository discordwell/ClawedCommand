#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
SSH_HOST="${DEPLOY_SSH_HOST:-ovh2}"
REMOTE_PATH="${DEPLOY_PATH:-/opt/clawed/site/}"

echo "=== ClawedCommand Deploy ==="
ssh -o ConnectTimeout=10 -o BatchMode=yes "$SSH_HOST" true
echo ""

"$SCRIPT_DIR/build.sh"
echo ""

# The downloads folder on the server is filled by hand; leave it alone.
echo ">> Deploying to ${SSH_HOST}:${REMOTE_PATH}"
# The pages last: a page that is there names only files that are there. What only the old pages
# named goes with them.
rsync -avz --exclude='downloads/' --exclude='*.html*' -e "ssh" "$PROJECT_ROOT/dist/" "${SSH_HOST}:${REMOTE_PATH}"
rsync -avz --delete --exclude='downloads/' -e "ssh" "$PROJECT_ROOT/dist/" "${SSH_HOST}:${REMOTE_PATH}"

echo ""
echo "=== Deploy complete ==="
echo "Site: https://clawedcommand.com"
echo "Play: https://clawedcommand.com/play"
