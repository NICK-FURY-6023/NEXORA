# syntax=docker.io/docker/dockerfile:1

# Stage 1: Build
FROM rust:1.75-bookworm AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    libasound2-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy dependency files first for better caching
COPY Cargo.toml Cargo.lock* ./

# Create dummy source to build dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release

# Remove dummy source
RUN rm -rf src target/release/deps/rust_lavalink*

# Copy actual source
COPY src ./src
COPY application.yml ./

# Build the application
RUN cargo build --release

# Stage 2: Runtime
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    libasound2 \
    ffmpeg \
    && rm -rf /var/lib/apt/lists/ \
    && groupadd -r lavalink && useradd -r -g lavalink -s /bin/false lavalink

WORKDIR /app

# Copy the binary from builder
COPY --from=builder /app/target/release/rust-lavalink .

# Copy configuration
COPY --from=builder /app/application.yml .

# Create directories
RUN mkdir -p logs plugins && \
    chown -R lavalink:lavalink /app

USER lavalink

# Expose ports
EXPOSE 2333 8080

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -f http://localhost:2333/version || exit 1

# Run the application
CMD ["./rust-lavalink", "--config", "application.yml"]