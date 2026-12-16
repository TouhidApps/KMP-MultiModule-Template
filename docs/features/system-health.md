# System health

Status: **done** (roadmap step 5.8). Backend: `backend/rust-topcoat`.

## What it does

**Monitoring → System health** (`/admin/system-health`) shows whether this server
and what it needs are working:

- **Problems** on top: 90% of the database connections in use, a job that waits
  for more than 5 minutes, jobs that failed for good in the last 24 hours, a last backup older than
  50 hours (unless its schedule is paused).
- **Services**, tried for real: email (connects and signs in, sends nothing),
  Firebase (a new sign-in with the service account key, sends nothing) and file
  storage (writes, reads and deletes a small file in `health-check/`).
- **Server**: version, commit, environment, running time.
- **Background jobs**: waiting, running, planned, failed.
- **Database**: size, size per table, speed, connections, last migration, last
  [backup](backups.md).

## Rules

- The services load after the page, at the same time, with 10 seconds each. Results
  are kept for one minute, so reloading the page can't flood them.
- The Firebase check proves that the key works, not that a push arrives.
- With several servers, version, running time, connections and service results are
  those of the server that answered.
- Row counts are PostgreSQL's estimates.
- Nothing is stored. Uptime monitors use `/health`, which needs no sign-in.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `system_health.view` | see the page | ✓ | ✓ |

The commit comes from `APP_COMMIT` at build time:
`docker build --build-arg APP_COMMIT=$(git rev-parse HEAD) .`

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Report, problems | `crates/domain/src/system_health/` |
| `ServiceCheck`, `ServiceState` | `crates/domain/src/shared/service_check.rs` |
| Trying the services | `crates/infrastructure/src/service_checks.rs`; each check is in `mail.rs`, `fcm.rs`, `storage.rs` |
| Database and queue numbers | `crates/infrastructure/src/postgres/system_health.rs` |
| Admin page | `crates/web/src/app/admin/system_health.rs`, `system_health/services.rs` |

To check another service, implement `ServiceCheck` for its adapter and add it to
`checks` in `AppState::postgres` (`crates/web/src/state.rs`).

## Tests

Domain (`system_health/`), adapters (`service_checks`, `mail`, `fcm`, `storage`),
HTTP (`crates/web/tests/system_health_test.rs`) and PostgreSQL
(`the_database_and_the_job_queue_are_measured`).
