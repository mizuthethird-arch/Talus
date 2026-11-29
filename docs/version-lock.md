# Version lock

`VERSION.lock` is the single source of truth for the Pumpkin build.

| Key | Meaning |
|---|---|
| `PUMPKIN_TAG` | The upstream release tag the image downloads. |
| `PUMPKIN_COMMIT` | The submodule commit that tag points at. |
| `MINECRAFT_VERSION` | The Java Edition version the pinned release speaks. |
| `MC_PROTOCOL` | The Java protocol number for that version. |

`tools/check-version` reads the lock and fails when any of these disagree:

- `PUMPKIN_COMMIT` with `git -C pumpkin rev-parse HEAD`.
- `PUMPKIN_TAG` with the submodule's exact tag.
- `MINECRAFT_VERSION` with `CURRENT_MC_VERSION` in the submodule source.
- `MC_PROTOCOL` with the `protocol_version()` value for that version in the submodule source.
- The four build arguments in `docker-workspace/docker-compose.yml` with the lock.

CI runs `bash tools/check-version` on every push and pull request, after checking out the submodule.

## Bumping

A bump is one commit:

1. Check out the new upstream tag in the submodule:
   `git -C pumpkin fetch --tags && git -C pumpkin checkout <tag>`
2. Update the four values in `VERSION.lock`.
3. Update the four build arguments in `docker-workspace/docker-compose.yml` to match.
4. Run `bash tools/check-version` and the regression suite; both must pass.
5. Commit the submodule pointer, `VERSION.lock` and `docker-compose.yml` together in one commit, then open the pull request.

A bump that changes the commit without a green regression suite is not allowed.

## Rollback

Revert the bump commit. That restores the submodule pointer, `VERSION.lock` and the compose build arguments in one step, and the next build uses the previous pinned release. The previous image is also still available by its recorded image id.
