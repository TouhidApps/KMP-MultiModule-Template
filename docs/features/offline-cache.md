# Offline cache and the offline banner

Status: **done** (roadmap step 7.9). App only; it uses the `ETag` / `304`
the backend already sends for [notices](notices.md), [banners](banners.md)
and [FAQs](faqs.md).

## What it does

- **Saved answers (stale-while-revalidate).** Notices (the list, the home
  card and a notice's page), banners and questions and answers show what was
  saved last time at once, then ask the server again with the saved `ETag`:
  - `304`: the saved answer stays and counts as checked now;
  - `200`: the new answer replaces it, on screen and on the device;
  - a failure: the saved answer stays on screen; the screen's error shows
    only when there is nothing saved.
- **Offline banner.** A strip under the top bar says "You're offline.
  Showing what was saved." while there is no connection. It appears when:
  - the system says there is no network (Android `ConnectivityManager`,
    iOS `nw_path_monitor`, the browser's `online` / `offline` events), or
  - a request couldn't reach the server (no route, no DNS). Any answer from
    the server, even an error, clears it, and so does the network coming back.
    A timeout says nothing either way. The desktop app has no network events,
    so there only failed requests count.

![Offline, with saved answers](../screenshots/offline/saved-faqs-light.png)

More (dark, Bangla) in `docs/screenshots/offline/`. Render them again with
`SCREENSHOTS=1 ./kotlin test -p jvm -m help`.

## Rules

- **Public content only.** Answers are saved in plain preferences
  (`KeyValueStore`), which must never hold personal data. So the
  notification inbox and the profile are not saved; they stay online only.
- Each answer is filed under what changes it: `faqs:<language>`,
  `notices:<platform>:<language>`, `banners:<platform>:<placement>:<language>`.
  Switching the language shows that language's saved answer, or loads.
- Saved notices that ended (or haven't started) by the time they are shown
  are left out, and a notice that ended can't be opened from the saved list.
- Saved banners older than a day aren't shown: banners carry no end date in
  the app, and an offer may have ended.
- Answers over 256 KB are used but not saved. A saved answer that no longer
  decodes (an older app version wrote it) is ignored, and its `ETag` isn't
  sent, so the server answers in full.

## Adding a cached read

1. The API returns `HttpFetch` with `client.fetch(path, etag) { parameter(...) }`
   and offers a `cacheKey()` built from every parameter that changes the answer.
2. The repository keeps a `CachedRead(cache, key = api::cacheKey, decode = ...)`
   and offers `saved()` and the refresh (`read.refresh(api::call)`).
3. The use case returns `savedThenFresh(repository::saved, repository::call)`,
   a `Flow`; the ViewModel collects it and keeps the data on an error.

## Where things are

| Piece | Path |
|---|---|
| `CachedRead`, `savedThenFresh`, `HttpFetch`, `ResponseCache` | `core/network/src/bd/kmp/network/cache/` |
| `NetworkStatus` and the request plugin | `core/network/src/bd/kmp/network/NetworkStatus.kt` |
| `ConnectivitySource` per platform | `core/common/src*/bd/kmp/common/network/` |
| Saved answers in preferences | `app/shared/src/PreferencesResponseCache.kt` |
| `OfflineBanner` (in the `banner` slot of `MainNavigation`) | `core/ui/src/bd/kmp/ui/customUI/OfflineBanner.kt` |

## Tests

`CachedReadTest` (saving with the tag, `304`, failures, too old, per key,
large answers, unreadable saved answers, saved-then-fresh), `NetworkStatusTest`
(system network, unreachable server, recovery), `PreferencesResponseCacheTest`,
the notice and help repository and ViewModel tests (saved first, offline keeps
them, ended notices left out, banner expiry).

The system network watchers were built for Android, iOS and the web but not
tried on a device here. Screens don't refresh by themselves when the network
comes back; reopen the screen to refresh it.
