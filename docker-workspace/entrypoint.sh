#!/usr/bin/env bash
set -euo pipefail

config=/pumpkin/pumpkin.toml
motd="${TALUS_MOTD:-Talus}"
difficulty="${TALUS_DIFFICULTY:-Normal}"
online_mode="${TALUS_ONLINE_MODE:-true}"
view_distance="${TALUS_VIEW_DISTANCE:-16}"
max_players="${TALUS_MAX_PLAYERS:-15}"
whitelist="${TALUS_WHITELIST:-true}"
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

require_bool TALUS_ONLINE_MODE "$online_mode"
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

case "$log_level" in
  trace|debug|info|warn|error|off) ;;
  *)
    echo "invalid TALUS_LOG_LEVEL: $log_level" >&2
    exit 1
    ;;
esac

escaped_motd="${motd//\\/\\\\}"
escaped_motd="${escaped_motd//\"/\\\"}"

cat > "$config" <<EOF
default_difficulty = "$difficulty"
white_list = $whitelist
enforce_whitelist = $whitelist

[networking.java]
motd = "$escaped_motd"
online_mode = $online_mode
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

exec /usr/local/bin/pumpkin
