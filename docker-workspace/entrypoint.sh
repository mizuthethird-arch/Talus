#!/usr/bin/env bash
set -euo pipefail

config="${TALUS_CONFIG_PATH:-/pumpkin/pumpkin.toml}"
pumpkin_bin="${TALUS_PUMPKIN_BIN:-/usr/local/bin/pumpkin}"

if [ -z "${TALUS_MOTD:-}" ]; then
  echo "missing required environment variable: TALUS_MOTD" >&2
  exit 1
fi
motd="$TALUS_MOTD"

difficulty="${TALUS_DIFFICULTY:-Normal}"
gamemode="${TALUS_GAMEMODE:-Survival}"
online_mode="${TALUS_ONLINE_MODE:-true}"
encryption="${TALUS_ENCRYPTION:-true}"
view_distance="${TALUS_VIEW_DISTANCE:-16}"
max_players="${TALUS_MAX_PLAYERS:-15}"
whitelist="${TALUS_WHITELIST:-true}"
spawn_protection="${TALUS_SPAWN_PROTECTION:-16}"
log_level="${TALUS_LOG_LEVEL:-info}"

require_bool() {
  case "$2" in
    true|false) ;;
    *)
      echo "invalid $1: $2 (expected true or false)" >&2
      exit 1
      ;;
  esac
}

case "$difficulty" in
  Peaceful|Easy|Normal|Hard) ;;
  *)
    echo "invalid TALUS_DIFFICULTY: $difficulty (expected Peaceful, Easy, Normal or Hard)" >&2
    exit 1
    ;;
esac

case "$gamemode" in
  Survival|Creative|Adventure|Spectator) ;;
  *)
    echo "invalid TALUS_GAMEMODE: $gamemode (expected Survival, Creative, Adventure or Spectator)" >&2
    exit 1
    ;;
esac

require_bool TALUS_ONLINE_MODE "$online_mode"
require_bool TALUS_ENCRYPTION "$encryption"
require_bool TALUS_WHITELIST "$whitelist"

case "$view_distance" in
  ''|*[!0-9]*)
    echo "invalid TALUS_VIEW_DISTANCE: $view_distance" >&2
    exit 1
    ;;
esac
if [ "$view_distance" -lt 2 ] || [ "$view_distance" -gt 64 ]; then
  echo "invalid TALUS_VIEW_DISTANCE: $view_distance (2 to 64)" >&2
  exit 1
fi

case "$max_players" in
  ''|*[!0-9]*)
    echo "invalid TALUS_MAX_PLAYERS: $max_players" >&2
    exit 1
    ;;
esac

case "$spawn_protection" in
  ''|*[!0-9]*)
    echo "invalid TALUS_SPAWN_PROTECTION: $spawn_protection" >&2
    exit 1
    ;;
esac

case "$log_level" in
  trace|debug|info|warn|error|off) ;;
  *)
    echo "invalid TALUS_LOG_LEVEL: $log_level" >&2
    exit 1
    ;;
esac

motd_with_newlines="${motd//\\n/$'\n'}"
escaped_motd="${motd_with_newlines//\\/\\\\}"
escaped_motd="${escaped_motd//\"/\\\"}"
escaped_motd="${escaped_motd//$'\n'/\\n}"

cat > "$config" <<EOF
default_difficulty = "$difficulty"
default_gamemode = "$gamemode"
white_list = $whitelist
enforce_whitelist = $whitelist
spawn_protection = $spawn_protection

[networking.java]
motd = "$escaped_motd"
online_mode = $online_mode
encryption = $encryption
view_distance = $view_distance
max_players = $max_players

[logging]
level = "$log_level"
color = false

[networking.bedrock]
enabled = false

[telemetry]
enabled = false

[update_checker]
enabled = false
EOF

# T086: ship the baked combat-plugin wasm into the writable plugins folder.
# /pumpkin is the talus-world volume (read_only rootfs otherwise); the image
# copy lives outside it at /opt/talus/plugins (root-owned, read-only).
# The loader cache is content-hash keyed (pumpkin-wasm-host/src/runtime.rs:370),
# so a replaced wasm simply gets a new cache entry; no cache clearing needed.
# The -f guard keeps the entrypoint runnable on a host (test-config.sh) where
# no baked plugin exists; test-plugin-loaded.sh is the production gate.
plugin_src="/opt/talus/plugins/combat-plugin.wasm"
plugin_dir="/pumpkin/plugins"
if [[ -f "$plugin_src" ]]; then
  mkdir -p "$plugin_dir"
  cp "$plugin_src" "$plugin_dir/combat-plugin.wasm"
  chmod 644 "$plugin_dir/combat-plugin.wasm"
fi

exec "$pumpkin_bin"
