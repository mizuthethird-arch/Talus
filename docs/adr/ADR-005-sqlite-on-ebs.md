# ADR-005: SQLite on EBS

- Status: Accepted
- Date: 2026-11-29

## Context

The world is written by one server at a time, and NPC, memory and event data is modest in size. The operator wants one artifact to snapshot and restore, without running a database server. Snapshots go to versioned S3 storage and the world volume is EBS.

## Decision

Application state is stored in a SQLite database file on the EBS world volume.

- The database lives inside the world volume next to the world data, so one snapshot captures both.
- The lease makes the server the only writer; SQLite is never opened by two processes.
- Schema changes ship as migrations, and a checksummed snapshot is taken before each migration.
- Snapshots go to versioned S3 storage and are restore-tested; a restore from a copy of the world is a gate criterion.
- The lease registry, not the database, holds the lease and the instance registry.

## Consequences

- Backup and restore have one unit: the world volume.
- Reads and writes scale only as far as one writer allows, which matches ADR-001.
- A corrupt database is recovered by restoring a snapshot, so the restore drill is mandatory.
- A future multi-writer or hosted database requires a new ADR that supersedes this one.
