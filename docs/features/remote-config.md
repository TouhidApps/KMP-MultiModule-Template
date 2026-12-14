# Remote config (app API)

Status: **done on the backend** (roadmap step 1.3). Backend: `backend/rust-topcoat`.
The KMP app does not call it yet (see "In the app" below).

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

## In the app (next)

The KMP app still uses `GET /api/v1/app/status` (`feature/appStatus`). Moving it to
this call is planned with the app side of Phase 1:

- call it on start and on resume, sending the stored `ETag`; keep the last good
  config in `core/preferences` and use it offline;
- feed `status` to the existing maintenance and update dialogs;
- expose switches and settings through one `RemoteConfig` interface in
  `core/common`, so features read `remoteConfig.isOn("users.sign_up")` and never
  parse JSON themselves;
- replace the `TODO` constants in `core/common/.../Const.kt` with the settings.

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
