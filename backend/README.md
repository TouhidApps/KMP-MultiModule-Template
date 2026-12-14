# Backend templates

Server-side templates for the KMP app in this repository. Each folder is an
independent, production-ready starting point. Pick one and delete the others.

| Template | Stack | Admin UI | Status |
|---|---|---|---|
| [`rust-topcoat/`](rust-topcoat/) | Rust, [Topcoat](https://github.com/tokio-rs/topcoat), PostgreSQL (SQLx), Tailwind CSS, htmx | Server-rendered (Topcoat + htmx) | Ready |

Planned: `spring-boot/`, `ktor/`, `laravel/`. Add a template as a new sibling
folder that serves the same API contract.

## Rules every template follows

- **One API contract.** The KMP app must work with any template. JSON uses the
  `{"data": ..., "error": {"code", "message", "fields"?}}` envelope that the app's
  `core/network/ApiEnvelope.kt` expects, with camelCase keys, string IDs, ISO-8601 UTC times
  and everything under `/api/v1`.
- **UAT and PROD.** One build runs in both; configuration comes only from
  environment variables (`APP_ENV=uat|prod`). Use separate databases and secrets.
- **Layers.** Transport → use cases → repository interfaces → infrastructure.
  Features never import each other; shared code goes into a core module.
- **Plain SQL migrations** in git, newest file never edited once applied.
- **Tests first.** Domain rules are tested with in-memory fakes, HTTP with the
  real router, and SQL against a real database in CI.
- **Lists use cursor pagination** (`(created_at DESC, id DESC)`, never `OFFSET`).
- `backend/` is not an Amper module. The KMP build ignores it.
