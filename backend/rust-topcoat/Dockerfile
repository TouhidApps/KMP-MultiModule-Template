# syntax=docker/dockerfile:1

# ---- toolchain ---------------------------------------------------------------
# Rust plus CA certificates: build.rs downloads Tailwind (checksum-verified).
# Also the image of the compose `test` service.
FROM rust:1.99-slim-bookworm AS toolchain
WORKDIR /app
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/*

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
ENV HOST=0.0.0.0 PORT=3000
EXPOSE 3000
USER nonroot
ENTRYPOINT ["/server"]
