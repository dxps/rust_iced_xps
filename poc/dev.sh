#!/usr/bin/env bash
#
# Starts the Axum backend and the iced wasm frontend (via trunk serve).
# All output is merged on stdout, each line prefixed with HH:MM:SS. The
# script's own lines carry only the time; subprocess lines are tagged:
#   [be]   backend (cargo + Axum)
#   [fe]   frontend (trunk serve)

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

BACKEND_ADDR="${BACKEND_ADDR:-127.0.0.1:3001}"
FRONTEND_ADDR="${FRONTEND_ADDR:-127.0.0.1:8090}"

# Colored tags when the terminal supports it.
if [[ -t 1 ]] && command -v tput >/dev/null 2>&1 && [[ "$(tput colors 2>/dev/null || echo 0)" -ge 8 ]]; then
  C_BE="$(tput setaf 3)"    # yellow
  C_FE="$(tput setaf 5)"    # magenta
  C_OFF="$(tput sgr0)"
else
  C_BE=""; C_FE=""; C_OFF=""
fi

# Prefix each incoming line with time + tag. Line-buffered.
prefix() {
  local color="$1" tag="$2" line
  while IFS= read -r line || [[ -n "$line" ]]; do
    printf '%s %s%s%s %s\n' "$(date +%H:%M:%S)" "$color" "$tag" "$C_OFF" "$line"
  done
}

say() {
  printf '%s %s\n' "$(date +%H:%M:%S)" "$*"
}

need() {
  command -v "$1" >/dev/null 2>&1 \
    || { say "missing '$1'. ${2:-}"; exit 1; }
}
need cargo
need trunk    "Install with: cargo install trunk"
need curl
rustup target list --installed | grep -q wasm32-unknown-unknown \
  || { say "missing wasm32 target. Install with: rustup target add wasm32-unknown-unknown"; exit 1; }

BACKEND_PID=""
FRONTEND_PID=""
cleaning=0
cleanup() {
  [[ "$cleaning" -eq 1 ]] && return
  cleaning=1
  for pid in "$FRONTEND_PID" "$BACKEND_PID"; do
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
      say "stopping pid $pid"
      # Also knock over any child processes (e.g. trunk's spawned cargo).
      pkill -TERM -P "$pid" 2>/dev/null || true
      kill -TERM "$pid" 2>/dev/null || true
    fi
  done
  wait 2>/dev/null || true
}
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM
trap cleanup EXIT

say "building backend …"
# Process substitution keeps the build in the foreground while routing its
# output through prefix().
cargo build -q -p backend > >(prefix "$C_BE" "[be]") 2>&1

say "starting backend on http://$BACKEND_ADDR"
# `> >(prefix …) 2>&1 &` makes $! the cargo PID (not a pipeline tail), so
# the trap can actually stop it. stdbuf keeps cargo line-buffered.
RUST_LOG="${RUST_LOG:-backend=info,tower_http=info}" \
  stdbuf -oL -eL cargo run -q -p backend > >(prefix "$C_BE" "[be]") 2>&1 &
BACKEND_PID=$!

for i in {1..50}; do
  if curl -sf "http://$BACKEND_ADDR/health" >/dev/null; then
    say "backend is up"
    break
  fi
  if ! kill -0 "$BACKEND_PID" 2>/dev/null; then
    say "backend exited early"
    exit 1
  fi
  sleep 0.2
  if [[ "$i" == "50" ]]; then
    say "backend did not become healthy in time"
    exit 1
  fi
done

say "starting frontend (trunk serve) on http://$FRONTEND_ADDR"
IFS=: read -r TRUNK_ADDR TRUNK_PORT <<<"$FRONTEND_ADDR"
(
  cd "$ROOT/frontend"
  exec stdbuf -oL -eL trunk serve --address "$TRUNK_ADDR" --port "$TRUNK_PORT"
) > >(prefix "$C_FE" "[fe]") 2>&1 &
FRONTEND_PID=$!

say "open http://$FRONTEND_ADDR in a browser"
say "Ctrl-C to stop both"
wait "$FRONTEND_PID"
