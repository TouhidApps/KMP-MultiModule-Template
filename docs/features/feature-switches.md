# Feature switches (admin panel)

Status: **done** (roadmap step 1.3). Backend: `backend/rust-topcoat`.

## What it does

Admins turn parts of the app on or off on `/admin/features`, without a release.
Each module **declares** its switches in code, each with a label, help text and a
default. The page shows one card per switch, and each switch can be:

- **On or off** for everyone.
- **Limited to some platforms:** Android, iOS, Desktop, Web.
- **From a build:** older builds never get the feature, which is useful when
  only new builds have the code for it.
- **Rolled out to a share of installs**, from 0 to 100%. The install id
  decides who is in the share, so one install keeps its answer, and raising the
  share only adds installs. Each switch orders installs differently, so the same
  installs are not always first.

The app reads its answer for every switch in
[remote config](remote-config.md) (`features` object).

Switches that come with the template:

| Key | Default | Effect |
|---|---|---|
| `users.sign_up` | on | **New sign-ups.** Off: the app hides "Create account" on the sign-in screen, and the API refuses to create accounts (`403 sign_up_closed` on register, on a first emailed-code sign-in, and on a first Google or Apple sign-in). People who already have an account still sign in. |

## Rules

- **Defaults live in code.** Only switches an admin changed have a row, so a new
  switch needs no migration. Rows of removed switches are ignored.
- **The app gets targeting; server code gets on/off.** `snapshot.is_on(&DEF)`
  ignores platform, build and rollout, because the server does not know them on
  every request. `users.sign_up` therefore stays open on the server for every
  platform while it is on, even if the card limits it to some platforms.
- **A partial rollout needs the install id.** If the app sends no
  `installation_id`, switches below 100% are off for it.
- Ticking every platform is stored as "every platform", so platforms added later
  are included. A switch that is on needs at least one platform.
- "From build" 0 or empty means no limit; the highest value is 2,000,000,000.
- **Cache:** `FeatureSwitchService::snapshot()` is reused for `CACHE_SECONDS`
  (15 s). A save refreshes the saving server at once; other servers catch up
  within 15 s. The app caches config for 30 s, so a change reaches the app
  within about a minute.
- Each save writes one audit entry: `features.updated`, target
  `feature:<key> (on|off)`.
- Permissions: `features.view` (see the page) and `features.manage` (save). The
  migration grants view to Admin and Viewer, and manage to Admin.

## Reading a switch in server code

```rust
use app_domain::users::features::SIGN_UP;

let switches = state(cx).features.snapshot().await.or_http()?;
if switches.is_on(&SIGN_UP) { /* … */ }
```

In the domain, take `Arc<FeatureSwitchService>` as a dependency (as
`AccountService` does for `users.sign_up`). The web state and the account
service share **one** instance, so a save applies to sign-up at once.

## Adding a switch to a module

1. Declare it next to the module, e.g. `crates/domain/src/<module>/features.rs`:

   ```rust
   pub const CHAT: FeatureDef = FeatureDef {
       key: "<module>.chat",          // must start with the module key
       label: "Chat",
       help: "Shows the chat tab in the app.",
       default_on: false,             // ship dark, turn on from the panel
   };
   pub const ALL: &[FeatureDef] = &[CHAT];
   ```

2. Point the module's `MODULE.features` at `ALL`. A card appears on the page.
3. In the app, add it to `FeatureSwitches` in
   `core/common/src/bd/kmp/common/config/FeatureSwitch.kt` with the same key and
   default, and read it through `RemoteConfig` (`isOn` or `observe`), as the
   sign-in screen does for `FeatureSwitches.SignUp`. Hide the entry point
   (button, tab, menu row) while it is off. See [remote config](remote-config.md).

`registry::tests::feature_switches_belong_to_their_module_and_have_clean_keys`
fails on a wrong prefix or a bad key. Never rename a key: the app and the stored
rules use it.

## Where things are

| Piece | Path |
|---|---|
| Types, rules, rollout bucket, snapshot | `crates/domain/src/features/model.rs` |
| Service (cache, save, audit) | `crates/domain/src/features/service.rs` |
| Catalog from every module | `registry::feature_catalog()` in `crates/domain/src/registry.rs` |
| Sign-up switch | `crates/domain/src/users/features.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/features.rs` |
| Table | `migrations/20260101000014_create_feature_switches.sql` |
| Page | `crates/web/src/app/admin/features.rs` |

## Table

`feature_switches (key PK, enabled, platforms TEXT[] (empty = all), min_build NULL,
rollout_percent 0–100, updated_by → admins, updated_at)`: changed switches only.

## Routes

| Method | Path | Permission |
|---|---|---|
| GET | `/admin/features` | `features.view` |
| POST | `/admin/features/save` (`key`, `enabled`, `platform_android|ios|desktop|web`, `min_build`, `rollout_percent`) | `features.manage` |

## Tests

- Domain: `features/model.rs` (targeting, rollout spread and stability, input
  checks), `features/service.rs` (save, audit, permission, cache),
  `users/account/service.rs` (`closed_sign_ups_refuse_new_accounts_but_not_existing_ones`).
- HTTP: `crates/web/tests/features_test.rs`.
- PostgreSQL: `feature_switches_store_one_rule_per_key`.
