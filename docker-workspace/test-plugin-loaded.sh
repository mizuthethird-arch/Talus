#!/usr/bin/env bash
set -euo pipefail

CONTAINER="${1:-talus-pumpkin-1}"

started=$(docker inspect --format '{{.State.StartedAt}}' "$CONTAINER")
logs=$(docker logs --since "$started" "$CONTAINER" 2>&1)
if ! grep -qF "Loaded combat-plugin" <<<"$logs"; then
  echo "FAIL: no 'Loaded combat-plugin' line in logs of $CONTAINER since $started" >&2
  exit 1
fi

echo "PASS: combat-plugin loaded in $CONTAINER (logs since $started)"