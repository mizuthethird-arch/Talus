# Starter world

`config/worldgen.toml` fixes the world seed. `world/check-determinism.sh` uses it to generate the starter world twice and compares the result.

## Seed

Seed `12345` was chosen after generating it with the pinned server (0.2.2+26.3-26.60, protocol 777):

- World spawn: `103 200 -28` (recorded in `level.dat`).
- Player ground level at spawn: about `y=142`, a highland spawn island.
- Terrain around the spawn is stone, dirt and grass with surface air above it; the sampled block states below record the exact mix at fixed offsets.

Pumpkin's configuration exposes only the seed, not per-biome worldgen settings. The spawn island and the biome mix are therefore whatever the vanilla 26.3 generator produces for this seed; this file records the choice rather than overriding the generator.

## Determinism gate

The gate is not byte-identical region files: Pumpkin's saved chunk metadata (`InhabitedTime`, light, ticks, partial chunk status) differs between runs by design. The gate is:

1. The same world spawn in two fresh runs.
2. The same block type at fixed sample offsets around the player, measured with server commands.

`world/check-determinism.sh`:

- Generates two fresh worlds under `talus-worldgen-test/` next to the repository (on the same drive, not in the repo).
- Lets the headless bot join, then pauses it so the chunks stay loaded.
- Reads the player position with `data get entity <player> Pos` and the world spawn from `world/level.dat`.
- Probes 34 common block types at six offsets with `fill <pos> <pos> <block> replace <block>` and reads the "filled" feedback; a match identifies the block type.
- Compares the two runs and then checks that the compose world survives `docker compose down` and `docker compose up`.

It needs the local `talus-pumpkin:0.2.2-26.3-26.60` image and the pinned Rust image. It is a local verification, not wired into CI.
