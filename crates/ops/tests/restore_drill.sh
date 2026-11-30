#!/usr/bin/env bash
# Run from the Talus folder: bash crates/ops/tests/restore_drill.sh
set -euo pipefail
export MSYS_NO_PATHCONV=1

IMAGE="rust:1.97-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97"
SOURCE="$(pwd -W 2>/dev/null || pwd)"
DRILL="talus-restore-drill-$$"
trap 'docker volume rm "$DRILL" >/dev/null' EXIT
docker volume create "$DRILL" >/dev/null
started=$(date +%s)

# Fixture data is fake. The world stays in this container, so the clean one never sees it.
docker run --rm -i -v "$SOURCE:/work:ro" -v "$DRILL:/drill" -v talus-ops-target:/target \
  -v talus-ops-cargo:/usr/local/cargo/registry -e CARGO_TARGET_DIR=/target -w /work "$IMAGE" bash -seu <<'SEED'
cargo build --locked -p talus-ops --bin talus-ops --example drill_seed
cp /target/debug/talus-ops /drill/
mkdir -p /tmp/world/playerdata /tmp/world/region
inventory=/tmp/world/playerdata/00000000-0000-0000-0000-000000000001.dat
echo 'inventory: dirt 1' > "$inventory"
for build in 1 2 3 4; do head -c 8192 /dev/urandom > "/tmp/world/region/build-$build.mca"; done
/target/debug/examples/drill_seed /tmp/world /tmp/warm /drill/mock-s3
printf 'inventory: diamond_pickaxe 1, torch 64, bread 12\n' > "$inventory"
head -c 8192 /dev/urandom > /tmp/world/region/build-5.mca
/target/debug/examples/drill_seed /tmp/world /tmp/warm /drill/mock-s3
cp /tmp/warm/snapshots.jsonl /drill/
(cd /tmp/world && find . -type f -print0 | sort -z | xargs -0 sha256sum) > /drill/expected.sha256
SEED
seeded=$(date +%s)

clean() {
  docker run --rm -i --network none --user 10001:10001 --cap-drop ALL \
    --security-opt no-new-privileges --read-only --tmpfs /tmp -v "$DRILL:/drill:ro" "$IMAGE" bash -seu
}

clean <<'RESTORE'
/drill/talus-ops restore /drill/mock-s3 /drill/snapshots.jsonl /tmp/restored
cd /tmp/restored
grep -qx 'inventory: diamond_pickaxe 1, torch 64, bread 12' playerdata/00000000-0000-0000-0000-000000000001.dat
echo 'PASS inventory'
[ "$(find region -name 'build-*.mca' | wc -l)" -eq 5 ]
find . -type f -print0 | sort -z | xargs -0 sha256sum | diff /drill/expected.sha256 -
echo 'PASS five builds and every file match exactly'
RESTORE
restored=$(date +%s)

# The store is read-only, so a copy is corrupted.
clean <<'CORRUPT'
cp -r /drill/mock-s3 /tmp/store
newest=$(ls /tmp/store/snapshots | sort -n | tail -1)
echo 'corrupted' >> "/tmp/store/snapshots/$newest/files/region/build-5.mca"
mkdir /tmp/out
if /drill/talus-ops restore /tmp/store /drill/snapshots.jsonl /tmp/out/restored 2> /tmp/error; then
  echo 'FAIL corrupted snapshot was restored'; exit 1
fi
cat /tmp/error
grep -qx 'restore failed: downloaded file does not match the manifest: region/build-5.mca' /tmp/error
[ -z "$(ls -A /tmp/out)" ]
echo 'PASS corrupted snapshot rejected, no files left'
CORRUPT
rejected=$(date +%s)

echo "PASS drill: seed $((seeded - started))s, clean restore $((restored - seeded))s, corrupted check $((rejected - restored))s"
