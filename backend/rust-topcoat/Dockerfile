# syntax=docker/dockerfile:1

# ---- build -----------------------------------------------------------------
FROM rust:1.99-slim-bookworm AS build
WORKDIR /app

# Tailwind is downloaded by build.rs (checksum-verified); only CA certificates are needed.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/*

COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked --bin server \
 && cp target/release/server /server

# ---- run -------------------------------------------------------------------
# Distroless: no shell, no package manager, runs as non-root.
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /server /server
ENV HOST=0.0.0.0 PORT=3000
EXPOSE 3000
USER nonroot
ENTRYPOINT ["/server"]
