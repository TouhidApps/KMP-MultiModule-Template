# Devices

Status: **done** (backend: roadmap step 1.2, `backend/rust-topcoat`; app: step 7.5,
`core/network` + `core/firebase`).

Every install of the KMP app reports itself, so admins can see who uses which
platform and version, and later steps can send [pushes](push.md) (Phase 3) and count
active users (Phase 5).

## API: `POST /api/v1/devices`

```json
{"installationId": "0193…", "platform": "android", "appVersion": "1.2.0",
 "build": 12, "osVersion": "15", "model": "Pixel 9", "locale": "bn-BD",
 "pushToken": "fcm…", "testBuild": false}
```

→ `{"data": {"id": "…", "signedIn": true, "pushEnabled": true, "testDevice": false}}`

- `installationId`: a random UUID the app makes **once** and keeps in its
  storage (not the advertising id, not a hardware id). Same id, same device row.
- `platform`: `android`, `ios`, `desktop` or `web`. `appVersion` and `build`
  come from `config/version.properties`.
- **When to call:** on every start, after signing in, after signing out, and
  when the FCM token changes. Cheap and idempotent.
- **Who:** with `Authorization: Bearer <accessToken>` the device belongs to
  that user; without one it is signed out (the user is cleared). An expired
  token gives `401 invalid_access_token`: refresh and call again.
- `pushToken`: leave it out (or `null`) when notifications are not allowed. A
  token moves to the newest install that sends it (it is unique to an install).
- `testBuild`: `true` from UAT and debug builds (`EnvConfig.isUat`), never
  from release builds. Such a device is a **test device**: it gets test
  sends of [pushes](push.md#test-devices). Left out means `false`.
  `testDevice` in the answer says whether this install is one (a test build,
  or marked by an admin).
- Errors: `422` with `error.fields` (`platform`, `appVersion`, `locale`,
  `osVersion`, `model`, `pushToken`), `400` for a body that is not this JSON.

## Admin

- **Devices** (People section, `devices.view`): every install, newest first,
  with live search (user email, model, app version), a platform filter and
  infinite scroll. The header counts installs, those seen in 30 days, those
  that can get pushes, test devices, and installs per platform.
- **Test devices:** a "Test build" badge shows on installs that said
  `testBuild`. Admins with `devices.manage` can **Mark as test device** any
  install (a QA phone on a release build) and unmark it; the row updates in
  place, the mark survives check-ins, and the audit log records
  `device.test_marked` / `device.test_unmarked`. The **Test devices only**
  box filters the list.
- The **user page** lists that user's devices (for admins with `devices.view`).
- Built-in roles: Admin and Viewer get `devices.view` (migration 13); Admin
  gets `devices.manage` (migration 23).

## Data

`app_devices` (migration `20260101000013_create_app_devices.sql`), plus
`test_build` (from the app) and `test_marked` (from an admin) with a partial
index on test devices that can get pushes
(`20260101000023_add_test_devices.sql`). Deleting a
user keeps their devices, signed out (`user_id` set to NULL). Push tokens are
personal data of a kind: only admins with `devices.view` see whether one
exists, never the token itself.

## KMP app

`DeviceRegistration` (`core/network/.../device/`) checks in:

- **on start**, once the app has restored the user's language (`App.kt`);
- **when the push token changes** (a new FCM token, or notifications turned
  on or off as seen at the next token);
- **when the account changes**: sign-in, sign-out and account deletion raise
  `AccountSignal` (where `feature/auth` and `feature/user` already drop the
  client's cached tokens), and a session the server ended raises `SessionSignal`.

A newer reason replaces a check-in still in flight. A failed one is only
logged; the next start or change sends it again. The check-in goes through the
app's `HttpClient`, so a signed-in user's token goes along and links the device.

What it sends:

| Field | From |
|---|---|
| `installationId` | `InstallationIdStore` (`core/preferences`): a random UUID made once, the same one [remote config](remote-config.md) sends |
| `platform`, `appVersion`, `build` | `currentAppPlatform`, `AppEnvironment.versionName` / `versionCode` |
| `osVersion`, `model` | `currentDeviceDetails()` (`core/common`, per platform; cut to 100 characters). Android: release and maker + model. iOS: system version and `UIDevice.model`. Desktop: OS name + version and CPU arch. Web: none. |
| `locale` | the app's language (`en`, `bn`), the language pushes should use |
| `pushToken` | `PushTokenSource` (`core/common`); left out when null |
| `testBuild` | `true` in UAT and debug builds |

**Push token per platform**

- **Android:** `FcmPushTokens` (`core/firebase`), bound only when the
  environment has a Firebase project. It gives the token only while
  notifications are allowed. `AppMessagingService` (declared in
  `app/androidApp`'s manifest) passes new tokens on. On Android 13+ nothing
  asks for the notification permission yet (that comes with the notification
  inbox, step 7.6), so those devices check in without a token until then.
- **iOS, desktop, web:** `NoPushTokens`. iOS needs the Firebase iOS SDK linked
  from Xcode (`core/firebase` is Android only); it checks in without a token.

App tests: `DeviceRegistrationTest` (body, null token left out, start, token
change, account change, failures, start once, long values) and
`DeviceDetailsTest`.

## Code

- Domain: `crates/domain/src/devices/` (`DevicesService`, `DeviceCheckIn`
  validation, permissions).
- PostgreSQL: `postgres/devices.rs`.
- Web: `app/api/v1/devices.rs`, `app/admin/devices.rs` (+ `devices/rows.rs`),
  devices card in `app/admin/users/user_id.rs`.
- Tests: `devices::service` unit tests,
  `devices_check_in_move_push_tokens_and_lose_deleted_users` and
  `test_devices_are_test_builds_or_marked_and_keep_their_mark` (PostgreSQL),
  `crates/web/tests/devices_test.rs`.
