#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
entrypoint="$repo_root/docker-workspace/entrypoint.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fail() {
  echo "RED: $*" >&2
  exit 1
}

missing_error="$work/missing-motd.err"
if TALUS_PUMPKIN_BIN=/bin/true TALUS_CONFIG_PATH="$work/missing-motd.toml" \
  env -u TALUS_MOTD bash "$entrypoint" >/dev/null 2>"$missing_error"; then
  fail "the entrypoint accepted an unset TALUS_MOTD"
fi
grep -qF "TALUS_MOTD" "$missing_error" || fail "the missing-key error does not name TALUS_MOTD"

config="$work/pumpkin.toml"
TALUS_PUMPKIN_BIN=/bin/true TALUS_CONFIG_PATH="$config" \
  TALUS_MOTD='Talus\nA private survival world' bash "$entrypoint" >/dev/null

grep -qF 'motd = "Talus\nA private survival world"' "$config" || fail "the MOTD is not two lines in the generated config"
grep -qF 'white_list = true' "$config" || fail "white_list is not enabled"
grep -qF 'enforce_whitelist = true' "$config" || fail "enforce_whitelist is not enabled"
grep -qF 'spawn_protection = 16' "$config" || fail "spawn protection is not the default 16"
grep -qF 'view_distance = 16' "$config" || fail "view distance is not the default 16"
grep -qF 'default_difficulty = "Normal"' "$config" || fail "difficulty is not the default Normal"

echo "GREEN: missing TALUS_MOTD fails fast by name; config has the two-line MOTD and the survival defaults"
