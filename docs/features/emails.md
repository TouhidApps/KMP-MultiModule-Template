# Emails

Roadmap 3.4. Every email the server sends has a built-in text. Admins can
replace it on **Engagement → Emails**, per language, with a preview and a test
send. These are the emails sent to one person because of something they did;
there are no newsletters or bulk emails.

## The emails

| Key | Sent when | Values | Built-in languages |
|---|---|---|---|
| `app.sign_in_code` | signing in to the app with a code; confirming account deletion; confirming a new email (sent to the new address) | `code` (required), `minutes` | en, bn |
| `app.welcome` | a new app account (password, code, Google or Apple). **Off until an admin turns it on** | | en, bn |
| `app.account_deleted` | a user deleted their account | | en, bn |
| `app.password_changed` | a user set or changed their password in the app | | en, bn |
| `app.email_changed` | a user moved their account to another email (sent to the **old** address, without the new one) | | en, bn |
| `admin.sign_in_code` | an admin signs in with a code | `code` (required), `minutes` | en |
| `admin.password_reset` | an admin forgot their password | `link` (required), `minutes` | en |
| `admin.already_registered` | registering with an email that has an account | | en |
| `admin.approved` | a registration is approved | | en |
| `admin.email_changed` | sent to the old address | `new_email` (required) | en |
| `admin.password_changed` | an admin changed their password | | en |
| `admin.two_factor_on`, `admin.two_factor_off` | two-step sign-in changed | | en |
| `app_errors.spike` | an app error suddenly happens often ([app errors](app-errors.md)) | `errors`, `link` (both required) | en |
| `app_errors.daily_summary` | every day with app errors | `errors`, `link` (both required), `total`, `new` | en |

Every email can also use `app_name` and `site_url`.

## Rules

- **Values** are written `{{code}}`. An unknown or unclosed value can't be
  saved, and a required one must stay in the text of every language.
- **Plain text only.** Nothing is read as HTML. A value is filled in once, so
  a value that contains `{{…}}` is shown as it is.
- Subject: one line, up to 150 characters. Text: up to 5000. The default
  language is required; another language needs both or neither.
- **Language:** app emails follow the request's `Accept-Language`, else the
  default language. So the app should send its own language setting in that
  header. Admin emails use the default language, as the admin panel is English.
- **An email never fails because of its text.** If the saved text can't be
  read, or lacks a required value, the built-in text is sent and the server
  logs the read error.
- Only the welcome email can be turned off. The others are needed to sign in
  or warn about an account.
- **The welcome email doesn't offer the user's name.** Anyone can register
  with someone else's address, so a name would let them write that person a
  message. Registering with a password doesn't prove the address either: keep
  this in mind before turning it on.
- **Test:** "Send me a test" sends the form, unsaved, to the signed-in admin
  only: one email per language, sample values, `[Test]` in the subject, at
  most 10 clicks in 15 minutes. In UAT without `SMTP_URL`, emails are only
  written to the server log; with Docker Compose they are in Mailpit
  (`http://localhost:8025`).
- **Built-in text:** "Use the built-in text" drops the admin's text. A saved
  text equal to the built-in one isn't stored, so it keeps following the code.
- Two admins editing at once: the second save is refused (`revision`).
- Audit log: `email_template.updated`, `email_template.reset`.

## Permissions

| Key | Allows | Admin | Viewer |
|---|---|---|---|
| `emails.view` | read every text and its preview | ✓ | ✓ |
| `emails.manage` | edit, test, turn the welcome email on, reset | ✓ | |

The Owner has every permission. Samples are made up: a preview never shows a
real code or link.

## Routes

| Method | Path | |
|---|---|---|
| GET | `/admin/emails` | the list |
| GET | `/admin/emails/{key}` | one email |
| POST | `/admin/emails/{key}/save`, `./preview`, `./test`, `./reset` | |

## Table

`email_templates` has a row only for emails an admin saved: `key`, `subject`
and `body` (`jsonb` per language; both `NULL`: built-in), `enabled`,
`revision`, `updated_at`, `updated_by`.

## Where things are

| Piece | Path |
|---|---|
| Rules, rendering, sending | `crates/domain/src/emails/` |
| Emails to app users | `crates/domain/src/users/account/emails.rs` |
| Emails to admins | `crates/domain/src/auth/emails.rs` |
| SMTP and log mailers | `crates/infrastructure/src/mail.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/email_templates.rs` |
| Table and permissions | `migrations/20260101000026_create_email_templates.sql` |
| Admin | `crates/web/src/app/admin/emails.rs`, `emails/email_key.rs` |

## Add an email

1. Declare an `EmailDef` in the feature's `emails.rs` and add it to that
   file's `EMAILS`. A new feature's list goes into `emails::catalog()`.
2. Send it with `EmailService::send(&DEF, to, accept_language, &[("code", &code)])`.

It then shows in the admin. A test checks every built-in text against the
rules. Never rename a key: saved texts are stored under it.

## Tests

- Domain: `emails/text.rs` (filling in), `emails/service.rs` (built-in texts,
  save and reset, language, required and unknown values, fallback, optional,
  test sends, permission, revision).
- HTTP: `crates/web/tests/emails_test.rs` (preview, test, save, the real
  email in Bangla, reset, welcome on and off, Viewer rights).
- PostgreSQL: `email_texts_are_saved_by_revision_and_can_be_built_in`.
