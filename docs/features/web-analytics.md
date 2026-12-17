# Web analytics

Roadmap 5.5. Counts the visits of the public website, its pages, where visitors
come from and clicks on the store buttons. Admins see them on **Monitoring → Web
analytics**.

## How it counts

The server counts the pages it sends. There is **no script, no cookie and no
visitor ID**: nothing is stored on or read from a visitor's device, and the
website stays free of JavaScript. So the counting does not depend on a cookie
choice, and the site shows no cookie banner for it. The banner appears only when
admins add Google Analytics ([cookie consent](landing-page.md#cookie-consent)). Laws differ, so have your privacy policy
checked.

| Count | What |
|---|---|
| Page view | a page of the website sent to a browser (`200` or `304`) |
| Visit | a page view that came from outside the site. Links inside the site name it in their `Referer` header |
| Source | of a visit: `utm_source`, else the site it came from (`google.com`), else `(direct)` |
| Campaign | `utm_source / utm_medium / utm_campaign` of a visit, for links you share |
| Store button | a click on a store button of the website |

What this means for the numbers:

- **Visits are not people.** Someone who comes back an hour later is a new visit,
  and so is reloading the first page. Counting people would need an ID.
- **Not counted:** known crawlers, link previews, monitors and scripts; browsers
  that send `Sec-GPC: 1` or `DNT: 1`; pages loaded ahead; pages shown inside the
  app (`?view=app`); pages that were not found; the admin panel and the API.
  Robots that pretend to be a browser are counted.
- **Other addresses of the site:** links from them count as outside, unless it is
  `APP_BASE_URL` or the address the page was opened on.
- **A CDN or proxy that caches pages** hides visits from the server. Let it pass
  them on.

## Store buttons: `GET /go/{store}`

The buttons lead to `/go/android` or `/go/ios`. The server counts the click and
answers `302` to the store address from the App status page, or `404` without
one. The address never comes from the request, so nobody can use it to send
people elsewhere. `robots.txt` keeps crawlers out of `/go/`, and no page can take
the address `go`.

"Get the app" and other links inside a page are not counted: that needs a script.

## Rules

- Names are cut and cleaned: sources keep the host only, never the full address;
  campaign names keep letters, digits, `.`, `_` and `-`. **Don't put personal
  data in campaign names.**
- Counts wait in memory and are saved every 5 seconds, so pages never wait for
  them. A server that stops loses the last seconds. While the database is away
  they wait, up to 5,000 different names.
- At most 2,000 different names per day and kind are stored, so made-up sources
  can't fill the database. Visits and views are still counted for known pages.
- Days are UTC.

## Settings (Settings → Web analytics)

| Key | Default | What |
|---|---|---|
| `web_analytics.collecting` | on | when off, nothing is stored |
| `web_analytics.keep_days` | 365 | days kept, 90 to 730 |

The job `web_analytics.cleanup` deletes older days at 04:15 UTC.

## Admin page

`/admin/web-analytics?days=`: 7, 30 or 90 days. Visits per day and the top 10
pages, first pages, sources, campaigns and store buttons.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `web_analytics.view` | see the page | ✓ | ✓ |

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Who counts, sources, campaigns | `crates/domain/src/web_analytics/model.rs` |
| Waiting counts, report, cleanup | `crates/domain/src/web_analytics/service.rs` |
| Table `web_counts` | `migrations/20260101000032_create_web_analytics.sql`, `crates/infrastructure/src/postgres/web_analytics.rs` |
| Counting each page (`count_view`) | `crates/web/src/app/_site.rs` |
| Store redirect | `crates/web/src/app/_site/go/store.rs` |
| Saving every 5 seconds | `save_web_counts` in `crates/web/src/jobs.rs` |
| Admin page | `crates/web/src/app/admin/web_analytics.rs` |

A new page under `app/_site/` is counted by itself.

## Tests

- Domain (`web_analytics/`): browsers and robots, visits, sources, campaigns,
  limits, report, database away, off switch, cleanup, permission.
- HTTP: `crates/web/tests/web_analytics_test.rs`.
- PostgreSQL: `web_counts_add_up_and_made_up_names_are_stopped`.

## Removing it

Follow "Removing a module" in [the guide](../guides/add-backend-module.md). Also
delete `count_view` and `app/_site/go/`, and let the store buttons use the store
address again.
