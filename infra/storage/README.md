# Snapshot storage

- `lifecycle.json`: S3 lifecycle configuration. It deletes objects tagged `talus-retention=expired`.
- `talus-ops retain <mock-s3-folder> <snapshots.jsonl>` tags every snapshot except the newest of each of the last 7 days and 4 weeks (UTC, weeks start Monday) that have one. Age-only rules are not used, because they would delete the last snapshots of an idle server.
- `verify.crontab`: weekly job. `talus-ops verify` downloads and rehashes the retained snapshots; the alert is an `ALERT` line on stderr and exit code 1.

Retention does not remove rows from `snapshots.jsonl`. Verification checks only retained snapshots. If a killed run leaves the scratch folder, delete it before the next run.

## Limits

S3 is a mock folder store, so no bucket has the lifecycle rule applied; a test simulates it. There is no real AWS adapter, so `retain` is not scheduled, and nothing delivers the alert: the crontab is not installed.

## Test bucket run

Run from the `Talus` folder: `bash infra/storage/test-bucket.sh`

2026-12-01, passed. Three snapshots on one day, output:

    uploaded snapshot 1796082573341847229
    uploaded snapshot 1796082573358014123
    uploaded snapshot 1796082573372427432
    retention kept 1, expired 2
    snapshots/1796082573358014123/
    snapshots/1796082573341847229/
    verified 1 snapshots
    ALERT snapshot 1796082573372427432: downloaded file does not match the manifest: level.dat
    PASS retention and verification on the test bucket
