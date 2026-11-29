#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
config="$repo_root/config/worldgen.toml"
work_root="${TALUS_WORLDGEN_ROOT:-$(cd "$repo_root/.." && pwd)/talus-worldgen-test}"
bot_target="${TALUS_BOT_TARGET:-$(cd "$repo_root/.." && pwd)/talus-bot-target}"
image="talus-pumpkin:0.2.2-26.3-26.60"
rust_image="rust:1.97-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97"
network="talus-worldgen"

offsets=("0 -1 0" "2 -1 2" "-4 -1 -3" "6 -1 -6" "-8 -1 8" "10 -1 -10")
candidates=(
  air stone deepslate cobbled_deepslate dirt coarse_dirt grass_block podzol mud clay
  sand red_sand gravel water lava bedrock andesite diorite granite tuff calcite
  snow_block ice oak_log spruce_log birch_log oak_leaves spruce_leaves short_grass fern
  coal_ore iron_ore copper_ore sandstone
)

fail() {
  echo "RED: $*" >&2
  exit 1
}

if [ ! -f "$config" ]; then
  fail "config/worldgen.toml is missing"
fi
seed="$(grep -E '^seed = ' "$config" | head -1 | cut -d'"' -f2)"
[ -n "$seed" ] || fail "config/worldgen.toml has no seed"

mkdir -p "$work_root"
docker network create "$network" >/dev/null 2>&1 || true

if [ ! -x "$bot_target/debug/talus-bot" ]; then
  docker run --rm -v "$repo_root":/work -v "$bot_target":/target -w /work \
    -e CARGO_TARGET_DIR=/target "$rust_image" cargo build -q -p talus-bot
fi

generate() {
  local name="$1" dir="$work_root/$1" server="wg-$1" bot="wgbot-$1" player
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

  docker run -di --rm --name "$server" --network "$network" -v "$dir":/pumpkin "$image" >/dev/null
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
  docker pause "$bot" >/dev/null

  player="$(docker logs "$server" 2>&1 | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' \
    | grep "joined the game" | tail -1 | awk '{print $3}')"
  [ -n "$player" ] || fail "$name: could not read the bot name from the server log"

  echo "data get entity $player Pos" | docker attach "$server" >/dev/null 2>&1 || true
  local position
  position="$(docker logs "$server" 2>&1 | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' \
    | grep "following entity data" | tail -1 \
    | grep -oE '\-?[0-9]+(\.[0-9]+)?d' | tr -d 'd' | tr '\n' ' ')"
  [ -n "$position" ] || fail "$name: could not read the player position"
  read -r px py pz <<< "$position"
  local sx sy sz
  sx="$(awk -v v="$px" 'BEGIN { printf "%d", (v >= 0 ? v : v - 1) }')"
  sy="$(awk -v v="$py" 'BEGIN { printf "%d", (v >= 0 ? v : v - 1) }')"
  sz="$(awk -v v="$pz" 'BEGIN { printf "%d", (v >= 0 ? v : v - 1) }')"

  : > "$dir/queries.txt"
  for off in "${offsets[@]}"; do
    read -r dx dy dz <<< "$off"
    for candidate in "${candidates[@]}"; do
      echo "fill $((sx + dx)) $((sy + dy)) $((sz + dz)) $((sx + dx)) $((sy + dy)) $((sz + dz)) minecraft:$candidate replace minecraft:$candidate" >> "$dir/queries.txt"
    done
  done
  { cat "$dir/queries.txt"; sleep 2; echo "stop"; } | docker attach "$server" >/dev/null 2>&1 || true

  for _ in $(seq 1 60); do
    docker ps --format '{{.Names}}' | grep -qx "$server" || break
    sleep 1
  done
  docker unpause "$bot" >/dev/null 2>&1 || true
  docker stop "$bot" >/dev/null 2>&1 || true

  docker logs "$server" 2>&1 | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' \
    | grep -E '^(Successfully filled|No blocks were filled|That position is not loaded)' \
    > "$dir/results.txt"

  python3 "$repo_root/world/spawn.py" "$dir/world/level.dat" > "$dir/spawn.txt"
  echo "$px $py $pz" > "$dir/player.txt"
}

report_samples() {
  python3 - "$1" "$2" <<'PY'
import sys

offset_count = 6
candidate_count = 34


def load(directory, offset_count, candidate_count):
    with open(f"{directory}/results.txt") as results:
        lines = [line.strip() for line in results if line.strip()]
    if len(lines) != offset_count * candidate_count:
        raise SystemExit(f"RED: {directory} has {len(lines)} results, expected {offset_count * candidate_count}")
    matched = []
    for offset in range(offset_count):
        block = "unknown"
        for index in range(candidate_count):
            if lines[offset * candidate_count + index].startswith("Successfully filled"):
                block = candidates[index]
                break
        matched.append(block)
    return matched


candidates = [
    "air", "stone", "deepslate", "cobbled_deepslate", "dirt", "coarse_dirt",
    "grass_block", "podzol", "mud", "clay", "sand", "red_sand", "gravel", "water",
    "lava", "bedrock", "andesite", "diorite", "granite", "tuff", "calcite",
    "snow_block", "ice", "oak_log", "spruce_log", "birch_log", "oak_leaves",
    "spruce_leaves", "short_grass", "fern", "coal_ore", "iron_ore", "copper_ore",
    "sandstone",
]

run1, run2 = sys.argv[1], sys.argv[2]
samples1 = load(run1, offset_count, candidate_count)
samples2 = load(run2, offset_count, candidate_count)
equal = True
for index, (a, b) in enumerate(zip(samples1, samples2)):
    status = "equal" if a == b else "DIFF"
    if a != b:
        equal = False
    print(f"sample {index}: run1={a} run2={b} {status}")
sys.exit(0 if equal else 1)
PY
}

generate run1
generate run2

spawn1="$(cat "$work_root/run1/spawn.txt")"
spawn2="$(cat "$work_root/run2/spawn.txt")"
echo "spawn run1: $spawn1"
echo "spawn run2: $spawn2"
[ "$spawn1" = "$spawn2" ] || fail "spawn differs: $spawn1 vs $spawn2"

report_samples "$work_root/run1" "$work_root/run2" || fail "sampled block states differ"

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

echo "GREEN: same spawn ($spawn1), same sampled block states, and the world survived docker compose down/up"
