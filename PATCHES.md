# Patches

Every change to the Pumpkin fork is listed here. A patch that is not in this file does not exist.

The fork lives at `https://github.com/mizuthethird-arch/Pumpkin-mc-fork.git`. The submodule pins the commit that carries these patches.

| Patch | Owner | Upstream file | What it does | Why |
|---|---|---|---|---|
| `fix(net): log whitelist rejections at warn level` (`6f5763ddd`, branch `talus/whitelist-log`) | `fork-keeper` | `crates/pumpkin-core/src/net/mod.rs`, `can_not_join` | Before returning the whitelist disconnect, logs `Player <name> is not whitelisted` at warn level. | Operators could not see who was rejected or why. The upstream kick path only logs `Closing connection for <id>` at debug. |
| `fix(entity): scale player damage by world difficulty` (`819c6a087`, branch `talus/whitelist-log`) | `fork-keeper` | `crates/pumpkin-core/src/entity/player.rs`, `Player::damage_with_context` | Scales player damage by world difficulty (Peaceful 0.0, Easy `min(amount/2+1, amount)`, Normal unchanged, Hard `amount*3/2`), matching vanilla `Player.hurtServer`. | The old code was a flat TODO; difficulty scaling was missing so Peaceful/Easy/Hard dealt Normal damage. |
| `fix(docker): use the Azure Ubuntu mirror for image builds` (`e0297f1f0`, branch `talus/whitelist-log`) | `fork-keeper` | `Dockerfile` | Points apt at `azure.archive.ubuntu.com` before installing packages. | GitHub Actions runners could not connect to `archive.ubuntu.com` and `security.ubuntu.com`, so the game server image failed to build. |
