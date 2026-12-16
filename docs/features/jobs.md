# Background jobs and schedules

Status: **done** (roadmap step 0.7). Backend: `backend/rust-topcoat`.

## What it does

Work that should not happen inside a request runs as a **job**: sending a push
campaign, resizing images, building reports, cleaning tables. A job is a row in
the `jobs` table. Worker loops in every server process take due jobs, run them,
and retry failures with back-off. **Schedules** queue jobs on a cron pattern
(nightly cleanup, hourly sync).

Admins see it all on **Monitoring → Background jobs** (`/admin/jobs`).

## Rules

- **At least once.** A job can run twice (a worker dies after finishing but
  before recording it). Handlers must be safe to repeat: check before acting,
  or use the job's `unique_key` / ids from the payload.
- **Claiming:** `UPDATE … WHERE id IN (SELECT … FOR UPDATE SKIP LOCKED)`. Any
  number of workers on any number of servers poll at once; none waits for
  another and no job is taken twice at the same time.
- **Lease:** a claimed job is `running` until `locked_until` (10 minutes,
  `LEASE_SECONDS`). A worker stops a run after 9 minutes
  (`JOB_TIMEOUT_SECONDS`). If the worker crashed, another one takes the job
  over when the lease runs out; that counts as a new attempt.
- **Retries:** a failed run goes back to `queued` after 30 s, 1 min, 2 min, …
  (doubling, at most 1 hour) until `max_attempts` runs have started; then it
  is **Failed** (`dead`). `JobFailure::permanent` (a bad payload) fails at
  once. A kind with no handler fails at once too.
- **Logging:** a failure that will be retried is a warning in the log output.
  Only the last one is an error, shown under [Server errors](server-errors.md).
- **Panics:** a job that panics counts as a failed run. Its worker goes on.
- **Unique keys:** `enqueue` with `unique_key` skips the job when one with the
  same key is waiting or running (a partial unique index enforces it).
  Scheduled runs use `schedule:<kind>`, so a slow job never piles up.
- **Schedules** are five-field cron patterns in **UTC**
  (`minute hour day month weekday`). Each has a row in `job_schedules` with its
  next run. Every server ticks every 20 s; the one whose
  `UPDATE … WHERE next_run_at = <due>` succeeds queues the run, so each run is
  queued once. Missed runs (server down) are not caught up: the next tick
  queues one run and plans the next.
- **Paused schedules** keep their row; resuming plans the next run from now.
- **Keeping the table small:** `jobs.cleanup` (daily 03:15 UTC) deletes
  succeeded and cancelled jobs after 7 days and failed ones after 30.

## Admin page

| Part | What | Permission |
|---|---|---|
| Counts | jobs per status | `jobs.view` |
| Schedules | label, pattern in words, next and last run, Active / Paused | `jobs.view` |
| Run now | queues the scheduled job now (refused while one is waiting or running) | `jobs.manage` |
| Pause / Resume | stops or restarts a schedule | `jobs.manage` |
| Jobs | newest first, filter by status, infinite scroll; attempts and last error | `jobs.view` |
| Retry | a failed or cancelled job runs again with fresh attempts | `jobs.manage` |
| Cancel | a queued job that has not started | `jobs.manage` |

Every action is in the audit log (`job.retried`, `job.cancelled`,
`job.run_now`, `schedule.enabled`, `schedule.disabled`). An action that no
longer applies (the job just started) shows its reason on the page.

The Admin role gets both permissions and the Viewer role `jobs.view`
(migration `20260101000009_create_jobs.sql`).

## Built-in jobs

| Kind | Schedule | What |
|---|---|---|
| `jobs.cleanup` | daily 03:15 UTC | deletes old finished jobs |
| `admins.cleanup_sessions` | hourly at :07 | deletes expired admin sessions, and sign-in codes and reset links expired over a day ago |
| `users.cleanup_tokens` | hourly at :37 | deletes expired app user token pairs, app sign-in codes expired over a day ago, and app sign-in history older than 90 days ([app-auth](app-auth.md), [users admin](users-admin.md)) |
| `feedback.cleanup` | hourly at :47 | deletes the feedback and screenshots of deleted accounts ([feedback](feedback.md)) |
| `app_errors.spikes` | every 15 minutes | emails app errors that suddenly happen often ([app errors](app-errors.md)) |
| `app_analytics.cleanup` | daily 04:05 UTC | deletes [app analytics](app-analytics.md) older than the set number of days |
| `web_analytics.cleanup` | daily 04:15 UTC | deletes [web analytics](web-analytics.md) older than the set number of days |
| `login_analytics.cleanup` | daily 04:25 UTC | deletes [sign-in tries](login-analytics.md) older than the set number of days |
| `rate_limits.cleanup` | daily 04:35 UTC | deletes [API callers](rate-limits.md) older than the set number of days |
| `backups.create` | daily 02:30 UTC | [backs up the database](backups.md) and deletes old backups |
| `app_errors.daily_summary` | daily 03:05 UTC | emails the app errors of the last 24 hours |
| `app_errors.cleanup` | daily 03:35 UTC | deletes app errors not seen for the set number of days |
| `server_errors.cleanup` | daily 03:45 UTC | deletes [server errors](server-errors.md) not seen for the set number of days |
| `outgoing_calls.cleanup` | daily 03:55 UTC | deletes [outgoing calls](outgoing-calls.md) older than the set number of days |

## Adding a job

1. In the feature's domain folder, declare the kind and, if recurring, the
   schedule, and list them in its `MODULE`:

   ```rust
   pub const SEND: JobDef = JobDef { kind: "push.send", label: "Send a push campaign", max_attempts: 5 };
   pub const MODULE: Module = Module { /* … */ jobs: &[SEND], schedules: &[] };
   ```

   Kinds start with the module key; the registry test checks it, and that
   every schedule's pattern parses and names a declared kind.
2. Implement `JobHandler` next to the service. Return
   `JobFailure::retry(..)` for errors another try may fix (`AppError`
   converts to it) and `JobFailure::permanent(..)` for the rest.
3. Register the handler in `handlers()` in `crates/web/src/jobs.rs`. A test
   fails while a declared kind has no handler.
4. Queue work from a service:
   `jobs.enqueue(SEND.kind, json!({"campaign": id}), Enqueue { unique_key: Some(format!("push.send:{id}")), ..Default::default() })`.
5. Test the handler with the in-memory fakes:
   `fakes.job_runner(JobHandlers::new().with(..)).run_once(10)`.

## Configuration

| Variable | Default | Meaning |
|---|---|---|
| `JOB_WORKERS` | `2` | worker loops in this process (0 to 32). `0` runs no jobs and no scheduler here: use it for web-only replicas when other processes run jobs. |

## Code

- Domain: `crates/domain/src/jobs/` (`model.rs` types and back-off,
  `service.rs` `JobsService`, `JobRunner`, `Scheduler`, `builtin.rs`).
- PostgreSQL: `crates/infrastructure/src/postgres/jobs.rs`,
  `migrations/20260101000009_create_jobs.sql`.
- Worker loops and handler registry: `crates/web/src/jobs.rs`, started in
  `main.rs`.
- Admin page: `crates/web/src/app/admin/jobs.rs` (+ `jobs/rows.rs`,
  `jobs/job_id.rs`).
- Tests: `jobs::service` and `jobs::builtin` unit tests,
  `jobs_are_claimed_once_retried_and_unique` (PostgreSQL),
  `crates/web/tests/jobs_test.rs`.
