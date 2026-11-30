# E2E scenario timings

Scripted bot against the content crate (no live server). Measured in `rust:1.97-bookworm` Docker, debug build, already compiled.

Run: `cargo test --manifest-path tests/e2e/Cargo.toml`

| Scenario | Wall time, 3 runs (ms, includes cargo startup) | Test time reported by cargo (s) |
|---|---|---|
| full_run | 310, 287, 274 | 0.02 |
| death_mid_quest | 296, 282, 288 | 0.02 |
| restart_mid_quest | 297, 294, 286 | 0.03 |
