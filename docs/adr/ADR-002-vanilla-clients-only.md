# ADR-002: Vanilla clients only

- Status: Accepted
- Date: 2026-11-29

## Context

Friends connect with unmodified Minecraft Java clients. Distributing a resource pack or asking players to install a client mod adds a support burden, a version coupling and a redistribution question the project does not want. Bedrock cross-play is parked.

## Decision

The server speaks the pinned vanilla Minecraft Java protocol, and every feature works for an unmodified client.

- No resource pack, no client mod, no Bedrock client, in or after v1.
- A feature that needs a pack or a mod is out of scope; it does not enter the backlog.
- Content is delivered through server-side behaviour and the vanilla protocol only.
- The Minecraft version is pinned in exactly one lock file and bumped only with a green regression suite.
- The protocol is exercised by the headless bot in CI and by a real vanilla client before a gate is marked green.

## Consequences

- The client version is a hard compatibility boundary; server features cannot assume a modded client.
- UI is limited to what vanilla clients render, such as chat, written books, boss bars and titles.
- Custom content must reuse vanilla entities and server-side mechanics rather than client assets.
- Packs, mods and Bedrock cross-play require a new ADR that supersedes this one.
