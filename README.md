This is a Kotlin Multiplatform project targeting Android, Desktop (JVM), iOS, Web, Server, built with the [Kotlin Toolchain](https://kotlin-toolchain.org/dev/).

## KMP MultiModule Template with AI Skills which helps to write human readable code
### Start your project with KMP, CMP, (Android, iOS, Web, Desktop), Kotlin SpringBoot Server, Amper

### Getting started

```bash
python3 scripts/use_env.py uat   # pick the environment (required once after cloning)
./kotlin test -p jvm             # run the unit tests
./kotlin run -m androidApp       # or desktopApp, iosApp, webApp
```

Starting your own app from it? Rename the package, app id and name first:
`python3 scripts/rename_project.py --package com.example.shop --name "Shop Now" --dry-run`
([guide](docs/guides/rename-project.md)).

Every build targets **UAT** or **PROD**. `scripts/use_env.py` reads `config/<env>/` and
generates the git-ignored `GeneratedEnvironment.kt` (base URL, debug flag, version), the
Firebase config and the launcher name ("KMP.BD (UAT)"). A build that fails with
"Unresolved reference: GeneratedEnvironment" just needs the script. See
[config/README.md](./config/README.md) for the per-environment files and the release check.


- [/app/androidApp](./app/androidApp) contains the Android application.
- [/app/desktopApp](./app/desktopApp) contains the desktop (JVM) application.
- [/app/iosApp](./app/iosApp) contains the iOS application.
- [/app/shared](./app/shared) holds the code shared across your applications — Compose UI, business logic, and platform-specific implementations. [src](./app/shared/src) is for common code; the sibling `src@<platform>` folders (for example `src@android`) hold code compiled only for the platform named in the folder.
- [/app/webApp](./app/webApp) contains the web application, compiled to WebAssembly with Kotlin/Wasm.
- [/core](./core) is a namespace (not a module) holding the shared building blocks. Modules depend downward only; nothing in `core` may depend on `app`.
  - [/core/common](./core/common) — base of the graph: `AppEnvironment` (UAT/PROD), `UiError`, `AppLogger`, `AppPlatform`, `BaseViewModel`, localization (`Strings`/`StringsEn`/`StringsBn`), the `Analytics` interface + a `NoOpAnalytics` fallback, `AnalyticsTracker`, `LogRedactor` and `ReportingLogger` (errors go to the server's app errors, [docs](docs/features/app-telemetry.md)). Depends on nothing else in `core`.
  - [/core/network](./core/network) — the one shared Ktor client: `createHttpClient(NetworkConfig, TokenProvider, ...)` with the base URL from the environment, bearer auth, retries only for GET/HEAD on 5xx or IO errors, logging only in debug, and `HttpStatusException` for every non-2xx. `safeApiCall` turns failures into typed `NetworkError`s (and rethrows cancellation); `toUiError()` maps them to `UiError` for screens. Also `ApiEnvelope`, `MaintenanceSignal`, the saved-answer cache for public reads (`cache/CachedRead`, `ETag`/304) and `NetworkStatus` for the offline banner ([docs](docs/features/offline-cache.md)), and `telemetry/` for queued error reports and analytics events. Per-platform engines: okhttp on android/jvm, darwin on iOS, js on wasmJs.
  - [/core/database](./core/database) — local persistence via **Room KMP + KSP** (see below). `AppDatabase`/`DbFactory` plus a `NoteEntity`/`NoteDao` placeholder pair to copy from. **Not built for wasmJs** — neither Room nor the bundled SQLite driver target Kotlin/Wasm.
  - [/core/security](./core/security) — `SecureStorage` for sign-in tokens and other secrets: Android Keystore, iOS Keychain, a user-only file on desktop, memory on web ([docs](./docs/features/app-tokens.md)).
  - [/core/preferences](./core/preferences) — observable key/value user settings (`AppPreferences`) and a plain `KeyValueStore` for feature caches, backed by `multiplatform-settings`.
  - [/core/firebase](./core/firebase) — Firebase Analytics (free products only; auth and data go through Supabase, see the `kmp-supabase` skill) via the [GitLive KMP SDK](https://github.com/GitLiveApp/firebase-kotlin-sdk) (`FirebaseAnalytics`, `FirebaseConfig`, initialized from the per-environment `GeneratedFirebaseConfig`). **Android only** — GitLive's iOS binding needs the native Firebase iOS frameworks linked through CocoaPods/SPM, which Amper has no integration for; wiring that up is on you if a real iOS app needs Firebase. Not on jvm/wasmJs either (no desktop/web Firebase SDK story worth the setup here). Every other platform binds `NoOpAnalytics` (from `core/common`) instead — see `app/*/src/*KoinModules.kt`.
  - [/core/ui](./core/ui) — the design system: **Navigation3** router (`MainNavigation`, `Route`, adaptive two-pane scenes), theme (colors, fonts, scaffold, nav drawer), localization manager, `LocalAppEnvironment`, `Strings.message(UiError)`, reusable components (`ConfirmDialog` / `InfoDialog` / `ChoiceDialog` ([docs](docs/features/app-dialogs.md)), `MyAsyncImage`, `ErrorWithRetry`, `AppVersionText`, `ProgressUi`). Every `Route` must be registered in `navSerializersModule`; a test enforces it. The only `core` module that may see Compose.
- [/feature](./feature) is a namespace (not a module) holding one module per user-facing feature, each with its own MVI stack (`Contract`/`State`/`Events`/`Actions`/`ViewModel`). ViewModels are registered with Koin's `viewModel { }` and obtained with `koinViewModel()`, so each screen keeps one instance that is cleared when it leaves the back stack. A feature may depend on `core`; it may **not** depend on `app` or on another feature.
  - [/feature/home](./feature/home) — the landing screen.
  - [/feature/flowers](./feature/flowers) — **the reference feature**: full data/domain/presentation stack, a remote list + details screen backed by `core/network`, with mapper, repository, use case and ViewModel tests. Copy it for a new backend-driven feature.
  - [/feature/help](./feature/help) — questions and answers (`api/v1/faqs`) and the feedback form with a screenshot (`api/v1/feedback`) ([docs](docs/features/app-help.md)).
  - [/feature/notice](./feature/notice) — notices (`api/v1/notices`: a card on Home, a list, a notice's page with Markdown) and promo banners (`api/v1/banners`) in the Home and More slots ([docs](docs/features/app-notices.md)).
  - [/feature/notification](./feature/notification) — the push inbox (`api/v1/push/inbox`), the top bar's bell with the unread count, push-tap actions and push events ([docs](docs/features/app-notifications.md)).
  - [/feature/more](./feature/more) — a menu hub screen (Language/About/Notifications) that only issues navigation intents.
  - [/feature/language](./feature/language) — in-app language picker; the choice is persisted in `core/preferences`.
  - [/feature/auth](./feature/auth) — sign in, sign up with the Terms/Privacy checkbox, sign in with an emailed code (also "forgot password"), Google/Apple behind `SocialSignIn`, sign out ([docs](./docs/features/app-sign-in.md)).
  - [/feature/user](./feature/user) — the signed-in profile: photo, name, change password or set a first one, change email with a code sent to the new address, delete account ([docs](./docs/features/app-profile.md)).
  - [/feature/about](./feature/about) — static product information plus license/disclosure/tools/contact sub-pages.
  - [/feature/settings](./feature/settings) — user settings (dark mode over `core/preferences`; Language/About rows just navigate).
  - `home`, `flowers`, `notification`, `notice`, `help`, `more`, `language`, `about`, `settings` each expose a `fooEntry()` function wired into `app/shared`'s `AppEntryProvider` (reachable via `Route`/`MainNavigation`), and a `fooModule` Koin module listed in `app/shared`'s `appModules`.
  - [/feature/appStatus](./feature/appStatus), [/feature/alertWelcome](./feature/alertWelcome) — not navigable screens; they're overlays composed around `MainNavigation()` in `app/shared`'s `App.kt`. `AppStatusHost` reads the status part of `GET api/v1/app/config` (remote config, `core/network`) and shows the maintenance screen or a soft/force update dialog (admin controlled, see the `kmp-update-maintenance-alerts` skill); `WelcomeAlert` shows once per install (state in `core/preferences`).
- [/server](./server) contains the Spring Boot server application (Amper's native `settings.springBoot` — no Gradle plugin needed; starters are declared as full Maven coordinates, e.g. `org.springframework.boot:spring-boot-starter-web`, version-managed by the Spring BOM). JSON goes through kotlinx.serialization, not Jackson — `SerializationConfig` registers `KotlinSerializationJsonHttpMessageConverter` ahead of Spring's default. That converter needs `kotlin-reflect` on the classpath or it 500s at first request; easy to lose track of since nothing fails until you actually hit an endpoint.

### Room + KSP (core/database)

Amper supports [KSP](https://kotlin-toolchain.org/dev/user-guide/advanced/ksp/) natively via `settings.kotlin.ksp` (see `core/database/module.yaml`) — no Gradle plugin needed. Two things that are easy to get wrong if you extend this:

- **Don't write the `actual` for `DbFactory` yourself.** Room's KSP processor generates it from the `@ConstructedBy(DbFactory::class)` on `AppDatabase`; only the platform *builder* functions (`androidDatabaseBuilder`, `iosDatabaseBuilder`, `jvmDatabaseBuilder`) are hand-written, one per platform, each supplying the file path/`Context` Room needs.
- **Don't call `.setQueryCoroutineContext(Dispatchers.IO)` explicitly.** `Dispatchers.IO` has a real kotlinx.coroutines visibility quirk on Kotlin/Native (it can resolve as `internal`); Room already defaults to `Dispatchers.IO` when you don't set it, so `buildDatabase()` in `AppDatabase.kt` just omits the call.

To add your own table: add an `@Entity`/`@Dao` pair (copy `NoteEntity.kt`), list the entity in `AppDatabase`'s `entities = [...]`, bump `version`, and supply a migration.

### Module graph

```
   app/androidApp   app/desktopApp   app/iosApp   app/webApp
          \                |              |            /
           \_______________|______________|___________/
                                 |
                            app/shared                                server
                                 |                                       |
                                 |                                       |
     home · flowers · notification · more · language · about ·          |
     settings          (appStatus, alertWelcome: overlays around        |
                        MainNavigation, not routes)                     |
                                 |                                       |
              ___________________|___________________                   |
             |             |                |          |                 |
         core/ui     core/network    core/preferences core/common       |
             |             |                |          |                 |
             |_____________|________________|__________|                 |
                                 |                                       |
                            core/common                                 |
                                                                          |
   core/database (android/ios/jvm) and core/firebase (android only)     |
   are NOT reachable from app/shared (it targets wasmJs) — wired into   |
   androidApp/iosApp/desktopApp directly, see their *KoinModules.kt <----
```

Rules that keep this from rotting:

1. **Dependencies point one way only** — `app` → `feature` → `core`, and inside `core` everything points at `core/common`. A `core` module never imports from `feature` or `app`; a `feature` never imports from `app`.
2. **Siblings do not talk to each other.** `core/network` must not depend on `core/database`, and `feature/settings` must not depend on `feature/language`. If two `core` modules need to share a type, it goes in `core/common` (or a new `core/model`). If one feature needs to reach another, it raises a callback — `SettingsScreen(onOpenLanguage = ...)` — and `app/shared` wires the two together.
3. **Features own their screens, the app owns navigation.** A feature exposes composables and a `ViewModel`/`Contract`, never a platform API. Most features additionally expose a `fooEntry()` wired into `core/ui`'s `Route`/`MainNavigation` from `app/shared`'s `AppEntryProvider`.
4. **Only `core/ui` and `feature/*` enable Compose.** Keeping Compose out of `network`/`database`/`preferences` is what makes them testable and reusable on the server.
5. **Expose interfaces, hide SDKs.** `core/firebase` exports `Analytics`, not `FirebaseAnalytics` directly; `core/database` exports `AppDatabase`'s DAOs, not Room internals, to feature code. This is what lets a platform that can't support the SDK swap in a no-op — see `NoOpAnalytics` bound in `app/desktopApp`/`app/webApp`/`app/iosApp`'s `*KoinModules.kt`.
6. **Platform lists are a real constraint.** A module can only be consumed by a module whose platform list is a subset of its own. `app/shared` targets wasmJs, so it cannot depend on `core/database` or `core/firebase` — those get wired into `androidApp`/`iosApp`/`desktopApp` directly (see each app's `*KoinModules.kt`), gated behind the shared `Analytics` interface where a platform has no real implementation.

### Adding a feature module

1. `mkdir -p feature/<name>/src` and write `feature/<name>/module.yaml` (copy `feature/notification/module.yaml` for a `core/network`-backed feature with a Navigation3 entry, or `feature/about/module.yaml` for the smallest MVI shape). Give it a **unique** `compose.resources.packageName`.
2. Keep the platform list identical to `core/ui`'s, or `app/shared` will not be able to depend on it.
3. Add `feature/<name>` to the `modules:` list in [project.yaml](./project.yaml), and `//feature/<name>` to `app/shared`'s dependencies.
4. If it needs a screen reachable from navigation: add a case to `core/ui`'s `Route`, register it in `navSerializersModule` and give it a title in `screenTitle` (`NavSerializationTest` fails otherwise), write a `fooEntry()` function, and call it from `app/shared`'s `AppEntryProvider`. Add its Koin module to `app/shared`'s `appModules`.
5. Write the tests first, in `feature/<name>/test/` (copy the shape of `feature/flowers/test`), and add `test-dependencies` (`kotlinx-coroutines-test`, `ktor-client-mock`, `turbine`).

### Adding another core module

1. `mkdir -p core/<name>/src` and write `core/<name>/module.yaml` (copy `core/preferences/module.yaml` as the starting point).
2. Add `core/<name>` to the `modules:` list in [project.yaml](./project.yaml) — Amper does not auto-discover modules.
3. Declare the dependency from whoever consumes it, using the `//core/<name>` path form.

The `kotlin` (macOS/Linux) and `kotlin.bat` (Windows) scripts in the project root are self-bootstrapping wrappers for the Kotlin Toolchain: they download the pinned toolchain version on first use, so no separate installation is required. Build the whole project with `./kotlin build`.

### Tests and CI

- Every module keeps its tests in `test/` next to `src/`. Run them with `./kotlin test -p jvm`
  (or `-m <module>` for one module). Network code is tested with Ktor's `MockEngine`
  against `https://test.local/uat/`, which also proves request paths keep the `/uat/` prefix.
- [.github/workflows/ci.yml](./.github/workflows/ci.yml) runs on every pull request: it selects
  UAT, runs the tests, and builds JVM, Android and Web on Linux and iOS on macOS.
- [.github/workflows/backend.yml](./.github/workflows/backend.yml) runs when the backend changes:
  format, clippy, every test against the Docker Compose PostgreSQL and S3, and a Docker image
  build that must answer `/health` ([guide](docs/guides/backend-ci.md)).
- [.github/workflows/backend-release.yml](./.github/workflows/backend-release.yml) publishes the
  backend's Docker image for a `server-v<version>` tag after the same checks
  ([deploy guide](docs/guides/deploy.md)).

### Running

Use the run configurations provided by the run widget in your IDE's toolbar. You can also run each module from the command line:

- Android app: `./kotlin run -m androidApp`
- Desktop app: `./kotlin run -m desktopApp`
- iOS app: `./kotlin run -m iosApp`
- Web app: `./kotlin run -m webApp`
- Server: `./kotlin run -m server`

### AI assistance (Claude Code)

This template ships with [Claude Code](https://claude.com/claude-code) project skills in [`.claude/skills/`](./.claude/skills/) and project rules in [CLAUDE.md](./CLAUDE.md). The skills teach the AI this project's layout and conventions, so the code it writes fits the template.

#### How to use

1. Install [Claude Code](https://claude.com/claude-code) and run `claude` from the project root. The skills and CLAUDE.md load automatically.
2. Describe the task in plain words. Claude picks the matching skill on its own, for example:
   - `Add a profile feature with a screen that loads the user from the API`
   - `Set up UAT and PROD environments with separate Supabase projects`
   - `Generate the app icon and splash from a new logo`
3. Or call a skill directly with `/<skill-name>`, for example `/kmp-feature-scaffold add a "favorites" feature`.
4. Review the changes and run the tests before you commit.

The rules in CLAUDE.md apply to every task: TDD, MVI, the core/feature module layout and UAT/PROD environments. Claude never uploads to Firebase or the stores without your confirmation. Keep credentials out of the repo; personal Claude settings go in `.claude/settings.local.json`, which git ignores.

#### Skills

| Skill | Use it to |
| --- | --- |
| **Architecture and code** | |
| `kmp-clean-architecture` | Design a feature's layers, add use cases, repositories and mappers, and keep the dependency rule |
| `kmp-feature-scaffold` | Add a new screen or feature module with Koin DI, MVI, Navigation 3, Material 3 and tests |
| `kotlin-readable-code` | Write, refactor or review Kotlin with clean-code naming, structure and idioms |
| `compose-multiplatform-ui` | Build or restyle Material 3 screens, the common theme, resources and translations |
| **Data and backend** | |
| `kmp-networking-ktor` | Add API calls with Ktor, auth/token refresh, error handling, uploads and pagination |
| `kmp-supabase` | Use Supabase for auth, Postgres, storage, realtime and edge functions |
| `web-admin-landing` | Build the admin portal and landing page (Next.js + PHP/MySQL API under `backend/`) |
| **App setup** | |
| `kmp-environments` | Set up UAT and PROD API URLs, Supabase and Firebase, and the app version label |
| `kmp-security` | Apply HIGH (payments, banking) or BASIC security: TLS pinning, root/jailbreak checks, encrypted storage |
| `kmp-analytics-logging` | Add screen views, click events, logs, API telemetry and error reporting |
| **App features** | |
| `kmp-push-notifications` | Add FCM push sent from the admin portal, a push list, tap actions and push analytics |
| `kmp-update-maintenance-alerts` | Add admin-controlled maintenance screens and soft/force update dialogs |
| `kmp-legal-consent` | Link the Privacy Policy and Terms, add sign-up consent and re-acceptance |
| **Graphics** | |
| `app-graphics-generator` | Design the logo and generate all app icons, splash and brand graphics (with a UAT badge) |
| `store-assets-generator` | Make Play Store and App Store screenshots, feature graphic and store icon |
| **Distribution** | |
| `firebase-app-distribution` | Send Android and iOS test builds to testers through Firebase App Distribution |
| `play-console-release` | Release PROD Android bundles to Google Play tracks with staged rollout |
| `app-store-connect-release` | Upload PROD iOS builds to TestFlight and submit them for App Review |

---

Learn more about [Kotlin Multiplatform](https://www.jetbrains.com/help/kotlin-multiplatform-dev/get-started.html), [Kotlin Toolchain](https://kotlin-toolchain.org/dev/), [Compose Multiplatform](https://kotlinlang.org/compose-multiplatform/), [Kotlin/Wasm](https://kotl.in/wasm/), [Ktor](https://ktor.io/), [Room KMP](https://developer.android.com/kotlin/multiplatform/room), [Firebase Kotlin SDK](https://github.com/GitLiveApp/firebase-kotlin-sdk).
