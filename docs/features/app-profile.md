# App profile

Status: **done** (roadmap step 7.3). App: `feature/user`. Backend:
`backend/rust-topcoat` (`/api/v1/me/*`). Sign in and sign out:
[app sign-in screens](app-sign-in.md), [app user sign-in API](app-auth.md).

## What it does

- **Account → Edit profile** (when signed in) opens the profile: photo, name,
  email, and the rows **Change password** (or **Set a password**), **Change
  email** and **Delete account**.
- **Photo:** **Change photo** opens the phone's photo picker; **Remove photo**
  asks first, then deletes it. The app shrinks the photo to a JPEG of at most 1024 px before
  sending it.
- **Name:** the pencil edits it in place. An empty name clears it.
- **Change password:** asks for the current password and a new one. Other
  devices are signed out; this one stays signed in. An account that signs in
  only with codes, Google or Apple has no password: the row reads **Set a
  password** and no current password is asked.
- **Change email:** a code is emailed to the **new** address; entering it
  moves the account there. The old address gets a notice that names no new
  address.
- **Delete account:** with the password, or with a code emailed to the
  account (accounts with no password). A red [confirm dialog](app-dialogs.md)
  asks once more first. Afterwards the app forgets the tokens
  and goes Home.
- Opened while signed out, the profile offers **Sign in**.

![Profile](../screenshots/user/profile-light.png)
![Change password](../screenshots/user/change-password-light.png)
![Delete account, dark](../screenshots/user/delete-account-dark.png)

More screenshots (dark, Bangla, editing the name, set a password) are in
`docs/screenshots/user/`. Render them again with
`SCREENSHOTS=1 ./kotlin test -p jvm -m user`.

## API

All with `Authorization: Bearer …` and answered `Cache-Control: no-store`.
The ones that change the profile answer with the profile, as `GET` does:

```json
{"data": {"id": "…", "email": "ada@example.com", "name": "Ada", "createdAt": "…",
          "hasPassword": true, "photoUrl": "https://example.com/files/public/2026/12/….jpg"}}
```

| Method | Path | Body | Answer |
|---|---|---|---|
| GET | `/api/v1/me` | — | the profile |
| POST | `/api/v1/me/profile` | `{name}`; empty or missing clears it | the profile |
| POST | `/api/v1/me/photo` | `multipart/form-data`, part `photo`: PNG, JPEG or WebP, up to 5 MB, 4096 px | the profile |
| POST | `/api/v1/me/remove-photo` | — | the profile |
| POST | `/api/v1/me/password` | `{currentPassword, newPassword}`; `currentPassword` left out when there is none | `{changed: true}` |
| POST | `/api/v1/me/email-code` | `{email}`: the new address | `{sent: true}` |
| POST | `/api/v1/me/email` | `{email, code}` | the profile |
| POST | `/api/v1/me/delete-code`, `/api/v1/me/delete` | see [app user sign-in](app-auth.md) | |

Errors use the usual envelope. `validation_error` names the field:
`name`, `photo`, `currentPassword`, `newPassword`, `email`, `code`,
`password`. A photo over 6 MB is `413 content_too_large`. Five wrong current
passwords lock password changes for a while (`429 too_many_requests`), as
sign-in does; email codes follow the code limit (3 per 15 minutes).

## Rules

- **The photo is a public file** (an unguessable URL under `/files/public/`,
  `UploadPolicy::AVATAR`). A new photo deletes the old file; so do **Remove
  photo** and deleting the account. `app_users.photo_file_id` points at it
  (migration `20260101000039_add_app_user_photo.sql`).
- **Password change** checks the current password first (the same lock as
  sign-in), then revokes every token family of the user except the one that
  sent the request, and emails `app.password_changed`.
- **Email change** refuses an address that is taken or the same as now
  (`email` field), checks the code that was sent to the new address (`code`
  field), and emails `app.email_changed` to the old address. Tokens stay
  valid: the password did not change.
- **Checked on the phone first:** name up to 100 characters, photo up to 5 MB,
  new password 8 to 128 characters, email shape, code of 6 digits.
- **Errors** are shown in the app's language from `error.code` and
  `error.fields`, never the server's text.

## Photo picker per platform

| Platform | Picker | Notes |
|---|---|---|
| Android | the system photo picker (`PickVisualMedia`) | no storage permission; EXIF rotation applied (Android 7+) |
| iOS | `PHPickerViewController` | no photo library permission; HEIC is read and sent as JPEG. Built for the simulator, **not yet tried on a device** |
| Desktop | the system file dialog | |
| Web | none yet | **Change photo** is hidden; **Remove photo** still works |

## Code

- Backend domain: `crates/domain/src/users/account/profile.rs`
  (`AccountService::profile`, `update_name`, `replace_photo`,
  `change_password`, `send_email_change_code`, `change_email`), emails in
  `emails.rs`, repository methods in `repository.rs`
  (`update_name`, `update_password`, `update_email`, `photo`, `set_photo`,
  `revoke_user_except`).
- PostgreSQL: `crates/infrastructure/src/postgres/accounts.rs`.
- Web: `crates/web/src/app/api/v1/me.rs`.
- App: `feature/user` (`domain/`, `data/`, `presentation/profile`,
  `password`, `email`, `deleteaccount`, the photo picker is the shared
  `rememberImagePicker` in `core/ui/src*/bd/kmp/ui/picker/`, also used by
  feedback). Routes `Profile`, `ChangePassword`, `ChangeEmail`,
  `DeleteAccount` in `core/ui`. The form fields shared with `feature/auth`
  are in `core/ui/.../customUI/FormUi.kt`.
- Tests: `users::account::profile` unit tests,
  `app_users_change_their_profile` (PostgreSQL),
  `crates/web/tests/app_profile_test.rs`; in the app
  `UserUseCasesTest`, `UserRepositoryImplTest` (Ktor `MockEngine`),
  `UserViewModelsTest`, `DeleteAccountConfirmTest` (Compose UI test); the picker's sizes in `ImageSizeTest` (`core/ui`).

## Next

- A web photo picker (`<input type="file">` through Kotlin/Wasm interop).
- Try the iOS picker on a device.
