# Feedback

Roadmap 4.1 and 4.2. People write to you from the app, signed in or not, with
an optional screenshot, or from the website's [contact form](#contact-form).
Admins work through both on **Support → Feedback**. The backend is done; the
app screen is not built yet (see [In the app](#in-the-app)).

## Sending: `POST /api/v1/feedback`

`multipart/form-data`, so one call carries the text and the picture:

| Part | Rule |
|---|---|
| `category` | `bug`, `feature`, `question`, `complaint`, `praise` or `other` |
| `message` | 5 to 5000 characters |
| `email` | optional: where to answer |
| `platform`, `appVersion`, `build`, `osVersion`, `model`, `locale` | optional details of the phone. Odd values are cut or left out, never refused |
| `screenshot` | optional file: PNG, JPEG or WebP, up to 5 MB |

Headers: `X-Installation-Id` (the install's UUID, as sent to
`/api/v1/devices`) and, when signed in, `Authorization: Bearer …`.

| Answer | When |
|---|---|
| `201` `{"id", "createdAt"}` | stored |
| `400` `bad_request` | not multipart, or unreadable |
| `401` `invalid_access_token` | expired token: refresh, then send again |
| `413` `content_too_large` | over 6 MB in all |
| `422` `validation_error` | `fields` names every problem |
| `429` `too_many_requests` | over the limit |

## Contact form

`/contact`, or `/bn/contact` in Bangla: a topic, an email and a message. Linked
from the site's header and footer, and in the sitemap.

- **No JavaScript.** A sent message redirects to `?sent=1`, so a reload can't
  send it twice. After a mistake the form comes back as typed.
- **The email is required** here: without one there is no way to answer.
- **Spam:** the limits below, and a trap field (`website`) that people don't
  see. A message with the trap filled gets the same thanks and is thrown away.
  There is no CAPTCHA. Bots that skip the trap still get through, up to the
  limits; if that becomes a problem, add a CAPTCHA in `contact.rs`.
- **Turn it off** in **Settings → Feedback** (`feedback.contact_form`, on by
  default): the page answers `404` and its links disappear.
- `?view=app` hides the site's header and footer, for the app's browser.
- **Texts** are in `crates/web/src/ui/contact_view.rs`, in English and Bangla.
  Another language in `LOCALES` needs its own `Texts`; until then its page
  shows the English form.
- `contact` can't be used as the address of a page under Content → Pages. A
  page that already has it is hidden by the form.

## Rules

- **Limits:** 5 an hour from one account or install (else from one email) and 20 an hour from one
  address. A form with mistakes does not count. The counts are kept in memory,
  so each server counts for itself. Behind a proxy, set `TRUSTED_PROXIES`, or
  everyone shares the proxy's address.
- **Screenshots are private files.** The admin page shows them through a
  signed link that works for 15 minutes ([files](files.md)).
- The sender comes from the token, never from the form. The network address is
  only used for the limit and is not stored.
- Messages are shown as plain text, never as HTML.
- **Status:** new → in progress → resolved, or dismissed (spam, a duplicate).
  Any status can move to any other. The page shows who changed it last.
- **Private notes** are never sent to the app. They can't be edited.
- **Deleting** removes the message, its notes and its screenshot.
- **Deleted accounts:** the job `feedback.cleanup` (hourly, minute 47) deletes
  what a deleted account sent, with the screenshots. Feedback sent while signed
  out has no account and stays until an admin deletes it.
- Status changes and deletions are in the audit log; message texts are not.

## Admin

- `/admin/feedback`: tabs with counts, category filter, infinite scroll, and
  search in messages, emails, phone models, app versions and notes.
- `/admin/feedback/{id}`: the message, screenshot, sender, phone, status and
  notes. **Reply by email** opens the admin's own mail app with the address
  given, else the account's.
- The dashboard shows how many are new.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `feedback.view` | read feedback, screenshots and notes | ✓ | ✓ |
| `feedback.manage` | change the status, add notes, delete | ✓ | |

Feedback holds personal data. Remove `feedback.view` from the Viewer role, or
use a custom role, if viewers should not read it.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Rules, limits, cleanup job | `crates/domain/src/feedback/` |
| Upload policy `SCREENSHOT` | `crates/domain/src/files/model.rs` |
| Tables `feedback`, `feedback_notes` | `migrations/20260101000027_create_feedback.sql`, `crates/infrastructure/src/postgres/feedback.rs` |
| App API | `crates/web/src/app/api/v1/feedback.rs` |
| Contact form | `crates/web/src/app/_site/contact.rs`, `crates/web/src/ui/contact_view.rs` |
| Setting `feedback.contact_form` | `crates/domain/src/feedback/settings.rs` |
| Admin pages | `crates/web/src/app/admin/feedback.rs`, `feedback/rows.rs`, `feedback/feedback_id.rs` |

To add a category, add it to `FeedbackCategory` and to the table's `CHECK` in
a new migration.

## Tests

- Domain (`feedback/service.rs`): cleaning, every problem at once, both limits,
  statuses, notes, permissions, deletion, deleted accounts.
- HTTP: `crates/web/tests/feedback_test.rs`, `crates/web/tests/contact_test.rs`.
- PostgreSQL: `feedback_round_trips_filters_notes_and_finds_orphans`.

## In the app

Not built yet. A `feature/feedback` module needs: a form with the categories,
a message, an optional email (hidden when signed in) and a picture picker; the
multipart call with the two headers; field errors from `422`; and a message
for `429`. Keep the text when sending fails. Follow the skills
`kmp-feature-scaffold` and `kmp-networking-ktor`.
