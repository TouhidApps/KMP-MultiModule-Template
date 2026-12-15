# Notices

Status: **done, roadmap step 2.3** (backend). Backend: `backend/rust-topcoat`.

## What it does

Admins announce things in the app without a release: news, a slower
service, an outage. Each notice has a title and text in every language,
an optional image, a severity, the platforms it shows on, and a start and
end time.

- **Admin** (`/admin/notices`, sidebar: Content → Notices):
  - The list shows every notice, newest first, with its severity, status,
    dates and platforms. Tabs filter by status: **All**, **Live**,
    **Scheduled**, **Ended**, **Hidden**. More rows load as you scroll.
  - **New notice** opens the form:
    - **Severity**: Info, Warning or Critical, with what each means.
    - **Title** and **Text**, with a tab per language. A red dot marks a
      language with an error. The text is short Markdown.
    - **Image (optional)**: an `https://` address, or an image chosen
      with "Choose from the media library" ([media](media.md)).
    - **Preview** shows each language as the app will show it.
    - **Starts** and **Ends** (UTC). An empty start means now; an empty
      end means it shows until ended or hidden.
    - **Platforms**: Android, iOS, Desktop, Web. None ticked means every
      platform (ticking all four is stored the same way).
    - **Shown**: untick it to hide the notice at once, whatever the dates,
      or to keep it as a draft.
  - The notice's page shows its card as in the app and its status, then
    the form. **Save notice** stays on the page with "Saved.".
  - **End now** (live notices only) sets the end to now; the notice leaves
    the app at its next check, and stays in the list as Ended.
  - **Delete notice** asks for confirmation first. To keep a record of
    what was shown, end it instead.
- **In the app**: `GET /api/v1/notices` returns what to show now (below).

## Statuses

Worked out from the flag and the clock, never stored:

| Status | When |
|---|---|
| Hidden | "Shown" is off |
| Scheduled | shown, and the start is still ahead |
| Live | shown, started, and not ended |
| Ended | shown, and the end has passed |

## Rules

- **Languages** come from `LOCALES`. The default language needs a title
  and text; other languages are optional. The app gets a notice's title
  and text in the same language: the one asked for when both are
  translated, otherwise the default.
- **Lengths:** title up to 120 characters, text up to 2,000.
- **Text** uses the Markdown subset of pages ([pages](pages.md#rules)).
- **Image:** `https://` or a media library address (`/files/public/…`),
  no spaces, up to 500 characters. The API sends library images as full
  URLs.
- **End** must come after the start.
- **Severity:**
  - `info`: news and tips.
  - `warning`: something users should know.
  - `critical`: shown first, and **cannot be closed** (`dismissible:
    false`).
- **Order in the app:** critical, then warning, then info; newest start
  first within each. At most 20.
- **Two admins editing at once:** each save adds 1 to the `revision`. A
  save from an older revision is refused with "Someone else saved this
  notice…", and the admin's text stays in the form.
- **Audit log:** `notice.created`, `notice.updated`, `notice.ended` and
  `notice.deleted`, recording e.g. `notice:"Holiday hours" (warning,
  scheduled)`.

## Permissions

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `notices.view` | the list and every notice, read-only | ✓ | ✓ |
| `notices.manage` | create, edit, end, hide, delete | ✓ | |

## API for the app

`GET /api/v1/notices?platform=android&locale=bn`
- Public: no sign-in is needed.
- `platform` (`android`, `ios`, `desktop`, `web`) adds the notices meant
  only for that platform. Without it, only notices for every platform
  come. An unknown value is a `422`.
- Without `locale`, `Accept-Language` decides.

```json
{ "data": { "items": [
    { "id": "01a2…", "severity": "critical", "dismissible": false,
      "title": "Payments are slow right now",
      "bodyMd": "We are working on it.", "bodyHtml": "<p>We are working on it.</p>\n",
      "imageUrl": null,
      "startsAt": "2026-01-01T03:40:00Z", "endsAt": "2026-01-01T10:40:00Z",
      "locale": "en", "fallback": true },
    { "id": "01a2…", "severity": "info", "dismissible": true,
      "title": "নতুন: ডার্ক মোড", "bodyMd": "…", "bodyHtml": "…",
      "imageUrl": "https://cdn.example.com/dark.png",
      "startsAt": "2025-12-30T04:40:00Z", "endsAt": null,
      "locale": "bn", "fallback": false } ] },
  "error": null }
```
- `fallback: true` means that notice is not written in the language asked
  for; `locale` says which language you got.
- `Cache-Control: public, max-age=60` and `Vary: Accept-Language`.
- The `ETag` covers the language, the platform and each live notice's id
  and revision. It changes when a notice starts, ends, changes or is
  hidden. Send it back in `If-None-Match` to get `304`.

KMP side, not built yet (roadmap phase 7):
- A `feature/notice` module: fetch on start and on resume (`core/network`,
  `ResultNet`), keep the last answer and `ETag` in `core/database`.
- Show the first notice as a banner or card on the home screen, coloured
  by `severity`, with a close button only when `dismissible`.
- Remember closed notice `id`s in `core/preferences`, so a closed notice
  stays closed. An edited notice keeps its id and stays closed too.
- Render `bodyHtml`, or `bodyMd` with a Markdown renderer. Open links in
  the `InAppBrowser`.

## Table

`notices`:
- `title`, `body` (`jsonb` per language)
- `image_url` (`https://` only), `severity`, `platforms` (`text[]`, empty
  means all)
- `starts_at`, `ends_at` (checked: after the start), `active`
- `revision`, `created_at`, `updated_at`, `updated_by`
- Indexes: newest first for the list; a partial index on `starts_at` for
  shown notices, for the app's query.

## Where things are

| Piece | Path |
|---|---|
| Model, rules, service | `crates/domain/src/notices/` |
| PostgreSQL | `crates/infrastructure/src/postgres/notices.rs` |
| Table and permissions | `migrations/20260101000019_create_notices.sql` |
| Admin | `crates/web/src/app/admin/notices.rs`, `notices/rows.rs`, `notices/new.rs`, `notices/notice_id.rs` |
| The card (admin preview) | `crates/web/src/ui/notice_view.rs` |
| Date-and-time inputs (UTC) | `crates/web/src/http/datetime_local.rs` |
| Shared with banners: statuses, dates, platforms, `https://` check | `crates/domain/src/shared/schedule.rs`, `crates/web/src/ui/schedule.rs`, `crates/web/src/ui/form_feedback.rs` |
| API | `crates/web/src/app/api/v1/notices.rs` |

## Tests

- Domain:
  - `notices/model.rs`: statuses, platforms, validation (image, dates,
    Markdown, required language), severities.
  - `notices/service.rs`: what the app gets per platform and its order,
    status tabs, the revision check, end now, permissions.
- Web: `http/datetime_local.rs` (UTC round trip, empty, nonsense).
- HTTP: `crates/web/tests/notices_test.rs`:
  - create with field errors, preview, edit, stale save, end now, delete
  - status tabs and infinite scroll
  - the API: platform filter, order, `dismissible`, per-notice fallback,
    `ETag`/304 and a new `ETag` after end now
  - Viewer rights
- PostgreSQL: `notices_filter_by_status_page_and_check_revisions` (also
  the end-after-start check in the table).
