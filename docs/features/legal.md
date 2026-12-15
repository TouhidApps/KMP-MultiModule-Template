# Privacy policy and Terms (versioned, with consent)

Status: **done, part 2 of roadmap step 2.1** (backend). Backend:
`backend/rust-topcoat`. App side: the `kmp-legal-consent` skill (not built yet,
see the end of this page).

## What it does

Admins write the Privacy policy and the Terms of service on the admin
panel. Each publish makes a new **version** that never changes again. The
website and the app always show the version in effect. When a version is
marked "users must accept", the app asks every signed-in user to accept it
before they go on. Each acceptance is recorded: who, which version, which
language, a SHA-256 of the exact text, when, from which platform and build.

- **Admin** (`/admin/legal`, sidebar: Content → Privacy and terms):
  - One card per document, which shows:
    - the version in effect, and a link to its public page
    - an announced next version, with its date
    - the draft, if there is one
    - a table of every published version: when it took effect, whether users
      had to accept it, and how many users accepted it
  - **Start a draft** copies the newest published text. The first draft
    starts from the built-in template (`crates/domain/src/legal/templates/`).
    The template has placeholders such as `{{APP_NAME}}` and
    `[REVIEW: …]` notes.
  - The draft editor has these fields, each with a tab per language:
    - **Title**
    - **Text** (Markdown)
    - **What changed** (from version 2 on)

    It also has **Preview** and **Save draft**. Saving keeps you on the
    page with "Saved.".
  - The **Publish** section (needs `legal.publish`) has:
    - **In effect from (UTC)**: empty means now; a later time announces the
      version first.
    - **Users must accept this version**: always on for version 1.

    It asks for confirmation, because a published version is final.
  - **Delete draft** asks for confirmation first.
  - A published version opens read-only, with its text in every language
    and the count of users who accepted it (at sign-up or again later).
- **Website**:
  - `/privacy` and `/terms` show the version in effect. The page shows:
    - "Version N · in effect from …"
    - a notice for an announced next version, with what changed
    - the list of every version that took effect
  - `/privacy/v/2` shows one version, current or not, so anyone can read
    the exact text a user accepted. A version that is not in effect is
    marked so.
  - `/bn/privacy` shows the Bangla text; `?view=app` hides the site header
    and footer (for the in-app browser). An untranslated version shows the
    default language.
  - Until the first publish, `/privacy` and `/terms` show the built-in
    template text (with "Template text, shown in UAT only" outside PROD), so
    the store listing's links work from day one.

## Rules

- **Versions:**
  - Numbers go 1, 2, 3… per document.
  - There is one draft per document at a time.
  - A published version is never changed or deleted. Fixing a typo means
    publishing a new version without "users must accept".
  - The database enforces this too: a trigger refuses `UPDATE` and `DELETE`
    of published rows.
- **In effect:** the version in effect is the newest published one whose
  time has come.
  - Only one announced (future) version may wait at a time.
  - The time can be at most 365 days ahead, and not in the past (5 minutes
    of clock difference count as now).
- **Who must accept:** a user must accept when the newest version in effect
  that requires acceptance is newer than the newest version they accepted.
  So version 3 without "must accept" does not ask users who accepted
  version 2.
