# ADR-001: One world, one server

- Status: Accepted
- Date: 2026-11-29

## Context

Talus is one persistent survival world for a whitelisted group of up to 15 concurrent players. The operator wants the world to be always available while the bill stays near zero, so the game server stops when idle and wakes on demand. A world written by two server processes at once is corrupt, and the project explicitly parks multi-world shards and a second concurrent world.

## Decision

Exactly one world volume is served by exactly one game server process at a time.

- The world state lives in the world volume. No other store holds game state.
- A server acquires the lease before it writes to the world, and releases it on clean shutdown. The lease registry holds only the lease and the instance registry, never game state.
- A server that cannot acquire the lease refuses to start instead of waiting or force-taking it.
- Snapshots are taken from the leased writer only.
- A second concurrent world and multi-world shards stay parked.

## Consequences

- Player count is bounded by one server and the contract in the scope document: 15 concurrent players.
- Wakes and handoffs serialize: a new server starts only after the previous writer released or lost its lease.
- Any future multi-world or shard work requires a new ADR that supersedes this one, and it must name the tasks it displaces.
