#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
scope_doc="$repo_root/docs/scope.md"

if [ ! -f "$scope_doc" ]; then
  echo "RED: docs/scope.md is missing" >&2
  exit 1
fi

required_headings=(
  "## Server gate"
  "## NPC v1 gate"
)

missing=0
for heading in "${required_headings[@]}"; do
  if ! grep -qF -- "$heading" "$scope_doc"; then
    echo "RED: docs/scope.md does not list '$heading'" >&2
    missing=1
  fi
done

if [ "$missing" -ne 0 ]; then
  exit 1
fi

echo "GREEN: docs/scope.md exists and lists both gates"
