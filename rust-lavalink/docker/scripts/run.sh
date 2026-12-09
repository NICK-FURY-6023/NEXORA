#!/bin/bash
# Run script for rust-lavalink

set -e

CONFIG="${1:-application.yml}"

echo "Starting rust-lavalink with config: $CONFIG"

# Run the application
./target/release/rust-lavalink --config "$CONFIG"