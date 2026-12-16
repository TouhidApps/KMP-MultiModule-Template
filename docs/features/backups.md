# Backups

Status: **done** (roadmap step 5.9). Backend: `backend/rust-topcoat`.

## What it does

Every night at 02:30 UTC a job copies the whole database with `pg_dump` to the
file storage, under `backups/<year>/<month>/`. **Administration → Backups**
(`/admin/backups`) lists the copies with result, size and time, starts one on
request, and lets the Owner download one. The last backup is also on the
[System health](system-health.md) page, which warns when it is over 50 hours old.

Uploaded files are **not** in a backup. Turn on versioning in the bucket for them.

## Rules

- The output of `pg_dump` goes straight to the storage: no memory or disk space
  is needed on the server. A dump that fails or takes over 8 minutes is dropped,
  and the job tries again (3 attempts). The reason is in the list.
- After each good backup, those older than **Keep backups for** (14 days, in
  Settings) are deleted. The newest one that worked is never deleted.
- A copy holds everything: personal data and password hashes. `/files/…` never
  serves it. Only the Owner can download it, and each download is in the audit log.
- To stop the schedule (your database host makes backups), pause it on the Jobs
  page. System health then stops warning.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `backups.view` | see the list | ✓ | ✓ |
| `backups.manage` | "Back up now" | ✓ | |
| (Owner only) | download | | |

## Before you rely on it

- **Use S3 storage in production**, a private, encrypted bucket. With
  `FILES_STORAGE=local` the backups are on the server itself, and the page says so.
- Add a lifecycle rule that deletes incomplete multipart uploads after a day: a
  server that stops during a backup can leave one.
- `PG_DUMP` names the program (default: `pg_dump` on the `PATH`). It must be the
  same major version as the database server or newer. The Docker image has
  version 17: change both `17`s in the `pg-dump` stage of the `Dockerfile` when
  you upgrade PostgreSQL.
- A database that needs more than 8 minutes has outgrown this. Use the backups
  and point-in-time recovery of your database host.
- **Try a restore** now and then. A backup that nobody restored is a guess.

## Restoring

Into a new, empty database, so that nothing is lost if the copy is the wrong one:

```bash
createdb app_restored
pg_restore --no-owner --exit-on-error --dbname=app_restored backup.dump
```

Look at the data, point `DATABASE_URL` at the new database and restart the server.
It applies any newer migrations by itself. Two things to know:

- Jobs that were waiting at the time of the backup run again, emails and pushes
  included. To prevent that: `UPDATE jobs SET status = 'cancelled' WHERE status = 'queued'`
  before the server starts.
- If the server is lost too, take the file from the bucket: the page needs a
  running server.

## On a computer without PostgreSQL

`docker/pg_dump.sh` runs the `pg_dump` of the compose database:
`PG_DUMP=docker/pg_dump.sh cargo run -p app-web --bin server`. The PostgreSQL
test uses it when `PG_DUMP` is not set.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Rules, job, setting | `crates/domain/src/backups/` |
| Running `pg_dump` | `crates/infrastructure/src/backups.rs` |
| Table | `migrations/20260101000037_create_backups.sql`, `crates/infrastructure/src/postgres/backups.rs` |
| Admin page, download | `crates/web/src/app/admin/backups.rs`, `backups/` |
| `pg_dump` in the image | `pg-dump` stage of the `Dockerfile` |

To make backups another way, implement `BackupStore`.

## Tests

Domain (`backups/service.rs`), running the program (`infrastructure/src/backups.rs`,
with a small script as `pg_dump`), HTTP (`crates/web/tests/backups_test.rs`) and a
real dump in PostgreSQL (`backups_are_made_listed_and_expire`).
