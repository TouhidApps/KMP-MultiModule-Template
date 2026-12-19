# Landing page

Status: **Phase 6 done** (content from admin, page cache, screenshots and
how-it-works, numbers, detail rows, closing call to action, languages,
metadata, crawl files, cookie consent, quality gates). Backend: `backend/rust-topcoat`.

## What it does

Admins write the public page at `/` themselves, with no deploy.

- **Admin** (`/admin/landing`, sidebar: Content → Landing page), one form:

  | Part | Fields |
  |---|---|
  | Announcement | text, optional link. A bar above the menu of the landing page; empty: no bar |
  | Top of the page | small line, title, subtitle, line under the buttons (where the app runs), picture, what the picture shows |
  | Main button | text, address (empty: the store buttons further down) |
  | Numbers | up to 4 short facts: value (`4`, `10k`; 12 characters), what it counts. **Up / Down**. Show on the page |
  | Features | heading, up to 6 cards: emoji, title, text. **Up / Down** change the order |
  | Detail rows | heading, up to 3 rows: title, text, up to 3 points, optional picture and what it shows. **Up / Down**. Show on the page |
  | How it works | heading, up to 4 numbered steps: title, text. **Up / Down**. Show on the page |
  | Screenshots | heading, up to 6: picture (media library or `https://`), what it shows. **Up / Down**. Hidden on the page while empty |
  | Store buttons | title, text |
  | Call to action | heading, text. Show on the page |
  | Search and sharing | title, description, share picture, what it shows |

  - The form opens with what the website shows now. Emptying a field brings
    its built-in text back; emptying every feature, number, detail row or
    step brings the built-in ones back (6 features, 3 numbers, 3 rows of 3
    points, 3 steps). Screenshots have no built-in ones, only a heading.
  - **Show on the page** (numbers, detail rows, how it works, call to
    action) leaves a section off the page without losing its text. Stored as
    `hidden_sections`; a switch missing from the form counts as shown.
  - Only write numbers that are true: the built-in ones count the app's
    platforms, languages and accounts.
  - **Preview** shows the real page in each language, without saving. Links in
    it don't open, and an address that would be refused is left out.
  - **Up / Down** change the order in the form; **Save and publish** keeps it.
  - A save shows on the next visit. If someone else saved in between, it is
    refused and your text stays in the form.
- **On the page:** hero, numbers, features, detail rows, how it works,
  screenshots, store buttons, questions, call to action.
  - **Numbers:** a band under the hero, the value large (`<dl>`).
  - **Detail rows** take turns left and right on wide screens and stack on
    phones. A row with a picture lists its points under its text; one
    without shows them in a card where the picture would be.
  - **Call to action:** a coloured card (kept in its colours in dark mode)
    with the main button and **Contact us**, or **Questions** while the
    contact form is off.
  - Screenshots are a row that scrolls sideways on phones (CSS only,
  snapping to each picture) and one centred row on wide screens. Each frame
  is upright (9:19) with a fixed shape, so the page doesn't move while
  pictures load (`loading="lazy"`).
- **Store addresses** come from App status and the **questions** from
  [FAQs](faqs.md).
- **The line under the buttons** says where the app runs. Its built-in text
  is the template's lowest versions (Android 7.0, `android-minSdk` 24; iOS
  18.2, `IPHONEOS_DEPLOYMENT_TARGET`): change it when you change those.

## Footer

Every public page (not inside the app) ends with the same footer, in the
page's language (`crates/web/src/ui/site_layout.rs`, `site_footer`):

| Part | What it shows |
|---|---|
| About | logo and name, Settings → General → About text (else "KMP.BD works on Android, iOS, desktop and the web."), the theme switch |
| The app | Features, How it works, Download (parts of `/`) |
| Help | Questions, Contact us (while the contact form is on), Settings → General → Support email as a `mailto:` link (when set) |
| Legal | Privacy policy, Terms, Cookie settings (while consent is needed) |
| Bottom line | © this year and Settings → General → Company name (else the app's name), "All rights reserved."; the Google Play and App Store trademark notes, as the page names both stores |

The settings are read from memory, so the footer costs no database query.

## Languages

Each offered language (`LOCALES`) has its own address:

| Page | Default language | Other languages |
|---|---|---|
| Landing | `/` | `/bn` |
| FAQ, contact, privacy, terms | `/faq`, `/contact`, … | `/bn/faq`, `/bn/contact`, … |
| Published pages | `/about` | `/bn/about` |

- The default language's code also works (`/en`, `/en/about`, for the app,
  which always sends its language); its canonical address is the one
  without it (`/`, `/about`).
- A page written in more than one language has `hreflang` links to each
  of them and `x-default` (the default language), in its `<head>` and in the
  sitemap. The landing page counts as written in a language when its title
  is (the built-in texts are in English and Bangla).
