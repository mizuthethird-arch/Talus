#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target_dir="${TALUS_BUILD_TARGET:-$(cd "$repo_root/.." && pwd)/talus-build-target}"
artifacts="$repo_root/docker-workspace/artifacts"

mkdir -p "$target_dir" "$artifacts"

docker run --rm \
  -v "$repo_root":/work \
  -v "$target_dir":/target \
  -w /work/pumpkin \
  -e CARGO_TARGET_DIR=/target \
  -e CARGO_BUILD_JOBS=1 \
  rust:1.97-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97 \
  cargo build --release -p pumpkin --features plugin-v0_2

cp "$target_dir/release/pumpkin" "$artifacts/pumpkin"
