# App analytics

Roadmap 5.4. The app sends which screens are opened, what is clicked and which
business events happen; admins see them on **Monitoring → App analytics** with
the active installs, platforms and versions. The backend is done; the app does
not send events yet (see [In the app](#in-the-app)).

## Sending: `POST /api/v1/app-events`

Up to 100 events in one call, signed in or not. At most 64 KB.

```json
{"platform": "android", "appVersion": "1.2.0", "events": [
  {"name": "screen_view", "screen": "profile"},
  {"name": "ui_click", "screen": "profile", "element": "save_button"},
  {"name": "profile_saved"}]}
```

- `platform` is `android`, `ios`, `desktop` or `web`.
- `screen_view` needs `screen`; `ui_click` needs `screen` and `element`. Every
  other name is a business event and is counted by its name only.
- Names are `snake_case` and start with a letter: events up to 40 characters,
  screens and elements up to 80. Events with other names are skipped.
- Other fields are ignored and never stored.
- `X-Installation-Id` (the install's UUID) counts the install as active. Without
  it the events are still counted.

| Answer | When |
|---|---|
| `202` `{"accepted": 3, "enabled": true}` | counted |
| `202` `{"accepted": 0, "enabled": false}` | collecting is off: send nothing more until the next start |
| `400` / `422` | not valid JSON for this call, an unknown platform or a bad installation ID |
| `429` `too_many_requests` | over 120 calls an hour from one install, or 6,000 from one address |

## Rules

- **Counts, not a history.** The server adds each event to a count per day,
  platform, name, screen and element. Single events are not stored, so questions
  such as "what did people do before they left" need Firebase Analytics.
- **Active installs** have one row per install and day. An install is counted
  once per period, with the platform and version it ran last.
- **Installs, not people:** one person with two phones is two installs, and a
  reinstall is a new one.
- **Not linked to a user.** The installation ID is stored as a SHA-256 hash, so
  it does not match the list under Devices by itself. Someone with full access
  to the database could still hash the known IDs and compare, so treat these rows
  as pseudonymous, not anonymous, in your privacy policy.
- **Days are UTC and use the time of arrival,** as phone clocks can be wrong.
  Events sent after a day offline count on the day they arrive.
- **At most 10,000 different names a day,** over all platforms. After that, only
  names already seen that day are counted: the endpoint is open to anyone, and
  made-up names must not fill the database. For the same reason, treat the
  numbers as a guide, not as proof.
- **Limits** are kept in memory, so each server counts for itself. Behind a proxy,
  set `TRUSTED_PROXIES`, or everyone shares the proxy's address and its limit.

## Settings (Settings → App analytics)

| Key | Default | What |
|---|---|---|
| `app_analytics.collecting` | on | the kill switch. Public: the app also reads it in [remote config](remote-config.md) |
| `app_analytics.keep_days` | 90 | days kept, 90 to 730. Never less than the longest period on the page |

The job `app_analytics.cleanup` deletes older days at 04:05 UTC.

## Admin page

`/admin/app-analytics?days=&platform=`: 7, 30 or 90 days, all platforms or one.
Active installs today, in 7 and in 30 days, screens opened, active installs per
day, and the top 10 screens, clicks, events and versions.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `app_analytics.view` | see the page | ✓ | ✓ |

The numbers are read when the page is opened. With very many active installs a
day, the 90-day view is the first thing to become slow: add a daily summary table
then.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Names, batches, periods | `crates/domain/src/app_analytics/model.rs` |
| Limits, report, cleanup | `crates/domain/src/app_analytics/service.rs` |
| Tables `app_event_counts`, `app_active_installs` | `migrations/20260101000031_create_app_analytics.sql`, `crates/infrastructure/src/postgres/app_analytics.rs` |
| App API | `crates/web/src/app/api/v1/app_events.rs` |
| Admin page | `crates/web/src/app/admin/app_analytics.rs` |
| Charts, shared with the error pages | `crates/web/src/ui/charts.rs` |

## Tests

- Domain (`app_analytics/`): names, batches, periods, the report, limits, kill
  switch, cleanup, permission.
- HTTP: `crates/web/tests/app_analytics_test.rs`.
- PostgreSQL: `app_events_are_counted_per_day_and_installs_once`.

## In the app

Not built yet (roadmap 7.10). Follow the skill `kmp-analytics-logging`:
`AnalyticsTracker` sends each event to Firebase and to this endpoint. For this
endpoint:

- `screen_view`: send the skill's `screen_name` param as `screen`.
- `ui_click`: send its `screen` as `screen` and `element_id` as `element`.
- Leave the other params out; they go to Firebase only.
- Keep events in a queue on the device and send them about once a minute and when
  the app goes to the background. Drop a batch on `400`, `422` and `429`.
- Send nothing without the user's consent where your market needs it, while
  `app_analytics.collecting` is off, or after an answer with `enabled: false`.

## Removing it

Follow "Removing a module" in [the guide](../guides/add-backend-module.md). Keep
`ui/charts.rs`: the error pages use it too.
