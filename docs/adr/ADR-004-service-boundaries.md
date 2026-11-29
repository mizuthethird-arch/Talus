# ADR-004: Service boundaries

- Status: Accepted
- Date: 2026-11-29

## Context

Game, simulation, dialogue and the wake front door run on one small host to keep cost near zero. They have different failure modes: the game tick must never stall, the model is slow and can fail, and the front door is the only thing a player reaches directly. Without explicit boundaries these would collapse into one blocking process.

## Decision

Four services with explicit boundaries, deployed together with Docker Compose on one host.

- **Game server** owns the world state and the tick. It never waits on the dialogue service or the model.
- **Simulation** advances NPC needs, schedules, memories and relationships; it reads and writes only through the world volume and the lease registry.
- **Dialogue** is asynchronous: a request has a timeout, a model outage falls back to canned lines, and its result is delivered without blocking the tick.
- **Front door** is the only public entry point. It performs the whitelist check, wakes the server, holds the client while it boots and proxies the session. Every other service is reachable only on the private network.
- No service stores state outside the world volume or the lease registry.
- Contracts between services are versioned, and a change is additive unless an ADR says otherwise.

## Consequences

- Latency budgets are explicit: the tick budget and the dialogue fallback deadline are separate limits.
- Each service can be tested against a mock: a canned dialogue responder and a local AWS mock.
- A model outage degrades conversation, not play.
- Any new public port or new state store requires a new ADR.
