# Restore drill

Run from the `Talus` folder, with Docker running:

    bash crates/ops/tests/restore_drill.sh

Run it before launch and after every schema change. It restores the latest snapshot in a clean container (no network, read-only, non-root).

Restore command: `talus-ops restore <mock-s3-folder> <snapshots.jsonl> <new-world-folder>`.
It picks the newest row of `snapshots.jsonl` (`ops.snapshots`) and never falls back to an older one.
The destination must not exist; its parent folder must. If a restore is killed, delete `<new-world-folder>.partial` before retrying.

## Limits

- S3 is a mock folder store (`crates/ops/tests/mock_s3`); real S3 is not proven.
- The world is a fake fixture: one inventory file and five build files of 8 KiB random bytes. It does not prove that a game server loads the restored world, or timings for a real world.

## Record: 2026-11-30, passed

Docker 29.9.2, image `rust:1.97-bookworm`, warm build cache. Output without Cargo lines:

    uploaded snapshot 1796071694421477348
    uploaded snapshot 1796071694703294358
    restored snapshot 1796071694703294358
    PASS inventory
    PASS five builds and every file match exactly
    restore failed: downloaded file does not match the manifest: region/build-5.mca
    PASS corrupted snapshot rejected, no files left
    PASS drill: seed 3s, clean restore 2s, corrupted check 2s
