# App errors

Roadmap 5.1. The app reports its errors and crashes; admins see them on
**Monitoring → App errors**, one line per error however often it happens, and
get an email when one spikes. The backend is done; the app does not send
reports yet (see [In the app](#in-the-app)).

## Reporting: `POST /api/v1/app-errors`

Up to 20 errors in one call, signed in or not. At most 512 KB.

```json
{"errors": [{
  "platform": "android", "appVersion": "1.2.0", "build": 12,
  "osVersion": "16", "model": "Pixel 9", "occurredAt": "2026-10-28T06:30:00Z",
  "fatal": false, "tag": "profile.data", "message": "save failed",
  "exceptionClass": "SerializationException", "stackTrace": "…", "screen": "profile"
}]}
```

- Needed: `platform` (`android`, `ios`, `desktop`, `web`) and one of `message`
  and `exceptionClass`. Errors without them are skipped, and odd values are cut
  or left out: the app can't fix a report about its own error.
- Each error carries its own version, because a crash may be sent after an update.
- `X-Installation-Id` is used for the limits only and not stored.

| Answer | When |
|---|---|
| `202` `{"accepted": 1, "enabled": true}` | stored |
| `202` `{"accepted": 0, "enabled": false}` | collecting is off: send nothing more until the next start |
| `400` `bad_request` | not valid JSON for this call |
| `429` `too_many_requests` | over 60 calls an hour from one install, or 600 from one address |

## Rules

- **Same error, one group.** The class, the tag and the top three stack frames
  decide, without line numbers and addresses, so a new build stays in the same
  group. Without a stack trace the message decides, with its numbers left out.
  Android builds with R8 send short names that can change with each version, so
  the same error may then start a new group.
- **Small on purpose.** Per group the server keeps counts per hour, platform and
  version, and the newest 20 reports. There are at most 5,000 groups; further
  new errors are dropped with a warning in the server log. Counts use the time
  a report arrives, as phone clocks can be wrong. "Last 24 hours" starts at a
  full hour, so it covers up to 25.
- **Limits** are kept in memory, so each server counts for itself. Behind a proxy,
  set `TRUSTED_PROXIES`, or everyone shares the proxy's address and its limit.
- **Masked.** Emails, bearer tokens, JWTs, `password=` and `token:` values, URL
  query strings, phone, card and other long numbers, IP addresses and user names
  in desktop paths become `***` before anything is stored. This is a safety net:
  the app must still not log personal data. Names typed by a user, for example,
  are not recognised.
- **No user or install** is stored with an error.
- **Resolved** errors open again by themselves when they arrive from a platform
  and version that did not have them before. Reports from old versions only
  count. **Ignored** errors are counted but never alerted or in the summary.

## Settings (Settings → App errors)

| Key | Default | What |
|---|---|---|
| `app_errors.reporting` | on | the kill switch. Public: the app also reads it in [remote config](remote-config.md) |
| `app_errors.alert_email` | empty | where alerts go. **Empty sends none, so set it** |
| `app_errors.spike_threshold` | 50 | times in one hour that count as a spike |
| `app_errors.daily_summary` | on | the daily email |
| `app_errors.keep_days` | 30 | errors not seen for this long are deleted |

A change reaches every server within the settings cache time
([settings](settings.md)).

## Alerts

| Email | When |
|---|---|
| `app_errors.spike` | checked every 15 minutes: one error reached the threshold in this hour or the last one, and at least 3 times its average hour of the 7 days before. The same error alerts at most every 6 hours |
| `app_errors.daily_summary` | 03:05 UTC, when the last 24 hours had errors: total, new ones and the 10 most frequent |

Admins can change the texts under [Emails](emails.md). The lists name errors by
class and tag only, never by message: anyone can call the endpoint and must not
be able to write to the team through it.

## Admin pages

- `/admin/app-errors`: totals of the last 24 hours, status tabs (open first),
  platform filter, infinite scroll, and search in classes, tags, messages and
  versions.
- `/admin/app-errors/{id}`: chart of 14 days, platforms, versions, the newest
  reports with stack traces, status, delete.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `app_errors.view` | see errors and stack traces | ✓ | ✓ |
| `app_errors.manage` | resolve, ignore, reopen, delete | ✓ | |

Status changes and deletions are in the audit log.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Service, limits, alerts | `crates/domain/src/app_errors/service.rs` |
| Masking, grouping | `crates/domain/src/shared/redact.rs` (also used by [server errors](server-errors.md)), `crates/domain/src/app_errors/fingerprint.rs` |
| Jobs, emails, settings | `crates/domain/src/app_errors/jobs.rs`, `emails.rs`, `settings.rs` |
| Tables `app_error_groups`, `app_error_counts`, `app_error_samples` | `migrations/20260101000028_create_app_errors.sql`, `crates/infrastructure/src/postgres/app_errors.rs` |
| App API | `crates/web/src/app/api/v1/app_errors.rs` |
| Admin pages | `crates/web/src/app/admin/app_errors.rs`, `app_errors/rows.rs`, `app_errors/error_id.rs` |

## Tests

- Domain (`app_errors/`): masking, grouping, limits, kill switch, reopening,
  spikes, summary, cleanup, permissions.
- HTTP: `crates/web/tests/app_errors_test.rs`.
- PostgreSQL: `app_errors_are_grouped_counted_and_cleaned`.

## In the app

Not built yet. Follow the skill `kmp-analytics-logging`, section 8
(`RemoteErrorReporter`), with these differences:

- The path is `api/v1/app-errors`; the skill's `client-errors` belongs to the
  PHP backend.
- Send `fatal: true` for crashes saved at the last run.
- Stop until the next start when the answer has `enabled: false`, and send
  nothing while `app_errors.reporting` is off in remote config.
- Never report the reporter's own failures, and drop a batch on `429`.

## Removing it

Follow "Removing a module" in [the guide](../guides/add-backend-module.md). Keep
`shared/redact.rs`, `shared/error_log.rs` and `ui/error_log.rs`: the
[server error log](server-errors.md) uses them too.
