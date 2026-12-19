# Backend CI

Roadmap step 9.1. The workflow is `.github/workflows/backend.yml`. It runs on
every pull request and every push to `main` that changes `backend/rust-topcoat/`
or the workflow itself, and it can be started by hand from the Actions tab
(**Run workflow**). The KMP app has its own workflow, `ci.yml`.

## What it checks

| Job | Steps | Fails when |
|---|---|---|
| **Format, lint and test** | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo test --workspace --locked -- --include-ignored` | code isn't formatted, clippy warns, `Cargo.lock` is out of date, or any test fails |
| **Docker image** | builds the production `Dockerfile` (not pushed), starts it against PostgreSQL and waits for `/health` | the image doesn't build, or the server doesn't start and answer within a minute |

- **The same services as local development.** The test job starts `db`, `s3`
  and `s3-setup` from `docker-compose.yml`. Tests run against the same
  PostgreSQL image (`postgres:17-alpine`) and the same S3 storage (SeaweedFS)
  as `docker compose --profile test run --rm test`. When you change an image
  in `docker-compose.yml`, CI follows.
- **Every test runs**, the ignored ones included:
  - the PostgreSQL tests (`#[sqlx::test]` gives each one its own database);
  - the S3 storage test;
  - the backup test, which runs `pg_dump` inside the `db` container through
    `docker/pg_dump.sh`, so its version always matches the server.
- **Caches.** Cargo builds are cached by `Swatinem/rust-cache`, and image
  layers in GitHub's cache (`type=gha`). A first run takes longer.
- The image is built with `APP_COMMIT` set to the commit, as a release would
  be. Publishing images is roadmap step 9.3.

## Run the same checks locally

```sh
cd backend/rust-topcoat
docker compose --profile s3 up -d --wait db s3 s3-setup
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
DATABASE_URL=postgres://app:app@localhost:5432/app S3_ENDPOINT=http://localhost:8333 \
  cargo test --workspace --locked -- --include-ignored
docker build -t app-server:ci .
```

Without Rust installed, `docker compose --profile test run --rm test` runs the
tests in Docker.

## Make it required

In GitHub: **Settings → Rules → Rulesets** (or **Branches → Branch protection**)
for `main`. Require **Format, lint and test** and **Docker image**. Because the
workflow only runs when the backend changes, a pull request that touches only
the app never starts these checks. A required check that never starts blocks the
merge. Either require them only on a backend ruleset, or remove the `paths:`
filters so the workflow runs on every pull request.

## When it fails

- **Format:** run `cargo fmt --all` and commit.
- **Lint:** fix the warning; `#[allow(...)]` only with a comment saying why.
- **`--locked`:** run `cargo build` locally and commit `Cargo.lock`.
- **Tests:** the job prints the `db`, `s3` and `s3-setup` logs when it fails.
- **Docker image:** the step prints the server's log when `/health` doesn't
  answer. A missing or wrong setting shows there.

`backend-release.yml` runs this workflow (`workflow_call`) before it publishes
an image for a `server-v*` tag; see [Deploy](deploy.md).