- **Language menu:** in the header, on those pages only. A `<details>`
  menu: it opens with a tap and needs no JavaScript. It lists each language
  by its own name and leads to the same page in it. Not shown inside the
  app (`?view=app`).
- **The site's own words** (menu, footer, section labels, store buttons,
  "Coming soon", the FAQ page title) follow the page's language, and so do
  its links: `/bn` leads to `/bn/faq`. They are in
  `crates/web/src/ui/site_texts.rs`; a language without them shows English.
- **No automatic redirect** from `/` by the browser's language: search
  engines crawl without one and would never see the other languages, and
  people can always choose in the menu.
- An offered language the landing page is not written in (`/fil` with no
  Filipino texts) shows the default language, with `/` as canonical.
- A page slug can't be a language code, so `/bn` is never a page.

## Cookie consent

The site needs no consent by itself: its [visit counts](web-analytics.md) use
no cookie, and its only cookies keep admins signed in. So by default there is
**no banner**. Visitors are asked only when admins add something that needs
consent: today **Google Analytics** (Settings → Landing page → Google
Analytics ID, such as `G-ABC123DEF4`; anything else is refused).

- **Before an answer** the page shows a card at the bottom: the question,
  **Reject** and **Accept** as equal buttons, and a link to `/cookies`.
  Nothing from Google is loaded.
- **The answer** is a form sent to `POST /consent` (no JavaScript), which keeps
  it for 180 days in the `__Host-consent` cookie (`analytics` or `none`;
  `HttpOnly`, `Secure`, `SameSite=Lax`) and returns to the same page.
  Rejecting also deletes Google's `_ga` cookies. A form sent from another
  site is refused (`Sec-Fetch-Site: cross-site`).
- **Accepted:** Google's script (`async`) is added to every public page.
- **Global Privacy Control:** a browser that sends `Sec-GPC: 1` and hasn't
  answered counts as Reject, without a banner.
- **`/cookies`** (and `/bn/cookies`) lists the cookies, shows the answer and
  changes it; the footer links to it ("Cookie settings") while consent is needed.
- **Not asked:** inside the app (`?view=app`, the app asks for itself) and in
  the admin's preview.
- The landing page in memory keeps one copy per language and answer, and
  says `Vary: Cookie, Sec-GPC`.

Have your privacy policy list Google Analytics and say how to change the
choice; laws differ by country.

## Search engines and link previews

Every public page (landing, privacy, terms, FAQ, contact, pages) has:

- a title (`Privacy policy · KMP.BD`; on `/` the app's name comes first:
  `KMP.BD · Android, iOS, desktop and web`), a description and a canonical URL;
- Open Graph tags and a large X (Twitter) card. The picture is the landing
  page's share picture when admins set one there (on `/` only), else
  `/static/share.png`: the logo on a light background, 1200 × 630, sent with
  its size. Social networks don't show SVG, so the logo itself isn't used.

`/` also has schema.org data (JSON-LD): an `Organization` (name, address,
logo) and a `MobileApplication` (name, description, picture, screenshots, and the
platforms and store addresses set on App status). Ratings and prices are left
out, as they must be real. The questions are marked up once, as `FAQPage`
on `/faq`. Text in the data is escaped, so it can't end the `<script>`.

Check a deployed page with Google's Rich Results Test and each network's link
preview tool; they can't reach `localhost`.

## Crawl files

| File | What it has |
|---|---|
| `/robots.txt` | PROD: everything but `/admin`, `/auth` and `/go/`, and the sitemap's address. UAT: `Disallow: /` |
| `/sitemap.xml` | `/`, privacy, terms, FAQ, contact and published pages. Each page in every language it is written in, linked to its translations (`xhtml:link hreflang`, plus `x-default`). `lastmod` for `/` (last save), the legal pages (when the version took effect) and pages |
| `/site.webmanifest` | The app's name, `start_url` `/`, theme colour, 192 and 512 PNG icons. Pages also link a 180 PNG `apple-touch-icon` |
| `/app-ads.txt` | Settings → Landing page → `app-ads.txt`, as written. Not found while empty; only needed when the app shows ads |

**UAT stays out of search engines.** Besides `robots.txt`, every UAT
response has `X-Robots-Tag: noindex, nofollow` (`http/no_index.rs`), and
public pages say `noindex` instead of `index, follow`. Every other tag is the
same as in PROD, so previews can be checked on UAT.

The icons (`assets/images/icon-180.png`, `-192`, `-512`) are the logo on its
colour, square: phones round the corners themselves.

## Cache

`/` and `/bn` are kept in memory as ready HTML, one copy per language, so a visit reads
nothing from the database (`crates/web/src/landing_cache.rs`).

