#!/usr/bin/env sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

echo "==> Installing Rust toolchain"
rustup show

echo "==> Formatting"
cargo fmt --all

echo "==> Checking"
cargo check --workspace --all-targets --locked

echo "==> Testing"
cargo test --workspace --locked

echo "==> Linting"
cargo clippy --workspace --all-targets --locked -- -D warnings

echo "==> Building release binary"
cargo build --release --locked

echo "Setup complete: $ROOT/target/release/lavalink-rs"
