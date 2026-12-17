# App user sign-in (API)

Status: **done** (roadmap step 1.1). Backend: `backend/rust-topcoat`.

The KMP app signs its users in through this backend (not Supabase Auth), so
one server owns users, devices, pushes and analytics.

## Endpoints

JSON in, the `{"data": …, "error": …}` envelope out (`ApiEnvelope` in the
app). Every response that carries tokens or the user has `Cache-Control: no-store`.

| Method | Path | Body | Answer |
|---|---|---|---|
| POST | `/api/v1/auth/register` | `{email, password, name?}` | `201` tokens |
| POST | `/api/v1/auth/sign-in` | `{email, password}` | tokens |
| POST | `/api/v1/auth/code` | `{email}` | `{sent: true, expiresInMinutes: 10}`; the email is in the language of `Accept-Language` ([emails](emails.md)) |
| POST | `/api/v1/auth/verify-code` | `{email, code}` | tokens; creates the account on first use |
| POST | `/api/v1/auth/google` | `{idToken, nonce?}` | tokens |
| POST | `/api/v1/auth/apple` | `{idToken, nonce?, name?}` | tokens |
| POST | `/api/v1/auth/refresh` | `{refreshToken}` | a new pair of tokens |
| POST | `/api/v1/auth/sign-out` | — (Bearer) | `{signedOut: true}`, always |
| GET | `/api/v1/me` | — (Bearer) | the profile: the user plus `hasPassword` and `photoUrl` |
| POST | `/api/v1/me/profile`, `/me/photo`, `/me/remove-photo`, `/me/password`, `/me/email-code`, `/me/email` | see [app profile](app-profile.md) | |
| POST | `/api/v1/me/delete-code` | — (Bearer) | emails a code (accounts with no password) |
| POST | `/api/v1/me/delete` | `{password}` or `{code}` (Bearer) | `{deleted: true}` |

Tokens:

```json
{"data": {
  "accessToken": "…", "refreshToken": "…", "tokenType": "Bearer",
  "expiresIn": 900, "accessExpiresAt": "2026-12-15T10:15:00Z",
  "user": {"id": "…", "email": "ada@example.com", "name": "Ada", "createdAt": "…"}
}, "error": null}
```

Send the access token as `Authorization: Bearer <accessToken>`.

## Errors the app should handle

| Status | `error.code` | When | App does |
|---|---|---|---|
| 400 | `bad_request` | body is not the expected JSON | bug: log it |
| 401 | `invalid_credentials` | wrong email or password | show the message |
| 401 | `invalid_code` | wrong, used or expired code (5 tries per code) | show the message |
| 401 | `invalid_id_token` | the Google or Apple token did not check out | sign in again with the provider |
| 404 | `provider_disabled` | no client id set for Google or Apple on this server | hide that button |
| 401 | `invalid_access_token` | missing, expired or revoked access token | refresh once, then sign in |
| 401 | `invalid_refresh_token` | spent, revoked or expired refresh token | clear tokens, sign in |
| 403 | `account_suspended` | an admin suspended the user (after the right password only) | show the message |
| 403 | `sign_up_closed` | an admin turned off **New sign-ups** (`users.sign_up`) and this would create an account: register, a first emailed-code sign-in, or a first Google/Apple sign-in | show the message; hide sign-up when `features["users.sign_up"]` is `false` in [remote config](remote-config.md) |
| 422 | `validation_error` | `error.fields` names the field (`email`, `password`, `name`, `code`) | show under the field |
| 429 | `too_many_requests` | 5 wrong passwords or 3 code emails per email in 15 minutes, or over the [limits of the API](rate-limits.md) | wait |

## Rules

- **Access tokens** last 15 minutes. **Refresh tokens** last 30 days and work
  **once**: `refresh` returns a new pair. Only SHA-256 hashes are stored
  (`app_user_tokens`).
