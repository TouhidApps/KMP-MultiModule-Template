# Remote config (app API)

Status: **done** (backend: roadmap step 1.3, `backend/rust-topcoat`; app: step 7.4,
`core/network` + `feature/appStatus`). See "In the app" below.

## What it does

One public call gives the app everything it needs on start:

- **public settings** ([settings](settings.md) marked `public: true`),
- its answer for every **feature switch** ([feature switches](feature-switches.md)),
- the **app status**: maintenance and soft/force update for this platform and build,
  the same as `GET /api/v1/app/status`.

Each server serves one environment (UAT or PROD), so the app gets the config of
the environment its `BASE_URL` points at.

```
GET /api/v1/app/config?platform=android&build=12&installation_id=0193…
If-None-Match: "8c6a106ef1f81b7be2a5ff77"        (optional)
```

| Query | Required | Notes |
|---|---|---|
| `platform` | yes | `android`, `ios`, `desktop` or `web` |
| `build` | yes | the build number (`VERSION_CODE`) |
| `installation_id` | no | the install's UUID, the same one sent to `POST /api/v1/devices`. Without it, switches with a partial rollout are off. |

No sign-in is needed: the app calls it before sign-in.

## Response

```json
{
  "data": {
    "settings": {
      "settings.company_name": "Acme Ltd",
      "settings.support_email": "help@acme.test",
      "settings.website_url": "",
      "settings.default_language": "en",
      "settings.about_text": {"en": "Find flowers", "bn": "ফুল খুঁজুন"},
      "settings.show_disclaimer": false,
      "settings.disclaimer": {}
    },
    "features": {"users.sign_up": true},
    "status": {
      "update": {"type": "none", "latestVersion": null, "latestBuild": null,
                 "minSupportedBuild": null, "storeUrl": null,
                 "remindAfterHours": null, "title": null, "message": null},
      "maintenance": null
    },
    "serverTime": "2026-12-15T09:30:00Z"
  },
  "error": null
}
```

- Setting values are typed: `true`/`false` for toggles, a number, text, or, for a
  translated setting, an object of language → text. Languages with no text are
  left out. The app picks the user's language and falls back to
  `settings.default_language`.
- `status` has the same fields as `GET /api/v1/app/status`, without `serverTime`,
  which is sent once at the top.
- Keys never change. The app treats a missing key as "use my built-in default"
  (and a missing switch as off), so an older app keeps working when keys are
  added.

## Caching

- `ETag`: a hash of the settings, switches and status (not the time). It changes
  only when the content does.
- Send it back in `If-None-Match` and the server answers **`304 Not Modified`**
  with no body when nothing changed. `*` and a list of tags work too.
- `Cache-Control: private, max-age=30`. Switches can differ per install, so shared
  caches (CDNs) must not keep it.
- The server caches settings and switches for 15 s, so an admin's change reaches
  the app within about a minute.

## Errors

| Status | `error.code` | When |
|---|---|---|
| 400 | `bad_request` | `platform` or `build` is missing, or `build` is not a number |
| 422 | `validation_error` | unknown `platform` (`fields.platform`), or `installation_id` is not a UUID (`fields.installation_id`) |

## In the app

The app makes **this one call** on start, on resume (at most every 5 minutes)
and when any API call answers "under maintenance". It no longer calls
`GET /api/v1/app/status`.

- `AppConfigRepositoryImpl` (`core/network`) sends `platform`, `build`
  (`VERSION_CODE`), the install's UUID and the stored `ETag`. On `304` it reuses
  the cached config.
- The last good response is kept in plain preferences (`app_config.body`,
  `app_config.etag`, by `PreferencesAppConfigCache` in `app/shared`). The app
  **starts with it** and keeps it when a call fails, so switches still apply offline.
- The same object is the app's `RemoteConfig` (`core/common`). Features read
  switches and settings through it and never parse JSON:

  ```kotlin
  remoteConfig.isOn(FeatureSwitches.SignUp)                 // now
  remoteConfig.observe(FeatureSwitches.SignUp).collect { }  // now and on every change
  remoteConfig.values.value.text("settings.about_text", language = "bn")
  remoteConfig.values.value.flag("settings.show_disclaimer", default = false)
  ```

  Until the app has loaded a config once, each switch uses its built-in
  default (`FeatureSwitch.defaultOn`). After that, a switch the server doesn't
  send is off. `text` falls back to `settings.default_language`, then any
  language; blank means "use the app's own text".
- `feature/appStatus` reads the `status` part and shows the maintenance screen
  and the update dialogs, as before. Its own last-good status (force updates
  kept offline, others for 24 hours) is unchanged.
- **Install id:** `InstallationIdStore` (`core/preferences`) makes a random UUID
  the first time and keeps it (`app.installation_id`). It decides partial
  rollouts. [Device registration](devices.md) (step 7.5) sends the same id.
- Still to do: the About texts in `core/common/.../Const.kt` keep their
  built-in values; read them from `settings.*` when the About page is reworked.

### Where things are in the app

| Piece | Path |
|---|---|
| `RemoteConfig`, `FeatureSwitch(es)`, `ConfigValue`, `InstallationId` | `core/common/src/bd/kmp/common/config/` |
| Call, `304`, cache, mapping | `core/network/src/bd/kmp/network/config/` |
| Install id | `core/preferences/src/InstallationIdStore.kt` |
| Cache in preferences, Koin bindings | `app/shared/src/PreferencesAppConfigCache.kt`, `app/shared/src/KoinModules.kt` |
| Status from the config | `feature/appStatus/.../data/repository/AppStatusRepositoryImpl.kt` |

Tests: `RemoteConfigValuesTest` (core/common), `AppConfigRepositoryImplTest`
(core/network: query, `ETag` and `304`, cache on start, offline, odd values),
`InstallationIdStoreTest`, `PreferencesAppConfigCacheTest`,
`AppStatusRepositoryImplTest`.

## Where things are

| Piece | Path |
|---|---|
| Route | `crates/web/src/app/api/v1/app/config.rs` |
| Status DTO (shared with `/app/status`) | `crates/web/src/app/api/v1/app/status.rs` |
| Public settings | `SettingsSnapshot::public` in `crates/domain/src/settings/model.rs` |
| Switch answers | `FeatureSnapshot::for_client` in `crates/domain/src/features/model.rs` |

## Tests

HTTP: `crates/web/tests/remote_config_test.rs` (shape, only public settings,
admin changes and ETag, targeting by platform, build and install, `304`, errors).
