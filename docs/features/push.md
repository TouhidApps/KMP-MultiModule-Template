# Push notifications

Status: **done, roadmap step 3.1** (backend). Backend: `backend/rust-topcoat`.
The KMP side is described below and is built in roadmap phase 7
(`kmp-push-notifications` skill).

## What it does

Admins write a push in every language, choose who gets it and what a tap
opens, check it on their own phone, then send it now or at a set time. The
push page shows how many phones it went to, how many got it and how many
opened it, per platform.

- **Admin** (`/admin/push`, sidebar: Engagement → Push notifications):
  - The list shows every push, newest first, with its status, audience and
    results ("Sent 1200 · opened 84 (7%)"). Tabs filter by status: **All**,
    **Draft**, **Scheduled**, **Sending**, **Sent**, **Stopped**. More rows
    load as you scroll.
  - **New push** opens the form. Saving it makes a **draft**; nothing is
    sent yet.
    - **Title** (up to 65 characters) and **Text** (plain text, up to 240),
      with a tab per language. The default language is required; phones in
      another language get the default text when theirs is empty.
    - **Image (optional)**: `https://` or an image from the
      [media library](media.md). Library images go out as full URLs.
    - **Preview** shows each language as a phone's notification.
    - **When tapped, open**:

      | Choice | Sent as `type` | Extra fields |
      |---|---|---|
      | The notification list | `default` | none |
      | A page of the app | `deeplink` | **App page** (Home, Notification list, One notice, Profile, Settings, More) and its **parameter** when it needs one (One notice: the notice id) |
      | The store to update | `app_update` | none: the app opens its own store page |
      | A web page | `web_url` | **Web address**, `https://` only |

      Only the chosen choice's fields show (CSS only, no JavaScript).
    - **Audience**: **Platforms** (Android, iOS; none ticked means both),
      **Device language** (none ticked means every language), **One user**
      (an app user's email: only their devices), **Only signed-in users**.
      Under it, "Reaches N devices now." updates as the fields change.
    - **Send at (UTC, optional)**: empty sends when Send is pressed.
  - The push page shows the notification, what a tap opens, the audience
    with its device count, and what can be done now:

    | Status | Actions |
    |---|---|
    | Draft | edit, **test send**, **Send now** or **Schedule for …**, duplicate, delete |
    | Scheduled | edit (a new time moves it; clearing it makes it a draft again), unschedule, duplicate |
    | Sending | **Stop sending**, duplicate |
    | Sent, Stopped | duplicate |

  - **Test send** to **all test devices**, **Android test devices** or
    **iOS test devices** (each with its count; up to 50 phones), or to
    **one app user's phones** by email (up to 10). The push goes out at
    once, whatever its status, with what failed and why. A test changes
    nothing and is not counted in the stats. See [Test devices](#test-devices).
  - **Results** (after sending started): Devices, Sent, Failed, Received
    (Android only), Opened and Open rate (opened ÷ sent), then the same per
    platform. The last delivery problem shows in red at the top.
  - A banner says when pushes are not really sent (see
    [Environments](#environments-and-firebase)).
- **In the app**: the app reports what arrived and what was tapped with
  `POST /api/v1/push/events` (below).

## Templates

Roadmap 3.2. A template is a **named message**: the title and text in each
language, the image and what a tap opens. The audience and the send time
are chosen on each push, so one template serves any audience. (The source
project's templates held the Bangla and English title and text, an image
and a type; tap actions are added here.)

- **Push templates** (`/admin/push/templates`, the "Templates" button on
  the push list): by name, with search by name or title in any language,
  what a tap opens, and how often each was used ("Used 3 times · last …").
  Up to 200 are listed; the list is not paged.
- **New template** / edit: a name (up to 80 characters, unique with case
  ignored) and the push's message and tap action fields, checked by the
  same rules as a push. Two admins editing at once: the older save is
  refused (`revision`).
- **Use it:** "Use for a new push" on the list or the template, or **Start
  from a template** on the new push page, fills the form. Changing the push
  never changes the template. Saving the push adds 1 to the template's use
  count.
- **Save as a template** on any push's page keeps its message (not its
  audience) under a name, prefilled with its title.
- Deleting a template leaves the pushes started from it as they are.
- Rights: `push.view` sees templates (read-only), `push.send` writes, edits,
  deletes and uses them. Audit log: `push_template.created`,
  `push_template.updated`, `push_template.deleted`.
- Table `push_templates` (migration 24): `name` (unique on `lower(name)`),
  `title`, `body`, `image_url`, `action`, `target`, `target_param`, `url`
  (with the same checks as `pushes`), `use_count`, `last_used_at`,
  `revision`, `created_*`, `updated_*`.

## Inbox

Roadmap 3.3. The app's own notification list and its badge, so a push that
was swiped away can still be read. Every call sends `X-Installation-Id` (the
id from `POST /api/v1/devices`) and, when signed in, `Authorization: Bearer`.
One of them is needed (`422` otherwise); an expired token is a `401`.
Answers are `no-store`.

| Call | `data` |
|---|---|
| `GET /api/v1/push/inbox?locale=bn` | `{"items": [...], "unread": 3}`: the latest 30, newest first |
| `GET /api/v1/push/inbox/unread` | `{"unread": 3}`, for the badge |
| `POST /api/v1/push/inbox/read` with `{"pushIds": ["..."]}` (at most 50) | `{"unread": 2}`; unknown ids are ignored |
| `POST /api/v1/push/inbox/read-all` | `{"unread": 0}` |

```json
{"id": "0193...", "type": "deeplink", "title": "Eid offer", "body": "Half price today.",
 "imageUrl": null, "target": "notice_details", "params": {"id": "42"}, "url": null,
 "sentAt": "2026-12-16T08:40:00Z", "readAt": null}
```

- **Language:** `locale`, else `Accept-Language`; a missing translation
  comes in the default language.
- **Whose list:** pushes Firebase accepted for this install, plus the ones
  sent to the user's other devices while they were signed in there.
- **A push for one user shows to that user only**, never to someone who
  signs in on the same phone later, and not while signed out. Other pushes
  stay with the phone they were sent to, whoever uses it.
- **Read state** is shared between the user's devices. A reported tap
  (`opened`, `list_opened`) also marks the push read; marking it read does
  **not** count as opened, so the open rate stays honest. Two people using
  one phone share the read state of the pushes sent to that phone.
- **The unread count** covers the 30 listed, so the badge never counts
  something the list can't show. Read-all also covers older ones.
- Test sends are not listed: they leave no recipient rows.
- A push shows once its send was tried; failed devices don't list it.
- Data: `push_recipients.user_id` (who was signed in when the recipients
  were chosen) and `read_at` (migration 25). For pushes sent before the
  migration, the device's user when the migration runs is used.

**App side (not built yet):** show the list, the badge and "mark all read"
in the notification screen; open items with the same parser as tray taps.

## Test devices

A push can be tried on real phones before anyone else gets it, as in the
source project's `all_test` / `android_test` / `ios_test` topics, but
without topics: the server picks the devices.

- **A test device** is an install that is a UAT or debug build (the app
  sends `testBuild: true`, see [Devices](devices.md)), or one an admin
  marked in **Devices** (for a QA phone running a release build).
- Release builds never send `testBuild`, so a test send cannot reach a
  customer unless an admin marked their phone.
- Test devices still get normal pushes when they match the audience.
- The audit entry names the target: `push:"Eid offer" to Android test devices`.

## Statuses

| Status | Meaning |
|---|---|
| Draft | saved, not sent; can be edited, tested and deleted |
| Scheduled | waits for its time; editable |
| Sending | the job is sending it; can be stopped |
| Sent | every chosen device was tried |
| Stopped | an admin stopped it; untried devices got nothing |

Sent and stopped pushes are never deleted: they keep their stats. To send
one again, **Duplicate** it.

## How sending works

1. **Send** checks the push: Firebase must be set up (not in PROD without
   credentials), the audience must reach at least one device, and a
   scheduled time must be in the future. Then the push becomes Scheduled
   or Sending and a `push.send` [job](jobs.md) is queued (delayed to the
   time for scheduled ones). The job's unique key includes the time, so
   moving a scheduled push queues a new job and the old one does nothing.
2. The job **chooses the recipients once**: every Android and iOS device
   with a push token that matches the audience at that moment, one row
   each in `push_recipients`. A device's language matches without its
   region (`bn-BD` → `bn`). Devices that check in later don't get it.
3. It sends in batches of 500, up to 5,000 per run; a bigger push queues
   the next run. Before each batch it checks the push is still Sending, so
   **Stop** takes effect within one batch.
4. Each device gets the push in its language. Results:
   - **sent**: Firebase accepted it.
   - **failed**, token no longer valid (app uninstalled, or a token of
     another Firebase project): the token is also removed from the device,
     so it is never tried again.
   - **failed**, other reason given by Firebase.
   - **Firebase unavailable** (5xx, 429, refused credentials): the job
     keeps what was sent, records the problem on the push and retries
     later (up to 8 attempts, with growing waits). Untried devices are
     sent on the next try; sent ones are never sent twice.
5. When no device is left, the push becomes **Sent**.

## Environments and Firebase

Each environment has its own Firebase project (`kmp-environments`), so a
UAT server can never reach PROD phones: their tokens belong to another
project and Firebase refuses them.

| `FCM_CREDENTIALS_FILE` | UAT | PROD |
|---|---|---|
| set | sent through Firebase | sent through Firebase |
| not set | written to the server log (push id, platform and type only), counted as sent, with a yellow banner | **refused**: "Push is not set up", red banner, Send disabled |

To set it up: Firebase console → Project settings → Service accounts →
**Generate new private key**, store the JSON file outside the repo (a
Docker secret or a read-only mount), and point `FCM_CREDENTIALS_FILE` at
it. For iOS, also upload one APNs auth key (`.p8`) in **both** Firebase
projects (Project settings → Cloud Messaging). The server signs in to
Google with the key (a short RS256 JWT traded for an access token, kept
until shortly before it expires) and posts each message to FCM HTTP v1.

What Firebase gets:
- **Android**: a data-only, high-priority message (TTL 24 h). The app
  builds the notification itself, so it looks the same in every state and
  reports `received`.
- **iOS**: an APNs alert (title, text, sound) with the same data; with an
  image, `mutable-content` is set and the image is passed for a
  Notification Service Extension.
- Both: `fcm_options.analytics_label` = the push id, so Firebase's own
  delivery report (console → Messaging → Reports) matches the admin page.

Data keys (all strings, the same on Android and iOS):

| Key | Example | Notes |
|---|---|---|
| `push_id` | `01a2…-…` | the push's UUID (v7), always |
| `type` | `default`, `deeplink`, `app_update`, `web_url` | always |
| `title`, `body` | in the device's language | always |
| `image` | `https://abc.com/files/public/…png` | only with an image |
| `target` | `notice_details` | `deeplink` only |
| `params` | `{"id":"42"}` | `deeplink` only, a JSON object of strings |
| `url` | `https://abc.com/offer` | `web_url` only |

Note for the app: `push_id` is a **UUID**, not the ULID the
`kmp-push-notifications` skill's parser expects; parse it as a UUID.

## API for the app: `POST /api/v1/push/events`

The app reports pushes that arrived and pushes the user tapped. No sign-in
is needed; the installation id is the one the app sends to
[`POST /api/v1/devices`](devices.md), which is also how the server learns
the device's push token, language and user.

```json
{ "installationId": "0193…",
  "events": [
    { "pushId": "01a2…", "event": "received", "occurredAt": "2026-11-02T10:15:04Z" },
    { "pushId": "01a2…", "event": "opened", "source": "tray", "occurredAt": "2026-11-02T10:16:03Z" } ] }
```
→ `{"data": {"counted": 2}, "error": null}`

- `event`: `received` (Android only), `opened` (tapped in the tray) or
  `list_opened` (tapped in the app's notification list). Both kinds of tap
  count as opened. Unknown names are skipped, so new app versions work
  with older servers. `source` is accepted and not stored.
- At most 50 events per call (`422` above that); `400` for a body that is
  not this JSON.
- An event counts only for a device the push was sent to, and once per
  push and device: sending a batch twice is harmless. `counted` says how
  many were new or already known for a sent device.
- `occurredAt` is optional (default: now); times in the future or more
  than 30 days ago are moved into that range, because phone clocks can be
  wrong.
- Answers `Cache-Control: no-store`.

KMP side, not built yet (roadmap phase 7, `kmp-push-notifications`):
- Register the FCM token through `POST /api/v1/devices` (`pushToken`) on
  start, on token refresh, after sign-in and sign-out, after a language
  change and when the notification permission changes.
- Android: `FirebaseMessagingService` shows the data-only message and
  reports `received`; a tap opens `MainActivity` with the data.
- iOS: the Swift bridge (FirebaseMessaging) passes taps to Kotlin.
- Parse the data keys above into a closed set of targets (`https` only,
  known pages only, required params only), and fall back to the
  notification list. Report `opened` or `list_opened`, queued and sent in
  batches.
- `app_update` opens the store URL from the app's own release policy
  ([app status](../ROADMAP.md)), never a URL from the push.

## Rules

- **Who may do what:**

  | Permission | Allows | Admin | Viewer |
  |---|---|---|---|
  | `push.view` | the list and every push with its stats, read-only | ✓ | ✓ |
  | `push.send` | write, edit, test send, send, schedule, unschedule, stop, duplicate, delete drafts | ✓ | |
  | `devices.manage` | mark and unmark test devices (in Devices) | ✓ | |

- **Validation** reports every problem at once: title and text in the
  default language, lengths, image and web address (`https://`, no
  spaces, up to 500 characters), the app page and its parameter (up to
  100 characters), known platforms and languages, an existing app user,
  a send time in the future.
- **Two admins editing at once:** each save adds 1 to the `revision`; a
  save or Send from an older revision is refused and the text stays in the
  form.
- **A deleted user:** a push for one user keeps the email and loses the
  user id, so it then reaches nobody (never everyone).
- **Privacy:** tokens are stored on the recipient row only until that
  device was tried. Logs never contain tokens or message text.
- **Audit log:** `push.created`, `push.updated`, `push.tested`,
  `push.sent`, `push.scheduled`, `push.unscheduled`, `push.stopped`,
  `push.deleted`.

## Tables

`pushes`:
- `title`, `body` (`jsonb` per language), `image_url`
- `action` (`default`, `deeplink`, `app_update`, `web_url`), `target`,
  `target_param`, `url` (checked against the action)
- audience: `platforms` (`android`/`ios`, empty means both), `locales`
  (empty means all), `user_id` + `user_email`, `signed_in_only`
- `status`, `scheduled_at` (required when scheduled), `sent_at`,
  `finished_at`, `last_error`, `recipients_chosen_at`
- `revision`, `created_at`, `created_by`, `updated_at`, `updated_by`

`push_recipients`: one row per device a push went to: `push_id`,
`device_id`, `platform`, `locale`, `token` (cleared once tried), `status`
(`pending`, `sent`, `failed`), `error`, `tried_at`, `received_at`,
`opened_at`, `user_id`, `read_at`. Unique per push and device; a partial index finds pending
rows. The stats are counted from these rows.

## Where things are

| Piece | Path |
|---|---|
| Model, validation, messages | `crates/domain/src/push/model.rs` |
| Service and the `push.send` job | `crates/domain/src/push/service.rs` |
| Repository and sender traits | `crates/domain/src/push/repository.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/push.rs` |
| FCM HTTP v1 sender, log/off sender | `crates/infrastructure/src/fcm.rs` |
| Tables and permissions | `migrations/20260101000022_create_pushes.sql` |
| Test devices | `migrations/20260101000023_add_test_devices.sql`, `crates/domain/src/devices/` |
| Inbox | `crates/domain/src/push/inbox.rs`, `crates/web/src/app/api/v1/push/inbox.rs`, `migrations/20260101000025_add_push_inbox.sql` |
| Templates | `crates/domain/src/push/template.rs`, `postgres/push_templates.rs`, `migrations/20260101000024_create_push_templates.sql`, `crates/web/src/app/admin/push/templates.rs` (+ `templates/new.rs`, `templates/template_id.rs`) |
| Config | `FCM_CREDENTIALS_FILE` in `crates/core/src/config.rs`, `.env*.example` |
| Admin | `crates/web/src/app/admin/push.rs`, `push/rows.rs`, `push/new.rs`, `push/push_id.rs` |
| Action and test send CSS | `crates/web/styles/app.css` ("push actions") |
| API | `crates/web/src/app/api/v1/push/events.rs` |
| Job registration | `crates/web/src/jobs.rs` |

## Tests

- Domain (`push/model.rs`, `push/service.rs`): validation with every error
  at once, audience matching and summaries, the message per language and
  absolute library images, open rate; sending to each language, expired
  tokens, retries on outages, stop, scheduling and moving a schedule, test
  send to a user and to test devices per platform, one-user audiences, empty audiences, drafts only deletable,
  sending refused without Firebase, Viewer rights, the 50-event limit.
- FCM (`fcm.rs`, a local fake Google server and a throwaway RSA key):
  Android data-only and iOS alert bodies, answer classification, one
  sign-in for several messages, a refused sign-in, bad credentials.
- Config: `push_is_off_until_a_credentials_file_is_set`.
- HTTP (`crates/web/tests/push_test.rs`): form errors, preview, audience
  count, test send (by email and to test devices), send, results and list after events, scheduling,
  unschedule, duplicate, delete, the banners without Firebase, Viewer
  rights, bad event batches.
- PostgreSQL: `pushes_choose_recipients_once_record_results_and_count_events`,
  `test_devices_are_test_builds_or_marked_and_keep_their_mark`,
  `push_templates_keep_unique_names_revisions_and_use_counts`,
  `the_push_inbox_follows_the_user_and_remembers_reads`.
- Inbox: `push/inbox.rs` unit tests (whose list, a phone that changes hands,
  shared reads, reading is not opening) and
  `crates/web/tests/push_inbox_test.rs`.
- Templates: `push/template.rs` unit tests (names, revisions, use counts,
  push validation rules, rights) and `crates/web/tests/push_templates_test.rs`
  (form errors, taken names, use for a new push and its count, edit, save
  from a push, delete, Viewer rights).

## Next

- **Topics** (FCM topics, e.g. "offers") are not built: the audience
  filters cover the template's needs. Add them with the app's topic
  subscriptions when a project needs them.
- The app's notification list and badge, on the inbox API (3.3).
