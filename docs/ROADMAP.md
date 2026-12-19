# Template roadmap: enterprise admin panel, landing page and app platform

Status: **Roadmap complete (Phase 9 done; Phase 8 not needed, decided 2026-12-19)** (plan written 2026-12-15; Phase 0 and the Phase 1 backend done; 2.1 to 2.5, 3.1 to 3.4, 4.1, 4.2, 5.1 to 5.10, 6.1 to 6.6, 7.1 to 7.11, 9.1 to 9.4 done; the KMP app side of Phase 1 is listed in each feature page). Update the checkboxes and the
"Status" column as steps land, so the next person or AI session knows where to resume.

## 1. Goal

Make this repository a starting point for large projects: one KMP app (Android, iOS,
Desktop, Web), one backend with an admin panel, and one SEO-friendly landing page. A team
should be able to copy it, switch modules on or off, rename the brand, and ship.

The feature list comes from a production app (the "reference project", PHP + MySQL +
jQuery admin, Gradle KMP app). We take **concepts, not code**: every feature below was
checked for "would most projects need this?". Project-specific features are listed in
section 7 and are deliberately left out.

## 2. Technology mapping (reference project → this template)

| Concern | Reference project | This template | Why |
|---|---|---|---|
| App build | Gradle | **Amper** (`./kotlin`), `libs.versions.toml` | Already the template's toolchain |
| App architecture | Multi-module, Clean, BaseViewModel | Same, plus Contract-based **MVI**, Navigation 3, Koin | `kmp-clean-architecture`, `kmp-feature-scaffold` |
| Backend | PHP 8, hand-rolled router, `v1`/`v2` folders | **Rust**, Topcoat, Cargo crates `core → domain → infrastructure → web` | Type-safe, one binary, scales horizontally |
| Database | MySQL, dated `.sql` files | **PostgreSQL** + SQLx, plain `.sql` migrations run at startup | JSONB, partial indexes, `SKIP LOCKED` queues |
| Admin UI | jQuery + Bootstrap, JSON calls | **Server-rendered Topcoat + htmx + Tailwind**, with CSS motion: page enter, fade-in of swapped content, progress bar, press feedback; off for reduced motion | No SPA build, works without JS for reads; no animation library |
| Landing page | PHP templates | Topcoat `app/_site/` route group | Same binary, SSR, fast first paint |
| Translated content | `title_en` / `title_bn` columns | **`jsonb` per field** `{"en": "...", "bn": "..."}`, locales listed in config | Works for any number of languages |
| Cron | `cron.php` every minute | **Scheduler inside the server**, guarded by a Postgres advisory lock | Only one instance runs jobs, no OS cron |
| Background work | Inline in requests | **`jobs` table** worked with `FOR UPDATE SKIP LOCKED` | Retries, back-off, visible in the admin |
| Uploads | `uploads/` folder | **`FileStorage` trait**: local disk (dev) or S3-compatible (UAT/PROD) | Stateless servers |
| Push | Firebase Admin PHP | **FCM HTTP v1** from Rust (service-account JSON from env) | No PHP SDK |
| Local services | Shared cPanel host | **Docker Compose**: PostgreSQL, Mailpit, S3-compatible storage (MinIO) and the server, one command | Same stack for every developer and for CI |
| Blue/green release | `releaseRouter` + `v1`/`v2` slots | **Docker image** (multi-stage, distroless, non-root) + health check + rolling deploy | Belongs to the platform, not the app |
| API docs | `help.md` | **OpenAPI** file generated from the routes, served at `/api/docs` in UAT only | Machine-readable, kept in sync by a test |
| Environments | `deploy-env/{local,uat,production}` | `APP_ENV=uat|prod` (backend), `config/{uat,prod}` (app) | Already in place |

## 3. Architecture rules for every new module

These keep the template modular and manageable by people as it grows.

**Backend (one feature = one folder in each layer):**

```
crates/domain/src/<feature>/        model.rs, repository.rs (traits), service.rs (+ unit tests with fakes)
crates/infrastructure/src/<feature>/ Postgres repository, external clients
crates/web/src/app/admin/<feature>/  admin pages (htmx)
crates/web/src/app/api/v1/<feature>/ JSON for the app
migrations/<timestamp>_<feature>_*.sql
docs/features/<feature>.md          what it does, tables, routes, permissions, config keys
```

