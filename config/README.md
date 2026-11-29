# Server configuration

`docker-workspace/entrypoint.sh` writes `pumpkin.toml` from environment variables at container start. The compose file supplies the defaults below; a variable without a default is required.

| Variable | Default | Meaning |
|---|---|---|
| `TALUS_MOTD` | none (required) | Server-list message. Use `\n` for a second line. |
| `TALUS_DIFFICULTY` | `Normal` | `Peaceful`, `Easy`, `Normal` or `Hard`. |
| `TALUS_GAMEMODE` | `Survival` | `Survival`, `Creative`, `Adventure` or `Spectator`. |
| `TALUS_ONLINE_MODE` | `true` | Verify players against Mojang. |
| `TALUS_ENCRYPTION` | `true` | Encrypt the login. Required when online mode is on. |
| `TALUS_VIEW_DISTANCE` | `16` | Chunks, 2 to 64. |
| `TALUS_MAX_PLAYERS` | `15` | Player cap; `0` means unlimited. |
| `TALUS_WHITELIST` | `true` | Enables the whitelist and its enforcement. |
| `TALUS_SPAWN_PROTECTION` | `16` | Radius in blocks; `0` disables it. |
| `TALUS_LOG_LEVEL` | `info` | `trace`, `debug`, `info`, `warn`, `error` or `off`. |

A required variable that is missing stops the container before the server starts, with an error that names the variable.

## Test-only overrides

`TALUS_CONFIG_PATH` changes where `pumpkin.toml` is written (default `/pumpkin/pumpkin.toml`) and `TALUS_PUMPKIN_BIN` changes the server binary that is started (default `/usr/local/bin/pumpkin`). Tests use these so the entrypoint can run without a container.

`docker-workspace/test-config.sh` checks the required-key failure, the two-line MOTD and the survival defaults.
