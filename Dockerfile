FROM rust:1.100-bookworm AS builder

WORKDIR /build
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home lavalink

WORKDIR /app
COPY --from=builder /build/target/release/lavalink-rs /usr/local/bin/lavalink-rs
COPY application.yml /app/application.yml

RUN mkdir -p /app/plugins /app/logs \
    && chown -R lavalink:lavalink /app

USER lavalink
EXPOSE 2333
VOLUME ["/app/application.yml", "/app/plugins", "/app/logs"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl --fail --silent http://127.0.0.1:2333/health >/dev/null || exit 1

ENTRYPOINT ["lavalink-rs"]
CMD ["start", "--config", "/app/application.yml"]
