# ADR-003: The fork is a submodule

- Status: Accepted
- Date: 2026-11-29

## Context

Talus runs on a fork of Pumpkin, a young Rust Minecraft server. The project needs its own protocol and gameplay patches but wants to follow upstream fixes without carrying a divergent copy of the whole server. The licence check and the fork name are still open and must not block the boundary decision.

## Decision

The Pumpkin fork lives in its own repository and is vendored into Talus as a git submodule at a pinned commit.

- The submodule commit is the single source of the server version; bumps are one pull request with a green regression suite.
- The Minecraft protocol version is pinned in one lock file read by the build and by CI.
- Talus patches are kept small and inventoried, so a bump replays them deliberately rather than merging blindly.
- The fork keeps the upstream licence and publishes its patches. The name stays `pumpkin` in paths and CI until the licence check decides otherwise.
- The built image digest is recorded so a bad bump rolls back in one command.

## Consequences

- A clone must initialize submodules before it builds.
- CI checks out the pinned submodule commit, and the regression suite runs on every bump.
- Upstream churn costs a monthly rebase with a patch inventory.
- Renaming the fork later is a find-and-replace plus a release note, not an architecture change.
