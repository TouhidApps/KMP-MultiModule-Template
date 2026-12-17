# FAQs

Status: **done, roadmap step 2.2** (backend). Backend: `backend/rust-topcoat`.

## What it does

Admins write the questions people ask most, once, in every language. They
show on the landing page, at `/faq` and in the app, with no deploy and no
app release.

- **Admin** (`/admin/faqs`, sidebar: Content → FAQs):
  - The list shows the FAQs in order, with their languages. Hidden FAQs
    are marked "Hidden".
  - **↑ / ↓** move a FAQ one place. The list updates in place.
  - **New FAQ** adds one at the end. The form has:
    - **Question** and **Answer**, with a tab per language. A red dot marks
      a language with an error.
    - **Shown**: untick it to hide the FAQ without deleting it.

    **Preview** renders every language's answer as the website will.
  - **Edit** saves and stays on the page with "Saved.". **Delete FAQ** asks
    for confirmation first.
  - **Import** adds many FAQs at once (see below). **Export CSV**
    downloads them all in the import's format.
- **Website**:
  - The landing page shows the first six FAQs, with "See all questions →"
    when there are more. The section is hidden while there are none.
  - `/faq` lists every shown FAQ. The site header's "FAQ" link goes there.
  - `/bn/faq` shows the Bangla text. A FAQ that is not translated shows in
    the default language, marked as such (`lang="en"`). The page gets
    language tabs and `hreflang` links when FAQs are translated.
  - `?view=app` hides the site header and footer, for the in-app browser.
  - `/faq` carries schema.org `FAQPage` data for search engines. `/faq`
    and `/bn/faq` are in `/sitemap.xml` while there are shown FAQs.
- **In the app**, either:
  - open `{WEB_URL}{language}/faq?view=app` in the in-app browser,
  - or read `GET /api/v1/faqs?locale=bn` and show them natively.

A fresh database has the four FAQs the landing page used to hard-code, in
English and Bangla. They are template text: rewrite them for your app.

## Import

1. Paste the rows into the box. Either:
   - a CSV file's text, or
   - cells copied from Excel, Numbers or Google Sheets (they paste
     separated by tabs), header row included.
2. Choose what to do:
   - **Add** puts the rows after the current FAQs.
   - **Replace** deletes every current FAQ first.
3. **Check rows** shows every row, with its problems in the default
   language's field names. Nothing changes yet.
4. When every row is fine, **Import N FAQs** imports them all in one
   transaction (Replace asks for confirmation). The rows are checked again
   first, so an import never half-happens.

The header names the columns, in any order:

```text
question[en],answer[en],question[bn],answer[bn],active
```

- `question` and `answer` without a language mean the default language.
- Other languages may be left out or empty.
- `active` is `yes` or `no` (also `true`/`false`, `1`/`0`). Empty means yes.
- Cells in quotes may hold commas and line breaks (`""` is one quote).

The checks:
- The file must have a header, at least one row, and at most 1,000 KB.
- Unknown or repeated columns are refused, and the default language's
  question and answer columns are required.
- Each row must pass the same rules as the form.
- No row may have more cells than the header.
- No question may appear twice in the file. With Add, no question may
  already be in the list (compared case-insensitively, in the default
  language).
- The import may not take the list past 200 FAQs.

**Round trip:** export, edit the file in a spreadsheet, then import it with
Replace. The export guards cells that start with `=`, `+`, `-` or `@` with
a `'`, so spreadsheets don't run them as formulas; the import removes the
guard. A Markdown list (`- Android`) survives this unchanged.

File upload (rather than pasting) comes with the media library, step 2.5.

## Rules

- **Languages** come from `LOCALES`. The default language needs a question
  and an answer; other languages are optional and fall back to it. A
  question and its answer are always shown in the same language.
- **Lengths:**
  - question: up to 200 characters
  - answer: up to 5,000 characters
- **At most 200 FAQs** (`MAX_FAQS`), so one page lists them all without
  paging.
