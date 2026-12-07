# syntax=docker/dockerfile:1.7
#
# Multi-stage build producing a single image that serves both the iced
# wasm UI and the Axum API on one port.
#
# Build:
#   docker build -t poc:dev .                 (build context = ./poc)
# Run:
#   docker run --rm -p 3001:3001 -v poc-data:/data poc:dev
# Then open http://localhost:3001

ARG DEBIAN_RELEASE=trixie
ARG TRUNK_VERSION=0.22.2

# ──────────────────────────────────────────────────────────────────────
# ui-build: compile the iced frontend to wasm via trunk.
# ──────────────────────────────────────────────────────────────────────
FROM rust:1-${DEBIAN_RELEASE} AS ui-build
ARG TRUNK_VERSION
WORKDIR /src

# Pre-built trunk binary (avoids the long `cargo install trunk` and its
# MSRV bump) + wasm target.
RUN set -eux; \
    case "$(uname -m)" in \
      x86_64)  tgz="trunk-x86_64-unknown-linux-gnu.tar.gz" ;; \
      aarch64) tgz="trunk-aarch64-unknown-linux-gnu.tar.gz" ;; \
      *) echo "unsupported arch $(uname -m)" >&2; exit 1 ;; \
    esac; \
    curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/${tgz}" \
      | tar xz -C /usr/local/bin trunk; \
    chmod +x /usr/local/bin/trunk; \
    rustup target add wasm32-unknown-unknown

# Workspace manifests + both members' manifests must be present so cargo
# can resolve the workspace even while only the frontend is being built.
COPY Cargo.toml Cargo.lock ./
COPY backend/Cargo.toml backend/Cargo.toml
RUN mkdir -p backend/src && echo 'fn main() {}' > backend/src/main.rs
COPY frontend/ frontend/

WORKDIR /src/frontend
RUN trunk build --release

# ──────────────────────────────────────────────────────────────────────
# api-build: compile the Axum backend.
# ──────────────────────────────────────────────────────────────────────
FROM rust:1-${DEBIAN_RELEASE} AS api-build
WORKDIR /src

COPY Cargo.toml Cargo.lock ./
COPY frontend/Cargo.toml frontend/Cargo.toml
RUN mkdir -p frontend/src && echo 'fn main() {}' > frontend/src/main.rs
COPY backend/ backend/

RUN cargo build --release -p backend

# ──────────────────────────────────────────────────────────────────────
# runtime: minimal image with just the binary + UI assets.
# ──────────────────────────────────────────────────────────────────────
FROM debian:${DEBIAN_RELEASE}-slim AS runtime

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates libsqlite3-0 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --home-dir /app --create-home app \
 && mkdir -p /data \
 && chown app:app /data

COPY --from=api-build --chown=app:app /src/target/release/backend /app/backend
COPY --from=ui-build  --chown=app:app /src/frontend/dist          /app/ui

USER app
WORKDIR /app

ENV BACKEND_ADDR=0.0.0.0:3001 \
    UI_DIR=/app/ui \
    DATABASE_URL=sqlite:///data/messages.db?mode=rwc \
    RUST_LOG=backend=info,tower_http=info,sqlx=warn

EXPOSE 3001
VOLUME ["/data"]

ENTRYPOINT ["/app/backend"]
