# App notices and promo banners

Status: **done** (roadmap step 7.7). App: `feature/notice`, with
`MarkdownText` and `PromoBanner` in `core/ui`. API: [notices](notices.md) and
[banners](banners.md).

## What it does

- **Home card:** the most important notice the user hasn't closed shows
  at the top of Home. Its colour and icon follow the severity (info,
  warning, important). Tapping it opens the notice. A close button removes
  it for good, except on `critical` notices, which the server marks as not
  closable. Home asks again each time the app comes back to the front.
- **Notices list** (More → Notices, or an `app:notices` link): every live
  notice as a card, most important first.
- **A notice's page:** severity, title, start date, picture, and the text
  in the backend's Markdown (headings, lists, bold, italic, code, quotes,
  links). `https:` and `mailto:` links open in the browser; other links
  stay plain text. A notice that ended meanwhile (an old push or link) says
  "This notice has ended."
- **Promo banners:** `home_top` under the notice card on Home, `more` under
  the title on More. Several banners turn every 5 seconds, with dots. A tap
  counts a click (`POST api/v1/banners/{id}/clicks`, failures ignored) and
  opens the link: `web` in the browser, `screen` in the app. A screen this
  build doesn't know does nothing.
- **Push links** (`deeplink` pushes, [app notifications](app-notifications.md)):
  `notices` opens the list, `notice_details` with `id` opens that notice.

![List](../screenshots/notice/list-light.png)
![A notice](../screenshots/notice/details-light.png)
![Home cards, dark](../screenshots/notice/home-cards-dark.png)

More (dark, empty, ended, Bangla) in `docs/screenshots/notice/`. Render them
again with `SCREENSHOTS=1 ./kotlin test -p jvm -m notice`.

## Rules

- Requests send `platform` (`android`, `ios`, `desktop`, `web`) and the app's
  language as `locale`.
- **Closed notices** are kept on the device (`notices.dismissed`, the last
  100 ids). An edited notice keeps its id, so it stays closed.
- **What a notice may contain:** a notice without id or title is skipped;
  an unknown severity shows as info; a picture must be `https://`.
- **Banner links**, checked again in the app: `web` must be `https://`, up to
  500 characters, no spaces and no `user@`; `screen` must be lower-case
  letters, digits, `_`, `-` and `/`. Anything else leaves the banner without
  a link. A banner without an `https://` picture or with an unknown
  placement is skipped.
- **App screens a banner can open:** `home`, `notices`, `notices/<id>`,
  `notifications`, `profile`, `settings`, `more`, `language`, `about`. Add more
  in `presentation/banner/BannerRoutes.kt`.
- A failed refresh keeps what is shown. Notices and banners are saved on
  the device and show at once, then are checked with their `ETag`; saved
  banners last a day ([offline cache](offline-cache.md)).
- `home_feed` banners have a placement and picture size in the app
  (`BannerPlacement.HomeFeed`) but no slot yet: Home has no item list to put
  them between.

## Where things are

| Piece | Path |
|---|---|
| Models, repositories, use cases | `feature/notice/src/.../domain/` |
| API, DTOs, mappers, link checks, closed notices | `feature/notice/src/.../data/` |
| List, notice page, home card, banner slot | `feature/notice/src/.../presentation/` |
| Markdown parser and renderer | `core/ui/src/bd/kmp/ui/markdown/` |
| `PromoBanner`, `PromoBannerPager` | `core/ui/src/bd/kmp/ui/customUI/PromoBanner.kt` |
| Routes `Notices`, `NoticeDetails` | `core/ui/src/bd/kmp/ui/nav/Route.kt` |
| Home and More slots | `homeEntry(top = …)`, `moreEntry(top = …)`, filled in `app/shared/src/AppEntryProvider.kt` |

## Tests

`NoticeMappersTest` (severities, dates, unsafe pictures and links),
`NoticeRepositoriesTest` (paths, `platform`, `locale`, `placement`, clicks,
closed notices), `NoticeViewModelsTest` (home card, closing, list, a
notice's page from memory or from a push, ended, banner taps),
`BannerRoutesTest`, `MarkdownTest` (`core/ui`), `PushRoutesTest`
(`feature/notification`), `NoticeScreenshotsTest`.

Not tried against the running backend (it isn't running here), and banner
pictures don't load in the headless screenshots, so there is no banner
screenshot.
