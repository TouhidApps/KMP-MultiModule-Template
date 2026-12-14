# App user sign-in (API)

Status: **in progress** (roadmap step 1.1). Email + password, emailed codes,
tokens, sign out and account deletion are done; Google and Apple sign-in are
next. Backend: `backend/rust-topcoat`.

The KMP app signs its users in through this backend (not Supabase Auth), so
one server owns users, devices, pushes and analytics.

## Endpoints

JSON in, the `{"data": …, "error": …}` envelope out (`ApiEnvelope` in the
app). Every response that carries tokens or the user has `Cache-Control: no-store`.

| Method | Path | Body | Answer |
|---|---|---|---|
| POST | `/api/v1/auth/register` | `{email, password, name?}` | `201` tokens |
| POST | `/api/v1/auth/sign-in` | `{email, password}` | tokens |
| POST | `/api/v1/auth/code` | `{email}` | `{sent: true, expiresInMinutes: 10}` |
| POST | `/api/v1/auth/verify-code` | `{email, code}` | tokens; creates the account on first use |
| POST | `/api/v1/auth/refresh` | `{refreshToken}` | a new pair of tokens |
| POST | `/api/v1/auth/sign-out` | — (Bearer) | `{signedOut: true}`, always |
| GET | `/api/v1/me` | — (Bearer) | the user |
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
| 401 | `invalid_access_token` | missing, expired or revoked access token | refresh once, then sign in |
| 401 | `invalid_refresh_token` | spent, revoked or expired refresh token | clear tokens, sign in |
| 403 | `account_suspended` | an admin suspended the user (after the right password only) | show the message |
| 422 | `validation_error` | `error.fields` names the field (`email`, `password`, `name`, `code`) | show under the field |
| 429 | `too_many_requests` | 5 wrong passwords or 3 code emails per email in 15 minutes | wait |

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
- The job `users.cleanup_tokens` (hourly, minute 37) deletes expired pairs
  and day-old codes. Spent refresh tokens are kept until they expire so reuse
  is still recognised.

## Code

- Domain: `crates/domain/src/users/account/` (`AccountService`, model,
  repositories, emails, cleanup job).
- PostgreSQL: `postgres/accounts.rs`,
  `migrations/20260101000011_app_user_sign_in.sql`.
- Web: `crates/web/src/app/api/v1/auth.rs`, `app/api/v1/me.rs`; helpers in
  `http/api.rs` (`json_body`, `bearer_token`).
- Tests: `users::account` unit tests, `app_accounts_tokens_and_codes_are_stored`
  (PostgreSQL), `crates/web/tests/app_auth_test.rs`.

## Next

- Google and Apple sign-in: the app sends the provider's ID token; the server
  checks its signature against the provider's public keys, the audience
  (client ids per environment) and expiry, then links by verified email.
- The KMP app's `feature/auth` on these endpoints, with tokens in
  `core/security`'s secure storage.
