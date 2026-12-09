#!/usr/bin/env sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CONFIG=${LAVALINK_CONFIG:-"$ROOT/application.yml"}

exec "$ROOT/target/release/lavalink-rs" start --config "$CONFIG"
