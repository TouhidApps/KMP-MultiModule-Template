# Login analytics

Status: **done** (roadmap step 5.6). Backend: `backend/rust-topcoat`.

## What it does

Records every try to sign in, of app users and of admins: how it ended, the
method, the IP address and the device. `/admin/login-analytics` shows the
numbers, how many people who start to sign up get an account, and the single
tries. The app sends nothing extra.

## What counts as a try

| Who | Route | Method |
|---|---|---|
| App | `POST /api/v1/auth/register` | `register` |
| App | `./sign-in` | `password` |
| App | `./code`, `./verify-code` | `email_code` |
| App | `./google`, `./apple` | `google`, `apple` |
| Admin | `/auth/login` | `password` |
| Admin | `/auth/email-code/send`, `./verify` | `email_code` |
| Admin | `/auth/two-factor` | `two_step` |

Token refreshes, requests with broken JSON, password resets and requests for an
admin account are not tries.

| Outcome | Kind | When |
|---|---|---|
| `signed_in` | success | |
| `account_created` | success | the first sign-in of a new app account |
| `code_sent` | not finished | a code was asked for, also when the email has no account |
| `needs_two_step` | not finished | an admin's password or emailed code was right |
| `wrong_captcha` | failed | the [captcha](captcha.md) on the form was not solved; admins only |
| `wrong_details` | failed | wrong password or code, unknown email, refused Google or Apple token |
| `not_accepted` | failed | a field was not valid, or the email has an account already |
| `blocked` | failed | right details of a suspended, disabled or unapproved account |
| `too_many_tries` | failed | the limit per email was reached |
| `sign_up_closed` | failed | **New sign-ups** is off |
| `server_error` | failed | the database or a service was away |

Success rate = successes / (successes + failed). An admin with two-step sign-in
counts once, at the second step.

## Sign-up funnel

People without an account when they tried, once per step, by email address:

1. **Started:** asked for a code, or sent the sign-up form.
2. **Sent details or code:** sent the form, entered a code, or came with
   Google or Apple.
3. **Got an account.**

Not in it: wrong passwords on the sign-in form, and refused Google or Apple
tokens (they give no email). Someone who opens the sign-up screen and leaves is
only seen by [app analytics](app-analytics.md).

## Privacy

- The email address is **not stored**, only a SHA-256 fingerprint and a hint
  (`a***@example.com`). The fingerprint finds and counts the same person. It is
  not anonymous: someone with the database can check whether an address they
  already know is in it.
- What was typed in the email field is dropped when it is not an email address:
  people type passwords there. Passwords, codes and tokens are never passed in.
- IP addresses and user agents are personal data. The job
  `login_analytics.cleanup` (daily 04:25 UTC) deletes old tries. Mention them in
  the privacy policy.
- When app users delete their account, their tries go at once.
- The address is read like in the sign-in history: set `TRUSTED_PROXIES` behind
  a proxy ([users admin](users-admin.md)).

## Rules

- A try that can't be stored only writes a warning; it never stops a sign-in.
- Each server stores at most 600 tries a minute, so a flood can't fill the
  database. The rest are missing from the numbers.
- The user's own page keeps its separate history of successful sign-ins.

## Setting (Settings → Login analytics)

| Key | Default | What |
|---|---|---|
| `login_analytics.keep_days` | 90 | days kept, 7 to 365. Below 90, the 90-day view is incomplete |

## Admin page

`/admin/login-analytics?who=&days=&result=&q=`: app users or admins, 7, 30 or 90
days (UTC). Sign-ins per day, methods, devices, why tries fail, the five IP
addresses that fail most, then the tries, latest first. Search takes a **whole**
email or IP address. With `users.view`, a try links to the user.

| Permission | Allows | Admin | Viewer |
|---|---|---|---|
| `login_analytics.view` | see the page, with IP addresses | ✓ | ✓ |

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Outcomes, methods, devices, search | `crates/domain/src/login_analytics/model.rs` |
| Recording, report, cleanup | `crates/domain/src/login_analytics/service.rs` |
| Table `sign_in_attempts` | `migrations/20260101000033_create_login_analytics.sql`, `crates/infrastructure/src/postgres/login_analytics.rs` |
| What the routes call | `crates/web/src/sign_in_log.rs` |
| Admin page | `crates/web/src/app/admin/login_analytics.rs`, `login_analytics/rows.rs` |

A new way to sign in needs a `Method` and a call to `sign_in_log`.

## Tests

- Domain (`login_analytics/`): what is stored and what not, search, report,
  funnel, floods, cleanup, permission.
- HTTP: `crates/web/tests/login_analytics_test.rs` (every route, account
  deletion, the page).
- PostgreSQL: `sign_in_tries_are_listed_counted_and_forgotten`.

## Removing it

Follow "Removing a module" in [the guide](../guides/add-backend-module.md). Also
delete the `sign_in_log` calls in `auth.rs`, `app/auth/` and `app/api/v1/auth.rs`,
and `forget_app_user` in `app/api/v1/me.rs`.
