# Deploying the backend

Roadmap step 9.3. How `backend/rust-topcoat` goes from a tag to a running UAT
or PROD server:
1. publish an image;
2. fill in the environment's settings;
3. run it behind `/health`;
4. update it with no downtime;
5. keep backups.

UAT and PROD are two separate deployments of the **same image**. Each has its
own database, secrets, Firebase key, sign-in client ids and domain. Only the
settings differ.

## What the server does on start

`/server` (the image's entry point) runs these steps in order. If any step
fails, it exits with an error and `/health` never answers:
1. reads and checks its settings;
2. connects to PostgreSQL;
3. **runs the pending migrations**;
4. creates the first admin from `SEED_ADMIN_*` if there is no admin yet;
5. starts the background jobs (`JOB_WORKERS`);
6. serves on `HOST:PORT`.

On `SIGTERM` (`docker stop`, a rolling update) it stops taking new
connections and gives requests in flight up to 30 seconds to finish.

`/health` answers `200 {"ok": true}` when the database answers, and
`503 {"ok": false}` otherwise. The image has no shell or curl, so the binary
checks itself: `/server healthcheck` asks `http://127.0.0.1:$PORT/health` and
exits 0 or 1. The image's `HEALTHCHECK` uses it.

## 1. Publish an image

`.github/workflows/backend-release.yml` publishes to GitHub Container
Registry:

```sh
# 1. Set the version in backend/rust-topcoat/Cargo.toml ([workspace.package] version = "0.2.0")
# 2. Commit, then tag that commit and push the tag
git tag server-v0.2.0
git push origin server-v0.2.0
```

- **Checks first:** the workflow runs every check of [backend CI](backend-ci.md):
  format, clippy, every test with PostgreSQL and S3, and the image smoke test.
  It refuses a tag that doesn't match `Cargo.toml`.
- **Tags:** it publishes three, for example:
  - `ghcr.io/<owner>/<repo>/server:0.2.0`, the exact version (deploy this one);
  - `:0.2`, the newest patch of 0.2;
  - `:sha-1a2b3c4`, the commit.
- **No `latest`:** a deploy always names the exact version, so a rollback is
  the previous version number.
- **What the image knows:** its version and commit appear under
  **Administration → System health**.
- **Access:** the package starts private. A server pulls it after
  `docker login ghcr.io` with a token that has `read:packages`. To publish
  somewhere else (Docker Hub, ECR, Artifact Registry), change the
  `login-action` and `images:` lines.

## 2. Settings per environment

Start from `backend/rust-topcoat/.env.uat.example` or `.env.prod.example`.
They list every setting the server reads; `crates/core/tests/env_examples_test.rs`
fails when a new setting is missing from them.

| | UAT | PROD |
|---|---|---|
| `APP_ENV` | `uat` | `prod` |
| `APP_BASE_URL` | the UAT address | required, `https://` |
| `DATABASE_URL` | its own database | its own database, never shared with UAT |
| `SMTP_URL`, `MAIL_FROM` | optional (emails go to the log) | required |
| `FILES_SIGNING_KEY` | optional | required, 32+ random characters: `openssl rand -base64 48` |
| `FILES_STORAGE` | `local` or `s3` | `s3` when more than one replica runs |
| `FCM_CREDENTIALS_FILE` | the UAT Firebase key (or none: pushes are only logged) | the PROD Firebase key (without it, sending is refused) |
| `GOOGLE_CLIENT_IDS`, `APPLE_CLIENT_IDS` | the UAT app's client ids | the PROD app's client ids |
| `TRUSTED_PROXIES` | the proxy's network | the proxy's network |
| `SEED_ADMIN_EMAIL`, `SEED_ADMIN_PASSWORD` | first start only | first start only, then remove |

- **Secrets:** keep them in the host's secret store or the platform's settings
  (GitHub environments, Fly secrets, a Kubernetes Secret), never in git.
  `deploy/.env` is git-ignored.
- **Different per environment:** every secret differs between UAT and PROD.
- **The KMP app:** its UAT build points at the UAT server
  (`config/uat/env.properties`) and its PROD build at PROD. See the
  `kmp-environments` skill.

## 3. One server with Docker Compose

`backend/rust-topcoat/deploy/` runs a published image behind Caddy, which
gets and renews the HTTPS certificate:

```sh
cd backend/rust-topcoat/deploy
cp ../.env.prod.example .env            # fill it in
docker login ghcr.io                    # a token with read:packages
export APP_IMAGE=ghcr.io/<owner>/<repo>/server:0.2.0 APP_DOMAIN=admin.example.com
docker compose up -d
docker compose ps                       # server: healthy
```

- **DNS:** point `APP_DOMAIN` at the host, and open ports 80 and 443.
- **Database:** PostgreSQL is not in this file. Use a managed database (it has
  its own backups and upgrades), or a separate host, and set `DATABASE_URL`.
- **Uploads:** they stay in the `files` volume with `FILES_STORAGE=local`.
- **Caddy:** it only sends traffic to replicas whose `/health` passes
  (`health_uri`), and retries a request on another replica for up to 10
  seconds.

## 4. Updating

### The simple way (a few seconds of downtime)

```sh
export APP_IMAGE=ghcr.io/<owner>/<repo>/server:0.3.0
docker compose pull server && docker compose up -d server
```

Compose stops the old container, starts the new one, which migrates, and
Caddy sends traffic once `/health` passes.

### Rolling, with no downtime

This needs two replicas and `FILES_STORAGE=s3`. Background jobs are safe on
any number of replicas: jobs are claimed with `SKIP LOCKED`, and each
scheduled run is queued once.

```sh
docker compose up -d --scale server=2           # once
export APP_IMAGE=ghcr.io/<owner>/<repo>/server:0.3.0
docker compose pull server
for old in $(docker compose ps -q server); do
  docker stop "$old" && docker rm "$old"        # SIGTERM: requests in flight finish
  docker compose up -d --no-deps --no-recreate --scale server=2 server   # a new replica on 0.3.0
  until [ "$(docker inspect -f '{{.State.Health.Status}}' \
      $(docker compose ps -q server | grep -v "$old" | tail -1))" = healthy ]; do sleep 2; done
done
```

One replica always serves, and Caddy skips a replica until its `/health`
passes. The `docker rollout` Compose plugin does the same in one command.

### Blue-green

Run the new version as a second project (`docker compose -p app-green up -d`
with the new `APP_IMAGE`). Wait until it is healthy, then point Caddy's
upstream at it and stop the old project. The two versions share the
database, so the migration rules below apply.

### On a platform

- **Kubernetes:**
  - a readiness probe `httpGet: {path: /health, port: 3000}`;
  - `terminationGracePeriodSeconds: 35`;
  - a `RollingUpdate` with `maxUnavailable: 0`;
  - a liveness probe on the same path with a larger `failureThreshold`.

  Kubernetes ignores the image's `HEALTHCHECK`.
- **Fly.io, Render, Railway, ECS, Cloud Run:** set the health check path to
  `/health` and port 3000; their rolling deploy then waits for it.

## 5. Migrations

- **When:** they run on start, before `/health` answers.
- **Several replicas:** each runs them under PostgreSQL's advisory lock, so
  only one applies them and the others wait.
- **A failed migration:** the new server exits and never turns healthy. With a
  rolling deploy the old replicas keep serving: fix it, then publish a new
  version.
- **Old and new together:** during a rolling or blue-green deploy, the old
  version runs on the new schema, so a migration must work for both.
  - **Expand:** add tables, columns with a default, and indexes.
  - **Then contract:** drop or rename only in a later release, once no
    running version uses the old name.
  - Never edit a migration that already ran in UAT or PROD; add a new one.
- **Rolling back:** there are no "down" migrations. You can roll back by
  deploying the previous image, which is safe as long as the new release's
  migrations only added things. Otherwise, restore a backup.
- **Order:** always deploy UAT first, then PROD with the same image.

## 6. Backups

- **What the server keeps:** a database backup every night with its own
  `pg_dump`, kept 14 days in file storage. See
  [Backups](../features/backups.md), which also covers the
  **Administration → Backups** page.
- **Store them off the server:** use `FILES_STORAGE=s3` in PROD. With `local`
  they sit on the server they would restore.
- **Managed databases:** a managed database's own point-in-time backups are
  better still. Then you can pause the `backups.run` job.
- **Uploads:** uploaded files are not in the database backup. Turn on
  versioning in the bucket.
- **Test a restore:** do one now and then, into a new database:
  `createdb app_restored && pg_restore --no-owner --exit-on-error --dbname=app_restored backup.dump`.

## First PROD deploy checklist

- [ ] UAT runs the same image version and was tested with the UAT app build
- [ ] PROD database, SMTP, S3 bucket (versioned), Firebase key and sign-in client ids exist, separate from UAT
- [ ] `.env` filled from `.env.prod.example`; `FILES_SIGNING_KEY` generated; `APP_BASE_URL` is `https://`
- [ ] `SEED_ADMIN_*` set for the first start, then removed (and the admin's password changed)
- [ ] `docker compose ps` shows `healthy`; `https://<domain>/health` answers `{"ok":true}`
- [ ] **Administration → System health** shows the version and commit you meant to deploy
- [ ] The first nightly backup succeeded (Administration → Backups), and one restore was tried
