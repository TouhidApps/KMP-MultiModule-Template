# Promo banners

Status: **done, roadmap step 2.4** (backend). Backend: `backend/rust-topcoat`.

## What it does

Admins put pictures in fixed places in the app, such as an offer at the
top of home, without a release. Each banner has an image and alt text per
language, an optional link, a placement, a priority, the platforms it
shows on, and a start and end time. The app reports taps, so each banner
has a click count.

- **Admin** (`/admin/banners`, sidebar: Content → Promo banners):
  - The list shows every banner, newest first, with a thumbnail, its
    dates, platforms, status, placement, priority and clicks.
  - Two rows of tabs filter it:
    - status: **All**, **Live**, **Scheduled**, **Ended**, **Hidden**
    - placement: **All places**, **Home, top**, **Home, between items**,
      **More screen**

    More rows load as you scroll.
  - **New banner** opens the form:
    - **Image**: an `https://` address per language, or an image chosen
      with "Choose from the media library" ([media](media.md)). Languages
      without their own image use the default one.
    - **Alt text**: what the picture says, per language, for screen
      readers. It also names the banner in the admin.
    - **Link** (optional): `https://…` opens a page in the in-app browser;
      `app:settings` or `app:plans/pro` opens a screen in the app.
    - **Placement** and **Priority** (0–100, higher shows first).
    - **Preview** shows each language as the app will, and what a tap
      opens.
    - **Starts**, **Ends** (UTC), **Platforms** and **Shown**, as for
      [notices](notices.md).
  - The banner's page shows it as in the app, with its status and click
    count, then the form. **Save banner** stays on the page with "Saved.".
  - **End now** (live banners only) sets the end to now.
  - **Delete banner** asks for confirmation first. It also deletes the
    click count; to keep the count, end the banner instead.
- **In the app**: `GET /api/v1/banners` returns what to show, and
  `POST /api/v1/banners/{id}/clicks` counts a tap (below).

## Placements

| Placement | `placement` | Image size | In the app |
|---|---|---|---|
| Home, top | `home_top` | 1200 × 500 | A carousel at the top of home |
| Home, between items | `home_feed` | 1200 × 630 | A card between the home items |
| More screen | `more` | 1200 × 300 | A strip on the More screen |

The sizes are hints for designers; the server doesn't check images. To
add a placement, add it to `Placement` in
`crates/domain/src/banners/model.rs` and to the table's `CHECK` in a new
migration.

## Statuses

