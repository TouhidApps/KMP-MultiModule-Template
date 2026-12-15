# Devices

Status: **done** (roadmap step 1.2). Backend: `backend/rust-topcoat`.

Every install of the KMP app reports itself, so admins can see who uses which
platform and version, and later steps can send [pushes](push.md) (Phase 3) and count
active users (Phase 5).

## API: `POST /api/v1/devices`

```json
{"installationId": "0193…", "platform": "android", "appVersion": "1.2.0",
 "build": 12, "osVersion": "15", "model": "Pixel 9", "locale": "bn-BD",
 "pushToken": "fcm…"}
```

→ `{"data": {"id": "…", "signedIn": true, "pushEnabled": true}}`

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
- Errors: `422` with `error.fields` (`platform`, `appVersion`, `locale`,
  `osVersion`, `model`, `pushToken`), `400` for a body that is not this JSON.

## Admin

- **Devices** (People section, `devices.view`): every install, newest first,
  with live search (user email, model, app version), a platform filter and
  infinite scroll. The header counts installs, those seen in 30 days, those
  that can get pushes, and installs per platform.
- The **user page** lists that user's devices (for admins with `devices.view`).
- Built-in roles: Admin and Viewer get `devices.view` (migration 13).

## Data

`app_devices` (migration `20260101000013_create_app_devices.sql`). Deleting a
user keeps their devices, signed out (`user_id` set to NULL). Push tokens are
personal data of a kind: only admins with `devices.view` see whether one
exists, never the token itself.

## Code

- Domain: `crates/domain/src/devices/` (`DevicesService`, `DeviceCheckIn`
  validation, permissions).
- PostgreSQL: `postgres/devices.rs`.
- Web: `app/api/v1/devices.rs`, `app/admin/devices.rs` (+ `devices/rows.rs`),
  devices card in `app/admin/users/user_id.rs`.
- Tests: `devices::service` unit tests,
  `devices_check_in_move_push_tokens_and_lose_deleted_users` (PostgreSQL),
  `crates/web/tests/devices_test.rs`.
