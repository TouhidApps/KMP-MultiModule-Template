# Docker for the backend

Everything the Rust backend (`backend/rust-topcoat`) needs runs with Docker
Compose. Run the commands below from `backend/rust-topcoat/`.

## Services

| Service | Image | Port | Profile | What |
|---|---|---|---|---|
| `db` | `postgres:17-alpine` | 5432 | — | the database (user, password and database are all `app`) |
| `mail` | `axllent/mailpit` | 8025 (web), 1025 (SMTP) | — | catches every email: sign-in codes, reset links, notices |
| `server` | built from `Dockerfile` | 3000 | — | the admin panel, site and API |
| `s3` | `chrislusf/seaweedfs` | 8333 | `s3`, `test` | S3-compatible storage for uploads |
| `s3-setup` | `amazon/aws-cli` | — | `s3`, `test` | creates the `app-files` bucket, then exits |
| `test` | `Dockerfile` target `toolchain` | — | `test` | runs every test, PostgreSQL and S3 included |

Profiles keep optional services off: a plain `docker compose up` starts only
`db`, `mail` and `server`.

## Common tasks

```sh
# The whole app
docker compose up --build
#   http://localhost:3000   admin panel (SEED_ADMIN_* in docker-compose.yml)
#   http://localhost:8025   emails

# The app with uploads in S3 instead of the files-data volume:
# uncomment the S3 lines of `server` in docker-compose.yml, then
docker compose --profile s3 up --build

# Every test, with nothing installed but Docker
docker compose --profile test run --rm test

# Only the database and mail, to work with `cargo run` on the host
docker compose up -d db mail
cp .env.example .env          # once; then edit
set -a; source .env; set +a
cargo run -p app-web --bin server

# Tests on the host against the compose database
DATABASE_URL=postgres://app:app@localhost:5432/app \
  cargo test --workspace -- --include-ignored

# The admin panel on in-memory data (no Docker at all)
cargo run -p app-web --example preview
```

## Settings

`server` gets its settings from `environment:` in `docker-compose.yml`. An
optional `.env` next to it adds more (copy `.env.example`); the values in the
compose file always win, and `HOST`/`PORT` are fixed there so a `.env` made
for `cargo run` (`HOST=127.0.0.1`) still works in the container.

UAT and PROD deployments use their own files: `.env.uat.example` and
`.env.prod.example` list every setting. PROD refuses to start without the
required secrets (for example `FILES_SIGNING_KEY`).

## Data

| Volume | Holds |
|---|---|
| `db-data` | the PostgreSQL database |
| `files-data` | uploads when `FILES_STORAGE=local` (mounted at `/data/files`) |
| `s3-data` | the SeaweedFS bucket |
| `test-target`, `cargo-registry` | build caches of the `test` service |

`docker compose down` keeps the volumes. **`docker compose down -v` deletes
them all, the database included.** To clear only the test caches:
`docker volume rm rust-topcoat_test-target rust-topcoat_cargo-registry`.

## The image

`Dockerfile` has four stages:

1. `pg-dump`: PostgreSQL's `pg_dump` and its libraries, for
   [backups](../features/backups.md). Keep its version at or above your database's.
2. `toolchain`: Rust plus CA certificates (`build.rs` downloads Tailwind and
   checks its checksum). The `test` service uses this stage with the source
   mounted.
3. `build`: compiles the release `server` binary with cached cargo folders.
4. The final image: `gcr.io/distroless/cc-debian12:nonroot`, the binary, `pg_dump` and an
   empty `/data/files` owned by the runtime user. No shell, no package manager,
   not root.

Deploying a published image to UAT or PROD: [Deploy](deploy.md).

The server runs migrations on start and creates the first admin from
`SEED_ADMIN_*` when there is none. Background jobs run in the same process
(`JOB_WORKERS`, `docs/features/jobs.md`).

Push notifications need the environment's Firebase service account key.
Mount it read-only (for example as a Compose secret at
`/run/secrets/fcm.json`) and set `FCM_CREDENTIALS_FILE` to that path; never
bake it into the image or commit it. Without it, UAT only logs pushes and
PROD refuses to send (`docs/features/push.md`).

## Troubleshooting

- **Port already in use:** another PostgreSQL (5432) or the preview (3000) is
  running. Stop it, or change the left side of `ports:`.
- **`test` cannot reach S3:** `s3-setup` must finish first; it waits up to a
  minute for SeaweedFS. Run `docker compose --profile test logs s3-setup`.
- **Old schema after switching branches:** migrations only move forward. Reset
  the database with `docker compose down -v` (deletes all local data).
