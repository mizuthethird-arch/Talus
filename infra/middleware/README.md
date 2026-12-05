# Wake Lambda (T030)

Rust Lambda `talus-wake` for `POST /v1/wake/join` and `GET /v1/wake/status` (`docs/contracts/wake-api.md`). It reads the one row of `ops.server_registry` (DynamoDB, key `region`), starts the stopped game-server instance, and returns warmth and address.

## Test (Docker, no AWS)

```bash
docker run --rm -u 0 --entrypoint bash -v "$PWD:/work" -w /work talus-ci:local \
  -c "cargo test --locked -p talus-middleware"
```

Recorded run, 2026-12-05: 11 passed, 0 failed.

| Case | Response |
|---|---|
| Join, instance `stopped` | `503` `WAKING`, `region: us-east-1`, exactly one `StartInstances` |
| Join, instance `running` | `200` `state: ready`, `upstream: <host>:<port>`, `max_players: 15` |
| Join, second while `pending` | `503` `WAKING`, no second start |
| Join, start fails / no row | `502` `BOOT_FAILED`, `retryable: false`; detail in CloudWatch only |
| Join, bad JSON, unknown field, bad UUID/name/world | `400` `DENIED`, no start |
| Join, body over 4 KiB | `413` `DENIED`, no start |
| Status, `stopped` / `pending` | `200` `state: stopped` / `waking` with `retry_after_seconds: 5`; never starts |

## Build the Lambda zip (arm64)

```bash
docker run --rm -v "$PWD:/work" -w /work ghcr.io/cargo-lambda/cargo-lambda \
  cargo lambda build --release --arm64 --output-format zip -p talus-middleware
```

Output: `target/lambda/talus-middleware/bootstrap.zip`.

## Deploy and try on real AWS (by hand)

```bash
cd infra/middleware
terraform init
terraform plan  -var instance_id=i-XXXXXXXX -var upstream_host=10.0.0.X \
  -var lambda_zip=../../target/lambda/talus-middleware/bootstrap.zip
terraform apply -var instance_id=i-XXXXXXXX -var upstream_host=10.0.0.X \
  -var lambda_zip=../../target/lambda/talus-middleware/bootstrap.zip
```

The function URL uses `AWS_IAM` auth, so calls must be SigV4-signed:

```bash
URL=$(terraform output -raw wake_url)
curl --aws-sigv4 "aws:amz:us-east-1:lambda" --user "$AWS_ACCESS_KEY_ID:$AWS_SECRET_ACCESS_KEY" \
  -X POST "${URL}v1/wake/join" -H "content-type: application/json" \
  -d '{"player_uuid":"550e8400-e29b-41d4-a716-446655440000","player_name":"TalusPlayer"}'
curl --aws-sigv4 "aws:amz:us-east-1:lambda" --user "$AWS_ACCESS_KEY_ID:$AWS_SECRET_ACCESS_KEY" \
  "${URL}v1/wake/status"
```

Expect `503 WAKING` on the first join of a stopped instance, then `status` moves `waking` → `ready`.

## Known limits

- `players_online` is `0` and `lease_holder` is `null`: the lease and player count sources are not built yet.
- The whitelist check belongs to the front door (ADR-004); this Lambda only validates the request shape.
- `ec2:DescribeInstances` cannot be scoped to one instance in IAM, so it uses `*`; `StartInstances` is scoped to the one instance.
