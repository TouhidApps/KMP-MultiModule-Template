# Pages (CMS)

Status: **done, part 1 of roadmap step 2.1**. The Privacy policy and Terms
are their own module, with versions and user consent ([legal](legal.md)). Backend:
`backend/rust-topcoat`.

## What it does

Admins write pages such as About or Help once, in every language, and they
show on the website and in the app, with no deploy and no app release.

- **Admin** (`/admin/pages`, sidebar: Content → Pages):
  - The list shows each page's title, address, Published/Draft, its languages
    and when it last changed. Published pages have an "Open" link.
  - The editor has these fields:
    - **Address** (slug).
    - **Title**, **Description** and **Text**, one tab per language. A red dot
      marks a language with an error; a grey dot marks one that is not filled in.
    - **Published**.
  - **Preview** renders every language as the website will, and shows any
    Markdown problem above it.
  - Saving keeps you on the page with "Saved.".
  - **Delete page** asks for confirmation first. To hide a page for a while,
    untick Published instead.
- **Website**:
  - `/about` shows the page in the default language, and `/bn/about` in Bangla.
  - A page that is not translated shows the default language's text, marked
    with that language (`<html lang="en">`), so the page is never empty.
  - Translated pages get a language switcher and `hreflang` links, and each
    language they are written in is listed in `/sitemap.xml` with `lastmod`.
  - The description goes into the `<meta name="description">` and Open Graph
    tags; if it is empty, the title is used.
- **In the app**, either:
  - open `{WEB_URL}{language}/{slug}?view=app` in the in-app browser.
    `?view=app` hides the site header and footer. `/en/about` works too; its
    canonical URL is `/about`.
  - or read `GET /api/v1/pages/{slug}?locale=bn` and show the page natively.

A fresh database has a published **About** page in English and Bangla,
written as template text. Rewrite it for your app.

## Rules

- **Address:** lower-case letters, digits and single dashes, up to 60
  characters, unique. These slugs are refused because the site already uses
  them:
  - its own paths and names: `admin`, `api`, `auth`, `files`, `health`,
    `static`, `sitemap`, `robots`, `uat`, `prod`, `www`, `index`, `home`
  - the legal pages: `privacy`, `terms`, `legal`
  - the FAQ page: `faq`
  - language codes (`en`, `bn`)

  Fixed routes always win over page addresses in the router too.
- **Languages** come from `LOCALES`. The first one (the default) must have a
  title and a text; other languages are optional and fall back to it.
- **Lengths:**
  - title: up to 120 characters
  - description: up to 200 characters (search engines show about 160)
  - text: up to 100,000 characters
- **At most 200 pages** (`MAX_PAGES`), so the admin list and the sitemap stay
  small without paging.
- **Markdown subset** (`app_domain::shared::check_markdown`):
  - Allowed:
    - headings: `##` and `###`
    - text: paragraphs, `---`, block quotes, bullet and numbered lists
    - formatting: `**bold**`, `*italic*`, `` `code` `` and code blocks
    - links to `https:`, `mailto:`, a page of this site (`/about`) or a
      heading (`#contact`)
  - Images: `![alt](https://…)` or a [media library](media.md) image
    `![alt](/files/public/…)`.
  - Refused, with the line number:
    - HTML
    - `#` (the title is the only one), and `####` or smaller
    - other links: `http:`, `javascript:`, `data:`, `//host`
  - Tables are plain text.

  The website, the preview and `bodyHtml` share one renderer (`ui/markdown.rs`).
  It is safe even for text that skipped the check: HTML is shown as text,
  other images as their description, bad links as plain text. Headings get ids
  (`Contact us` → `#contact-us`; Bangla is kept).
- **Two admins editing at once:**
  - Each save adds 1 to the page's `revision`.
  - A save based on an older revision is refused with "Someone else saved
    this page…". The admin's text stays in the form, so nothing is lost.
- **Drafts** never reach the website or the API (404).
- **Audit log:**
  - `page.created` and `page.updated` record the page and its state, for
    example `page:about (published)`. A changed address is recorded as
    `page:help → page:support (draft)`.
  - `page.deleted` records the page, for example `page:about`.

## Permissions

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `pages.view` | the list and the editor, read-only | ✓ | ✓ |
| `pages.manage` | create, edit, publish, delete | ✓ | |

## API for the app

`GET /api/v1/pages/{slug}?locale=bn`
- Public: no sign-in is needed.
- Without `locale`, `Accept-Language` decides.

```json
{ "data": {
    "slug": "about", "locale": "en", "fallback": true,
    "title": "About us", "description": "Who makes the app, and how to reach us.",
    "bodyMd": "We build an app…\n\n## What we care about\n…",
    "bodyHtml": "<p>We build an app…</p>\n<h2 id=\"what-we-care-about\">…",
    "url": "https://example.com/about",
    "updatedAt": "2026-01-01T00:00:00Z" },
  "error": null }
```
- `fallback: true` means the page is not written in the language asked for,
  and `locale` says which language you got.
- `Cache-Control: public, max-age=300` and `Vary: Accept-Language`.
- The `ETag` changes with every save and with the language served. Send it
  back in `If-None-Match` to get `304`.
- Drafts and unknown slugs return `404 not_found`.

KMP side, not built yet:
- Show the page with the `InAppBrowser` and `?view=app` (simplest). Or show
  it natively from `bodyMd`, in a `feature/content` module (`core/network`
  call, `ResultNet`, a cache in `core/database`), with the language from
  `Language.code`.

## Where things are

| Piece | Path |
|---|---|
| Model, rules, service | `crates/domain/src/pages/` |
| Markdown subset check | `crates/domain/src/shared/markdown.rs` |
| Renderer, `prose` component | `crates/web/src/ui/markdown.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/pages.rs` |
| Table and About seed | `migrations/20260101000016_create_pages.sql` |
| Admin | `crates/web/src/app/admin/pages.rs`, `pages/new.rs`, `pages/page_id.rs` |
| Website | `crates/web/src/app/_site/lang_or_slug.rs`, `lang_or_slug/slug.rs` |
| API | `crates/web/src/app/api/v1/pages/slug.rs` |
| `ETag` helpers (shared with remote config) | `crates/web/src/http/etag.rs` |

## Tests

- Domain:
  - `pages/model.rs`: slugs, required language, lengths, Markdown.
  - `pages/service.rs`: drafts, revision check, unique slugs, renames,
    permissions, delete, the 200-page cap.
  - `shared/markdown.rs`
- Renderer: `crates/web/src/ui/markdown.rs` (heading ids, lazy images; script, image and
  link stripping).
- HTTP: `crates/web/tests/pages_test.rs`:
  - publishing, language fallback, the bare app view, form errors, stale saves
  - the preview
  - Viewer rights
  - the API with `ETag`/304
  - the sitemap
- PostgreSQL: `pages_round_trip_with_a_revision_check`. It also checks that
  the seeded About page passes the Markdown check.