- Features never import each other. Shared types go to `domain/src/shared`.
- Every admin page declares a **permission** (`<feature>.view`, `<feature>.manage`); see step 0.2.
- Every write goes through a domain service and writes an **audit log** entry.
- Every list is **cursor-paginated** with htmx infinite scroll (`ui::table`).
- Each feature registers its admin nav entry, permissions and scheduled jobs in **one
  `register()` function**, so removing a feature means deleting its folders and one line.
- Optional modules sit behind a Cargo feature (`--features ads,ai`), off by default.
- Every external service a feature needs (database, mail, storage) gets a Docker
  Compose service, so `docker compose up` is always enough to run and test it.

**App:** `feature/<name>` with `data / domain / presentation / di`, tests first. Core
modules follow the map in `.claude/skills/kmp-clean-architecture/SKILL.md` section 2b.

**API contract:** `/api/v1`, envelope `{"data", "error": {"code", "message", "fields"}}`,
camelCase, string IDs, ISO-8601 UTC, cursor pagination `{data, nextCursor}`.

## 4. Phases

Each step is one pull request, built test-first, and ends with its `docs/features/*.md`
page. Work top to bottom: later phases depend on earlier ones.

### Phase 0: Foundation (everything else builds on this)

| # | Step | What | Status |
|---|---|---|---|
| 0.1 | Commit current work | Commit `chore/template-hardening` (incl. `backend/`) | ☑ committed, not pushed |
| 0.2 | Roles and permissions | Replace fixed roles with a **permission matrix**: roles table, role → permissions, editable on `/admin/roles`; Owner role cannot be removed or locked out. See `docs/features/roles-and-permissions.md` | ☑ |
| 0.3 | Module registry | One `MODULE` per feature in each layer, listed in `domain/src/registry.rs` and `web/src/modules.rs` (tests keep them in step); sidebar sections built from it. Jobs join in 0.7. Guide: `docs/guides/add-backend-module.md` | ☑ |
| 0.4 | Settings store | Settings declared in code per module (type, default, public flag); only changes stored, with a version; cached 15 s; `/admin/settings` builds one form per module. See `docs/features/settings.md` | ☑ |
| 0.5 | Translated content | `Locale`, `Locales` (`LOCALES=en,bn`, default first) and `Localized` (`jsonb`, falls back to the default language) in `app_core::locale`; `localized_field` admin widget with a tab per language (no JS); About text and Disclaimer settings translated. See `docs/features/translations.md` | ☑ |
| 0.6 | Files | `FilesService`: type from content (PNG, JPEG, WebP, GIF, PDF; no SVG), image size from the header, upload policies, `files` table, storage in a folder or any S3-compatible bucket (`object_store`), signed expiring URLs for private files, `GET /files/{*key}` with safe headers; SeaweedFS as local S3 (`--profile s3`). See `docs/features/files.md` | ☑ |
| 0.7 | Jobs and scheduler | `jobs` table claimed with `FOR UPDATE SKIP LOCKED` (leases, crash takeover), retry with exponential back-off, unique keys, cron schedules (UTC) advanced by compare-and-set so one server queues each run, worker loops per process (`JOB_WORKERS`), `/admin/jobs` page (counts, schedules with run now / pause, list with retry / cancel), built-in cleanup jobs. See `docs/features/jobs.md` | ☑ |
| 0.8 | Admin profile | Change own name, email (old address told) and password (signs out other sessions); sign out other sessions; optional **TOTP two-step sign-in** with QR set-up, single-use codes, 10 recovery codes, code step after password or email code. See `docs/features/admin-profile.md` | ☑ |
| 0.9 | Docker dev stack | `docker compose up` runs db, Mailpit and the server; `--profile test run --rm test` runs every test (PostgreSQL and S3 included) with only Docker; profiles `s3` and `test` keep optional services off; optional `.env` for the server; `toolchain` stage shared by the image and the test runner. See `docs/guides/docker.md` | ☑ |
| 0.10 | kmp.bd branding | App id and bundle id `bd.kmp.app`; Kotlin packages `com.touhidapps.*` → `bd.kmp.*` (`bd.kmp.app`, `bd.kmp.core.*`, `bd.kmp.feature.*`); app, admin panel and landing page named **KMP.BD** with a "K." admin logo. Demo API stays on `touhidapps.com`. Checklist for new projects: `docs/guides/rename-project.md` | ☑ |

