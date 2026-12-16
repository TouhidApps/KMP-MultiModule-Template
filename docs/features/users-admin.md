# Users admin (admin panel)

Status: **done** (roadmap step 1.4). Backend: `backend/rust-topcoat`.

## What it does

`/admin/users` is where support and admins look after the app's users.

**List** (`/admin/users`)
- Live search by email or name, a status filter, and infinite scroll.
- Columns: user, status, joined, **last sign-in** ("Never" until the first one).
- **Export CSV** (with `users.export`): downloads the list with the search and
  status currently on screen. The link follows the live search: the rows
  fragment updates it out of band (`hx-swap-oob`).

**User page** (`/admin/users/{id}`)
- **Profile:** user id, email, name, joined, last sign-in, and **signs in with**
  (Password if the account has one, Emailed code always, plus linked Google or
  Apple accounts).
- **Status:** suspend or reactivate. A suspended user's tokens stop working at
  once and they cannot sign in ([app-auth](app-auth.md)).
- **Sign-ins:** how many devices are signed in (sign-ins whose refresh token
  still works), and **Sign out everywhere**. That revokes every token. The
  account stays active and the user can sign in again. Use it when a phone is
  lost or an account looks shared.
- **Devices:** the user's app installs ([devices](devices.md)).
- **Sign-in history:** the latest 20 sign-ins, newest first: when, how (created
  the account, password, emailed code, Google, Apple), IP address and the app's
  `User-Agent`. Token refreshes are not sign-ins and are not listed. Failed tries
  are in [login analytics](login-analytics.md).

## Rules

- **Privacy:** IP addresses and user agents are personal data. History is kept
  for `SIGN_IN_HISTORY_DAYS` (90 days); the hourly `users.cleanup_tokens` job
  deletes older rows. Deleting an account deletes its history (`ON DELETE CASCADE`).
- **IP behind a proxy:** the address comes from topcoat's `client_ip`. Behind
  nginx or a load balancer, set `TRUSTED_PROXIES` (addresses or CIDR networks)
  so the client's address is read from `X-Forwarded-For`; otherwise every row
  shows the proxy. Never list networks that clients can reach: they could then
  fake their address. The setting is checked at startup.
- **Export:**
  - It needs its own permission, `users.export`, because it hands out every
    email at once. The migration gives it to the Admin role; the Owner has
    everything; Viewers do not get it.
  - Each export writes an audit entry (`user.exported`) with the row count and
    the filter.
  - At most `MAX_EXPORT_ROWS` (20,000) rows per file, newest first; narrow the
    filter for more. The file is UTF-8 with a BOM, so Excel shows Bangla names,
    and it is sent with `Cache-Control: no-store`.
  - Cells starting with `=`, `+`, `-`, `@`, a tab or a carriage return get a
    leading `'`, so a name can never run as a spreadsheet formula.
  - Columns (stable): `id, email, name, status, joined_at, last_sign_in_at`
    (times in UTC, RFC 3339).
- Sign out everywhere needs `users.manage` and writes `user.signed_out_everywhere`
  to the audit log.

## Permissions

| Permission | Allows |
|---|---|
| `users.view` | the list and user pages |
| `users.manage` | suspend, reactivate, sign out everywhere |
| `users.export` | download the CSV |

## Where things are

| Piece | Path |
|---|---|
| Export, suspend | `crates/domain/src/users/service.rs` |
| Overview, history, sign out everywhere | `crates/domain/src/users/account/service.rs` |
| History model and repository trait | `crates/domain/src/users/account/history.rs` |
| History cleanup | `crates/domain/src/users/account/cleanup.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/accounts.rs` (`PgSignInHistoryRepository`) |
| Table | `migrations/20260101000015_create_app_user_sign_ins.sql` |
| List, export link | `crates/web/src/app/admin/users.rs`, `users/rows.rs` |
| CSV route | `crates/web/src/app/admin/users/export.rs` |
| CSV writer | `crates/web/src/http/csv.rs` |
| User page | `crates/web/src/app/admin/users/user_id.rs` |
| `TRUSTED_PROXIES` | `crates/core/src/config.rs`, `router_behind` in `crates/web/src/lib.rs` |

## Table

`app_user_sign_ins (id, user_id → app_users ON DELETE CASCADE, method, ip,
user_agent ≤ 300 chars, at)`, indexed by `(user_id, at DESC)` and `at`.

## Routes

| Method | Path | Permission |
|---|---|---|
| GET | `/admin/users`, `/admin/users/rows` | `users.view` |
| GET | `/admin/users/export?q=&status=` | `users.export` |
| GET | `/admin/users/{id}` | `users.view` |
| POST | `/admin/users/{id}/suspend`, `./reactivate`, `./sign-out-everywhere` | `users.manage` |

## Tests

- Domain: `users/service.rs` (export across pages, filter, audit, permission),
  `users/account/service.rs` (history recorded, refresh not; overview; sign out
  everywhere), `users/account/history.rs`, `users/account/cleanup.rs` (90-day cut).
- HTTP: `crates/web/tests/users_admin_test.rs`, `crates/web/tests/users_test.rs`;
  CSV writer unit test in `crates/web/src/http/csv.rs`.
- PostgreSQL: `sign_in_history_identities_and_active_sign_ins_are_read_back`.
- Config: `trusted_proxies_must_be_addresses_or_networks`.
