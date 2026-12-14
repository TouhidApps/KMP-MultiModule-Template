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
| `core/common/src/com/touhidapps/common/env/GeneratedEnvironment.kt` | `AppEnvironment` (base URL, debug flag, version) |
| `core/firebase/src/GeneratedFirebaseConfig.kt` | Firebase init on Android (`null` when no `google-services.json`) |
| `app/androidApp/res/values/env_strings.xml` | Launcher name, "KMP Template (UAT)" in UAT |
| `app/iosApp/src/GoogleService-Info.plist` | Copied when present |

It also writes the display name and version into `app/iosApp/src/Info.plist`
and the version into `app/androidApp/module.yaml`. Commit `Info.plist` only
after running `use_env.py prod`.

**Build fails with "Unresolved reference: GeneratedEnvironment"?** Run the
script. A fresh clone always needs it once.

## Files per environment

| File | Committed | Where to get it |
|---|---|---|
| `env.properties` | yes | Edit `BASE_URL`, `WEB_URL`, ids. `BASE_URL` must be https and end with `/` |
| `google-services.json` | **no** | Firebase console > Project settings > Your apps > Android app (one Firebase project per env) |
| `GoogleService-Info.plist` | **no** | Same, iOS app |
| `supabase.properties` | **no** | `SUPABASE_URL` and `SUPABASE_PUBLISHABLE_KEY` (never the secret key) |

UAT and PROD must use different Firebase and Supabase projects. The script
refuses a shared project, a wrong bundle id or a Supabase secret key.

## Release check

CI and release scripts refuse to upload unless the environment is PROD:

```bash
grep -q "EnvName.PROD" core/common/src/com/touhidapps/common/env/GeneratedEnvironment.kt \
  || { echo "Refusing to release: environment is not PROD"; exit 1; }
```
