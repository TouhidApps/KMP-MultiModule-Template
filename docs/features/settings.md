# Settings (admin panel)

Status: **done** (roadmap step 0.4). Backend: `backend/rust-topcoat`.

## What it does

Admins change values at runtime on `/admin/settings`, without a deploy. Features
**declare** their settings in code with a type, a default, a label and help text,
and say whether the app may read them. The page builds one form per module from
those declarations.

Settings that every project needs come with the template, under **General**:

| Key | Type | Sent to the app | Use |
|---|---|---|---|
| `settings.company_name` | text (80) | yes | About screen, copyright |
| `settings.support_email` | email | yes | Help screen; empty hides it |
| `settings.website_url` | URL | yes | About screen |
| `settings.default_language` | choice: `en`, `bn` | yes | until the user picks one |
| `settings.about_text` | translated long text (1000 per language) | yes | About screen |
| `settings.show_disclaimer` | on/off | yes | shows the disclaimer |
| `settings.disclaimer` | translated long text (1000 per language) | yes | About screen |
| `landing.app_ads_txt` | long text (10000) | no | served as `/app-ads.txt` when not empty ([landing page](landing-page.md#crawl-files)) |
| `landing.google_analytics_id` | pattern (`G-…`) | no | Google Analytics 4 on the website, only for visitors who accept it; empty: no cookie banner ([landing page](landing-page.md#cookie-consent)) |
| `feedback.contact_form` | on/off | no | the website's `/contact` form ([feedback](feedback.md#contact-form)) |
| `app_errors.reporting` | on/off | yes | collect [app errors](app-errors.md) |
| `app_errors.alert_email` | email | no | gets app error alerts; empty sends none |
| `app_errors.spike_threshold` | number | no | errors per hour that count as a spike |
| `app_errors.daily_summary` | on/off | no | daily email about app errors |
| `app_errors.keep_days` | number (7 to 365) | no | how long app errors are kept |
| `server_errors.keep_days` | number (7 to 365) | no | how long [server errors](server-errors.md) are kept |
| `app_analytics.collecting` | on/off | yes | kill switch for [app analytics](app-analytics.md) |
| `app_analytics.keep_days` | number (90 to 730) | no | how long app analytics are kept |
| `web_analytics.collecting` | on/off | no | count visits of the website ([web analytics](web-analytics.md)) |
| `web_analytics.keep_days` | number (90 to 730) | no | how long web analytics are kept |
| `login_analytics.keep_days` | number (7 to 365) | no | how long [sign-in tries](login-analytics.md) are kept |
| `outgoing_calls.keep_days` | number (2 to 90) | no | how long [outgoing calls](outgoing-calls.md) are kept |
| `rate_limits.blocking` | on/off | no | refuse API calls over the [limits](rate-limits.md) |
| `rate_limits.per_address`, `per_install`, `per_user` | number | no | API calls a minute ([rate limits](rate-limits.md)) |
| `rate_limits.keep_days` | number (7 to 90) | no | how long API callers are kept |
| `backups.keep_days` | number (1 to 365) | no | how long [backups](backups.md) are kept |

They replace the `TODO` constants in the app's `core/common/.../Const.kt` once
[remote config](remote-config.md) sends them.

## Rules

- **Types:** `Toggle`, `Number { min, max }`, `Text { max_chars }`,
  `LongText { max_chars }`, `Pattern { pattern, error }` (one line matching a
  regular expression, or empty), `Email`, `Url` (http/https only), `Choice { options }`,
  `Translated { max_chars, multiline }` (one tab per language in `LOCALES`, stored as
  JSON, read with `snapshot.text_in(&DEF, &locale, &locales)`; see
  [translations](translations.md)).
  Values are trimmed and checked; emails are lower-cased.
- **Defaults live in code.** The database stores only values an admin changed, so
  a new setting needs no migration. A stored value that no longer parses (its type
  changed) or whose setting was removed is ignored.
- **All or nothing:** a form with one invalid field saves nothing and shows every
  error. A missing toggle means "off"; any other missing field keeps its value.
- **Only changes are written.** Each save that changes something raises the
  version by one, in the same transaction, and writes one audit entry that lists
  the changed settings.
- **Cache:** `SettingsService::snapshot()` is reused for `CACHE_SECONDS` (15 s).
  A save refreshes the saving server at once; other servers catch up within 15 s.
- `public: true` settings are sent to the app by `GET /api/v1/app/config`
  ([remote config](remote-config.md)); its `ETag` changes when they do. **Never mark a secret public.**
- Permissions: `settings.view` (see the page) and `settings.manage` (save).

## Reading a setting in code

```rust
use app_domain::settings::general::SUPPORT_EMAIL;

let settings = state(cx).settings.snapshot().await.or_http()?;
let email: &str = settings.text(&SUPPORT_EMAIL);    // also .bool(), .int()
```

The constant is the key, so a typo does not compile.

## Adding a setting to a module

1. Declare it next to the module, e.g. `crates/domain/src/<module>/settings.rs`:

   ```rust
   pub const PAGE_SIZE: SettingDef = SettingDef {
       key: "<module>.page_size",      // must start with the module key
       label: "Rows per page",
       help: "How many rows a list loads at a time.",
       kind: SettingKind::Number { min: 10, max: 100 },
       default: "25",                  // must be valid for the kind
       public: false,
   };
   pub const ALL: &[SettingDef] = &[PAGE_SIZE];
   ```

2. Point the module's `MODULE.settings` at `ALL`. It now has its own form on the
   settings page, titled with the module's permission group label.
3. Read it with `snapshot.int(&PAGE_SIZE)`.

`registry::tests::settings_belong_to_their_module_and_have_valid_defaults` fails
on a wrong prefix or an invalid default. Never rename a key: values are stored by it.

## Where things are

| Piece | Path |
|---|---|
| Types, parsing, snapshot | `crates/domain/src/settings/model.rs` |
| Service (cache, save rules) | `crates/domain/src/settings/service.rs` |
| General settings | `crates/domain/src/settings/general.rs` |
| Catalog from every module | `registry::settings_catalog()` in `crates/domain/src/registry.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/settings.rs` |
| Tables | `migrations/20260101000007_create_settings.sql` |
| Page | `crates/web/src/app/admin/settings.rs` |

## Tables

- `settings (key PK, value TEXT, updated_by → admins, updated_at)`: changed values only.
- `settings_state (id = TRUE, version BIGINT)`: one row; grows on every save.

## Routes

| Method | Path | Permission |
|---|---|---|
| GET | `/admin/settings` | `settings.view` |
| POST | `/admin/settings/save` (field `_module` + the module's keys) | `settings.manage` |

## Tests

- Domain: `settings/model.rs` (parsing, snapshot), `settings/service.rs` (save rules, cache).
- HTTP: `crates/web/tests/settings_test.rs`.
- PostgreSQL: `settings_store_changes_and_bump_the_version`.
