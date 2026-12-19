# Adding a backend module (admin pages + API)

For `backend/rust-topcoat`. A **module** is one feature, such as "FAQs" or
"Push notifications". It lives in one folder per layer and is plugged in by one
line in each of two registries. Follow the steps in order and write each test
before its code.

Use `users` as the model to copy: it has a domain service, a Postgres
repository, a list page with search and infinite scroll, a detail page and
actions.

## 0. Decide

- **Key:** lower case, `snake_case`, never renamed (`faqs`). Permissions are
  `faqs.view`, `faqs.manage`.
- **Sidebar section:** one of `NavSection` in `crates/web/src/modules.rs`
  (People, Content, Engagement, Support, Monitoring, Administration).
- **Does the app read it?** Then it also gets `/api/v1/<key>` routes.

## 1. Domain (`crates/domain/src/<key>/`)

| File | Content |
|---|---|
| `mod.rs` | module doc, `pub use`, and `pub const MODULE: Module` |
| `permissions.rs` | `VIEW`, `MANAGE`, `GROUP` (copy `users/permissions.rs`) |
| `model.rs` | entities and validated inputs (`*Input::validate`) |
| `repository.rs` | storage trait; lists take `PageRequest` and return `Page<T>` |
| `service.rs` | use cases; each change starts with `actor.require(MANAGE)?` and ends with an audit entry |

Then:

1. Add `<key>::MODULE` to `registry::modules()` in `crates/domain/src/registry.rs`.
2. Add `AuditAction` variants for each change (`crates/domain/src/audit/model.rs`).
3. Add an in-memory repository to `crates/domain/src/testing.rs` and a
   `<key>_service()` helper.
4. Unit-test the service with the fakes: rules, validation, permission
   (`forbidden` without `MANAGE`), audit entry.
5. Background work (optional): declare `JobDef`s in `MODULE.jobs` (kinds
   start with `<key>.`) and `ScheduleDef`s in `MODULE.schedules`, implement
   `JobHandler`, and register it in `crates/web/src/jobs.rs`. A test fails
   until every kind has a handler. See `docs/features/jobs.md`.
6. Settings and switches (optional): runtime values in `MODULE.settings`
   (`docs/features/settings.md`) and app feature switches in
   `MODULE.features` (`docs/features/feature-switches.md`). Keys start with
   `<key>.`; a registry test checks it.

## 2. Database (`migrations/`, `crates/infrastructure/`)

1. New file `migrations/<yyyymmddhhmmss>_create_<key>.sql`. Never edit a
   migration that has run anywhere; add a new one.
   - Index `(created_at DESC, id DESC)` for cursor pagination.
   - Grant the new permissions to the built-in roles (see
     `docs/features/roles-and-permissions.md`, "Adding a permission").
2. `crates/infrastructure/src/postgres/<key>.rs`: the repository with
   `sqlx::query_as` (static SQL strings), export it in `postgres/mod.rs`.
3. Add a `#[sqlx::test]` round-trip test to `crates/infrastructure/tests/postgres_test.rs`.
   Run it with Docker:

   ```sh
   docker compose up -d db
   DATABASE_URL=postgres://app:app@localhost:5432/app \
     cargo test -p app-infrastructure -- --include-ignored
   ```

## 3. Web (`crates/web/`)

1. `src/state.rs`: add the service to `AppState` (and `Features` if it is not an
   account service), wired with the Postgres repository in `AppState::postgres`.
   Wire the fake in `tests/common/mod.rs` and `examples/preview.rs`.
2. `src/app/admin/<key>.rs` (URL `/admin/<key-with-dashes>`):
   - `crate::auth::permission_layer!(app_domain::<key>::permissions::VIEW);`
   - `pub const MODULE: crate::modules::WebModule` with its sidebar entry
     (copy the one in `app/admin/users.rs`).
   - the index `#[page]`; sub-modules for `rows.rs` (htmx list fragment) and
     `<key>_id.rs` (detail and actions).
   - Hide buttons with `crate::auth::can(cx, MANAGE)`; the service checks again.
3. Add `admin::<key>::MODULE` to `modules()` in `src/modules.rs`.
4. Numbers on the dashboard (optional): a `DASHBOARD` part next to `MODULE`,
   listed in `src/dashboard.rs` (`docs/features/dashboard.md`).
5. Update the route tree comment in `src/app.rs`.
6. If the app reads it: `src/app/api/v1/<key>.rs` returning the JSON envelope,
   with an `api_doc()` for `openapi.json` ([OpenAPI](openapi.md)).
7. HTTP tests in `tests/<key>_test.rs`: page renders, fragment is not a page,
   forbidden without the permission, actions work, phone layout rules
   (`tests/mobile_first_test.rs` covers shared components).

The tests in `src/modules.rs` fail until the domain and web lists match.

## 4. Docs

1. `docs/features/<key>.md`: copy the structure of
   `docs/features/roles-and-permissions.md` (what, rules, where, tables, routes,
   permissions, tests, how to remove).
2. Tick the step in `docs/ROADMAP.md`.
3. Add the routes to `backend/rust-topcoat/README.md`.

## 5. Check before committing

```sh
cd backend/rust-topcoat
cargo fmt --all
cargo clippy --workspace --all-targets
docker compose up -d db
DATABASE_URL=postgres://app:app@localhost:5432/app cargo test --workspace -- --include-ignored
cargo run -p app-web --example preview   # look at it: http://127.0.0.1:3000
```

## Removing a module

1. Delete its line in `crates/domain/src/registry.rs` and `crates/web/src/modules.rs`.
2. Delete `crates/domain/src/<key>/`, its Postgres repository, its `app/admin/<key>*`
   and `app/api/v1/<key>*` files, its fakes and tests, and its `AppState` field.
3. Add a migration that drops its tables and deletes its rows from
   `admin_role_permissions` (`WHERE permission LIKE '<key>.%'`). Keep its old
   migrations: they have run on existing databases.
4. Remove its `AuditAction` variants only if no stored audit entry uses them;
   otherwise keep them so old entries still display.
5. Delete `docs/features/<key>.md` and update the roadmap.
