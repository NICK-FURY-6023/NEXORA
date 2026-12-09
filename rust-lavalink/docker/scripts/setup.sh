#!/bin/bash
# Setup script for rust-lavalink

set -e

echo "Setting up rust-lavalink..."

# Check if Rust is installed
if ! command -v cargo &> /dev/null; then
    echo "Rust is not installed. Installing Rust..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
fi

# Check Rust version
RUST_VERSION=$(rustc --version)
echo "Rust version: $RUST_VERSION"

# Build the project
echo "Building rust-lavalink..."
cargo build --release

echo "Setup complete! Run with: ./target/release/rust-lavalink"