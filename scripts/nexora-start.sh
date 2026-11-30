#!/usr/bin/env bash
# NEXORA — one-command launcher for a normal (non-developer) setup.
# Usage:  bash scripts/nexora-start.sh
#         bash scripts/nexora-start.sh --build     (force a fresh release build)
# Stop it with Ctrl+C. Everything it creates lives in ./data and ./deploy.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

BIN="$ROOT/target/release/nexora-server"
CONFIG="$ROOT/deploy/nexora.lowram.toml"
DATA="$ROOT/data"
PASSWORD_FILE="$DATA/password.txt"
HOST="${NEXORA_HOST:-127.0.0.1}"
PORT="${NEXORA_PORT:-8080}"
PREFERRED_GRPC="${NEXORA_GRPC_PORT:-9090}"
# gRPC is internal-only. If an older Nexora still holds the usual port, move to
# a free one instead of printing a scary bind error at a first-time user.
if (exec 3<>"/dev/tcp/127.0.0.1/$PREFERRED_GRPC") 2>/dev/null; then
  GRPC_PORT=19090
  echo "Note: internal port $PREFERRED_GRPC is busy; using $GRPC_PORT instead."
else
  GRPC_PORT="$PREFERRED_GRPC"
fi

echo "== NEXORA =="

# Fresh builds on a small machine: keep cargo to two jobs so RAM stays low.
if [[ "${1:-}" == "--build" || ! -x "$BIN" ]]; then
  echo "Building the Rust server (first time takes a few minutes)..."
  CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" cargo build --release -p nexora-server
fi

mkdir -p "$DATA/media"

# Password: explicit env > saved file > generated once and remembered.
PASSWORD="${NEXORA_SERVER_PASSWORD:-}"
if [[ -z "$PASSWORD" && -s "$PASSWORD_FILE" ]]; then
  PASSWORD="$(tr -d '\r\n' < "$PASSWORD_FILE")"
fi
if [[ -z "$PASSWORD" ]]; then
  umask 077
  if command -v openssl >/dev/null 2>&1; then
    PASSWORD="$(openssl rand -base64 32 | tr -dc 'A-Za-z0-9_-' | cut -c1-32)"
  else
    PASSWORD="$(LC_ALL=C od -An -N24 -tx1 /dev/urandom | tr -d ' \n' | cut -c1-32)"
  fi
  printf '%s\n' "$PASSWORD" > "$PASSWORD_FILE"
  chmod 600 "$PASSWORD_FILE"
  echo "First run: a password was created and saved in $PASSWORD_FILE"
fi

echo "Address : http://${HOST}:${PORT}"
echo "Password: stored in ${PASSWORD_FILE} (or taken from NEXORA_SERVER_PASSWORD)"
echo "Health  : curl -fsS http://${HOST}:${PORT}/health"
echo "Bot API : base URL http://${HOST}:${PORT}, send header Authorization: Bearer <password>"
echo "Lavalink-style routes: /version, /nexora/loadtracks, /nexora/websocket"
echo "Nexora-native routes : /api/v1/* and /ws/v1/sessions/*"
echo "Stop    : press Ctrl+C"
echo

export NEXORA_SERVER_PASSWORD="$PASSWORD"
exec "$BIN" \
  --config "$CONFIG" \
  --host "$HOST" \
  --port "$PORT" \
  --grpc-port "$GRPC_PORT" \
  --media-root "$DATA/media" \
  --session-snapshot "$DATA/sessions.json" \
  --log-filter "${NEXORA_LOG:-info}"