- **Reuse detection:** every pair from one sign-in shares a *family*. Using a
  spent refresh token revokes the whole family (someone else has a copy).
  Two refreshes racing with one token: only one wins (`used_at IS NULL` in the
  update), the other ends the family. The app should refresh from one place
  (a mutex around refresh in `core/network`'s token provider).
- Signing out ends only this sign-in (its family); other devices stay signed in.
- Suspending a user in the admin panel stops their access tokens and refreshes
  at once.
- Each new sign-in (not a refresh) sets `last_sign_in_at` and adds a row to the
  user's **sign-in history**: method, IP address (`client_ip`, honouring
  `TRUSTED_PROXIES`) and `User-Agent`, kept 90 days. Send a `User-Agent` such as
  `KMP/1.2.0 (Android 15; Pixel 9)` so admins can tell devices apart. See
  [users admin](users-admin.md).
- Passwords: 8 to 128 characters, Argon2id. Unknown emails take as long as
  known ones (a dummy hash is checked), and every sign-in failure looks the
  same, so the API does not reveal who has an account. `code` always answers
  `sent: true` for the same reason.
- Emailed codes: 6 digits, 10 minutes, one use, 5 wrong tries; asking for a
  new code ends the old one. Code-only accounts have no password.
- **Delete account** (App Store 5.1.1(v), Google Play): the user confirms with
  the password, or with an emailed code if the account has none. The row is
  deleted; tokens cascade; uploaded files keep existing with no owner
  (`files.user_id` is set to NULL). An email confirms it.
- **Google and Apple:** the app signs in with the provider's SDK and sends
  the **ID token** (never an access token). The server checks the RS256
  signature against the provider's published keys (cached six hours, fetched
  again when a token names an unknown key), the issuer, the audience (one of
  `GOOGLE_CLIENT_IDS` / `APPLE_CLIENT_IDS`), expiry (one minute of leeway) and
  the nonce: when the app sends `nonce`, the token must carry it or its
  SHA-256 hex (Apple's convention); a token with a nonce needs one. The account
  is found by the provider's user id (`app_user_identities`); otherwise the
  account with the same **verified** email is linked (a password keeps
  working); otherwise one is created. A token without a verified email
  cannot create or link an account (`422`, field `idToken`).
- Apple sends the person's name only to the app, on the first sign-in: send it
  as `name` then. Apple "Hide my email" addresses are kept as they are.
- Each environment has its own client ids (separate Firebase/Google Cloud
  projects for UAT and PROD); leave a variable empty to turn that provider off.
- The job `users.cleanup_tokens` (hourly, minute 37) deletes expired pairs
  and day-old codes. Spent refresh tokens are kept until they expire so reuse
  is still recognised.

## Code

- Domain: `crates/domain/src/users/account/` (`AccountService`, model,
  repositories, `identity.rs` with `IdTokenVerifier`, emails, cleanup job).
- ID tokens: `crates/infrastructure/src/id_tokens.rs` (`JwksIdTokenVerifier`;
  its tests sign tokens with a throwaway RSA key made at run time).
- PostgreSQL: `postgres/accounts.rs`,
  `migrations/20260101000011_app_user_sign_in.sql`,
  `migrations/20260101000012_create_app_user_identities.sql`.
- Settings: `GOOGLE_CLIENT_IDS`, `APPLE_CLIENT_IDS` (`.env*.example`).
- Web: `crates/web/src/app/api/v1/auth.rs`, `app/api/v1/me.rs`; helpers in
  `http/api.rs` (`json_body`, `bearer_token`).
- Tests: `users::account` unit tests, `app_accounts_tokens_and_codes_are_stored`
  (PostgreSQL), `crates/web/tests/app_auth_test.rs`.

## Next

- The app's screens are done: [app sign-in screens](app-sign-in.md); tokens:
  [app sign-in tokens](app-tokens.md); profile, password, email and photo:
  [app profile](app-profile.md).
- The admin user page (step 1.4): linked providers, sign-in history.
