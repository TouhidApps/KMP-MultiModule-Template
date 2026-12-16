# Rate limits

Status: **done** (roadmap step 5.7). Backend: `backend/rust-topcoat`.

## What it does

Limits how often the API can be called, and shows on **Monitoring → Rate
limits** who calls it most and which calls were refused.

Every call under `/api/` counts for up to three callers:

| Caller | Known from | Default a minute |
|---|---|---|
| IP address | the connection, or `X-Forwarded-For` behind a listed proxy | 600 |
| Install | the `X-Installation-Id` header | 120 |
| User | the access token | 240, all devices together |

Over any of them, the call is refused before it does any work:

```
HTTP/1.1 429 Too Many Requests
Retry-After: 24
{"data": null, "error": {"code": "too_many_requests", "message": "Too many attempts. Please wait and try again."}}
```

The website, the admin panel, `/health` and uploaded files are not limited here.
The sign-in forms have [a captcha](captcha.md) and limits of their own.

## Rules

- **The last 60 seconds count**, not the calendar minute, so nobody gets twice
  the limit around a full minute. Refused calls don't count: a client that keeps
  trying gets through once it is below the limit.
- **Each server counts for itself**, in memory. With three servers, a caller can
  reach up to three times the limit. After a restart, counting starts again.
- **The address limit is high on purpose.** Everyone on a mobile network or in an
  office can share one address.
- **An IPv6 /64 network is one caller**: one customer has all its addresses.
- **An install ID can be made up**, so the install limit only stops an app that
  misbehaves. The address limit is the one that stops an attacker, and many
  addresses at once are a job for the proxy or CDN in front.
- **Set `TRUSTED_PROXIES` behind a proxy**, or every user has the proxy's address
  and shares one limit. Private addresses (`10.…`, `172.18.…`, `127.0.0.1`) are
  never limited, so a forgotten proxy in the same network can't lock everyone
  out; the page marks it. A proxy or CDN with a **public** address is limited:
  list it before going live.
- **When the settings can't be read, nobody is refused.**
- The stricter limits of single features stay: wrong passwords and codes
  ([app sign-in](app-auth.md)), [feedback](feedback.md), [app errors](app-errors.md),
  [app analytics](app-analytics.md).

## Settings (Settings → Rate limits)

| Key | Default | What |
|---|---|---|
| `rate_limits.blocking` | on | off: calls are counted and none is refused |
| `rate_limits.per_address` | 600 | calls a minute, 30 to 100,000 |
| `rate_limits.per_install` | 120 | calls a minute, 10 to 100,000 |
| `rate_limits.per_user` | 240 | calls a minute, 10 to 100,000 |
| `rate_limits.keep_days` | 30 | 7 to 90. Below 90, the 90-day view is incomplete |

A change works at once on the server that saved it, and within 15 seconds on the
others.

## Admin page

`/admin/rate-limits?days=&kind=`: calls and refused calls per day (UTC) for 7, 30
or 90 days, the ten callers with the most calls, and the refused calls, latest
first, with the route and how often. With `users.view`, a user links to their page.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `rate_limits.view` | see the page, with IP addresses | ✓ | ✓ |

## What is stored

- All calls per hour, and how many were refused (`api_call_counts`).
- Callers **only for hours with 60 calls or more, or a refused one**
  (`api_callers`), so normal users are not in it.
- Refused calls per hour, caller and route (`blocked_api_calls`). The route is the
  pattern (`/api/v1/pages/{slug}`), never the address with its ids.

Counts are saved every 10 seconds. While the database is away they wait; when the
process stops, the last seconds are lost. At most 50,000 callers of each kind are
remembered at once. During a flood from more than that, the newest ones are not
limited.

IP addresses are personal data: mention them in the privacy policy. The job
`rate_limits.cleanup` (daily 04:35 UTC) deletes old rows. When app users delete
their account, the rows with their user id go at once.

## In the app

Not built yet (roadmap phase 7). The app should send `X-Installation-Id` with
**every** call, and on `429` wait for the seconds in `Retry-After` before it tries
again, instead of retrying at once.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Counting and limits, in memory | `crates/domain/src/rate_limits/limiter.rs` |
| Checks, report, cleanup | `crates/domain/src/rate_limits/service.rs` |
| Callers, private addresses | `crates/domain/src/rate_limits/model.rs` |
| Tables | `migrations/20260101000035_create_rate_limits.sql`, `crates/infrastructure/src/postgres/rate_limits.rs` |
| The layer around the API | `crates/web/src/app/api.rs` |
| Admin page | `crates/web/src/app/admin/rate_limits.rs`, `rate_limits/rows.rs` |

New routes under `app/api/` are limited without any code. For one limit across
servers, keep the counts in Redis behind the methods of `RateLimiter`.

## Tests

- Domain (`rate_limits/`): the sliding minute, the time to wait, separate callers,
  settings, private addresses, floods, a database that is away, cleanup, permission.
- HTTP: `crates/web/tests/rate_limits_test.rs`.
- PostgreSQL: `api_callers_are_counted_listed_and_forgotten`.

## Removing it

Follow "Removing a module" in [the guide](../guides/add-backend-module.md). Also
delete `limit_calls` in `app/api.rs`, `save_api_calls` in `jobs.rs` and `main.rs`,
and `forget_user` in `app/api/v1/me.rs`.