- **Answers** use the Markdown subset of pages ([pages](pages.md#rules)).
- **Order:** each FAQ has a `position`. New FAQs go to the end. A move
  swaps two neighbours and renumbers the list 1, 2, 3….
- **Two admins editing at once:** each save adds 1 to the FAQ's `revision`.
  A save from an older revision is refused with "Someone else saved this
  FAQ…", and the admin's text stays in the form.
- The page slug `faq` is reserved, so no page can take `/faq`.
- **Audit log:**
  - `faq.created`, `faq.updated` and `faq.deleted` record the question,
    for example `faq:"Is the app free?" (hidden)`.
  - `faq.moved` records e.g. `faq:"Is the app free?" up`.
  - `faq.imported` records e.g. `12 FAQs added` or `12 FAQs, replacing 4`.

## Permissions

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `faqs.view` | the list, every FAQ read-only, the export | ✓ | ✓ |
| `faqs.manage` | add, edit, move, hide, delete, import | ✓ | |

## API for the app

`GET /api/v1/faqs?locale=bn`
- Public: no sign-in is needed.
- Without `locale`, `Accept-Language` decides.
- Returns the shown FAQs, in order:

```json
{ "data": {
    "locale": "bn",
    "url": "https://example.com/bn/faq",
    "items": [
      { "id": "00000000-0000-7000-8000-000000000201",
        "question": "অ্যাপটি কি বিনামূল্যে?", "answerMd": "হ্যাঁ। …", "answerHtml": "<p>হ্যাঁ। …</p>\n",
        "locale": "bn", "fallback": false },
      { "id": "…", "question": "Can I use it offline?", "answerMd": "…", "answerHtml": "…",
        "locale": "en", "fallback": true } ] },
  "error": null }
```
- `fallback: true` means that FAQ is not written in the language asked for,
  and its `locale` says which language you got.
- `Cache-Control: public, max-age=300` and `Vary: Accept-Language`.
- The `ETag` changes with any edit, move, hide or delete, and with the
  language. Send it back in `If-None-Match` to get `304`.

KMP side, not built yet:
- Simplest: a "Help" or "FAQ" item in More opens
  `{WEB_URL}{language}/faq?view=app` in the `InAppBrowser`.
- Native: a `feature/content` module (`core/network` call, `ResultNet`,
  a cache in `core/database` keyed by `ETag`). Show the list as expandable
  rows, with the language from `Language.code`.

## Table

`faqs`:
- `question`, `answer` (`jsonb` per language)
- `active`
- `position` (not unique, so two rows can swap without a conflict)
- `revision`, `created_at`, `updated_at`, `updated_by`

## Where things are

| Piece | Path |
|---|---|
| Model, rules, service | `crates/domain/src/faqs/` |
| Import format and checks | `crates/domain/src/faqs/import.rs` |
| CSV and pasted-cells reader | `crates/domain/src/shared/csv.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/faqs.rs` |
| Table and starting FAQs | `migrations/20260101000018_create_faqs.sql` |
| Admin | `crates/web/src/app/admin/faqs.rs`, `faqs/new.rs`, `faqs/faq_id.rs`, `faqs/import.rs`, `faqs/export.rs` |
| Website | `crates/web/src/ui/faq_view.rs`, `ui/landing_view.rs` (landing section), `app/_site/faq.rs`, `lang_or_slug/slug.rs` |
| API | `crates/web/src/app/api/v1/faqs.rs` |

## Tests

- Domain:
  - `faqs/model.rs`: required language, lengths, Markdown.
  - `faqs/import.rs`: the header, short column names, row problems,
    duplicates, the 200 limit, the modes.
  - `faqs/service.rs`: the order, moves, the revision check, import add
    and replace, the limit, permissions.
  - `shared/csv.rs`: quotes, line breaks, tabs, Bangla, the formula guard,
    broken quotes.
- Website: `crates/web/src/ui/faq_view.rs` (the structured data cannot
  close its `<script>`).
- HTTP: `crates/web/tests/faqs_test.rs`:
  - the landing page, `/faq`, `/bn/faq`, `?view=app` and the sitemap
  - the hidden section when there are no FAQs
  - add, edit, move, stale save, delete
  - import check, add and replace, and the export → import round trip
  - the API with per-FAQ fallback and `ETag`/304
  - Viewer rights
- PostgreSQL: `faqs_keep_order_check_revisions_and_import_all_or_nothing`.
  It also checks that the starting FAQs pass the rules.
