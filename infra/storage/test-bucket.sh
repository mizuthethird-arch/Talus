#!/usr/bin/env bash
# Runs retention and verification on a mock test bucket. Run from the Talus folder: bash infra/storage/test-bucket.sh
set -euo pipefail
export MSYS_NO_PATHCONV=1

IMAGE="rust:1.97-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97"
SOURCE="$(pwd -W 2>/dev/null || pwd)"

docker run --rm -i -v "$SOURCE:/work:ro" -v talus-ops-target:/target \
  -v talus-ops-cargo:/usr/local/cargo/registry -e CARGO_TARGET_DIR=/target -w /work "$IMAGE" bash -seu <<'RUN'
cargo build -q --locked -p talus-ops --bin talus-ops --example drill_seed
mkdir -p /tmp/world
for save in 1 2 3; do
  echo "save $save" > /tmp/world/level.dat
  /target/debug/examples/drill_seed /tmp/world /tmp/warm /tmp/bucket
done
ops=/target/debug/talus-ops
records=/tmp/warm/snapshots.jsonl

$ops retain /tmp/bucket "$records"
cat /tmp/bucket/.expired-tags
[ "$(wc -l < /tmp/bucket/.expired-tags)" -eq 2 ]
$ops verify /tmp/bucket "$records" /tmp/scratch

newest=$(ls /tmp/bucket/snapshots | sort -n | tail -1)
echo corrupted >> "/tmp/bucket/snapshots/$newest/files/level.dat"
if $ops verify /tmp/bucket "$records" /tmp/scratch 2> /tmp/alert; then
  echo 'FAIL corrupted snapshot passed verification'; exit 1
fi
cat /tmp/alert
grep -qx "ALERT snapshot $newest: downloaded file does not match the manifest: level.dat" /tmp/alert
echo 'PASS retention and verification on the test bucket'
RUN
