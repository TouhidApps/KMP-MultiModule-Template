# Landing page

Status: **6.1 done** (content from admin). Next: 6.1b (page cache), then 6.3 and
6.4 (search engines). Backend: `backend/rust-topcoat`.

## What it does

Admins write the public page at `/` themselves, with no deploy.

- **Admin** (`/admin/landing`, sidebar: Content → Landing page), one form:

  | Part | Fields |
  |---|---|
  | Announcement | text, optional link. A bar above the menu of the landing page; empty: no bar |
  | Top of the page | small line, title, subtitle, picture, what the picture shows |
  | Main button | text, address (empty: the store buttons further down) |
  | Features | heading, up to 6 cards: emoji, title, text. **Up / Down** change the order |
  | Store buttons | title, text |

  - The form opens with what the website shows now. Emptying a field brings
    its built-in text back; emptying every feature brings the built-in six back.
  - **Preview** shows the real page in each language, without saving. Links in
    it don't open, and an address that would be refused is left out.
  - **Up / Down** change the order in the form; **Save and publish** keeps it.
  - A save shows on the next visit. If someone else saved in between, it is
    refused and your text stays in the form.
- **Store addresses** come from App status and the **questions** from
  [FAQs](faqs.md).

`/` shows the default language (the first of `LOCALES`). Texts in other
languages are stored and previewed; their addresses (`/bn`) come with step 6.2.
The fixed words around the content (menu, "See what it does", "Coming soon") are
English until then.

## Rules

- Built-in texts are in `crates/domain/src/landing/built_in.rs`, in English and
  Bangla. Change them there for a new project, or on the page.
- A field saved unchanged is stored empty, so it follows the built-in text
  when a later version of the app changes it.
- A text written in any language needs the default language too.
- **Picture:** the media library or `https://`. `http://` is refused. An image
  used here can't be deleted from the library.
- **Links:** `https://…`, a path on this site (`/contact`) or a part of the page
  (`#features`). `javascript:`, `http://`, `mailto:` and `//other-site` are
  refused.
- Every text is escaped; HTML shows as text.
- Permissions: `landing.view`, `landing.manage`. The built-in Admin role has
  both, Viewer only the first. Each save writes "Changed the landing page" to
  the audit log.

## Table

`landing_page` (migration 38) has at most one row: `content` (`jsonb`, the fields
of `LandingContent`), `revision`, `updated_at`, `updated_by`. Without a row, the
page shows the built-in text. A new field needs no migration: it reads as empty
from older content.

## Where things are

| What | Where |
|---|---|
| Fields, checks, built-in text, service | `crates/domain/src/landing/` |
| Repository | `crates/infrastructure/src/postgres/landing.rs` |
| The page's layout | `crates/web/src/ui/landing_view.rs` (used by `/` and the preview) |
| Announcement bar | `crates/web/src/ui/site_layout.rs` |
| Admin form, preview, reorder | `crates/web/src/app/admin/landing.rs` |

## Tests

- `crates/domain/src/landing/` (unit): links, field errors, order, built-in
  text, stale saves, permissions.
- `crates/web/tests/landing_admin_test.rs`: save to website, refused links,
  escaping, preview, reorder, viewers.
- `crates/web/tests/landing_test.rs`: the public page.
- `crates/infrastructure/tests/postgres_test.rs`: one row, revisions, image use.
