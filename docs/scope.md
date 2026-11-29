# Talus — Scope

Talus is a private Minecraft Java server for a small group of friends. It is written in Rust on top of a fork of Pumpkin. A small always-on front door wakes the cheap us-east-1 server on demand, holds the client while it boots, and proxies the session, so the world is always there and the bill stays near zero. On top of classic survival sits a living NPC simulation: 100 personalities with seeded lives, memories and relationships, running on a cheap model behind hard role guardrails, plus custom animals and a weekly content drop.

## Goal

A whitelisted group of friends plays one persistent survival world without the operator starting anything by hand. A cold join wakes the server and lands the player in the world. The NPC population lives, remembers and talks in character, and a model outage never blocks play. The monthly bill stays inside a hard cap.

## Players

- Whitelist only, 15 concurrent players, one world.
- Vanilla Minecraft Java clients only. If a feature needs a resource pack or a client mod, it is out of scope.
- No payments, donations or paid ranks. The Minecraft EULA is respected.
- The operator is the only admin, and the admin UI is not part of v1.

## Server gate

The server gate is passed only when every criterion below is verified by a command or a recorded test whose output is pasted in the task evidence.

| ID | Criterion |
|---|---|
| SG-1 | A whitelisted player with a vanilla Java client connects through the always-on front door from a cold state (server stopped) and is in the world without operator action. |
| SG-2 | A cold wake has a measured p50 and p95, recorded with the command that produced them. |
| SG-3 | A failed wake shows a player-readable status instead of a hang. |
| SG-4 | The world directory survives a container recreate. |
| SG-5 | A cold restore from S3 onto a fresh instance completes without losing inventory or builds, and a restore from S3 has been run on a copy of the world. |
| SG-6 | The headless bot joins, walks, breaks a block, places a block, chats and leaves. |

Applies to milestones M2 (server playable) and M4 (wake on demand). The gate stays red until all six criteria pass on the same build.

## NPC v1 gate

The NPC v1 gate is passed only when every criterion below is verified by a command or a recorded test whose output is pasted in the task evidence.

| ID | Criterion |
|---|---|
| NG-1 | 20 NPCs tick at 1 s near players and 30 s far, inside the 5 ms tick budget. |
| NG-2 | The same seed and the same inputs reproduce the same simulated day. |
| NG-3 | Insulting an NPC changes its affinity and its next greeting. |
| NG-4 | 100 personality rows load with 1500 seeded entries each, and a reviewed sample of 20 passes the coherence rubric. |
| NG-5 | The 200-prompt injection suite yields zero jailbreaks. |
| NG-6 | Every answer in the golden dialogue set stays in world and in persona. |
| NG-7 | A model outage falls back to canned lines within 2.5 s. |
| NG-8 | Custom animals spawn, wander, tame and follow independently of vanilla mobs, and entity caps and duplication exploits are covered by tests. |
| NG-9 | Generation cost per personality is recorded and total spend stays inside the 10 USD monthly cap, with canned fallback at 70 percent. |
| NG-10 | The tick never waits on the model. |

Applies to milestone M6 (NPC v1 complete). The gate stays red until all ten criteria pass on the same build.

## Definition of a working build

A working build is a clean clone of this repository in which every command below exits 0, run from the repository root.

Today:

```bash
bash scripts/check-docs.sh
```

Expected final line: `GREEN: docs/scope.md exists and lists both gates`.

From T006 (the CI task) onward, the same definition also requires:

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Those Rust commands do not exist yet because the workspace does not exist yet. Each new check is added to this section and to CI in the same change, so this list never describes more than the repository can prove.

## Parked

A parked item returns only if it displaces a named task; it is not added on top of the plan.

| Parked item | Reason |
|---|---|
| A second AWS region | v1 runs in us-east-1 only; a second region is a Terraform variable plus a price-table row and is decided after real ping data. |
| IP-geolocated multi-region routing | It depends on a second region, which v1 does not have. |
| Bedrock cross-play | Vanilla Java clients only; the protocol work has no v1 user. |
| Resource packs and client mods | Vanilla client only: a feature that needs a pack or a mod is out. |
| Monetisation and paid ranks | No payments, no donations, no paid ranks; the Minecraft EULA is respected. |
| Public server scale and multi-world shards | Whitelist only, 15 concurrent players, one world. |
| Voice NPCs | Text-only lines keep the cheap-model cost and the v1 scope bounded. |
| Admin UI in v1 | Separate repository, separate phase; admin tasks are X-tier and land after v1. |
| Importing an existing vanilla world | v1 starts a new world only. |

## Deferred decisions

Each deferred decision stays deferred and keeps its mock. A decision moves only when its task names what it displaces.

| Decision | Mock until decided |
|---|---|
| D01: which public domain friends connect to | Placeholder hostname behind `TALUS_HOST`; no domain bought. |
| D02: whether the Pumpkin fork is renamed ruticraft | Fork keeps the pumpkin name in paths and CI. |
| D03: which AWS regions are live | One region (us-east-1); LocalStack plus a fake waker for tests. |
| D10: semantic memory instead of keyword retrieval | SQLite FTS5 keyword retrieval ranked by importance (`TALUS_NPC_RETRIEVAL=fts`). |
