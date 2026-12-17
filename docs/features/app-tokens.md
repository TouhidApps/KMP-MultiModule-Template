# App sign-in tokens

Status: **done** (roadmap step 7.1). App: `core/network`, `core/security`,
wired in `app/shared`. The API is in [app user sign-in](app-auth.md).

## What it does

Every request to the backend carries the user's access token. When it has
expired, the app gets a new pair with the refresh token and sends the
request once more, without the user noticing. When the refresh token is no
good any more, the tokens are cleared and the app is told to show sign-in.

```
request ──▶ 401 ──▶ refresh (one at a time) ──▶ save the new pair ──▶ same request again ──▶ 200
                          │
                          ├─ 401/400/403: clear tokens, SessionSignal.signedOut ──▶ sign-in
                          └─ no answer / 5xx: keep tokens, the request fails with its 401
```

## Rules

- **Refresh once, retry once.** Ktor's `Auth` plugin refreshes on a `401`
  and sends the request again with the new token. A second `401` is returned
  as it is, so it never loops.
- **Rotation.** A refresh token works once, so the new pair is saved before
  it is used. If the server leaves out a new refresh token, the old one is kept.
- **One refresh at a time.** Requests that fail together wait for one
  refresh and share its pair (`RefreshingTokenProvider`, a `Mutex`). A request
  sent with tokens that were already replaced gets the new ones without a
  second refresh. Two refreshes with the same token would look like theft to the
  server and end the session.
- **The refresh call sends no token.** It uses its own client created with
  `NoTokenProvider` (`RefreshClient` in `KoinModules.kt`), so a refresh can
  never start another refresh.
- **Rejected** (`401`, `400` or `403`, for example `invalid_refresh_token`):
  the tokens are cleared and `SessionSignal.signedOut` fires. One app-level
  observer (`SessionEndedHost`, [sign-in screens](app-sign-in.md)) offers
  sign-in; features don't watch it.
- **No connection or a server error:** the tokens stay; the next request
  tries again.
- **Tokens go only to the API's host** (`sendWithoutRequest`), never into
  logs (`Authorization` is hidden in debug logs and `AuthTokens.toString()`
  prints `***`).
- After sign-in or sign-out, call `HttpClient.forgetCachedTokens()`: Ktor
  keeps the tokens in memory and would otherwise send the old ones.

## Where the tokens are kept

`SecureStorage` (`core/security`), through `SecureTokenStore` in `app/shared`
(the two core modules never depend on each other):

| Platform | Class | Where |
|---|---|---|
| Android | `AndroidSecureStorage` | AES-256-GCM under a key in the Android Keystore; the file `secure_store.xml` is left out of backups (`res/xml/backup_rules.xml`, `data_extraction_rules.xml`) |
| iOS | `KeychainSecureStorage` | Keychain, service = the bundle id, `AfterFirstUnlockThisDeviceOnly` (a background refresh works; never synced to another device) |
| Desktop | `FileSecureStorage` | `~/.kmp-multimodule-template/<env>/secure-store.properties`, user-only (`rw-------`). No OS keychain without extra libraries: anyone signed in as the user can read it |
| Web | `InMemorySecureStorage` | memory only: a reload signs out. Browsers have no safe store for tokens |

If the Android Keystore key is lost (a new phone, a cleared lock screen), the
stored value can't be read: it is removed and the user signs in again.

## Where things are

| What | Where |
|---|---|
| `TokenProvider`, `TokenStore`, `AuthTokens` | `core/network/src/bd/kmp/network/TokenProvider.kt` |
| Refresh with rotation and a lock | `core/network/.../RefreshingTokenProvider.kt` |
| `POST api/v1/auth/refresh` | `core/network/.../TokenRefresher.kt` (`ApiTokenRefresher`) |
| Sign-out signal | `core/network/.../SessionSignal.kt` |
| 401 → refresh → retry, `forgetCachedTokens()` | `core/network/.../CreateHttpClient.kt` |
| `SecureStorage` and its platforms | `core/security/src*/bd/kmp/security/` |
| Wiring | `app/shared/src/KoinModules.kt`, `SecureTokenStore.kt`; each app's `*KoinModules.kt` binds `SecureStorage` |

## Tests

- `core/network/test`: `RefreshingTokenProviderTest` (rotation, five
  requests failing together refresh once, a late caller, rejected, no
  connection, no refresh token), `ApiTokenRefresherTest` (path with the
  `/uat/` prefix, body, no `Authorization`, rejected vs failed),
  `CreateHttpClientTest` (refresh and send again, a second `401` is not
  retried, `forgetCachedTokens()`).
- `core/security`: `InMemorySecureStorageTest`, `FileSecureStorageTest`
  (desktop: survives a restart, owner-only file, clear).
- `app/shared/test/SecureTokenStoreTest.kt`.
- The Android Keystore and iOS Keychain code compiles for both platforms
  but needs a device or simulator to run; check them by signing in on one
  (step 7.2) and restarting the app.