### Phase 1: App platform API (what every mobile app needs from its backend)

| # | Step | What | Status |
|---|---|---|---|
| 1.1 | App user auth | Email + password, email code, Google and Apple ID-token sign-in (keys, audience, nonce checked; linked by verified email), short-lived access token + rotating refresh token with reuse detection, sign out, **delete account** (store requirement). See `docs/features/app-auth.md` | ☑ |
| 1.2 | Devices | `POST /api/v1/devices` check-in (installation id, platform, app version, build, OS, model, locale, FCM token; signed-in user from the bearer token), push token unique per install; admin **Devices** list with search, platform filter and counts; devices on the user page. See `docs/features/devices.md` | ☑ |
| 1.3 | Remote config | `GET /api/v1/app/config`: public settings + **feature switches** + app status (maintenance, soft/force update) in one call, per platform and environment ([feature-switches](features/feature-switches.md), [remote-config](features/remote-config.md)) | ☑ |
| 1.4 | Users admin | Extend `/admin/users`: profile, devices, login history, suspend/reactivate, export CSV ([users-admin](features/users-admin.md)) | ☑ |

### Phase 2: Content (admin edits, app and website read)

| # | Step | What | Status |
|---|---|---|---|
| 2.1 | Pages (CMS) | Slug, translated title and body (Markdown), published flag; Privacy, Terms and About seeded; **versioned legal pages** with re-acceptance (`kmp-legal-consent`). Part 1: pages CMS, About seeded ([pages](features/pages.md)). Part 2: versioned Privacy and Terms, scheduled versions, consent records and the app consent API ([legal](features/legal.md)) | ☑ |
| 2.2 | FAQs | Translated Q&A, sort order, active flag, CSV import with preview; shown in the app and on the landing page ([faqs](features/faqs.md)) | ☑ |
| 2.3 | Notices | In-app announcements: translated title/body, image, start/end time, severity (info, warning, critical) ([notices](features/notices.md)) | ☑ |
| 2.4 | Promo banners | Image, link, position, priority, platform target, start/end, click count ([banners](features/banners.md)) | ☑ |
| 2.5 | Media library | Upload, browse, reuse images across pages, notices, banners and pushes ([media](features/media.md)) | ☑ |

### Phase 3: Engagement

