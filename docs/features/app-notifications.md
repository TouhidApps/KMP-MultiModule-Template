# App notifications (inbox, badge, push taps)

Status: **done** (roadmap step 7.6). App: `feature/notification`, Android
parts in `core/firebase` and `app/androidApp`. API: [push](push.md) (inbox,
events) and [devices](devices.md).

## What it does

- **Bell with a badge** at the end of the top bar on every screen. It shows
  the unread count (99+ above 99), opens the notification list, and asks the
  server for the count again each time the app comes to the front.
- **Notification list** (More → Notifications, or the bell): the latest 30
  pushes for this phone and its signed-in user, newest first, in the app's
  language. Unread ones are bold with a dot; **Mark all read** clears them.
  Tapping one marks it read, reports `list_opened` and opens what it points at.
- **Tapping a push in the tray** (Android) opens the app and the same thing,
  and reports `opened`; the server then marks it read.
- **Android shows pushes itself** (they are data-only) and reports
  `received`. On Android 13+ the app asks once for the notification
  permission at start, only in builds with a Firebase project. The answer
  updates the push token sent at [check-in](devices.md).

![List](../screenshots/notification/list-light.png)
![List, dark](../screenshots/notification/list-dark.png)
![Bell](../screenshots/notification/bell-light.png)

More (empty, offline, Bangla) in `docs/screenshots/notification/`. Render them
again with `SCREENSHOTS=1 ./kotlin test -p jvm -m notification`.

## What a tap opens

`PushActions` turns `type`, `target`, `params` and `url` into one action, for
the list and the tray alike. Anything it doesn't trust opens the list.

| `type` | Opens | Rules |
|---|---|---|
| `default` | the notification list | |
| `deeplink` | `home` → Home, `notices` → Notices, `notice_details` → that notice ([app notices](app-notices.md)), `profile`, `settings`, `more` | unknown page → the list; `notice_details` needs an `id` of letters, digits, `-`, `_`, or it opens the list |
| `app_update` | this app's store page (`StoreLink`); the list where there is none | never a link from the push |
| `web_url` | the page in the browser | `https://` only, no spaces, no `user@`, up to 500 characters |

A tray tap without a valid `push_id` (a UUID) is not ours and is ignored.

## Rules

- Every inbox call sends `X-Installation-Id` (the id from
  [remote config](remote-config.md) and check-ins); the shared HTTP client adds
  the user's token when signed in.
- The list and the bell share one `InboxRepository`, so reading in the list
  updates the bell at once. A failed count keeps the last one.
- **Events** (`received`, `opened`, `list_opened`) go in batches of at most 50
  through `PushEventSender`. A failed batch is sent again with the next event.
  The queue is in memory only: events are lost if the app is closed before
  they could be sent (the server's own `sent` counts are not affected).
- A tap that starts the app waits in `PushTaps` until the UI can handle it,
  so it isn't lost; after a rotation it is not handled twice.

## Platforms

| | List and bell | Shows pushes | Tray taps | Permission prompt |
|---|---|---|---|---|
| Android | ✓ | ✓ (with a Firebase project) | ✓ | Android 13+, once at start |
| iOS | ✓ | not yet: needs the Firebase iOS SDK and an APNs key, linked from Xcode | not yet | not yet |
| Desktop, web | ✓ (pushes sent to the signed-in user's other devices) | no | no | no |

## Where things are

| Piece | Path |
|---|---|
| Parser, tap handler | `feature/notification/src/.../domain/PushActions.kt`, `PushTapHandler.kt` |
| Inbox and events API, repository, sender | `feature/notification/src/.../data/` |
| List, bell, tap host, action performer | `feature/notification/src/.../presentation/` |
| `PushTaps`, `PushEvent`, `PushEventReporter`, `StoreLink` | `core/common/src/bd/kmp/common/push/` |
| Top bar slot | `MainNavigation(topBarActions = …)`, `AppScaffold(actions = …)` in `core/ui` |
| Android: show, tap intent, token re-read | `core/firebase/src@android/` (`AppMessagingService`, `PushNotifications`, `PushIntents`, `FcmPushTokens`) |
| Android: tap hand-over, permission, `received` | `app/androidApp/src/MainActivity.kt`, `MyApp.kt`, `AndroidKoinModules.kt` (store link) |

## Tests

`PushActionsTest` (every type, unsafe links and ids, tray data),
`InboxRepositoryImplTest` (paths, header, language, mapping, unread count),
`PushEventSenderTest` (batches, retry, at most 50, body),
`NotificationViewModelsTest` (list, open, mark all read, bell, tray taps),
`NotificationScreenshotsTest`.

The Android display and tap path compiles but needs a Firebase project and a
device to try: send a test push from `/admin/push` to a UAT build.
