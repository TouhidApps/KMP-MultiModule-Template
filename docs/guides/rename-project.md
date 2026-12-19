# Renaming the template for your project

The template ships under the **kmp.bd** brand:

| What | Template value | Where |
|---|---|---|
| Kotlin base package | `bd.kmp` (`bd.kmp.app`, `bd.kmp.core.*`, `bd.kmp.feature.*`, `bd.kmp.<feature>`) | every `.kt` file, source folders `src/bd/kmp/` |
| Android application id and namespace | `bd.kmp.app` | `app/androidApp/module.yaml`, `config/*/env.properties` |
| iOS bundle id | `bd.kmp.app` | `app/iosApp/module.xcodeproj/project.pbxproj`, `config/*/env.properties` |
| Compose resource packages | `bd.kmp.app.resources`, `bd.kmp.ui`, `bd.kmp.feature.<name>.resources` | `settings.compose.resources.packageName` in each `module.yaml` |
| Desktop and server main classes | `bd.kmp.app.MainKt`, `bd.kmp.server.ApplicationKt` | `app/desktopApp/module.yaml`, `server/module.yaml` |
| App name | `KMP.BD` | `APP_NAME` in `config/*/env.properties`, `appName` in `StringsEn.kt` / `StringsBn.kt`, `app/iosApp/src/Info.plist`, `app/webApp/resources/index.html` |
| Admin panel and landing page name | `KMP.BD` | `APP_NAME` in `backend/<stack>/.env*.example` and `docker-compose.yml`; default in `crates/core/src/config.rs` |
| Admin logo | "K." mark | `backend/rust-topcoat/crates/web/assets/images/logo.svg` |
| Link preview picture | "K." mark, 1200 × 630 | `backend/rust-topcoat/crates/web/assets/images/share.png` (or set one on `/admin/landing`) |
| Demo API | `https://touhidapps.com/` | `BASE_URL` / `WEB_URL` in `config/*/env.properties` (serves the flower list demo; point it at your backend) |

## With the script

`scripts/rename_project.py` (roadmap 9.4) does steps 1 and 2 below and the
names in steps 3 and 7. Run it on a clean working tree, before the first
release:

```bash
python3 scripts/rename_project.py --package com.example.shop --name "Shop Now" --dry-run   # see what changes
python3 scripts/rename_project.py --package com.example.shop --name "Shop Now"
git status && git diff --stat
```

What it does:
- **Package:** the Kotlin package `bd.kmp` becomes `--package`, and the
  source folders under `bd/kmp` move to match. Git-ignored generated files in
  those folders move too.
- **App id:** `bd.kmp.app` becomes `--app-id` (default `<package>.app`)
  wherever an id is meant: `applicationId`, the Xcode bundle id,
  `config/*/env.properties`, store links and `APPLE_CLIENT_IDS`. The app
  module's Kotlin package and Android `namespace` follow `--package`.
- **Name:** `KMP.BD` becomes `--name` in the apps, admin panel, emails,
  `.env` examples and the tests that expect it. The name may use letters (any
  script), digits, spaces, `.`, `-` and `_`, so it is safe in every file
  format it goes into.
- **Leftovers:** it checks for template values left over and lists them (exit
  code 1). It never touches build output, this guide or itself, and running
  it again finds nothing to do.
- **Tests:** `scripts/test_rename_project.py` renames a copy of the whole
  template, and CI runs it.

Afterwards it prints the steps it cannot do: steps 4 to 6, 8 and 9 below,
plus `BASE_URL`/`WEB_URL`.

## By hand

The same work without the script, step by step.

Use a reverse domain you own: `example.com` → `com.example`. Below, `com.example`
is the new base package and `com.example.app` the new app id.

1. **Folders.** Move every `…/src*/bd/kmp/` and `…/test/bd/kmp/` folder to
   `…/com/example/`. Use `mv`, not `git mv`, so the git-ignored generated files
   move too:
   ```bash
   for d in $(find app core feature server -type d -path "*/bd/kmp" -not -path "*/build/*"); do
     root=${d%/bd/kmp}; mkdir -p "$root/com" && mv "$d" "$root/com/example"
   done
   ```
   Then delete the empty `bd` folders that remain.
2. **Text.** Replace in all files except `build/` (the order matters):
   1. `bd.kmp.app` → `com.example.app`
   2. `bd.kmp.` → `com.example.`
   3. `bd/kmp/` → `com/example/`

   This covers packages, imports, `module.yaml` files, `scripts/use_env.py`,
   `config/README.md`, the Xcode project and the skills in `.claude/skills/`.
   Check nothing is left: `grep -rn "bd\.kmp\|bd/kmp" --exclude-dir=build .`
3. **App id and name.** In `config/uat/env.properties` and
   `config/prod/env.properties` set `APP_NAME`, `ANDROID_APPLICATION_ID`,
   `IOS_BUNDLE_ID`, `BASE_URL` and `WEB_URL`. Set `appName` in `StringsEn.kt` and
   `StringsBn.kt`, the `<title>` in `app/webApp/resources/index.html`, and
   `CFBundleDisplayName` in `app/iosApp/src/Info.plist`.
4. **Firebase and Supabase.** Register the new app id in both Firebase projects
   (UAT and PROD), download new `google-services.json` and
   `GoogleService-Info.plist` into `config/<env>/`, and change the Supabase auth
   redirect to `<app id>://auth-callback` (`kmp-environments` skill, section 2).
5. **Regenerate.** `python3 scripts/use_env.py uat`.
6. **Clean build.** Compose resource accessors are cached under the old
   package, so the first build after a rename must start clean:
   `./kotlin clean && ./kotlin test` (or build into a new folder with
   `./kotlin test --build-dir=<empty folder>`).
7. **Admin panel.** In `backend/<stack>/`, set `APP_NAME` and `MAIL_FROM` in the
   `.env*.example` files and `docker-compose.yml`, change `DEFAULT_APP_NAME` in
   `crates/core/src/config.rs`, replace `crates/web/assets/images/logo.svg`, `share.png` (1200 × 630) and
   the square icons `icon-180.png`, `icon-192.png`, `icon-512.png`, and
   update the name the tests expect (`grep -rn "KMP.BD" crates`).
   Run `cargo test --workspace`.
8. **Icons and store listing.** Make your own logo and app icons with the
   `app-graphics-generator` skill.
9. **Before publishing:** run `python3 scripts/use_env.py prod` so `Info.plist`
   is committed with the PROD name.

An app already in the stores can never change its application id: renaming it
publishes a new app. Rename before the first release.