| # | Step | What | Status |
|---|---|---|---|
| 3.1 | Push notifications | Compose (translated), target all / platform / user / locale / topic, schedule, **test send to test devices (UAT builds or marked phones, all / Android / iOS) or one user**, tap action (open screen, web link, store update), sent → delivered → opened stats (`kmp-push-notifications`). Topics deferred ([push](features/push.md)) | ☑ |
| 3.2 | Push templates | Reusable message templates: named title and text per language, image and tap action; start a push from one, save a push as one, use counts ([push](features/push.md#templates)) | ☑ |
| 3.3 | Notification inbox API | Per-user list (latest 30), read / read-all, unread count for the badge; works signed out per install ([push](features/push.md#inbox)) | ☑ |
| 3.4 | Email templates | Admin-editable transactional emails (sign-in code, reset, welcome) with preview, test send, per-language texts and a built-in fallback; the welcome email is off until turned on ([emails](features/emails.md)) | ☑ |

### Phase 4: Support

| # | Step | What | Status |
|---|---|---|---|
| 4.1 | Feedback | From the app (the website form is 4.2): category, message, optional private screenshot, device info, limits per sender; admin status workflow (new → in progress → resolved, or dismissed), private notes, search; deleted with the account ([feedback](features/feedback.md)) | ☑ |
| 4.2 | Contact form | `/contact` and `/bn/contact` → feedback, no JavaScript, with limits per email and address and a honeypot and [our own captcha](features/captcha.md) (no CAPTCHA vendor); can be turned off in Settings ([feedback](features/feedback.md#contact-form)) | ☑ |

### Phase 5: Observability and operations

| # | Step | What | Status |
|---|---|---|---|
| 5.1 | App error monitor | `POST /api/v1/app-errors` (batched, PII-masked); grouped by fingerprint, counts per platform/version, spike and daily e-mail alerts, kill switch in the response (`kmp-analytics-logging`). See `docs/features/app-errors.md` | ☑ |
| 5.2 | Server error log | Errors stored in Postgres (not files), grouped, linked to request ID. See `docs/features/server-errors.md` | ☑ |
| 5.3 | Third-party call log | Every outgoing call (FCM, email, Google and Apple sign-in, S3) with provider, duration, status and error. See `docs/features/outgoing-calls.md` | ☑ |
| 5.4 | App analytics | `POST /api/v1/app-events` (batched `screen_view`, `ui_click`, business events), kept as counts per day; dashboard: active installs, top screens, clicks and events, platform and version split; kill switch. See `docs/features/app-analytics.md` | ☑ |
| 5.5 | Web analytics | Page views, visits, referrer and UTM sources, store button clicks; counted by the server without a script, cookie or visitor ID, so it needs no cookie choice. See `docs/features/web-analytics.md` | ☑ |
| 5.6 | Login analytics | Admin and app-user sign-ins: success/fail, method, IP, device; funnel for sign-up. Emails are kept only as a hint and a fingerprint. See `docs/features/login-analytics.md` | ☑ |
| 5.6b | Captcha | A small sum drawn as a picture (replaceable, for example with ALTCHA) on admin sign-in, registration, email code, forgotten password and contact. See `docs/features/captcha.md` | ☑ |
| 5.7 | Rate limits | Per IP / device / user limits on the API, a page showing top callers and blocked requests. See `docs/features/rate-limits.md` | ☑ |
| 5.8 | System health | DB size per table, connection pool, job queue depth, FCM, SMTP and file storage checks, app version. See `docs/features/system-health.md` | ☑ |
| 5.9 | Backups | Scheduled `pg_dump` to file storage with retention, list and restore notes; download only for Owner. The last backup is on the System health page. See `docs/features/backups.md` | ☑ |
| 5.10 | Dashboard v2 | KPIs from the modules above, each card hidden when its module is off or the admin lacks permission. See `docs/features/dashboard.md` | ☑ |

### Phase 6: SEO landing page

| # | Step | What | Status |
|---|---|---|---|
| 6.1 | Content from admin | `/admin/landing`: announcement bar, hero, main button, features and closing section, translated, with preview; FAQs stay in their own module. See `docs/features/landing-page.md` | ☑ |
| 6.1b | Page cache | `/` served from memory as ready HTML, with no database query per visitor; a save is live at once. See `docs/features/landing-page.md#cache` | ☑ |
| 6.1c | More sections | Screenshots, how-it-works (with built-in steps), a numbers band, detail rows and a closing call to action, editable like the rest, each with a show switch; built after 6.3 and 6.4. See `docs/features/landing-page.md` | ☑ |
| 6.2 | Languages | `/{locale}/...` URLs, `hreflang` with `x-default`, language menu in the header, the site's own words translated. See `docs/features/landing-page.md#languages` | ☑ |
| 6.3 | Metadata | Title/description per page, canonical, Open Graph and Twitter cards, OG image, **JSON-LD** (`Organization`, `MobileApplication`, `FAQPage`). See `docs/features/landing-page.md#search-engines-and-link-previews` | ☑ |
| 6.4 | Crawl files | `sitemap.xml` from published pages and locales, `robots.txt`, `site.webmanifest`, optional `app-ads.txt`. See `docs/features/landing-page.md#crawl-files` | ☑ |
| 6.5 | Consent | Cookie banner only when something needs it (Google Analytics, optional), reject as easy as accept, nothing loaded before an answer, choice kept 180 days, Global Privacy Control, `/cookies` to change it. See `docs/features/landing-page.md#cookie-consent` | ☑ |
| 6.6 | Quality gates | Tests for meta tags, one `h1`, alt text, no render-blocking JS; size budget for CSS and JS. See `docs/features/landing-page.md#quality-gates` | ☑ |

#### Landing page plan (6.1)

The content (6.1), the cache (6.1b) and the extra sections (6.1c) are built: `docs/features/landing-page.md`.
The plan they followed:

**Build order:**

1. First version (6.1 and 6.1b): announcement, hero, main button, features,
   closing section, preview and the cache.
2. Right after it, the SEO steps 6.3 (titles, social previews, JSON-LD) and 6.4
   (sitemap, robots). The landing page is not finished without them.
3. Then the screenshots and how-it-works sections (6.1c).

**Content**, one `landing_page` row with a version. Texts are `jsonb` per language
(`Localized`), and a missing row or empty field shows the built-in text:

| Field | Notes |
|---|---|
| Announcement | text and optional link; the bar above the menu shows only when filled |
| Hero | title, subtitle, image; without an image, the phone drawn with CSS stays |
| Main button | text and address; by default it goes to the download section |
| Features | up to 6: icon, title, text; can be reordered |
| Screenshots, how-it-works | second version (6.1c); hidden while empty |
| Closing section | title and text above the store buttons, whose links still come from App status |

**Admin:** one form with the existing widgets (`localized_field`, `media_picker`),
permissions `landing.view` and `landing.manage`, a preview before saving, a
warning when someone else saved in between, and an audit entry.

**Cache:**

- `GET /` reads ready HTML from memory, one copy per language. Nothing on the page
  may depend on the visitor.
- **Browsers ask on every visit:** `Cache-Control: no-cache` with an `ETag`. An
  unchanged page is answered with an empty `304`, and a save shows on the next
  visit. With a long `max-age`, visitors would keep seeing the old page.
- It is rendered at startup. If the database can't be read then, the built-in
  texts are shown and it tries again.
- A save renders the new page first and then swaps it in, so it is live at once
  and a failed render keeps the old page.
- Everything else shown on the page refreshes it too: FAQs, store links and the
  contact form switch.
- **Several servers:** a save reaches only the memory of the server that handled
  it. The others compare versions in the background every 15 seconds, as settings do.

**Safety:** `view!` escapes every text. Images follow the template's rule (media
library or `https://`; `http://` is refused because browsers block or flag it on
a secure page). Button links may be `https://`, a path on this site or `#section`,
so `javascript:` and `//other-site` are refused.

**Tests first:** no repository call on a visit, a save shows on the next visit,
`304` while nothing changed and a new `ETag` after a save,
another server catches up, the fallback without a row, escaping, refused links.

### Phase 7: Mobile app (KMP, Amper)

| # | Step | What | Status |
|---|---|---|---|
| 7.1 | `core/network` auth | Token storage in `core/security`, refresh-token rotation, 401 → refresh → retry once. See `docs/features/app-tokens.md` | ☑ |
| 7.2 | `feature/auth` | Sign in, sign up, email code, forgot password, Google/Apple sign-in, legal consent checkbox. See `docs/features/app-sign-in.md` | ☑ |
| 7.3 | `feature/user` | Profile, photo upload, change email/password, delete account. See `docs/features/app-profile.md` | ☑ |
| 7.4 | Remote config | `AppConfigRepository` in `core`, feature switches hide entry points; replaces the separate app-status call. See `docs/features/remote-config.md` | ☑ |
| 7.5 | Device registration | Send device info and FCM token at start and on token change. See `docs/features/devices.md` | ☑ |
| 7.6 | `feature/notification` | Inbox from 3.3, badge, push tap deep links. See `docs/features/app-notifications.md` | ☑ |
| 7.7 | `feature/notice` + banner slot | Notices list/detail; `PromoBanner` composable in `core/ui`. See `docs/features/app-notices.md` | ☑ |
| 7.8 | `feature/help` | FAQs + feedback form with screenshot. See `docs/features/app-help.md` | ☑ |
| 7.9 | Offline cache | JSON cache with stale-while-revalidate for read APIs; network-state banner. See `docs/features/offline-cache.md` | ☑ |
| 7.10 | Error tracking + analytics | Queue on device, batch upload, PII mask, honour kill switch. See `docs/features/app-telemetry.md` | ☑ |
| 7.11 | Shared dialogs | Confirm (danger tone for delete), info and choice dialogs in `core/ui`. See `docs/features/app-dialogs.md` | ☑ |

### Phase 8: Optional modules (off by default)

**Not needed** (decided 2026-12-19): this template does not build Ads or the AI proxy, on the server or in the app. A project that needs one can still follow the steps below.

| # | Step | What | Status |
|---|---|---|---|
| 8.1 | Ads | Ad unit IDs and frequency rules in remote config, consent (UMP), report page; `core/ads` in the app | Not needed |
| 8.2 | AI proxy | Provider-agnostic `/api/v1/ai` (keys stay on the server), per-user rate limit, usage and cost log, admin knowledge base | Not needed |

### Phase 9: Delivery

| # | Step | What | Status |
|---|---|---|---|
| 9.1 | Backend CI | `cargo fmt`, `clippy`, all tests (PostgreSQL ones included) against the same Postgres image as Docker Compose; build the Docker image on every PR. See `docs/guides/backend-ci.md` | ☑ |
| 9.2 | OpenAPI | Generated spec + a test that fails when a route is missing from it. See `docs/guides/openapi.md` | ☑ |
| 9.3 | Deploy guide | Publish the Docker image (tagged by version and commit), env vars per environment (UAT/PROD), rolling/blue-green deploy behind `/health`, migrations on start, backups. See `docs/guides/deploy.md` | ☑ |
| 9.4 | Rename guide | Script or checklist to rename brand, package and bundle IDs for a new project. `scripts/rename_project.py`, see `docs/guides/rename-project.md` | ☑ |

## 5. Already in the template

Backend (`backend/rust-topcoat`): admin sign-in (password, email code), forgot/reset
password, registration with approval, admins list, app users list with suspend, audit
log, maintenance + soft/force update (`/api/v1/app/status`), landing, privacy, terms,
robots, sitemap, health check, mobile-first UI.

App: `feature/appStatus`, `about`, `home`, `language`, `more`, `notification`,
`settings`, `alertWelcome`, `flowers` (example); `core/common`, `database`, `firebase`,
`network`, `preferences`, `ui`; UAT/PROD config; CI.

## 6. Documentation to keep

| File | Content |
|---|---|
| `docs/ROADMAP.md` | This plan and its status |
| `docs/features/<feature>.md` | One page per feature: purpose, tables, API routes, admin pages, permissions, settings keys, app screens, how to remove it |
| `docs/guides/add-backend-module.md` | Step-by-step for a new admin/API module, and how to remove one |
| `docs/guides/add-app-feature.md` | Pointer to `kmp-feature-scaffold` plus project specifics |
| `docs/features/web-theme.md` | System / Light / Dark for the admin panel and website; how new UI follows the theme |
| `docs/guides/rename-project.md` | Rename package, app id and name for a new project: `scripts/rename_project.py` or by hand |
| `docs/guides/deploy.md` | Publish the backend image, UAT/PROD settings, deploy and update behind `/health`, migrations, backups |
| `docs/guides/openapi.md` | How `openapi.json` is generated and checked, and how to document a new route |
| `docs/guides/backend-ci.md` | What the backend workflow checks, how to run it locally, how to make it required |
| `backend/rust-topcoat/README.md` | Run, layout, routes (kept short; links to `docs/`) |
| `CLAUDE.md` | Points AI sessions to `docs/ROADMAP.md` and `docs/features/` |

## 7. Reference features left out, and why

| Feature | Decision |
|---|---|
| Shop, store, products, orders, merchants, shop verification | Domain-specific (e-commerce). A project adds it as its own feature module. |
| Deals, trending, explore, comics, comic studio, games and leaderboards, driving guide, money manager, Ramadan, metro card/fare/map | Specific to the reference app |
| Community chat, people chat, messenger and their reports | Large and product-specific; also built on Firestore, which the template avoids |
| Service alerts | Covered by **Notices** with a severity |
| Home tile order | Too specific; projects can store it as a JSON setting (0.4) |
| SMS OTP vendor | Vendor-specific; 1.1 keeps a `SmsSender` trait so a project can plug one in |
| Release router (`v1`/`v2` slots) | Replaced by container deploys (9.3) |
| Raw error log file viewer | Replaced by errors in the database (5.2) |
