# Admin profile

Status: **in progress** (roadmap step 0.8): name, email, password and
sessions done; two-step sign-in (TOTP) next. Backend: `backend/rust-topcoat`.

## What it does

Every admin manages their own account on **My profile** (`/admin/profile`),
opened by clicking their name in the top bar. No permission is needed.

| Card | What | Safeguards |
|---|---|---|
| Name | the name shown in the panel and the audit log | 1 to 100 characters |
| Email | the sign-in address, also used for sign-in codes and reset links | asks for the current password; refused when another admin has it; **the old address gets an email** about the change |
| Password | a new password (policy: 12 to 128 characters, as everywhere) | asks for the current password; must differ from it; **signs out every other session**; an email confirms the change |
| Sessions | how many other browsers or devices are signed in; "Sign out other sessions" | keeps the current session |

Every change is in the audit log: `admin.profile_updated`,
`admin.email_changed` (old → new), `admin.password_changed`,
`admin.other_sessions_signed_out`.

A wrong current password is a field error on the form ("That is not your
current password."). Password fields are never filled back in after an error.

## Code

- Domain: `ProfileService` in `crates/domain/src/auth/profile.rs`; emails in
  `auth/emails.rs`; repository methods `AdminRepository::set_name`,
  `set_email` and `SessionRepository::delete_others`, `count_active`.
- PostgreSQL: `postgres/admins.rs`, `postgres/sessions.rs`.
- Web: `crates/web/src/app/admin/profile.rs`; the link is the account block in
  `ui/shell.rs`.
- Tests: `auth::profile` unit tests, `admins_edit_their_profile_and_other_sessions`
  (PostgreSQL), `crates/web/tests/profile_test.rs`.
