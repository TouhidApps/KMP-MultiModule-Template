# App sign-in screens

Status: **done** (roadmap step 7.2). App: `feature/auth`. API:
[app user sign-in](app-auth.md). Tokens: [app sign-in tokens](app-tokens.md).

## What it does

- **More → Account** opens sign-in. When signed in, the same screen shows
  "Signed in as …", **Edit profile** (opens the [profile](app-profile.md),
  `feature/user`) and **Sign out**.
- **Sign in** with email and password.
- **Create account** (hidden while admins have turned off the `users.sign_up`
  [feature switch](feature-switches.md)) with an optional name, email, password and a required
  checkbox: "I have read and agree to the Terms of Service and the Privacy
  Policy", with links to both pages.
- **Sign in with a code**: the app emails a 6-digit code (10 minutes). A first
  code sign-in creates the account. This is also **Forgot password**: the
  backend has no reset link, so the user signs in with a code and changes the
  password in their [profile](app-profile.md).
- **Continue with Google / Apple** buttons, shown only when the app has a
  provider (see below).
- **Session ended**: when the server refuses the refresh token, a dialog says
  "Your session ended" and offers **Sign in**.

After any sign-in the app goes to Home.

![Sign in](../screenshots/auth/sign-in-light.png)
![Sign up](../screenshots/auth/sign-up-light.png)
![Email code, dark](../screenshots/auth/email-code-dark.png)
![Sign-ups closed](../screenshots/auth/sign-in-sign-ups-closed-light.png)

More screenshots (dark, Bangla) are in `docs/screenshots/auth/`. Render them
again with `SCREENSHOTS=1 ./kotlin test -p jvm -m auth`.

## Rules

- **Checked on the phone first**, with the server's limits: email shape,
  password 8 to 128 characters, code of 6 digits, the terms checkbox. The code
  field keeps digits only.
- **Errors** come from `error.code` and are shown in the app's language, never
  the server's text:

  | `error.code` | The app shows |
  |---|---|
  | `invalid_credentials` | "The email or password is not right." |
  | `invalid_code` | "That code is wrong or has expired. Ask for a new one." |
  | `invalid_id_token` | "Signing in with that account did not work." |
  | `provider_disabled` | a message, and the button is hidden |
  | `account_suspended` | "This account is suspended. Please contact us." |
  | `sign_up_closed` | "New sign-ups are closed right now." |
  | `too_many_requests` | "Too many tries. Please wait a few minutes." |
  | `validation_error` | the text for the field it names, under that field |
  | anything else | the usual offline / server / unknown texts |

- **Consent at sign-up:** after the account is created, the app reads the ids
  of the Terms and Privacy versions in effect (`GET api/v1/legal/{type}`; one
  that was never published is skipped) and sends them to
  `POST api/v1/legal/acceptances` with `source: signup`, the app's language,
  platform and build. If that fails, sign-up still succeeds: the account
  exists, and the legal status will ask again.
- **Legal links** open `{WEB_URL}terms?view=app` (English, the site's
  default) or `{WEB_URL}bn/terms?view=app` in the browser.
- **Tokens:** every sign-in saves the new pair in `SecureStorage` and calls
  `HttpClient.forgetCachedTokens()`. **Sign out** calls
  `POST api/v1/auth/sign-out` when it can and always clears the tokens on the
  device, even offline.
- Opening the account screen calls `GET api/v1/me`; a `401` after the refresh
  attempt counts as signed out.

## Google and Apple

The server checks the providers' ID tokens; the app needs each provider's SDK
to get one, which needs client ids per environment. The template has none, so
`SocialSignIn` defaults to `NoSocialSignIn` and both buttons stay hidden.

To turn one on, bind a `SocialSignIn` in the app module for that platform
(`AndroidKoinModules.kt`, `IosKoinModules.kt`):

- **Android:** Credential Manager with "Sign in with Google"
  (`GetSignInWithGoogleOption` with the web client id); return the
  `idToken` and the nonce you passed.
- **iOS:** `ASAuthorizationAppleIDProvider` from Swift (Kotlin can't link it
  under Amper), passed into Koin like the Crashlytics bridge; send the
  `fullName` as `name` on the first sign-in.
- Set the matching `GOOGLE_CLIENT_IDS` / `APPLE_CLIENT_IDS` on the backend.

`isAvailable()` decides whether a button shows; `credential()` returns null
when the user closes the sheet (no error is shown).

## Not done yet

- The blocking "we've updated our terms" screen (`GET api/v1/legal/status`,
  `source: reaccept`): part of the legal work in the `kmp-legal-consent` skill.
- Hiding **Create account** when the `users.sign_up` switch is off: needs remote
  config (step 7.4). Until then the server answers `sign_up_closed` and the app
  shows the message.

## Where things are

| What | Where |
|---|---|
| Models, `AuthError`, `SocialSignIn`, validator | `feature/auth/src/bd/kmp/auth/domain/` |
| Use cases | `domain/usecase/` |
| API, DTOs, error mapping, repository | `data/` |
| Screens and ViewModels | `presentation/signin`, `signup`, `code`; shared fields in `components/` |
| Session-ended dialog | `presentation/session/SessionEndedHost.kt` (in `MainNavigation`'s `overlay`, set in `App.kt`) |
| Routes | `core/ui/.../nav/Route.kt`: `SignIn`, `SignUp`, `EmailCode(email)` |
| Tap outside to hide the keyboard | `core/ui/.../customUI/KeyboardUi.kt` |

## Tests

- `AuthUseCasesTest`: field checks before any call, consent after sign-up
  (and not after a failed one), a failed consent keeps the account, codes,
  providers and cancel.
- `AuthRepositoryImplTest` (mock server through the real client): paths with
  `/uat/`, bodies, tokens saved, each `error.code`, offline, legal ids and the
  acceptance body, the current user, sign-out offline.
- `AuthViewModelsTest`: signed-in state and providers, sign-in, error cleared
  when typing, a disabled provider hidden, sign-out, the terms checkbox, the
  code steps and the digits-only code field.
- `LegalLinksTest`; `AuthScreenshotsTest` (JVM, writes PNGs only with
  `SCREENSHOTS=1`).
