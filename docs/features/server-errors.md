# Server errors

Roadmap 5.2. What goes wrong in the server is stored in PostgreSQL and shown on
**Monitoring → Server errors**, one line per error however often it happens.
Every error of a request carries the request's ID, so "it failed, here is the
ID" from a user leads straight to the cause.

## Request IDs

- Every answer has an `X-Request-Id` header. A caller may send its own; it is
  kept when it is a UUID and replaced when it is not.
- A failed page shows the ID: "Something went wrong. Please try again. Request
  ID: …". API calls keep the usual `internal` error; the ID is in the header.
- Every log line written during a request has the ID, so the log output can be
  searched for it too.

## Nothing to call

Write `tracing::error!(%error, "what failed")` as usual. It is stored by itself,
and so are panics and jobs that failed for the last time. Use `error` for what a
developer must look at and `warn` for what is expected or will be retried: only
errors are stored.

**Never log secrets or personal data.** Texts are masked as a safety net
([the rules](app-errors.md#rules)), but a name or a sign-in code in a sentence
is not recognised, and every admin with `server_errors.view` can read it.

## Rules

- **Same error, one group:** the source (request, job, other), the place, the
  source file, the log line and the message without its numbers decide.
- **The place is the route** (`GET /admin/users/{user_id}`) or the job kind,
  never the real address.
- **Small on purpose.** Counts per hour and the newest 20 reports per group, at
  most 2,000 groups. A request whose report was pushed out is found only in the
  log output. Messages are cut at 1,000 characters, details at 2,000 and
  backtraces at 8,000.
- **Never in the way.** Errors wait in memory (up to 500) and are saved in
  batches in the background. While the database is down they are tried again for
  about 5 minutes. What doesn't fit or can't be saved is only in the log output,
  with a warning.
- **Resolved** errors open again when they happen again. **Ignored** ones are
  only counted.
- Not stored: an error that stops the server while it starts, and errors still
  waiting when the process ends. Look in the log output for those.
- **No emails.** Unlike app errors, server errors don't alert anyone yet.

## Settings

| What | Default | Meaning |
|---|---|---|
| `server_errors.keep_days` (Settings → Server errors) | 30 | errors not seen for this long are deleted, daily 03:45 UTC |
| `RUST_BACKTRACE=1` (environment) | off | panics are stored with a backtrace |
| `RUST_LOG` (environment) | `info` | what it hides is not stored either, so keep at least `error` on |

## Admin pages

- `/admin/server-errors`: totals of the last 24 hours, status tabs (open first),
  source filter, infinite scroll, and search. A whole request ID finds its
  errors in every status.
- `/admin/server-errors/{id}`: message, place, source code line, chart of 14
  days, the newest reports with request ID and backtrace, status, delete.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `server_errors.view` | see errors and backtraces | ✓ | ✓ |
| `server_errors.manage` | resolve, ignore, reopen, delete | ✓ | |

Status changes and deletions are in the audit log.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Capturing, saving, log output | `crates/infrastructure/src/telemetry.rs` |
| Request IDs, the 500 page, panics in requests | `crates/web/src/http/request_log.rs` |
| Failed and panicking jobs | `crates/web/src/jobs.rs` |
| Grouping, service, cleanup job, setting | `crates/domain/src/server_errors/` |
| Masking | `crates/domain/src/shared/redact.rs` |
| Tables `server_error_groups`, `server_error_counts`, `server_error_samples` | `migrations/20260101000029_create_server_errors.sql`, `crates/infrastructure/src/postgres/server_errors.rs` |
| Admin pages | `crates/web/src/app/admin/server_errors.rs`, `server_errors/rows.rs`, `server_errors/error_id.rs` |
| Status card, shared with app errors | `crates/web/src/ui/error_log.rs` |
| Chart | `crates/web/src/ui/charts.rs` |

The log output and the capturing share **one** filter. With one filter per layer,
an error logged right after a database query is lost
(`an_error_right_after_a_query_is_not_lost` guards this).

## Tests

- Domain (`server_errors/`): grouping, masking, reopening, search, permissions.
- Telemetry and `request_log`: what is captured, floods, panics, request IDs.
- HTTP: `crates/web/tests/server_errors_test.rs`.
- PostgreSQL: `server_errors_are_grouped_found_by_request_and_cleaned`.
