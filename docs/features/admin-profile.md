# Admin profile

Status: **done** (roadmap step 0.8). Backend: `backend/rust-topcoat`.

## What it does

Every admin manages their own account on **My profile** (`/admin/profile`),
opened by clicking their name in the top bar. No permission is needed.

| Card | What | Safeguards |
|---|---|---|
| Name | the name shown in the panel and the audit log | 1 to 100 characters |
| Email | the sign-in address, also used for sign-in codes and reset links | asks for the current password; refused when another admin has it; **the old address gets an email** about the change |
| Password | a new password (policy: 12 to 128 characters, as everywhere) | asks for the current password; must differ from it; **signs out every other session**; an email confirms the change |
| Sessions | how many other browsers or devices are signed in; "Sign out other sessions" | keeps the current session |
| Two-step sign-in | an authenticator-app code after the password (optional, per admin) | see below |

Every change is in the audit log: `admin.profile_updated`,
`admin.email_changed` (old → new), `admin.password_changed`,
`admin.other_sessions_signed_out`.

A wrong current password is a field error on the form ("That is not your
current password."). Password fields are never filled back in after an error.

## Two-step sign-in (TOTP)

Optional for each admin. Works with any authenticator app (Google
Authenticator, Microsoft Authenticator, 1Password, Aegis…): RFC 6238, HMAC-SHA1,
6 digits, 30-second steps, implemented in `auth/totp.rs` and checked against
the RFC's own test values.

**Set up** (profile card): "Set up" shows a QR code (an SVG drawn on the
server, embedded as an image) and the key in groups of four. The first right
code turns it on and shows **10 recovery codes once** (`12345-67890`); only
their SHA-256 hashes are stored. Starting again before confirming replaces the
pending key. The admin gets an email when it turns on or off.

**Signing in:** after a correct password *or* email code, an admin with two-step
sign-in gets no session yet. The server stores a second-step token (hash only,
10 minutes, `TokenPurpose::SecondStep`) and sets it in a `__Host-second_step`
cookie (`Secure`, `HttpOnly`, `SameSite=Lax`), then sends the browser to
`/auth/two-factor`. The right code (or an unused recovery code) starts the
session. Wrong codes show an error; the fifth one, an expired step or a
missing cookie sends the admin back to the sign-in page ("timed out or had
too many wrong codes").

**Rules:**
- Codes from one step before or after are accepted (clock drift).
- **Each code works once**: the last accepted step is stored, and the update
  only succeeds for a newer step, so two requests racing with one code cannot
  both win.
- Each recovery code works once; "Make new codes" (current password) replaces
  them all. The card warns when fewer than 3 are left.
- Turning it off needs the current password **and** a code (or a recovery
  code), so a stolen session alone cannot do it.
- The TOTP secret is stored in clear in `admin_two_factor` because the server
  must compute codes from it, like every TOTP server. Keep database access
  restricted; a stolen database should also mean rotating secrets (each admin
  turns two-step sign-in off and on).
- An owner who loses both phone and recovery codes: another admin with
  database access deletes the row in `admin_two_factor` for that admin (no
  admin-panel reset yet; planned with the admin management screens).

Audit: `admin.two_factor_enabled`, `admin.two_factor_disabled`,
`admin.recovery_codes_regenerated`, `admin.recovery_code_used`.

## Code

- Domain: `ProfileService` in `crates/domain/src/auth/profile.rs`; emails in
  `auth/emails.rs` (text editable, see [emails](emails.md)); repository methods `AdminRepository::set_name`,
  `set_email` and `SessionRepository::delete_others`, `count_active`.
- PostgreSQL: `postgres/admins.rs`, `postgres/sessions.rs`.
- Two-step: `auth/totp.rs` (algorithm), `auth/two_factor.rs`
  (`TwoFactorService`), `postgres/two_factor.rs`,
  `migrations/20260101000010_create_admin_two_factor.sql`.
- Web: `crates/web/src/app/admin/profile.rs`; the link is the account block in
  `ui/shell.rs`; the code step is `app/auth/two_factor.rs`, and
  `auth::finish_sign_in` decides between a session and the code step.
- Tests: `auth::profile`, `auth::totp` and `auth::two_factor` unit tests;
  `admins_edit_their_profile_and_other_sessions` and
  `two_step_sign_in_secrets_codes_and_tokens_are_stored` (PostgreSQL);
  `crates/web/tests/profile_test.rs`, `crates/web/tests/two_factor_test.rs`.
