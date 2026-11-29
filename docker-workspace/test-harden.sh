#!/usr/bin/env bash
set -euo pipefail

CONTAINER="${1:-talus-pumpkin-1}"

uid=$(docker inspect --format '{{.Config.User}}' "$CONTAINER")
if [[ -z "$uid" || "$uid" == "0" || "$uid" == "root" || "$uid" == "0:0" ]]; then
  echo "FAIL: container user is root or unset ('$uid')" >&2
  exit 1
fi

ro=$(docker inspect --format '{{.HostConfig.ReadonlyRootfs}}' "$CONTAINER")
if [[ "$ro" != "true" ]]; then
  echo "FAIL: ReadonlyRootfs is '$ro', expected 'true'" >&2
  exit 1
fi

tmpfs=$(docker inspect --format '{{json .HostConfig.Tmpfs}}' "$CONTAINER")
if [[ "$tmpfs" == "null" || "$tmpfs" == "{}" ]]; then
  echo "FAIL: no tmpfs mount configured ('$tmpfs')" >&2
  exit 1
fi

echo "PASS: user=$uid ReadonlyRootfs=$ro tmpfs=$tmpfs"