Worked out from the flag and the clock, never stored. They are the same
as for [notices](notices.md#statuses): Hidden, Scheduled, Live, Ended.

## Rules

- **Languages** come from `LOCALES`. The default language needs an image
  and alt text; other languages are optional. The app gets a banner's alt
  text and image in the language asked for when both are there, otherwise
  in the default language (`fallback: true`).
- **Lengths:** alt text up to 80 characters; image and link up to 500.
- **Image:** `https://` or a media library address, no spaces. The API
  sends library images as full URLs.
- **Link:** `https://…`, or `app:` followed by lower-case letters, digits,
  `_`, `-` and `/`, starting with a letter or digit. The table refuses
  anything else, so a `javascript:` link can't get in.
- **End** must come after the start.
- **Order in the app:** by placement, then priority (higher first), then
  newest start. At most 30 banners.
- **Clicks** count only while the banner is live, and an admin save never
  changes them. They are totals, not unique users.
- **Two admins editing at once:** each save adds 1 to the `revision`. A
  save from an older revision is refused with "Someone else saved this
  banner…", and the admin's text stays in the form.
- **Audit log:** `banner.created`, `banner.updated`, `banner.ended` and
  `banner.deleted`, recording e.g. `banner:"Pro plan" (home_top, live)`.
  Clicks are not audited.

## Permissions

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `banners.view` | the list, every banner read-only, click counts | ✓ | ✓ |
| `banners.manage` | create, edit, end, hide, delete | ✓ | |

## API for the app

`GET /api/v1/banners?platform=android&placement=home_top&locale=bn`
- Public: no sign-in is needed.
- `platform` (`android`, `ios`, `desktop`, `web`) adds the banners meant
  only for that platform. Without it, only banners for every platform
  come.
- `placement` keeps one placement. Without it, all placements come, so one
  call fills every screen.
- An unknown `platform` or `placement` is a `422`.
- Without `locale`, `Accept-Language` decides.

```json
{ "data": { "items": [
    { "id": "01a2…", "placement": "home_top", "priority": 80,
      "title": "প্রো প্ল্যানে ২০% ছাড়",
      "imageUrl": "https://cdn.example.com/pro-bn.png",
      "linkType": "screen", "link": "plans/pro",
      "startsAt": "2025-12-31T04:40:00Z", "endsAt": "2026-01-04T04:40:00Z",
      "locale": "bn", "fallback": false },
    { "id": "01a2…", "placement": "home_top", "priority": 40,
      "title": "Invite friends", "imageUrl": "https://…",
      "linkType": "web", "link": "https://example.com/invite",
      "startsAt": "…", "endsAt": null, "locale": "en", "fallback": true } ] },
  "error": null }
```
- `title` is the alt text.
- `linkType` is `web` (open `link` in the in-app browser), `screen` (open
  the app route `link`, without `app:`) or `null` (no link).
- `Cache-Control: public, max-age=60` and `Vary: Accept-Language`.
- The `ETag` covers the language, platform, placement and each live
  banner's id and revision. Clicks don't change it. Send it back in
  `If-None-Match` to get `304`.

`POST /api/v1/banners/{id}/clicks`
- No body, no sign-in.
- `204` when counted; `404` when the banner is unknown or no longer live
  (an old screen). The app can ignore the answer.
- Send one per tap, and don't retry in a loop.

KMP side, not built yet (roadmap phase 7):
- A `feature/banners` module: fetch on start and on resume (`core/network`,
  `ResultNet`), and keep the last answer and `ETag` in `core/database`.
- `home_top` as a pager with dots that turns every few seconds;
  `home_feed` as a card; `more` as a strip. Load images with the app's
  image loader, with `title` as the content description.
- On tap: `web` opens the `InAppBrowser`; `screen` maps the route to a
  Navigation 3 `Route` (unknown routes do nothing). Send the click in the
  background, and log a `ui_click` with the banner id.

## Table

`banners`:
- `title`, `image_url` (`jsonb` per language)
- `link` (checked: `https://…` or `app:route`), `placement`, `priority`
  (0–100), `platforms` (`text[]`, empty means all)
- `starts_at`, `ends_at` (checked: after the start), `active`
- `clicks` (`bigint`), `revision`, `created_at`, `updated_at`, `updated_by`
- Indexes: newest first for the list; a partial index on
  `(placement, starts_at)` for shown banners, for the app's query.

## Where things are

| Piece | Path |
|---|---|
| Model, rules, service | `crates/domain/src/banners/` |
| Shared with notices: statuses, dates, platforms, image address check | `crates/domain/src/shared/schedule.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/banners.rs` (status filter: `schedule_status_matches!` in `postgres/mod.rs`) |
| Table and permissions | `migrations/20260101000020_create_banners.sql` |
| Admin | `crates/web/src/app/admin/banners.rs`, `banners/rows.rs`, `banners/new.rs`, `banners/banner_id.rs` |
| The card and thumbnail | `crates/web/src/ui/banner_view.rs` |
| Shared admin pieces (tabs, dates, start/end/platform fields, form messages) | `crates/web/src/ui/schedule.rs`, `crates/web/src/ui/form_feedback.rs` |
| API | `crates/web/src/app/api/v1/banners.rs`, `banners/banner_id.rs` |

## Tests

- Domain:
  - `banners/model.rs`: links (web, screen, refused schemes), required
    language, per-language images, priority, dates, placements.
  - `banners/service.rs`: what the app gets per platform and placement
    and its order, clicks (live only, kept across edits), the revision
    check, end now, the list filters, permissions.
  - `shared/schedule.rs`: statuses, the window, image addresses (`https://` or library),
    platforms.
- Web: `ui/schedule.rs` (form values, both bad dates reported).
- HTTP: `crates/web/tests/banners_test.rs`:
  - create with every field error at once, preview, edit, stale save,
    end now, delete
  - status and placement tabs, infinite scroll
  - the API: platform, placement, language fallback, link types, `422`
  - clicks: counted, refused when hidden, ended or unknown; the `ETag`
    stays after a click and changes after end now
  - Viewer rights
- PostgreSQL: `banners_filter_count_clicks_and_check_revisions` (also the
  table's link check, and that a save never resets clicks).
