#!/usr/bin/env bash
# Starts the Axum backend and the iced wasm frontend (via trunk serve).
# Stopping either (or Ctrl-C) tears both down.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

BACKEND_ADDR="${BACKEND_ADDR:-127.0.0.1:3001}"
FRONTEND_ADDR="${FRONTEND_ADDR:-127.0.0.1:8090}"
LOG_DIR="$ROOT/.dev-logs"
mkdir -p "$LOG_DIR"
BACKEND_LOG="$LOG_DIR/backend.log"
FRONTEND_LOG="$LOG_DIR/frontend.log"

need() { command -v "$1" >/dev/null 2>&1 || { echo "[dev.sh] missing '$1'. ${2:-}"; exit 1; }; }
need cargo
need trunk    "Install with: cargo install trunk"
need curl
rustup target list --installed | grep -q wasm32-unknown-unknown \
  || { echo "[dev.sh] missing wasm32 target. Install with: rustup target add wasm32-unknown-unknown"; exit 1; }

BACKEND_PID=""
FRONTEND_PID=""
cleanup() {
  for pid in "$FRONTEND_PID" "$BACKEND_PID"; do
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
      echo "[dev.sh] stopping pid $pid"
      kill "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
  done
}
trap cleanup EXIT INT TERM

echo "[dev.sh] building backend…"
cargo build -q -p backend

echo "[dev.sh] starting backend on http://$BACKEND_ADDR (logs: $BACKEND_LOG)"
: > "$BACKEND_LOG"
RUST_LOG="${RUST_LOG:-backend=info,tower_http=info}" \
  cargo run -q -p backend >"$BACKEND_LOG" 2>&1 &
BACKEND_PID=$!

for i in {1..50}; do
  if curl -sf "http://$BACKEND_ADDR/health" >/dev/null; then
    echo "[dev.sh] backend is up"
    break
  fi
  if ! kill -0 "$BACKEND_PID" 2>/dev/null; then
    echo "[dev.sh] backend exited early — see $BACKEND_LOG"
    tail -n 60 "$BACKEND_LOG" || true
    exit 1
  fi
  sleep 0.2
  if [[ "$i" == "50" ]]; then
    echo "[dev.sh] backend did not become healthy in time — see $BACKEND_LOG"
    tail -n 60 "$BACKEND_LOG" || true
    exit 1
  fi
done

echo "[dev.sh] starting frontend (trunk serve) on http://$FRONTEND_ADDR (logs: $FRONTEND_LOG)"
: > "$FRONTEND_LOG"
IFS=: read -r TRUNK_ADDR TRUNK_PORT <<<"$FRONTEND_ADDR"
(
  cd "$ROOT/frontend"
  trunk serve --address "$TRUNK_ADDR" --port "$TRUNK_PORT" >"$FRONTEND_LOG" 2>&1
) &
FRONTEND_PID=$!

echo "[dev.sh] open http://$FRONTEND_ADDR in a browser"
echo "[dev.sh] Ctrl-C to stop both"
wait "$FRONTEND_PID"
