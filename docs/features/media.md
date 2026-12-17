# Media library

Status: **done, roadmap step 2.5** (backend). Backend: `backend/rust-topcoat`.

## What it does

Admins upload an image once and use it again in pages, FAQs, notices and
banners (and pushes, step 3.x). The library sits on the [files](files.md)
service: every image is a public file, and the library adds a title, alt
text and "where used".

- **Admin** (`/admin/media`, sidebar: Content → Media library):
  - A grid of every image, newest first, with its title, type, size and
    dimensions. More load as you scroll. The search box finds a title or
    file name as you type.
  - **Upload images** (managers only): up to 10 files and 25 MB at once;
    PNG, JPEG, WebP or GIF up to 10 MB each. Each file gets one line:
    - "Added …"
    - "… is already in the library as …": the same bytes (SHA-256) are
      stored once, so uploading a copy changes nothing.
    - "… was not added: …" with the reason (wrong type, too big, …). One
      bad file doesn't stop the others.

    The grid refreshes in place.
  - An image's page shows the picture and its facts, then three fields
    to copy:
    - **Address for image fields**: `/files/public/2026/12/<id>.png`
    - **Markdown for pages and FAQs**: `![alt text](/files/public/…)`
    - **Full URL**: with the site's `BASE_URL`, for use elsewhere

    then **Where it is used** (links to each page, FAQ, legal version,
    notice and banner), the **Title** and **Alt text** form, and
    **Delete image**.
  - **Delete** is only offered when nothing uses the image; otherwise the
    page says how many places to change first. Deleting removes the file,
    so its address stops working.
- **The picker**: image fields (notice image, banner image per language)
  have "Choose from the media library" under them. Opening it loads the
  newest 18 images with a search box; clicking one puts its address in the
  field. Only admins with `media.view` see it.
- **Markdown images**: pages, FAQs, legal texts and notice text may now
  contain `![alt](https://…)` or `![alt](/files/public/…)`. The website
  shows them lazily loaded, at most the text's width.
- **In the app**: nothing new to call. APIs turn library addresses into
  full URLs: `imageUrl` in notices and banners, and images in `bodyMd` /
  `bodyHtml` (`answerMd` / `answerHtml` for FAQs). Content stores the
  path, so moving the site to another domain only changes `BASE_URL`.

## Rules

- **Library address**: `/files/public/` + a valid file key, not a PDF.
  Private files never qualify.
- **Image fields** (notices, banners) take an `https://` address or a
  library address. The `notices` table CHECK allows both (migration 21);
  banners check in the domain (their images are `jsonb`).
- **Title**: required, up to 120 characters; starts as the file name
  ("summer-sale_v2.png" → "summer sale v2"). The app never shows it.
- **Alt text**: optional, up to 250 characters. The Markdown snippet uses
  it (or the title when empty).
- **Two admins editing at once**: as for pages, each save adds 1 to the
  revision, and a save from an older one is refused.
- **Permissions**: `media.view` (browse, picker) and `media.manage`
  (upload, edit, delete). Admin gets both, Viewer gets view.
- **Audit**: `media.uploaded`, `media.updated`, `media.deleted`, with the
  title, type and dimensions.

## Where used

`MediaUsage` searches the content for the image's path:

| Kind | Looks in |
|---|---|
| Page | `body`, `description` (every language) |
| FAQ | `answer` |
| Privacy or terms | `body` of every version |
| Notice | `image_url`, `body` |
| Banner | `image_url` (every language) |
| Website | the landing page's pictures: top of the page, share picture, screenshots |

New content modules that store images add a line to the query in
`postgres/media.rs` and a `UsedIn` kind.

## Table

`media_items`:
- `file_id` (primary key, `REFERENCES files ON DELETE CASCADE`)
- `title`, `alt_text`, `revision`, `updated_at`, `updated_by`

The file's key, type, size, dimensions, hash, uploader and upload time
stay in `files`; the list joins the two.

## Where things are

| Piece | Path |
|---|---|
| Model, rules, service | `crates/domain/src/media/` |
| Library address check, content hash | `crates/domain/src/files/model.rs` (`is_library_path`), `files/service.rs` (`content_hash`) |
| Image fields and Markdown images | `crates/domain/src/shared/schedule.rs` (`check_image_url`), `shared/markdown.rs` |
| PostgreSQL (library, where used) | `crates/infrastructure/src/postgres/media.rs` |
| Table, notices CHECK, permissions | `migrations/20260101000021_create_media_items.sql` |
| Admin | `crates/web/src/app/admin/media.rs`, `media/rows.rs`, `media/media_id.rs`, `media/picker.rs` |
| Picker component | `crates/web/src/ui/library_picker.rs` (used by `text_field` and `localized_field` with `image_picker: true`) |
| Full URLs in APIs | `crates/web/src/http/media_urls.rs` |
| Markdown image rendering | `crates/web/src/ui/markdown.rs` |

## Tests

- Domain:
  - `media/model.rs`: paths, Markdown snippet, titles from file names,
    search, edit checks.
  - `media/service.rs`: upload (added, copy, refused), 1 to 10 files, the
    revision check, delete refused while in use (and the file goes with
    it otherwise), permissions.
  - `shared/schedule.rs`, `shared/markdown.rs`: library addresses allowed;
    private files, `..` and other paths refused.
- PostgreSQL (`postgres_test.rs`): the join, search with `%` and `_` taken
  literally, finding a copy by hash, revisions, where used (page and
  notice), the notices CHECK, cascade on file delete.
- Web:
  - `http/media_urls.rs`: full URLs for fields, Markdown and HTML.
  - `ui/markdown.rs`: images rendered with escaped attributes.
  - `tests/media_test.rs`: upload over multipart with mixed results, the
    grid, search, the image page, save and conflict, the picker (and its
    refusal of bad ids and private paths), delete, refused delete while in
    use, full URLs in the banners and notices APIs, viewers read-only.

## Next

- Push images use the picker when pushes arrive (phase 3).
- Thumbnails: the grid shows the original, scaled by the browser. A
  resize job can add small versions later without changing addresses.
