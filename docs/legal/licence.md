# Fork licence and EULA record

- Status: Recorded 2026-11-29
- Scope: the Pumpkin fork, the Minecraft EULA, and the `ruticraft` name
- This is a project record, not legal advice. Items marked **to confirm** are unverified and need the upstream licence text or a lawyer.

## Fork licence obligations

Source: the project compliance line "the Pumpkin fork keeps its upstream licence and our patches are published in the repo", and the scope document. The upstream licence text is not vendored yet and network access is not available, so the licence identifier and its exact clauses are **to confirm**.

What the project commits to today:

| Obligation | Status |
|---|---|
| Keep the upstream licence and copyright notices with the fork | **to confirm** which licence and which files |
| Publish the fork's modifications in the repository | Project rule (compliance line C01) |
| Do not relicense the fork or remove upstream notices | **to confirm** (licence-dependent) |
| Ship a notice or attribution file if the licence requires one | **to confirm** |
| Confirm the fork may use the upstream project name | **to confirm** |

What this means for the build:

- The licence file and notices travel with the fork submodule.
- Talus keeps its patches in the repository, so a source-availability requirement, if the licence has one, is met by construction.
- Any distributed image or source archive carries the same licence and notices as the fork.

## Minecraft EULA constraints

Source: project compliance line C02, "No paid access, no redistribution of Mojang assets, whitelist only", and the scope document. The current EULA text is not available offline, so its exact clauses are **to confirm**. The constraints below are the project's own stricter rules plus the standard prohibition the project relies on.

- No paid access. The server is private and whitelist-only, with no payments, donations or paid ranks.
- No redistribution of Mojang assets. The server never ships or repackages Minecraft client or server assets; players connect with their own vanilla client.
- No monetisation of any kind in v1. This is stricter than the EULA question and is a locked project decision.
- Custom content is server-side behaviour and data, never redistributed Mojang assets.
- **To confirm**: the exact EULA clauses that apply, whether any form of monetisation is permitted at all, and whether world data or screenshots may be published.

## Rename verdict

**Verdict: do not rename the fork to "ruticraft" today. The name is not cleared.**

- Decision D02 stays deferred (scope.md, Deferred decisions).
- Nothing depends on the name: the fork keeps the `pumpkin` name in paths, images and CI.
- Two checks are impossible offline and remain **to confirm**: whether the upstream licence permits using a derived name, and whether "ruticraft" is already used by someone else.
- The rename is not an architecture change; it is a find-and-replace plus a release note (scope.md D02).

Fallback if the name is not clean: keep the `pumpkin` name indefinitely. The brand is cosmetic and nothing technical depends on it.

The rename may happen only after a lawyer confirms that the upstream licence permits it and that the name does not collide with an existing mark, and the owner decides. Until then the answer is no.

## What a lawyer must still confirm

1. The exact upstream Pumpkin licence identifier and its obligations: notices, attribution, source availability, patent grant, and whether the fork's patches must use the same licence.
2. Whether the upstream licence permits a derived name such as "ruticraft" and any use of the upstream project name.
3. A trademark search for "ruticraft" in the relevant jurisdictions and classes.
4. The current Minecraft EULA clauses on paid access, monetisation, redistribution of game assets, and publication of world data.
5. Whether publishing the fork's patches in this repository satisfies any source-availability requirement of the licence.
6. Whether distributing a container image built from the fork triggers extra notice or source obligations.
7. Whether storing player identity and in-game events requires a privacy notice in the relevant jurisdiction.
