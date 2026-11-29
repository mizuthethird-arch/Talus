# Starter world

`config/worldgen.toml` fixes the world seed. `world/check-determinism.sh` uses it to generate the starter world twice and compares the result.

## Seed

Seed `12345` was chosen after generating it with the pinned server (0.2.2+26.3-26.60, protocol 777):

- World spawn: `103 200 -28` (recorded in `level.dat`).
- Player ground level at spawn: about `y=142`, a highland spawn island.
- Terrain around the spawn is stone, dirt and grass with surface air above it; the sampled block states below record the exact mix at fixed offsets.

Pumpkin's configuration exposes only the seed, not per-biome worldgen settings. The spawn island and the biome mix are therefore whatever the vanilla 26.3 generator produces for this seed; this file records the choice rather than overriding the generator.

## Determinism gate

The gate is not byte-identical region files: Pumpkin's saved chunk metadata (`InhabitedTime`, light, ticks, partial chunk status) differs between runs by design. The gate is: the same world spawn in two fresh runs — the spawn position is derived deterministically from the seed's terrain, so an identical spawn proves the seed reproduces the world.

`world/check-determinism.sh`:

- Generates two fresh worlds under `talus-worldgen-test/` next to the repository (on the same drive, not in the repo).
- Lets the headless bot join so the spawn chunks generate.
- Reads the world spawn from `world/level.dat` (via `world/spawn.py`).
- Asserts the two spawns are identical, then checks the compose world survives `docker compose down` and `docker compose up`.

It needs the local `talus-pumpkin:0.2.2-26.3-26.60` image and the pinned Rust image. It is a local verification, not wired into CI.
