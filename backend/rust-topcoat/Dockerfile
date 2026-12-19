# syntax=docker/dockerfile:1

# ---- pg_dump ---------------------------------------------------------------
# For backups (docs/features/backups.md). pg_dump refuses a database server
# newer than itself: keep this at or above the version of your PostgreSQL.
FROM postgres:17-bookworm AS pg-dump
RUN apt-get update \
 && apt-get install -y --no-install-recommends patchelf \
 && mkdir -p /opt/postgres/bin /opt/postgres/lib \
 && cp /usr/lib/postgresql/17/bin/pg_dump /opt/postgres/bin/ \
 # Its libraries, without the C library: that one is in the runtime image.
 && ldd /opt/postgres/bin/pg_dump | awk '$3 ~ /^\// { print $3 }' \
    | grep -vE '/lib(c|m|dl|rt|pthread|resolv)\.so' \
    | xargs -I{} cp -L {} /opt/postgres/lib/ \
 && patchelf --force-rpath --set-rpath '$ORIGIN/../lib' /opt/postgres/bin/pg_dump

# ---- toolchain ---------------------------------------------------------------
# Rust plus CA certificates: build.rs downloads Tailwind (checksum-verified).
# Also the image of the compose `test` service.
FROM rust:1.99-slim-bookworm AS toolchain
WORKDIR /app
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/*
# The backup test runs it.
COPY --from=pg-dump /opt/postgres /opt/postgres
ENV PG_DUMP=/opt/postgres/bin/pg_dump

# ---- build -----------------------------------------------------------------
FROM toolchain AS build
COPY . .
# The commit on the System health page: --build-arg APP_COMMIT=$(git rev-parse HEAD)
ARG APP_COMMIT=
ENV APP_COMMIT=$APP_COMMIT
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked --bin server \
 && cp target/release/server /server \
 && mkdir -p /files

# ---- run -------------------------------------------------------------------
# Distroless: no shell, no package manager, runs as non-root.
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /server /server
# Uploads when FILES_STORAGE=local. Owned by the runtime user, so a new volume
# mounted here is writable.
COPY --from=build --chown=nonroot:nonroot /files /data/files
COPY --from=pg-dump /opt/postgres /opt/postgres
ENV HOST=0.0.0.0 PORT=3000 PG_DUMP=/opt/postgres/bin/pg_dump
EXPOSE 3000
USER nonroot
# No shell or curl here: the binary asks its own /health (docs/guides/deploy.md).
# Kubernetes ignores this; give it an httpGet probe on /health instead.
HEALTHCHECK --interval=10s --timeout=5s --start-period=60s --retries=3 \
    CMD ["/server", "healthcheck"]
ENTRYPOINT ["/server"]
