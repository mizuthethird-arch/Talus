#!/usr/bin/env bash
set -euo pipefail

SCRIPT="$(dirname "${BASH_SOURCE[0]}")/build-pumpkin.sh"

line=$(grep -E '^\s*cargo build' "$SCRIPT" || true)
if [[ -z "$line" ]]; then
  echo "FAIL: no cargo build line in build-pumpkin.sh" >&2
  exit 1
fi

if [[ ! "$line" =~ --features[[:space:]=]+plugin-v0_2([[:space:]]|$) ]]; then
  echo "FAIL: plugin-v0_2 not enabled ('$line')" >&2
  exit 1
fi

if [[ "$line" != *"--release"* || "$line" != *"-p pumpkin"* ]]; then
  echo "FAIL: release pumpkin build changed ('$line')" >&2
  exit 1
fi

echo "PASS: $line"
