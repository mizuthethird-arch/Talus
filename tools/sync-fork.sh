#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PUMPKIN_DIR="$ROOT/pumpkin"
UPSTREAM_URL="https://github.com/Pumpkin-MC/Pumpkin.git"
CONFLICTS_FILE="$ROOT/docs/conflicts.md"
PUSH_FLAG="${1:-}"

if ! git -C "$PUMPKIN_DIR" remote get-url upstream >/dev/null 2>&1; then
  git -C "$PUMPKIN_DIR" remote add upstream "$UPSTREAM_URL"
fi
git -C "$PUMPKIN_DIR" config core.filemode false
git -C "$PUMPKIN_DIR" config core.autocrlf false

echo "Fetching upstream master and origin talus/*..."
git -C "$PUMPKIN_DIR" fetch upstream master
git -C "$PUMPKIN_DIR" fetch origin 'refs/heads/talus/*:refs/remotes/origin/talus/*'

upstream_sha=$(git -C "$PUMPKIN_DIR" rev-parse --short upstream/master)
branches=$(git -C "$PUMPKIN_DIR" for-each-ref --format='%(refname:short)' 'refs/remotes/origin/talus/*' | sed 's|^origin/||')

mkdir -p "$(dirname "$CONFLICTS_FILE")"
{
  echo "# Fork Sync Conflict Log"
  echo ""
  echo "- **Upstream:** \`$UPSTREAM_URL\` (\`master\` @ \`$upstream_sha\`)"
  echo "- **Date:** $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo ""
} > "$CONFLICTS_FILE"

any_conflict=0
while IFS= read -r branch; do
  [[ -z "$branch" ]] && continue
  echo "Rebasing $branch onto upstream/master ($upstream_sha)..."
  git -C "$PUMPKIN_DIR" checkout -B "$branch" "origin/$branch"
  if git -C "$PUMPKIN_DIR" rebase --autostash upstream/master; then
    new_sha=$(git -C "$PUMPKIN_DIR" rev-parse --short HEAD)
    echo "CLEAN: $branch -> $new_sha"
    echo "## \`$branch\` — clean (\`$new_sha\`)" >> "$CONFLICTS_FILE"
    echo "" >> "$CONFLICTS_FILE"
    if [[ "$PUSH_FLAG" == "--push" ]]; then
      git -C "$PUMPKIN_DIR" push --force-with-lease origin "$branch"
    fi
  else
    any_conflict=1
    echo "CONFLICT: $branch"
    {
      echo "## \`$branch\` — CONFLICT"
      echo ""
      echo "Conflicting files:"
      git -C "$PUMPKIN_DIR" diff --name-only --diff-filter=U | sed 's/^/- /'
      echo ""
      echo '```diff'
      git -C "$PUMPKIN_DIR" diff
      echo '```'
      echo ""
    } >> "$CONFLICTS_FILE"
    git -C "$PUMPKIN_DIR" rebase --abort
  fi
done <<< "$branches"

if [[ "$any_conflict" -ne 0 ]]; then
  echo "Sync finished with conflicts. See $CONFLICTS_FILE" >&2
  exit 1
fi

echo "Sync finished cleanly. See $CONFLICTS_FILE"
