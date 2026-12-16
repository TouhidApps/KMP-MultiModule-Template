# Outgoing calls

Roadmap 5.3. What the server asks of other services, how long it takes and what
fails, on **Monitoring → Outgoing calls**. It answers "is it us or them?" when
pushes or emails don't arrive.

## What is noted

| Service | Calls |
|---|---|
| Firebase | sign in, send a push |
| Email server | send an email |
| Google sign-in, Apple sign-in | get the public keys that check ID tokens |
| File storage | save, read and delete a file (S3 only; a local folder calls nobody) |

Each call has its start, duration, HTTP status or SMTP code, error, the route or
job that made it, and the request ID. A failed call links to its
[server error](server-errors.md).

## Rules

- **Every call is counted**, per hour: calls, failures, total and slowest time.
- **Single calls are listed, except two kinds.** One campaign sends a push to
  every device and every image shown can be a file read, so these are listed
  only when they fail.
- **What counts as failed:** no answer, a refusal, or a call that was stopped
  before the answer came. Not failed: a push to a device that is gone, and a file
  that doesn't exist. The service did its part.
- **An email that was accepted is not yet delivered.** The log ends at the email
  server. A push that FCM accepted may also never reach the device.
- **Never in the way.** Calls are noted in memory and saved every 5 seconds.
  While the database is away they wait: all are counted, and the newest 1,000 are
  listed. When the process is stopped, the last few seconds are lost.
- **Private.** Recipients, tokens, subjects and contents are never noted. Error
  texts are masked and cut at 500 characters ([the rules](app-errors.md#rules)).
- Without `SMTP_URL` or `FCM_CREDENTIALS_FILE`, UAT only writes emails and pushes
  to the log output. That calls nobody, so nothing is shown here.
- **No alerts.** Nobody gets an email when a service fails.

## Setting

`outgoing_calls.keep_days` (Settings → Outgoing calls, default 14, 2 to 90): older
calls and counts are deleted daily at 03:55 UTC.

## Admin page

`/admin/outgoing-calls`: a table of the last 24 hours per service, then the calls
with the tabs All and Failed, a service filter, infinite scroll, and search in
errors, routes and jobs. A whole request ID finds the calls of that request.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `outgoing_calls.view` | see the calls and their errors | ✓ | ✓ |

## Adding a call to another service

1. Add an `Operation` (and a `Provider` for a new service) in
   `crates/domain/src/outgoing_calls/model.rs`. Stored names are never renamed.
   Say in `only_counted` whether there can be thousands a minute.
2. Give the adapter the `Arc<CallRecorder>` from `AppState::postgres`.
3. Wrap the call:

   ```rust
   let call = Call::start(&self.calls, Operation::EmailSend);
   let answer = self.ask().await;
   call.finish(status, answer.as_ref().err().map(|error| with_causes(error)));
   ```

   Never put an address, a token or contents in the error.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| `Call`, saving in the background | `crates/infrastructure/src/outgoing.rs` |
| Services, counting, cleanup job, setting | `crates/domain/src/outgoing_calls/` |
| The calls themselves | `crates/infrastructure/src/fcm.rs`, `mail.rs`, `id_tokens.rs`, `storage.rs` |
| Tables `outgoing_calls`, `outgoing_call_counts` | `migrations/20260101000030_create_outgoing_calls.sql`, `crates/infrastructure/src/postgres/outgoing_calls.rs` |
| Admin page | `crates/web/src/app/admin/outgoing_calls.rs`, `outgoing_calls/rows.rs` |

## Tests

- Domain (`outgoing_calls/`): counting, floods, a database that is away, search,
  cleanup, permission.
- Adapters: `outgoing`, `fcm`, `mail`, `storage` (S3 needs
  `docker compose --profile s3 up -d s3 s3-setup`).
- HTTP: `crates/web/tests/outgoing_calls_test.rs`.
- PostgreSQL: `outgoing_calls_are_counted_listed_and_cleaned`.
