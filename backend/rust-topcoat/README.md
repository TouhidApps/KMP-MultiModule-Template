# Rust + Topcoat backend

The admin panel and API for the KMP app, as a single Rust binary:

- **[Topcoat](https://github.com/tokio-rs/topcoat) 0.12** (Tokio's full-stack framework): file-based routes, server-rendered components, sessions.
- **Tailwind CSS v4 without Node.js**: `build.rs` runs the standalone Tailwind CLI (downloaded and checksum-verified by Topcoat), and the CSS is embedded into the binary.
- **htmx 2** for partial updates: live search, infinite scroll, inline forms. It is self-hosted, with no CDN.
- **PostgreSQL + SQLx 0.9**: plain `.sql` migrations, runtime-checked queries (no DB needed to compile).
- **Argon2id** passwords, `__Host-` HttpOnly session cookies, built-in cross-origin (CSRF) protection, login throttling, and an append-only audit log.
- **Accounts**: password or **email-code** (password-less) sign-in, forgot / reset password, and self-service registration that an admin approves. Email goes over SMTP with `lettre` (rustls), or to the log in UAT.

> Topcoat is young (0.x) and may make breaking changes. Pin it and upgrade deliberately.

## Quick start

```sh
# 1. Look at the UI right away: in-memory data, no database
cargo run -p app-web --example preview
#    → http://127.0.0.1:3000  (owner@example.com / preview-password)
#    Sign-in codes and reset links are printed in the terminal.

# 2. Full stack with PostgreSQL (Docker)
docker compose up --build
#    → http://localhost:3000  (SEED_ADMIN_* in docker-compose.yml)
#    → http://localhost:8025  Mailpit: the emails the server sends

# 3. Every test, PostgreSQL and S3 included, with only Docker installed
docker compose --profile test run --rm test

# 4. Against your own PostgreSQL
cp .env.example .env              # edit DATABASE_URL and SEED_ADMIN_*
set -a; source .env; set +a
cargo run --bin server            # applies migrations on start
psql "$DATABASE_URL" -f seeds/dev_app_users.sql   # optional demo users (never in PROD)
```

Services, profiles, volumes and settings: [`docs/guides/docker.md`](../../docs/guides/docker.md).

The first build downloads the Tailwind CLI once, and it is cached after that. Optional:
`cargo install topcoat-cli` gives `topcoat dev` (rebuild + reload on save) and
`topcoat fmt` (formats `view!` blocks).

## Layout

```
rust-topcoat/
├── Cargo.toml                 # workspace: shared versions, lints, release profile
├── rust-toolchain.toml        # pinned Rust 1.99
├── migrations/                # plain SQL, applied at startup (sqlx::migrate!)
├── seeds/                     # demo data for local/UAT only
├── Dockerfile                 # multi-stage → distroless, non-root, single binary
├── docker-compose.yml         # PostgreSQL + Mailpit + server; profiles `s3`, `test`
├── .env.example  .env.uat.example  .env.prod.example
└── crates/
    ├── core/                  # LAYER 0 shared kernel: config, AppError, pagination, clock
    ├── domain/                # LAYER 1 business rules, per feature (no SQL, no HTML)
    │   └── src/{auth,admins,users,audit,app_status,shared}/
    │       ├── model.rs       #   entities, value objects, validated inputs
    │       ├── repository.rs  #   storage traits
    │       └── service.rs     #   use cases (+ unit tests with in-memory fakes)
    ├── infrastructure/        # LAYER 2 adapters: SQLx repositories, Argon2, SMTP, OS random, tracing
    └── web/                   # LAYER 3 Topcoat app + `server` binary
        ├── build.rs           #   Tailwind build (no Node.js)
        ├── styles/app.css     #   Tailwind entry + theme tokens
        ├── assets/            #   htmx, logo (embedded at compile time)
        ├── examples/preview.rs
        ├── tests/             #   black-box HTTP tests through the real router
        └── src/
            ├── main.rs        #   config → logging → DB → migrations → serve
            ├── lib.rs         #   router(state): used by main and by tests
            ├── modules.rs     #   module registry: sidebar entries per feature
            ├── state.rs       #   composition root (wires adapters into services)
            ├── auth.rs        #   session cookie → signed-in admin
            ├── http/          #   AppError → HTML / JSON responses, htmx helpers
            ├── ui/            #   design system: shell, auth layout, table, form, badge, alert…
            └── app/           #   file-based routes (module tree = URL tree)
```

**Modules.** Each feature is one folder per layer, plugged in by one line in
`crates/domain/src/registry.rs` and one in `crates/web/src/modules.rs`. Tests fail
when the two lists differ. To add or remove one, follow
[`docs/guides/add-backend-module.md`](../../docs/guides/add-backend-module.md).

The dependency rule is enforced by the compiler: `domain` cannot use `sqlx` or
`topcoat` because they are not in its `Cargo.toml`.

## Routes

The JSON API is described in [`openapi.json`](openapi.json) (OpenAPI 3.1),
generated from the code and checked by tests: see `docs/guides/openapi.md`.

| Method | Path | What |
|---|---|---|
| GET | `/health` | `{"ok": true}` or 503 when the DB is down |
| GET | `/api/v1/app/status?platform=android&build=12` | Maintenance + soft/force update only; the KMP app gets the same status from `/api/v1/app/config` |
| GET | `/api/v1/app/config?platform=android&build=12&installation_id=` | KMP app: public settings + feature switches + app status in one call, with `ETag` ([docs](../../docs/features/remote-config.md)) |
| GET | `/admin/features`, POST `./save` | Feature switches: on/off, platforms, from build, rollout % ([docs](../../docs/features/feature-switches.md)) |
| POST | `/api/v1/auth/register`, `sign-in`, `code`, `verify-code`, `google`, `apple`, `refresh`, `sign-out` | KMP app sign-in: bearer access token + rotating refresh token ([docs](../../docs/features/app-auth.md)) |
| POST | `/api/v1/devices` | The app checks in: install, version, language, push token ([docs](../../docs/features/devices.md)) |
| GET | `/api/v1/pages/{slug}?locale=bn` | A published page as Markdown and safe HTML, with `ETag` ([docs](../../docs/features/pages.md)) |
| GET | `/admin/pages`, `./new`, `./{id}`, POST `./{id}/save`, `./{id}/delete`, `./preview` | Pages editor: per-language title, description and Markdown, preview, draft/published ([docs](../../docs/features/pages.md)) |
| GET | `/api/v1/legal/{type}?locale=bn` | The Privacy policy or Terms in effect, plus an announced next version, with `ETag` ([docs](../../docs/features/legal.md)) |
| GET/POST | `/api/v1/legal/status`, `/api/v1/legal/acceptances` | What the signed-in user must accept; record acceptance ([docs](../../docs/features/legal.md)) |
| GET | `/admin/legal`, `./{id}`, POST `./drafts`, `./preview`, `./{id}/save`, `./{id}/publish`, `./{id}/delete` | Versioned Privacy policy and Terms: drafts, scheduled publish, acceptance counts ([docs](../../docs/features/legal.md)) |
| GET | `/api/v1/faqs?locale=bn` | The shown FAQs in order, Markdown and safe HTML, with `ETag` ([docs](../../docs/features/faqs.md)) |
| GET | `/api/v1/notices?platform=android&locale=bn` | Live notices, critical first, with `dismissible`, Markdown and safe HTML, `ETag` ([docs](../../docs/features/notices.md)) |
| GET | `/admin/notices?status=`, `./new`, `./{id}`; POST `./{id}/save`, `./{id}/end`, `./{id}/delete`, `./preview` | Notices: per-language title and text, image URL, severity, platforms, start and end, end now ([docs](../../docs/features/notices.md)) |
| GET | `/api/v1/banners?platform=android&placement=home_top&locale=bn` | Live promo banners by placement and priority, with `linkType` and `link`, `ETag` ([docs](../../docs/features/banners.md)) |
| POST | `/api/v1/banners/{id}/clicks` | Count a tap on a live banner (`204`, or `404` when not live) ([docs](../../docs/features/banners.md)) |
| GET | `/admin/banners?status=&placement=`, `./new`, `./{id}`; POST `./{id}/save`, `./{id}/end`, `./{id}/delete`, `./preview` | Promo banners: image and alt text per language, link, placement, priority, platforms, start and end, click count ([docs](../../docs/features/banners.md)) |
| GET | `/admin/media?search=`, `./rows`, `./{id}`, `./picker`, `./picker/pick`; POST `./upload`, `./{id}/save`, `./{id}/delete` | Media library: upload (multipart, 10 files / 25 MB), copies kept once, title and alt text, where used, the picker under image fields ([docs](../../docs/features/media.md)) |
| GET | `/admin/landing`; POST `./save`, `./preview`, `./move` | The landing page's texts, picture, main button and features, per language ([docs](../../docs/features/landing-page.md)) |
| GET | `/admin/faqs`, `./new`, `./{id}`, `./import`, `./export`; POST `./{id}/save`, `./{id}/up`, `./{id}/down`, `./{id}/delete`, `./import/preview`, `./preview` | FAQs: per-language question and answer, order, hide, CSV or pasted-cells import with a check first, export ([docs](../../docs/features/faqs.md)) |
| POST | `/api/v1/push/events` | The app reports pushes received and opened (`received`, `opened`, `list_opened`; at most 50) ([docs](../../docs/features/push.md)) |
| GET | `/api/v1/push/inbox?locale=`, `./unread`; POST `./read`, `./read-all` | The app's notification list (latest 30), unread count and read state, for the install (`X-Installation-Id`) and the signed-in user ([docs](../../docs/features/push.md#inbox)) |
| GET | `/admin/push?status=`, `./new`, `./{id}`; POST `./{id}/save`, `./{id}/test`, `./{id}/send`, `./{id}/unschedule`, `./{id}/stop`, `./{id}/duplicate`, `./{id}/delete`, `./preview`, `./audience` | Push notifications: per-language message, image, tap action, audience with a live device count, test send to test devices or one user, send or schedule, stop, sent / received / opened stats per platform ([docs](../../docs/features/push.md)) |
| GET | `/admin/push/templates?q=`, `./new`, `./{id}`; POST `./{id}/save`, `./{id}/delete`; `/admin/push/new?template=`; POST `/admin/push/{id}/template` | Push templates: named messages to start pushes from, save a push as one, use counts ([docs](../../docs/features/push.md#templates)) |
| GET | `/admin/emails`, `./{key}`; POST `./{key}/save`, `./{key}/preview`, `./{key}/test`, `./{key}/reset` | The text of every email the server sends, per language, with a preview, a test to yourself and the built-in text to go back to ([docs](../../docs/features/emails.md)) |
| POST | `/api/v1/feedback` | The app sends feedback as multipart: category, message, optional email, phone details and screenshot; works signed out ([docs](../../docs/features/feedback.md)) |
| GET/POST | `/contact`, `/bn/contact` | The website's contact form; messages arrive as feedback ([docs](../../docs/features/feedback.md#contact-form)) |
| GET | `/admin/feedback?status=&category=&q=`, `./{id}`; POST `./{id}/status`, `./{id}/notes`, `./{id}/delete` | Feedback: status tabs with counts, search, screenshot, private notes, reply by email ([docs](../../docs/features/feedback.md)) |
| POST | `/api/v1/app-events` | The app sends up to 100 screens, clicks and events; works signed out ([docs](../../docs/features/app-analytics.md)) |
| GET | `/admin/app-analytics?days=&platform=` | Active installs, top screens, clicks, events, platforms and versions ([docs](../../docs/features/app-analytics.md)) |
| GET | `/admin/web-analytics?days=` | Website visits, pages, sources, campaigns and store clicks ([docs](../../docs/features/web-analytics.md)) |
| GET | `/go/{store}` | Counts a click on a store button and redirects to the store ([docs](../../docs/features/web-analytics.md#store-buttons-get-gostore)) |
| GET | `/admin/login-analytics?who=&days=&result=&q=` | Sign-ins of app users and admins: results, methods, devices, failing IP addresses, sign-up funnel ([docs](../../docs/features/login-analytics.md)) |
| POST | `/api/v1/app-errors` | The app reports up to 20 errors or crashes; works signed out ([docs](../../docs/features/app-errors.md)) |
| GET | `/admin/app-errors?status=&platform=&q=`, `./{id}`; POST `./{id}/status`, `./{id}/delete` | App errors: grouped, with a chart, versions and stack traces ([docs](../../docs/features/app-errors.md)) |
| GET | `/admin/server-errors?status=&source=&q=`, `./{id}`; POST `./{id}/status`, `./{id}/delete` | Server errors: grouped, found by request ID. Every answer has an `X-Request-Id` ([docs](../../docs/features/server-errors.md)) |
| GET | `/admin/outgoing-calls?show=&provider=&q=` | Calls to push, email, sign-in and storage services: counts, speed and errors ([docs](../../docs/features/outgoing-calls.md)) |
| GET | `/admin/system-health`, `/admin/system-health/services` | Version, database, jobs, and live checks of email, Firebase and files ([docs](../../docs/features/system-health.md)) |
| GET | `/admin/backups`, `/admin/backups/rows`, `/admin/backups/{id}/download` | Database backups; only the Owner downloads ([docs](../../docs/features/backups.md)) |
| POST | `/admin/backups/create` | Back up now |
| GET | `/admin/rate-limits?days=&kind=` | API calls, top callers and refused calls. Every `/api/` call is limited per IP address, install and user ([docs](../../docs/features/rate-limits.md)) |
| GET | `/admin/devices?test=1`; POST `./rows/mark` | App installs, search, platform and test device filters, mark test devices ([docs](../../docs/features/devices.md)) |
| GET | `/api/v1/me`; POST `./delete-code`, `./delete` | The signed-in app user; delete account ([docs](../../docs/features/app-auth.md)) |
| POST | `/api/v1/me/profile`, `./photo`, `./remove-photo`, `./password`, `./email-code`, `./email` | Name, photo, password and email of the signed-in app user ([docs](../../docs/features/app-profile.md)) |
| GET/POST | `/auth/login` | Branded sign-in with a password |
| GET | `/auth/email-code`, POST `./send`, `./verify` | Sign in with a 6-digit code sent by email |
| GET/POST | `/auth/forgot-password` | Emails a reset link |
| GET/POST | `/auth/reset-password?token=` | Choose a new password (signs out every session) |
| GET/POST | `/auth/register` | Request an account (404 when `REGISTRATION_ENABLED=false`) |
| POST | `/auth/logout` | Sign out |
| GET | `/`, `/{language}` | Public landing page, written on `/admin/landing`: announcement, hero, features, store buttons, FAQ (indexable). `/bn` in another language. Served from memory with `ETag` / `304` ([docs](../../docs/features/landing-page.md)) |
| GET | `/privacy`, `/terms`, `./v/{version}`, `/{language}/privacy` | Privacy policy and terms of service: the version in effect, older versions, translations; template text until the first publish ([docs](../../docs/features/legal.md)) |
| GET | `/faq`, `/{language}/faq`, `?view=app` | Every shown FAQ, with schema.org `FAQPage` data; the landing page shows the first six ([docs](../../docs/features/faqs.md)) |
| GET | `/{slug}`, `/{language}/{slug}`, `?view=app` | Published pages such as `/about` and `/bn/about`; `?view=app` hides the site frame ([docs](../../docs/features/pages.md)) |
| GET | `/robots.txt`, `/sitemap.xml` | PROD: crawlers may index the public site only; the sitemap lists every public page with its translations (`hreflang`). UAT: crawlers are kept out of everything |
| GET, POST | `/cookies`, `/{language}/cookies`, `/consent` | The cookie choice: shown and changed on `/cookies`, kept by `POST /consent`. Only asked when Google Analytics is set ([docs](../../docs/features/landing-page.md#cookie-consent)) |
| GET | `/site.webmanifest`, `/app-ads.txt` | Add to home screen with the app's icon; `app-ads.txt` from Settings, only when written |
| GET | `/admin` | Dashboard: cards from every module and recent activity ([docs](../../docs/features/dashboard.md)) |
| GET | `/admin/users`, `/admin/users/rows` | Directory with live search, status filter, last sign-in and infinite scroll ([docs](../../docs/features/users-admin.md)) |
| GET | `/admin/users/export?q=&status=` | The filtered list as CSV; needs `users.export`, audited ([docs](../../docs/features/users-admin.md)) |
| GET | `/admin/users/{id}`, POST `./suspend`, `./reactivate`, `./sign-out-everywhere` | Profile, sign-in ways, sign-in history, devices; actions need `users.manage` ([docs](../../docs/features/users-admin.md)) |
| GET | `/admin/audit-logs`, `/admin/audit-logs/rows` | Append-only audit log, filter by action |
| GET | `/admin/app-status`, POST `./maintenance`, `./release-policy` | Maintenance mode and per-platform update policy |
| GET | `/admin/admins`, `/admin/admins/rows`, POST `/admin/admins/{id}/approve`, `./disable`, `./enable`, `./role` | Approve registrations, disable or enable admins, change their role |
| GET | `/files/{*key}` | Uploaded files; private ones need a signed link ([docs](../../docs/features/files.md)) |
| GET | `/auth/two-factor`, POST | The code step of two-step sign-in ([docs](../../docs/features/admin-profile.md)) |
| GET | `/admin/profile`; POST `./name`, `./email`, `./password`, `./sign-out-others`, `./two-factor-start`, `./two-factor-confirm`, `./two-factor-codes`, `./two-factor-disable` | The signed-in admin's own account ([docs](../../docs/features/admin-profile.md)) |
| GET | `/admin/jobs`, `/admin/jobs/rows`; POST `./run`, `./schedule`, `./{id}/retry`, `./{id}/cancel` | Background jobs and schedules ([docs](../../docs/features/jobs.md)) |
| GET | `/admin/settings`, POST `./save` | Runtime settings, one form per module ([docs](../../docs/features/settings.md)) |
| GET | `/admin/roles`, `/admin/roles/new`, `/admin/roles/{id}`, POST `./update`, `./delete` | Roles and the permission matrix ([docs](../../docs/features/roles-and-permissions.md)) |

Every page under `app/admin/` is guarded by one `#[layer]` in `app/admin.rs`.
The public site lives in the `app/_site/` route group (no URL segment). Its store
buttons use the store URLs set on the App status page. Write the landing page on
`/admin/landing`, and have `privacy.rs` / `terms.rs` reviewed before going live.

### Motion

Pages rise in on load, content htmx swaps in fades in, a thin progress bar shows
while a request runs, and buttons press in. It is plain CSS in `styles/app.css`
(no library, no extra JavaScript), 150–250ms, and switched off for anyone whose
system asks for reduced motion. Rules: `src/ui/mod.rs`, "Motion".

### Mobile first

Every page (landing, sign-in and admin) is designed for a 360px phone first and
enlarged with `sm:` / `md:` / `lg:`. The rules are in `src/ui/mod.rs`; the tests
in `tests/mobile_first_test.rs` and `tests/responsive_test.rs` enforce them
(no desktop-first `max-*:` classes, 44px tap targets, 16px inputs, tables that
keep their actions on phones, a menu instead of the sidebar below `lg`).
Each section checks its `view` permission in a layer, and the domain services check `manage` permissions again on every change.

## Accounts and sign-in

| Flow | How it is protected |
|---|---|
| Password | Argon2id; 5 failures per email lock it for 15 minutes; a wrong email takes as long as a wrong password. |
| Email code | 6 digits from the OS random generator, valid 10 minutes, single use, 5 guesses per code, 3 codes per 15 minutes. Only a SHA-256 hash is stored. |
| Forgot password | A 256-bit link, valid 30 minutes, single use, stored as a hash. Resetting signs the admin out everywhere. |
| Roles | Owner, Admin and Viewer are built in; teams add their own. Every page and change checks a permission. Nobody grants what they do not have, and only owners change owners. See [roles and permissions](../../docs/features/roles-and-permissions.md). |
| Registration | Creates a **pending viewer**. It cannot sign in until an admin approves it on `/admin/admins`; the owner gets an email. |

The forgot-password, email-code and registration pages answer the same way whether
or not an email has an account, and emails are sent in the background so timing
does not tell either. Turn off self-service sign-up with `REGISTRATION_ENABLED=false`.

Email settings: `MAIL_FROM` and `SMTP_URL` (`smtps://user:pass@host:465`, or
`smtp://user:pass@host:587?tls=required`). PROD refuses to start without them.
In UAT without `SMTP_URL`, emails (codes and links included) are written to the log.

## Adding a feature (TDD)

1. **Domain**: add `crates/domain/src/<feature>/` with `model.rs`, `repository.rs`
   (trait), `service.rs`. Write the service tests first, using an in-memory
   repository in `domain/src/testing.rs`.
2. **Migration**: add `migrations/<timestamp>_<name>.sql`.
3. **Infrastructure**: implement the trait in `crates/infrastructure/src/postgres/`.
   Add a `#[sqlx::test]` case to `tests/postgres_test.rs`.
4. **Web**: wire the service in `state.rs`, then add routes under `src/app/` (pages
   under `admin/` are protected automatically) and build the UI from `src/ui/`.
   Add HTTP tests in `crates/web/tests/`. An API route also gets an `api_doc()`
   and a regenerated `openapi.json` (`docs/guides/openapi.md`).
5. Link the page from the sidebar in `src/ui/shell.rs`.

## Tests

```sh
cargo test --workspace                       # unit + HTTP tests, no database needed
docker compose --profile s3 up -d --wait db s3 s3-setup
DATABASE_URL=postgres://app:app@localhost:5432/app S3_ENDPOINT=http://localhost:8333 \
  cargo test --workspace -- --include-ignored  # + PostgreSQL, S3 and backup tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

CI (`.github/workflows/backend.yml`) runs all of these against the same compose
services, and builds the Docker image. See `docs/guides/backend-ci.md`.

## Environments

| | UAT | PROD |
|---|---|---|
| `APP_ENV` | `uat` | `prod` |
| Logs | readable text | JSON lines |
| Admin badge | yellow "UAT" | red "PROD" |
| Database | its own | its own |
| `APP_BASE_URL` | optional (`http://localhost:3000`) | required, `https://` |
| `SMTP_URL`, `MAIL_FROM` | optional (log mailer) | required |

Set `SEED_ADMIN_EMAIL` and `SEED_ADMIN_PASSWORD` (12+ characters) for the first
start only. The admin is created only when no admin exists yet.

## Production notes

- Run behind HTTPS (the session cookie is `Secure`). A reverse proxy or the platform's TLS is fine.
- The login, code and registration throttles are per process and keyed by email.
  With several replicas, move them to Redis or PostgreSQL behind `LoginThrottle`'s
  methods, and add a per-IP limit at the proxy for the public `/auth/*` routes.
- Expired sessions, codes and links are removed hourly by a background task.
- Build with `docker build .`. The image contains only the binary (no shell);
  its `HEALTHCHECK` runs `/server healthcheck`, which asks `/health`.
- Publishing an image, UAT/PROD settings, rolling deploys, migrations and
  backups: `docs/guides/deploy.md`. A production Compose file with Caddy is in
  `deploy/`.