- **What it shows** is read in one go: the content, the store links (App
  status), the shown FAQs and the contact form switch.
- **Browsers** get `Cache-Control: no-cache` and an `ETag`. They ask on every
  visit and get an empty `304` while the page is the same, so a save shows on
  the next visit.
- **A change on this server:** any admin change (a `POST` under `/admin` that
  succeeds) makes the next visit read and render the page, once.
- **Other servers** read what the page shows every 15 seconds, like settings,
  and render it again when it changed.
- **At startup** the server renders `/` and each other language (`/bn`) before the first visitor. That request
  is not counted as a visit.
- **The database is down:** the page already shown stays. Without one yet, the
  built-in texts show, without store links or FAQs, until a check can read
  the database.

## Rules

- Built-in texts are in `crates/domain/src/landing/built_in.rs`, in English and
  Bangla. Change them there for a new project, or on the page.
- A field saved unchanged is stored empty, so it follows the built-in text
  when a later version of the app changes it.
- A text written in any language needs the default language too.
- **Pictures** (top of the page, detail rows, screenshots, share picture):
  the media library or `https://`. `http://` is refused. A picture needs
  what it shows. An image used here can't be deleted from the library.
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
| Title, Open Graph, X card, share picture | `crates/web/src/ui/layout.rs` (`document`); `assets/images/share.png` |
| JSON-LD | `crates/web/src/ui/landing_view.rs` (`structured_data`), `json_ld_script` in `ui/layout.rs` |
| Cache, 15-second check, startup render | `crates/web/src/landing_cache.rs`; started in `main.rs` |
| `GET /` with `ETag` and `304` | `crates/web/src/app/_site.rs` (`home`, `landing_response`) |
| `GET /bn` and other languages | `crates/web/src/app/_site/lang_or_slug.rs` |
| Cookie banner, `/cookies`, `POST /consent` | `crates/web/src/consent.rs`, `ui/consent_view.rs`, `app/_site/consent.rs`, `app/_site/cookies.rs` |
| Language menu, translated menu and footer | `crates/web/src/ui/site_layout.rs`; words in `ui/site_texts.rs` |
| Any admin change clears it | `crates/web/src/app/admin.rs` (`require_admin`) |

## Quality gates

`crates/web/tests/site_quality_test.rs` opens every public page (each
language, the app view, with the cookie banner, after Accept and after
Reject) on a site with pictures, FAQs and a page, and fails the build when a
page:

| Gate | Rule |
|---|---|
| Search tags | one `<title>`, `<html lang>`, a description of at most 160 characters, one canonical, `og:title`, `og:description`, `og:url`, `og:image`, viewport |
| Headings | exactly one `h1` |
| Pictures | every `img` has `alt`; an empty one only for the logo, which sits next to the app's name |
| Scripts | a script with `src` is `async` or `defer`; inline ones are JSON-LD or Google Analytics' start after Accept; no script at all otherwise |
| Size | `app.css` at most 80 KB, htmx (admin only) at most 60 KB, uncompressed; one stylesheet |

A new public page goes in its `public_pages` list. If the stylesheet grows
past its budget, look for unused classes before raising it.

## Tests

- `crates/domain/src/landing/` (unit): links, field errors, order, built-in
  text, stale saves, permissions.
- `crates/web/tests/landing_admin_test.rs`: save to website, refused links,
  escaping, preview, reorder, viewers; the built-in numbers, rows, steps and
  call to action in both languages and their order; writing them; a row's
  picture needs what it shows; each switch leaves its section off.
- `crates/web/tests/landing_cache_test.rs`: no database read per visit, `304`
  and a new `ETag` after a save, FAQs and store links, another server's save
  after a check, the database down, the startup render.
- `crates/web/tests/crawl_files_test.rs`: robots in PROD and UAT, the
  sitemap's translations and `lastmod`, the manifest and icons, `app-ads.txt`.
- `crates/web/tests/languages_test.rs`: `/bn` and `/en`, `hreflang` and
  `x-default`, a cached copy per language, the startup render, the
  language menu, translated menu and footer, the sitemap.
- `crates/web/tests/site_quality_test.rs`: the quality gates above.
- `crates/web/tests/consent_test.rs`: no banner by default, the ID check,
  nothing loaded before an answer, accept, reject, GPC, forged answers,
  `/cookies`, the app view.
- `crates/web/tests/landing_test.rs`: the public page, its title, share
  picture and JSON-LD.
- `crates/web/tests/site_footer_test.rs`: the footer's columns and links on
  every public page, the year, the company name, support email and About
  text from Settings, Bangla.
- `crates/infrastructure/tests/postgres_test.rs`: one row, revisions, image
  use (including a detail row's picture).
