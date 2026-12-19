# App error tracking and analytics

Status: **done** (roadmap step 7.10). App only; the server side is
[app errors](app-errors.md) (`POST api/v1/app-errors`) and
[app analytics](app-analytics.md) (`POST api/v1/app-events`).

## What it does

- **Errors.** Every `AppLogger.error(...)` is printed as before (debug builds)
  and also reported, with the app version and build, the OS version, the
  model, the time, the tag, the message, the exception class, the stack
  trace and the screen it happened on.
- **Crashes.** An uncaught exception is saved on the crashing thread
  (Android, desktop, iOS) and sent with `fatal: true` at the next start. The
  web has no such hook.
- **Analytics.** `AnalyticsTracker` hands every event to Firebase (where a
  platform binds it) and to the server's counts. Each screen change logs a
  `screen_view` with the screen's name (`Route.analyticsName`).
  `tracker.click("element_id")` logs a `ui_click` on the current screen, and
  `tracker.track("profile_saved")` logs a business event. The server gets only the name, plus the
  screen and element of views and clicks; other params go to Firebase only.
- **Queued on the device, sent in batches** about once a minute and when the
  app goes to the background: errors 20 per call (at most 50 waiting),
  events 100 per call (at most 500 waiting). The oldest go first when the
  queue is full. Both carry `X-Installation-Id`.

## Rules

- **Masked.** Messages, stack traces and event values pass `LogRedactor`
  before they leave the device: emails, bearer tokens, JWTs, `password=` /
  `token:` values, URL query strings, IP addresses, phone and card numbers
  become `***`. Messages are cut to 1,000 characters, stack traces to 8,000,
  event values to 100. A safety net only: never log personal data.
- **Personal params are refused.** Events with params named `email`,
  `phone`, `name`, `password`, `token`, `otp` and the like, or with names that
  aren't `snake_case` (40 characters at most, no `firebase_` / `google_` /
  `ga_`), are dropped.
- **Errors are for developers.** `error` means someone must look at it. No
  connection, a refused call and other expected failures use `warn`, which is
  printed but never reported. Device check-ins already do this.
- **Kill switches.** Nothing is sent, and the queue is emptied, while
  `app_errors.reporting` or `app_analytics.collecting` is off in
  [remote config](remote-config.md). Before the first config, both count as on.
  An answer with `enabled: false` stops that queue until the next start.
- **What happens to a failed batch.** `400`, `413`, `422` and `429` drop it,
  since sending it again won't help. No connection or a server error keeps it
  for the next try.
- **No loops.** The reporter never logs its own failures.
- **Only in memory.** Queued errors and events are lost if the app is killed;
  only the one pending crash is kept on the device.

## Before you ship

- **Consent.** There is no consent switch yet. If your market needs one
  before analytics, add a setting and include it in `AppEventSink`'s check.
  Mention both reports in your privacy policy: the installation id makes the
  counts pseudonymous, not anonymous.
- **Clicks.** Screens are tracked by themselves. Clicks are tracked only
  where a feature calls `tracker.click(...)`; none do yet.

## Where things are

| Piece | Path |
|---|---|
| `LogRedactor`, `ErrorReporter`, `ReportingLogger`, `AppLogger.warn` | `core/common/src/bd/kmp/common/logging/` |
| `AnalyticsTracker` | `core/common/src/bd/kmp/common/analytics/` |
| `installCrashHandler` per platform | `core/common/src*/bd/kmp/common/crash/` |
| Queue, API, error reporter, event sink, uploader | `core/network/src/bd/kmp/network/telemetry/` |
| Screen names | `core/ui/src/bd/kmp/ui/analytics/RouteAnalytics.kt` |
| Wiring, the pending crash in preferences | `app/shared/src/KoinModules.kt`, `App.kt`, `PreferencesPendingCrashStore.kt` |

## Tests

`LogRedactorTest`, `ReportingLoggerTest`, `AnalyticsTrackerTest`,
`BatchQueueTest` (batches, newest kept, failures kept, refused dropped,
`enabled: false`, switch off), `TelemetryTest` (every field and header,
masking, the crash at the next start, both switches, `429`, offline, the
event mapping), `RouteAnalyticsTest`, `PreferencesPendingCrashStoreTest`.

Not tried against the running backend, and no crash was forced on a device.
