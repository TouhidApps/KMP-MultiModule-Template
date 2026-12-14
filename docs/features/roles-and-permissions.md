# Roles and permissions (admin panel)

Status: **done** (roadmap step 0.2). Backend: `backend/rust-topcoat`.

## What it does

Every admin has one **role**. A role is a named set of **permissions**. Every
admin page and every change checks a permission, so a team can create roles such
as "Support" (users only) or "Release manager" (app status only).

| Role | Built in | Permissions | Can be edited | Can be deleted |
|---|---|---|---|---|
| Owner | yes | every permission, including ones added later | no | no |
| Admin | yes | every permission that existed when the role was seeded | yes | no |
| Viewer | yes | every `*.view` permission; new registrations get it | yes | no |
| Custom | no | whatever an admin ticks in the role editor | yes | when no admin has it |

The first admin (`SEED_ADMIN_*`) is an Owner. When the roles migration runs on an
existing database, admins keep their old access and the oldest active admin
becomes the Owner.

## Rules (enforced in the domain services, tested there)

- Each change calls `actor.require(<feature>::permissions::MANAGE)`.
- **No escalation:** nobody grants a permission they do not hold themselves, either
  in a role (`RolesService`) or by giving someone a role (`AdminsService::change_role`).
  So only owners make owners.
- Nobody edits a role that has permissions they lack (they would silently remove them).
- Only owners change or disable another owner, and nobody changes their own role or
  disables themselves, so an installation always keeps an active owner.
- Choosing `x.manage` also grants `x.view` (managing a feature needs its pages).
- A role change applies on the admin's next request. Roles are loaded with the
  admin on every request, so there is no cache to clear.

## Where things are

| Piece | Path |
|---|---|
| `Permission`, `PermissionSet`, `Actor::require` | `crates/domain/src/shared/actor.rs` |
| Roles: model, repository trait, service, catalog | `crates/domain/src/access/` |
| Each feature's permissions | `crates/domain/src/<feature>/permissions.rs` |
| Every module (and so every permission group), in editor order | `crates/domain/src/registry.rs` |
| PostgreSQL | `crates/infrastructure/src/postgres/roles.rs`, admins join in `admins.rs` |
| Tables and seed | `migrations/20260101000006_create_roles_and_permissions.sql` |
| Page guard (`permission_layer!`), `can`, `require` | `crates/web/src/auth.rs` |
| Role editor pages | `crates/web/src/app/admin/roles.rs`, `roles/new.rs`, `roles/role_id.rs` |
| Role picker on the admins list | `crates/web/src/app/admin/admins/rows.rs` |
| Sidebar entries and their permissions | each section's `MODULE` (`crates/web/src/modules.rs`), drawn by `crates/web/src/ui/shell.rs` |

## Tables

- `admin_roles (id, builtin, name, description, created_at)`: `builtin` is
  `owner | admin | viewer | NULL`; names are unique ignoring case.
- `admin_role_permissions (role_id, permission)`: one row per granted key. The
  Owner has no rows; the code treats it as "everything".
- `admins.role_id` references `admin_roles` with `ON DELETE RESTRICT`.

Built-in role ids are fixed (`BuiltinRole::id`) and appear in the migration.

## Routes

| Method | Path | Permission |
|---|---|---|
| GET | `/admin/roles` | `roles.manage` |
| GET, POST | `/admin/roles/new` | `roles.manage` |
| GET | `/admin/roles/{id}`; POST `./update`, `./delete` | `roles.manage` |
| POST | `/admin/admins/{id}/role` (form field `role_id`) | `admins.manage` |

## Permissions today

| Key | Meaning |
|---|---|
| `users.view`, `users.manage` | user directory; suspend and reactivate |
| `app_status.view`, `app_status.manage` | maintenance and update policy |
| `audit.view` | audit log |
| `admins.view`, `admins.manage` | admin accounts; approve, disable, change role |
| `roles.manage` | the role editor |

The dashboard needs no permission; each card appears only with the matching `view`.

## Adding a permission to a new feature

1. Create `crates/domain/src/<feature>/permissions.rs` with `VIEW`, `MANAGE` (keys
   `<feature>.<action>`, lower case) and a `GROUP` for the editor. Copy
   `users/permissions.rs`.
2. Point the feature's `MODULE` at that `GROUP` and list it in `registry::modules()`.
3. In the service, call `actor.require(MANAGE)?` at the top of every change.
4. In the web section module, add
   `crate::auth::permission_layer!(app_domain::<feature>::permissions::VIEW);`
   and give its `MODULE` sidebar entry the same permission.
5. Add a migration that grants the new keys to the built-in roles, so existing
   installations match the code (the Owner needs nothing):

   ```sql
   INSERT INTO admin_role_permissions (role_id, permission) VALUES
       ('00000000-0000-7000-8000-000000000002', '<feature>.view'),
       ('00000000-0000-7000-8000-000000000002', '<feature>.manage'),
       ('00000000-0000-7000-8000-000000000003', '<feature>.view');
   ```

   `seeded_roles_match_the_code` in `crates/infrastructure/tests/postgres_test.rs`
   fails until you do.

Never rename a key: roles store it. Add a new key and migrate the rows instead.

## Tests

- Domain: `access/service.rs`, `admins/service.rs`, `shared/actor.rs`, `registry.rs`.
- HTTP: `crates/web/tests/roles_test.rs` (editor, guards, sidebar, role picker).
- PostgreSQL (need `DATABASE_URL`): `seeded_roles_match_the_code`,
  `roles_round_trip_and_follow_admins`.

## Removing the feature

Not recommended: every page relies on permissions. To give everyone full access
instead, keep the tables and assign the Owner role to every admin.