- **Publishing checks:**
  - The default language needs a title and a text.
  - No `{{PLACEHOLDER}}` or `[REVIEW: …]` may be left ("Replace these
    before publishing: …"). A draft may keep them.
  - When users must accept a version above 1, "What changed" is required in
    the default language, because users read it first.
  - The same Markdown subset as pages ([pages](pages.md#rules)).
- **Lengths:**
  - title: up to 120 characters
  - text: up to 100,000 characters
  - what changed: up to 300 characters
- **Two admins editing at once:** each save adds 1 to the draft's revision.
  A save from an older revision is refused and the text stays in the form.
- **Accepting** (from the app):
  - 1 or 2 version ids at once (sign-up accepts both documents).
  - Each must be the version in effect, otherwise
    `409 legal_version_not_current`. The app then reloads the status and
    shows the new text.
  - Accepting the same version again is fine and records nothing new.
  - Acceptances are deleted with the user's account.
- **Audit log:**
  - `legal.draft_created`, `legal.draft_saved` and `legal.draft_deleted`
    record e.g. `terms v2`.
  - `legal.published` records e.g. `terms v2 (users must accept, from
    2026-02-01 00:00 UTC)`.

## Permissions

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `legal.view` | the list and every version, read-only | ✓ | ✓ |
| `legal.edit` | start, edit and delete drafts | ✓ | |
| `legal.publish` | publish a draft | ✓ | |

Publishing is a separate permission, so a writer can prepare text that a
second person reviews and publishes.

## API for the app

All three answer in the usual `{data, error}` envelope.

`GET /api/v1/legal/{type}?locale=bn` (`type`: `privacy` or `terms`)
- Public; without `locale`, `Accept-Language` decides.
- Returns the version in effect, as Markdown and safe HTML, plus the next
  one when it is announced:

```json
{ "data": {
    "type": "terms", "id": "01a2…", "version": 2, "locale": "en", "fallback": true,
    "title": "Terms of service", "bodyMd": "…", "bodyHtml": "<p>…",
    "effectiveAt": "2026-01-01T00:00:00Z", "publishedAt": "2025-12-02T00:00:00Z",
    "url": "https://example.com/terms",
    "upcoming": { "version": 3, "effectiveAt": "2026-03-01T00:00:00Z",
                  "changeSummary": "New rules for content.", "requiresAcceptance": true } },
  "error": null }
```
- `404 legal_not_published` before the first publish, and `404 not_found`
  for an unknown type.
- `Cache-Control: public, max-age=300`, `Vary: Accept-Language`, `ETag`
  (send it back in `If-None-Match` to get `304`).

`GET /api/v1/legal/status?locale=bn` (bearer token)
- Never cached.
- A document that was never published is left out of `items`.

```json
{ "data": { "items": [
    { "type": "terms", "currentId": "01a2…", "currentVersion": 2,
      "acceptedVersion": 1, "mustAccept": true, "title": "Terms of service",
      "changeSummary": "New rules for content.", "url": "https://example.com/terms" } ] },
  "error": null }
```

`POST /api/v1/legal/acceptances` (bearer token)

```json
{ "versionIds": ["01a2…", "01a3…"], "source": "signup", "locale": "bn",
  "platform": "android", "appBuild": 15 }
```
- `source`: `signup` or `reaccept`.
- `platform`: `android`, `ios`, `desktop` or `web`.
- Returns `201 {"accepted": 2}`: how many acceptances are new.
- `409 legal_version_not_current` for a stale id.
- `422` with `fields.versionIds` for 0, more than 2 or malformed ids.

KMP side, not built yet (`kmp-legal-consent`):
- Links in More, Settings and the sign-in screens open
  `{WEB_URL}{language}/privacy?view=app` in the in-app browser.
- Sign-up has a required checkbox. After sign-up, the app sends both
  current ids with `source: signup`.
- After sign-in and on app start, the app calls `status`. If any item has
  `mustAccept`, it shows a blocking screen with `changeSummary` and a link,
  then sends `source: reaccept`.

## Tables

- `legal_versions`:
  - `doc_type`, `version` (unique together)
  - `title`, `body`, `change_summary` (`jsonb` per language)
  - `requires_acceptance`
  - `effective_at` and `published_at`, both `NULL` for a draft
  - `published_by`, `revision`, `created_at`, `updated_at`
  - a partial unique index allows one draft per document
- `legal_acceptances`:
  - `user_id` (deleted with the user), `version_id`, `doc_type`, `version`
  - `locale`, `body_sha256`, `source`, `platform`, `app_build`,
    `accepted_at`
  - unique on (`user_id`, `version_id`)

## Where things are

| Piece | Path |
|---|---|
| Model, rules, service, templates | `crates/domain/src/legal/` |
| PostgreSQL | `crates/infrastructure/src/postgres/legal.rs` |
| Tables, trigger, grants | `migrations/20260101000017_create_legal_versions.sql` |
| Admin | `crates/web/src/app/admin/legal.rs`, `legal/version_id.rs` |
| Website | `crates/web/src/ui/legal_view.rs`, `app/_site/privacy.rs`, `terms.rs`, `*/v/version.rs`, `lang_or_slug/slug.rs` |
| API | `crates/web/src/app/api/v1/legal.rs`, `legal/` |

To add another document (for example a cookie policy), add a
`LegalDocType` variant with its slug, label and template, then widen the two
`CHECK`s in a new migration.

## Tests

- Domain:
  - `legal/model.rs`: the version in effect, upcoming and draft;
    `must_accept`; placeholders; lengths.
  - `legal/service.rs`: drafts from the template and from the last version,
    the revision check, publish rules (placeholders, dates, what changed,
    one upcoming), permissions, accepting, the status.
- HTTP: `crates/web/tests/legal_test.rs`:
  - the template fallback and `legal_not_published`
  - the admin flow from template to published, with the placeholder check
  - the app's accept and re-accept loop, and `legal_version_not_current`
  - an announced version on the site and in the API, old versions, `?view=app`
  - Viewer and editor rights
- PostgreSQL:
  `legal_versions_are_final_once_published_and_acceptances_unique` (the
  trigger, one draft per document, duplicate acceptances).
