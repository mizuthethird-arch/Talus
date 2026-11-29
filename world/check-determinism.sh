#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
config="$repo_root/config/worldgen.toml"
work_root="${TALUS_WORLDGEN_ROOT:-$(cd "$repo_root/.." && pwd)/talus-worldgen-test}"
bot_target="${TALUS_BOT_TARGET:-$(cd "$repo_root/.." && pwd)/talus-bot-target}"
image="talus-pumpkin:0.2.2-26.3-26.60"
rust_image="rust:1.97-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97"
network="talus-worldgen"

fail() {
  echo "RED: $*" >&2
  exit 1
}

if ! command -v mkfifo >/dev/null 2>&1; then
  fail "run this script from a Linux shell (WSL); mkfifo is required"
fi
if [ ! -f "$config" ]; then
  fail "config/worldgen.toml is missing"
fi
seed="$(grep -E '^seed = ' "$config" | head -1 | cut -d'"' -f2)"
[ -n "$seed" ] || fail "config/worldgen.toml has no seed"

mkdir -p "$work_root"

docker network create "$network" >/dev/null 2>&1 || true

cleanup() {
  local name
  for name in wg-run1 wg-run2 wgbot-run1 wgbot-run2; do
    docker unpause "$name" >/dev/null 2>&1 || true
    docker stop "$name" >/dev/null 2>&1 || true
  done
}
cleanup

if [ ! -x "$bot_target/debug/talus-bot" ]; then
  docker run --rm -v "$repo_root":/work -v "$bot_target":/target -w /work \
    -e CARGO_TARGET_DIR=/target "$rust_image" cargo build -q -p talus-bot
fi

generate() {
  local name="$1" dir="$work_root/$1" server="wg-$1" bot="wgbot-$1"
  local fifo="/tmp/$server.fifo" server_pid
  rm -rf "$dir"
  mkdir -p "$dir"
  cat > "$dir/pumpkin.toml" <<EOF
seed = "$seed"
white_list = false
enforce_whitelist = false
spawn_protection = 0

[networking.java]
online_mode = false
encryption = false
motd = "Talus"

[networking.bedrock]
enabled = false

[telemetry]
enabled = false

[update_checker]
enabled = false
EOF

  rm -f "$fifo"
  mkfifo "$fifo"
  docker run -i --rm --name "$server" --network "$network" -v "$dir":/pumpkin "$image" \
    < "$fifo" > "$dir/server.log" 2>&1 &
  server_pid=$!
  exec {server_fd}> "$fifo"

  for _ in $(seq 1 60); do
    docker logs "$server" 2>&1 | grep -q "Server is now running" && break
    sleep 1
  done
  docker run -d --rm --name "$bot" --network "$network" -v "$bot_target":/target \
    -w /target/debug "$rust_image" ./talus-bot "$server" 25565 >/dev/null
  for _ in $(seq 1 600); do
    docker logs "$server" 2>&1 | grep -q "joined the game" && break
    sleep 0.2
  done
  docker pause "$bot" >/dev/null 2>&1 || fail "$name: the bot exited before it could be paused"

  echo "stop" >&$server_fd
  exec {server_fd}>&-

  wait "$server_pid" || true
  docker stop "$bot" >/dev/null 2>&1 || true
  rm -f "$fifo"

  python3 "$repo_root/world/spawn.py" "$dir/world/level.dat" > "$dir/spawn.txt"
}

generate run1
generate run2

spawn1="$(cat "$work_root/run1/spawn.txt")"
spawn2="$(cat "$work_root/run2/spawn.txt")"
echo "spawn run1: $spawn1"
echo "spawn run2: $spawn2"
[ "$spawn1" = "$spawn2" ] || fail "spawn differs: $spawn1 vs $spawn2"

cd "$repo_root/docker-workspace"
docker compose down >/dev/null 2>&1 || true
docker compose up -d >/dev/null
for _ in $(seq 1 60); do
  docker compose exec -T pumpkin test -f /pumpkin/world/level.dat 2>/dev/null && break
  sleep 2
done
docker compose exec -T pumpkin test -f /pumpkin/world/level.dat || fail "no world before the restart"
docker compose down >/dev/null 2>&1 || true
docker compose up -d >/dev/null
for _ in $(seq 1 60); do
  docker compose exec -T pumpkin test -f /pumpkin/world/level.dat 2>/dev/null && break
  sleep 2
done
if docker compose logs --tail 200 2>&1 | grep -q "creating a new world"; then
  fail "the world was recreated after docker compose down/up"
fi
docker compose exec -T pumpkin test -f /pumpkin/world/level.dat || fail "the world is missing after docker compose down/up"
docker compose down >/dev/null 2>&1 || true

echo "GREEN: same spawn ($spawn1) and the world survived docker compose down/up"
