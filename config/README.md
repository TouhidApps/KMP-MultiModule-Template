# Environments (UAT and PROD)

Every build targets one environment. Pick it before building:

```bash
python3 scripts/use_env.py uat     # development and QA
python3 scripts/use_env.py prod    # store releases only
./kotlin build
```

The script reads `config/<env>/` and `config/version.properties`, then writes
these git-ignored files:

| Generated file | Used by |
|---|---|
| `core/common/src/bd/kmp/common/env/GeneratedEnvironment.kt` | `AppEnvironment` (base URL, debug flag, version) |
| `core/firebase/src/GeneratedFirebaseConfig.kt` | Firebase init on Android (`null` when no `google-services.json`) |
| `app/androidApp/res/values/env_strings.xml` | Launcher name, "KMP.BD (UAT)" in UAT |
| `app/iosApp/src/GoogleService-Info.plist` | Copied when present |

It also writes the display name and version into `app/iosApp/src/Info.plist`
and the version into `app/androidApp/module.yaml`. Commit `Info.plist` only
after running `use_env.py prod`.

**Build fails with "Unresolved reference: GeneratedEnvironment"?** Run the
script. A fresh clone always needs it once.

## Local backend (the Rust backend on your computer)

To run the UAT app against `backend/rust-topcoat` on your own machine:

```bash
cp config/uat/local.properties.example config/uat/local.properties   # git-ignored
python3 scripts/use_env.py uat
adb reverse tcp:3000 tcp:3000     # Android emulator only
./kotlin build -m androidApp
```

- `local.properties` replaces `BASE_URL` and `WEB_URL` only. Plain `http://`
  is accepted there for `localhost`, `127.0.0.1` and `10.0.2.2`, and nowhere
  else; PROD refuses the file.
- The script writes `app/androidApp/res/xml/network_security_config.xml`
  (git-ignored): plain http is blocked, except to that local backend while
  the file is in use.
- Keep `localhost` on the emulator and use `adb reverse`, so the picture
  links the backend builds (`http://localhost:3000/files/...`) work too. Run
  it again after the emulator restarts.
- Every endpoint the app calls is served by the Rust backend, the Flowers
  demo included (`GET /api/demo/jsondemoapi.php`, the same sample as the demo
  host, in `backend/rust-topcoat/crates/web/src/demo.rs`; its pictures stay
  on the demo host).
- Delete `local.properties` and run the script again to go back to `env.properties`.

## Files per environment

| File | Committed | Where to get it |
|---|---|---|
| `env.properties` | yes | Edit `BASE_URL`, `WEB_URL`, ids. `BASE_URL` must be https and end with `/` |
| `local.properties` | **no** | Optional, UAT only: a local backend (above) |
| `google-services.json` | **no** | Firebase console > Project settings > Your apps > Android app (one Firebase project per env) |
| `GoogleService-Info.plist` | **no** | Same, iOS app |
| `supabase.properties` | **no** | `SUPABASE_URL` and `SUPABASE_PUBLISHABLE_KEY` (never the secret key) |

UAT and PROD must use different Firebase and Supabase projects. The script
refuses a shared project, a wrong bundle id or a Supabase secret key.

## Release check

CI and release scripts refuse to upload unless the environment is PROD:

```bash
grep -q "EnvName.PROD" core/common/src/bd/kmp/common/env/GeneratedEnvironment.kt \
  || { echo "Refusing to release: environment is not PROD"; exit 1; }
```
