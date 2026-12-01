# Wake API contract

The Wake API is the private-network control contract between the always-on front door and the game-server lifecycle controller. It follows ADR-001 (one world, one server, 15 concurrent players) and ADR-004 (service boundaries: only the front door is public). Changes are additive unless an ADR says otherwise.

## Transport and security rules

- **Private network only**: endpoints listen only on the internal Docker/VPC network, never on a public port.
- **Authentication and fail closed**: every request requires a valid internal service token (constant-time check) or mTLS client identity. `shutdown` requires the operator/lifecycle role. Invalid or missing credentials fail closed.
- **Allowlist validation**: JSON request bodies are capped at 4 KiB, reject unknown fields, and validate every field against explicit types, lengths, and character allowlists.
- **Rate and size limits**: `join` and `status` are rate-limited per caller; responses return only allowlisted DTO fields with no internal paths, tokens, or stack traces.

## Endpoints

### `POST /v1/wake/join`

Authorizes a whitelisted player join and wakes the game server from a cold state if it is stopped.

#### Request

```json
{
  "player_uuid": "550e8400-e29b-41d4-a716-446655440000",
  "player_name": "TalusPlayer",
  "world": "default"
}
```

| Field | Type | Required | Validation |
|---|---|---|---|
| `player_uuid` | `string` | Yes | Canonical lowercase hyphenated UUID (36 chars). |
| `player_name` | `string` | Yes | 1–16 ASCII characters matching `[A-Za-z0-9_]`. |
| `world` | `string` | No | 1–128 ASCII characters matching `[A-Za-z0-9_-]`; defaults to `"default"`. |

#### Response (`200 OK`)

Returned when the game server holds the world lease, passes its health check, and has capacity (`players_online < max_players`).

```json
{
  "state": "ready",
  "upstream": "pumpkin:25565",
  "lease_holder": "server-01",
  "players_online": 3,
  "max_players": 15
}
```

| Field | Type | Meaning |
|---|---|---|
| `state` | `string` | Always `"ready"` on `200 OK`. |
| `upstream` | `string` | Private-network `host:port` for the front door to proxy; never sent to clients. |
| `lease_holder` | `string` | Active world lease holder identifier. |
| `players_online` | `integer` | Current connected player count (`0..=15`). |
| `max_players` | `integer` | Configured player cap (`15` per ADR-001). |

---

### `GET /v1/wake/status`

Reads current server lifecycle state without starting a stopped server.

#### Request

Optional query parameter `world` (`1..=128` ASCII `[A-Za-z0-9_-]`, defaults to `"default"`). No request body is accepted.

#### Response (`200 OK`)

```json
{
  "state": "waking",
  "players_online": 0,
  "max_players": 15,
  "lease_holder": null,
  "retry_after_seconds": 5
}
```

| Field | Type | Meaning |
|---|---|---|
| `state` | `string` | One of `"stopped"`, `"waking"`, `"ready"`, `"draining"`, `"failed"`. |
| `players_online` | `integer` | Current connected player count (`0..=15`). |
| `max_players` | `integer` | Configured player cap (`15` per ADR-001). |
| `lease_holder` | `string \| null` | Active world lease holder identifier, or `null` when stopped/unleased. |
| `retry_after_seconds` | `integer \| null` | Recommended poll delay in seconds while `"waking"`, otherwise `null`. |

---

### `POST /v1/wake/shutdown`

Requests a graceful server drain, world save, lease release, and stop.

#### Request

```json
{
  "reason": "idle_timeout",
  "grace_seconds": 30
}
```

| Field | Type | Required | Validation |
|---|---|---|---|
| `reason` | `string` | Yes | Allowlisted enum: `"idle_timeout"`, `"operator_stop"`, or `"maintenance"`. |
| `grace_seconds` | `integer` | No | Integer in `0..=300`; defaults to `30`. |

#### Response (`202 Accepted`)

```json
{
  "state": "draining",
  "lease_released": false,
  "grace_seconds": 30
}
```

| Field | Type | Meaning |
|---|---|---|
| `state` | `string` | `"draining"` while stopping, or `"stopped"` if already stopped. |
| `lease_released` | `boolean` | `true` once the world lease has been released; `false` while draining. |
| `grace_seconds` | `integer` | Applied drain window in seconds (`0..=300`). |

## Error model

All non-2xx responses return a generic JSON error envelope containing only allowlisted fields (no stack traces, internal file paths, or secret values).

```json
{
  "error": {
    "code": "WAKING",
    "message": "Server is waking up; retry shortly.",
    "retryable": true,
    "retry_after_seconds": 5
  }
}
```

| Condition | Error code | HTTP status | Retryable | Front-door behavior |
|---|---|---|---|---|
| Waking | `WAKING` | `503 Service Unavailable` | `true` | Hold the client and poll `GET /v1/wake/status` after `retry_after_seconds`. |
| At capacity | `AT_CAPACITY` | `503 Service Unavailable` | `true` | Disconnect with a generic "server is full" message (`15` player cap reached). |
| Denied | `DENIED` | `403 Forbidden` | `false` | Fail closed on bad token, missing role, or non-whitelisted player with a generic denial message. |
| Boot failed | `BOOT_FAILED` | `502 Bad Gateway` | `false` | Disconnect with a player-readable wake-failed status instead of hanging (SG-3); details go to server logs only. |

| Field | Type | Meaning |
|---|---|---|
| `error.code` | `string` | Stable machine code: `WAKING`, `AT_CAPACITY`, `DENIED`, or `BOOT_FAILED`. |
| `error.message` | `string` | Generic human-readable message safe to surface in logs or status text. |
| `error.retryable` | `boolean` | Whether the front door should retry or poll. |
| `error.retry_after_seconds` | `integer \| null` | Suggested wait in seconds when `retryable` is `true`, otherwise `null`. |

