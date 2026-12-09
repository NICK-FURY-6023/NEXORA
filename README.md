# lavalink-rs

A Lavalink v4-compatible audio streaming node written in Rust. `lavalink-rs` serves the Lavalink v4 REST and WebSocket API on a single port, resolves tracks from YouTube, Twitch, SoundCloud, direct HTTP(S) URLs, and local files, and streams the resulting audio into a Discord voice channel over RTP.

## Features

- **Lavalink v4 REST + WebSocket API** on one port. HTTP routes under `/v4/...` and the control WebSocket at `/v4/websocket`.
- **Session and player management** with per-guild players, resumable sessions, idle cleanup, and Lavalink-compatible `TrackStartEvent` / `TrackEndEvent` / `TrackExceptionEvent` / `PlayerUpdate` / `PlayerKillEvent` frames.
- **Pure-Rust audio pipeline** — Symphonia decoding, Rubato resampling to 48 kHz, a Lavalink-compatible DSP filter chain, and `opus-pure` Opus encoding. No C toolchain is required to build.
- **Discord voice transport** — voice gateway handshake, UDP IP discovery, RTP packetisation, and XSalsa20-Poly1305 payload encryption.
- **Source managers** — `http`, `local`, `youtube`, `soundcloud`, `twitch`, `twitch-live`, `twitch-vod`, with automatic source detection from the identifier.
- **Security controls** — IP allowlist, Lavalink-style `Authorization` header (raw password or HTTP Basic), per-IP token-bucket rate limiting, SSRF-safe media fetching (DNS-resolved public-IP allowlist on every redirect hop), and local-file confinement to configured roots.
- **Prometheus metrics** exposed at `/metrics`.
- **Native plugin loading** — C ABI v1 shared libraries are discovered in the plugin directory at startup.
- **Configuration** — a single YAML file with environment-variable overrides for the values that change most often in deployments.

## Requirements

- Rust 1.88 or newer to build the crate (the repository's `rust-toolchain.toml` pins toolchain `1.100.0`, which is what CI uses).
- No C compiler, CMake, or `libopus`/`ffmpeg` installation is needed. The Opus codec is `opus-pure`, the decoder is `symphonia`, and TLS is `rustls` with the `ring` provider.
- A Discord bot token and application are required to actually join a voice channel; the node itself does not talk to the Discord REST API.

## Quick start

Build and run in one step:

```sh
cargo build --release
./target/release/lavalink-rs start --config application.yml
```

The node listens on `0.0.0.0:2333` by default and serves HTTP and the WebSocket on the same port.

Check that it is up:

```sh
curl http://127.0.0.1:2333/health
```

```json
{
  "status": "ok",
  "version": "0.1.0",
  "uptime": 4211,
  "sessions": 0,
  "players": 0
}
```

Validate a configuration file without starting the server:

```sh
cargo run -- validate --config application.yml
```

The CLI has two subcommands:

| Subcommand | Purpose |
| --- | --- |
| `start` | Load the configuration and run the node. `--config <path>`, default `application.yml`, also read from `LAVALINK_CONFIG`. |
| `validate` | Load and validate the configuration, print a confirmation, and exit. |

Running the binary with no subcommand is equivalent to `start --config application.yml`.

Set a password before exposing the node to anything other than localhost:

```sh
LAVALINK_SERVER_PASSWORD='replace-me' cargo run --release -- start --config application.yml
```

## Configuration reference

The configuration is a single YAML file. Every field is optional; omitted fields take the default shown below. Keys use `kebab-case`.

### `server`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `server.host` | string | `0.0.0.0` | Interface the HTTP/WS listener binds to. Must parse as an `IpAddr`. |
| `server.port` | integer | `2333` | Listener port. Must be non-zero. |
| `server.address` | string | `0.0.0.0` | Public address advertised to clients. |
| `server.password` | string | unset | Lavalink password. When set to a non-empty value, protected routes require a matching `Authorization` header. |
| `server.cors.allowed-origins` | list of strings | `["*"]` | CORS origins. `*` allows any origin. |
| `server.rate-limit.requests-per-minute` | integer | `120` | Sustained per-IP request rate for the token bucket. |
| `server.rate-limit.burst` | integer | `30` | Token-bucket capacity, i.e. the maximum instantaneous burst. |
| `server.max-players-per-ip` | integer | `100` | Parsed but **not enforced** by the current code. |
| `server.whitelist` | list of strings | `["127.0.0.1", "::1"]` | Client IP allowlist. An empty list allows every client. Entries must parse as `IpAddr`. |

### `lavalink.server`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `lavalink.server.default-volume` | integer | `100` | Initial player volume, `0`–`1000`. Out-of-range values fail validation. |
| `lavalink.server.opus-bitrate` | integer | `128` | Target Opus bitrate in kbit/s, `64`–`512`. Out-of-range values fail validation. |
| `lavalink.server.frame-buffer-duration-ms` | integer | `5000` | Capacity of the bounded PCM frame buffer, in milliseconds. Must be greater than zero. |
| `lavalink.server.player-timeout-ms` | integer | `30000` | Idle timeout for sessions and players, in milliseconds. |
| `lavalink.server.sources.youtube` | boolean | `true` | Register the YouTube source manager. |
| `lavalink.server.sources.http` | boolean | `true` | Register the direct HTTP(S) source manager. |
| `lavalink.server.sources.twitch` | boolean | `true` | Register the Twitch, Twitch live, and Twitch VOD source managers. |
| `lavalink.server.sources.soundcloud` | boolean | `true` | Register the SoundCloud source manager. |
| `lavalink.server.sources.local` | boolean | `true` | Register the local filesystem source manager. |
| `lavalink.server.sources.local-directories` | list of strings | `["."]` | Directories the local source may read from. Files outside these roots are denied. |
| `lavalink.server.plugins.directory` | string | `./plugins` | Directory scanned for native plugin shared libraries. |

### `plugins`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `plugins.youtube.enabled` | boolean | `false` | Parsed but **not consulted**; the YouTube source is gated by `lavalink.server.sources.youtube`. |
| `plugins.youtube.oauth.client-id` | string | `""` | OAuth client identifier for YouTube token refresh. |
| `plugins.youtube.oauth.client-secret` | string | `""` | OAuth client secret. |
| `plugins.youtube.oauth.refresh-token` | string | `""` | Long-lived refresh token. When non-empty, the YouTube source exchanges it for an access token and sends it as a bearer token. |

> The shipped `application.yml` nests the YouTube block under `lavalink.plugins.youtube`. The code reads the top-level `plugins.youtube.oauth` path, so the values in the shipped file are inert. Put OAuth credentials under the top-level `plugins` key for them to take effect.

### `logging`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `logging.level` | string | `INFO` | `tracing` filter directive, e.g. `debug`, `lavalink_rs=trace`. Invalid directives fall back to `info`. |
| `logging.json` | boolean | `false` | Emit JSON-formatted log lines instead of the human-readable format. |
| `logging.file.path` | string | `logs/lavalink-rs.log` | Parsed but **not consumed**; file logging is not implemented. |
| `logging.file.max-size` | string | `20MiB` | Parsed but **not consumed**. |
| `logging.file.max-files` | integer | `5` | Parsed but **not consumed**. |

### `metrics`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `metrics.enabled` | boolean | `true` | Master switch for metric collection. |
| `metrics.prometheus.enabled` | boolean | `true` | Expose the Prometheus text endpoint at `/metrics`. When either flag is `false`, `/metrics` returns `404`. |
| `metrics.sentry.dsn` | string | `""` | Parsed but **not consumed**; no Sentry client is wired up. |
| `metrics.sentry.environment` | string | `production` | Parsed but **not consumed**. |

### `audio`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `audio.decode.max-duration-seconds` | integer | `7200` | Parsed but **not enforced**. |
| `audio.decode.max-file-size-mib` | integer | `128` | Maximum media download size in MiB. Enforced against both `Content-Length` and the received body length. |
| `audio.resampling.interpolation` | string | `sinc` | One of `sinc`, `linear`, `cubic`, `nearest`. Note that `sinc` currently selects linear interpolation in the resampler. |
| `audio.resampling.quality` | integer | `16` | Sinc window length factor; the effective window is `max(quality, 2) * 16` taps, minimum 32. |

### `cluster`

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `cluster.enabled` | boolean | `false` | Parsed but **not enforced**; there is no Redis client and no cross-node session migration. |
| `cluster.redis-url` | string | `""` | Parsed but **not consumed**. |
| `cluster.node-id` | string | `""` | Stable node identifier. When empty, the node uses the local identifier `local`. |

### Environment variable overrides

Environment variables are applied after the YAML file is parsed and before validation.

| Variable | Overrides | Notes |
| --- | --- | --- |
| `LAVALINK_SERVER_HOST` | `server.host` | Always applied. |
| `LAVALINK_SERVER_PORT` | `server.port` | Applied only when the value parses as a `u16`; otherwise it is silently ignored. |
| `LAVALINK_SERVER_ADDRESS` | `server.address` | Always applied. |
| `LAVALINK_SERVER_PASSWORD` | `server.password` | An empty value clears the password and disables authentication. |
| `LAVALINK_LOG_LEVEL` | `logging.level` | Always applied. |
| `LAVALINK_SESSION_TIMEOUT_MS` | `lavalink.server.player-timeout-ms` | Applied only when the value parses as a `u64`. |
| `LAVALINK_DEFAULT_VOLUME` | `lavalink.server.default-volume` | Applied only when the value parses as a `u16`. |
| `LAVALINK_OPUS_BITRATE` | `lavalink.server.opus-bitrate` | Applied only when the value parses as a `u16`. |

Additional variables read outside the configuration system:

| Variable | Effect |
| --- | --- |
| `LAVALINK_CONFIG` | Default path for the `--config` CLI flag. |
| `LAVALINK_GIT_COMMIT` | Commit hash reported by `/v4/info`. Defaults to `unknown`. |
| `LAVALINK_GIT_BRANCH` | Branch name reported by `/v4/info`. Defaults to `main`. |
| `YOUTUBE_API_KEY` | InnerTube API key for the YouTube source. When unset, the key is scraped from the YouTube homepage. |
| `TWITCH_CLIENT_ID` | Client identifier for the Twitch GraphQL API. |
| `SOUNDCLOUD_CLIENT_ID` | Client identifier for the SoundCloud API. |

## REST API

The route table below is the complete set of routes the node registers.

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/version` | Node version, split into major/minor/patch/preRelease/build. Public. |
| GET | `/health` | Health snapshot: status, version, uptime, session and player counts. Public. |
| GET | `/metrics` | Prometheus text exposition. Returns `404` when metrics are disabled. |
| GET | `/v4/info` | Node capabilities, version, git info, source managers, plugins, and server settings. |
| GET | `/v4/loadtracks` | Load a track by `identifier` query parameter. |
| POST | `/v4/loadtracks` | Load a track with a JSON body. |
| GET | `/v4/decodetrack` | Decode one encoded track from the `encodedTrack` query parameter. |
| POST | `/v4/decodetrack` | Decode one encoded track from a JSON body. |
| POST | `/v4/decodetracks` | Decode a batch of encoded tracks. |
| GET | `/v4/sessions/{session_id}` | Session state: id, `resuming`, `timeout`. |
| PATCH | `/v4/sessions/{session_id}` | Update `resuming` and/or `timeout`. |
| DELETE | `/v4/sessions/{session_id}` | Destroy a session and all of its players. Returns `204`. |
| GET | `/v4/sessions/{session_id}/stats` | Aggregate session statistics. |
| GET | `/v4/sessions/{session_id}/players` | List the players in a session. |
| GET | `/v4/sessions/{session_id}/players/{guild_id}` | Read one player. |
| PATCH | `/v4/sessions/{session_id}/players/{guild_id}` | Update volume, filters, paused state, position, track, and user data. |
| DELETE | `/v4/sessions/{session_id}/players/{guild_id}` | Destroy one player. Returns `204`. |
| GET | `/v4/sessions/{session_id}/players/{guild_id}/stats` | Per-player statistics. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/play` | Start a track. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/connect` | Connect the player to a Discord voice channel. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/disconnect` | Disconnect from the voice channel and stop playback. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/destroy` | Destroy the player (alias of `DELETE` on the player). |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/stop` | Stop playback and clear the queue. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/pause` | Pause playback. The optional body `{"paused": false}` pauses; the default is `true`. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/resume` | Resume playback. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/seek` | Seek to a position in milliseconds. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/volume` | Set the volume, `0`–`1000`. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/filters` | Replace the filter chain. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/changeSlider` | Lavalink v3-compatible alias of the volume route. |
| GET | `/v4/websocket` | Upgrade to the Lavalink control WebSocket. |

### Authentication

Protected routes expect the password in the `Authorization` header. Both of these are accepted:

```sh
curl -H "Authorization: replace-me" http://127.0.0.1:2333/v4/info
curl -u "lavalink:replace-me" http://127.0.0.1:2333/v4/info
```

For `curl -u`, the password is the part after the first `:` in the decoded Basic credential. Password comparison is constant-time. `/health` and `/version` are public and never require the header; `OPTIONS` preflight requests skip the check as well.

### Error responses

Every error uses the Lavalink error envelope:

```json
{
  "error": {
    "severity": "common",
    "message": "session main was not found"
  }
}
```

`severity` is one of `common`, `suspicious`, or `fault`. An optional `cause` field carries the root cause when one is available. Note that the Lavalink v3 `type` field is not emitted by this node.

| Status | Cause |
| --- | --- |
| `400` | Invalid request: malformed JSON, bad identifier, unsupported encoded-track version, volume above `1000`, invalid session id. |
| `401` | Missing or incorrect `Authorization` header. |
| `403` | Client IP is not on the allowlist, or the client IP could not be determined. |
| `404` | Unknown session, unknown player, or a disabled `/metrics` endpoint. |
| `409` | Conflict with the current resource state. |
| `429` | Per-IP rate limit exceeded. |
| `500` | Internal failure or a Lavalink exception. |

A full machine-readable description lives in [`docs/openapi.yaml`](docs/openapi.yaml).

## WebSocket API

The control WebSocket is served at `/v4/websocket`. A client must identify before any other operation is accepted.

### Identify

```json
{
  "op": "identify",
  "serverId": "your-node-id",
  "sessionId": "main",
  "timeout": 60000,
  "resumed": false
}
```

`timeout` defaults to `60000` milliseconds. The node replies with a `ready` frame:

```json
{
  "op": "ready",
  "resumed": false,
  "sessionId": "main"
}
```

A `resume` operation with an unknown `sessionId` is answered with a `WebSocketClosedEvent` carrying code `4009` and the socket is closed. Any operation other than `identify`/`resume` sent before identification is answered with code `4001` and the socket is closed.

### Inbound operations

| `op` | Fields | Purpose |
| --- | --- | --- |
| `identify` | `serverId`, `sessionId`, `timeout`, `resumed` | Register the connection and bind it to a session. |
| `resume` | `sessionId`, `resumeKey` | Reattach to an existing session. Lookup is by `sessionId`; `resumeKey` is accepted but not validated. |
| `play` | `guildId`, `track` (alias `encodedTrack`), `volume`, `paused`, `position`, `endTime`, `userData` | Start a track. `endTime` is parsed but not applied. |
| `stop` | `guildId` | Stop playback and clear the current track. |
| `pause` | `guildId`, `paused` | Pause or resume. `paused` defaults to `true`. |
| `volume` | `guildId`, `volume` | Set the player volume, `0`–`1000`. |
| `seek` | `guildId`, `position` | Seek to a position in milliseconds. |
| `filters` | `guildId`, `filters` | Replace the filter chain. |
| `voice` | `guildId`, `channelId`, `sessionId`, `token`, `endpoint`, `userId` | Connect to Discord voice. |
| `voiceStateUpdate` | `guildId`, `channelId`, `selfMute`, `selfDeaf` | Update the local mute/deaf state. |
| `destroyPlayer` | `guildId` | Destroy the player and emit `PlayerKillEvent`. |

Snowflakes may be sent as JSON strings or JSON numbers; both are accepted.

Example:

```json
{
  "op": "play",
  "guildId": "123456789012345678",
  "track": "QAAA...base64...",
  "volume": 80,
  "paused": false
}
```

### Outbound frames

Every event frame carries `"op": "event"` and a `"type"` discriminator, except `playerUpdate`, which uses its own `op` and has no `type` field. `guildId` is always serialised as a string.

| `type` | Fields | Emitted when |
| --- | --- | --- |
| `TrackStartEvent` | `guildId`, `track` | A track starts playing. |
| `TrackEndEvent` | `guildId`, `reason` | A track ends. `reason` is one of `finished`, `loadFailed`, `stopped`, `replaced`, `cleanup`. |
| `TrackExceptionEvent` | `guildId`, `track`, `exception` | A track cannot be played, or a WebSocket operation fails. |
| `TrackStuckEvent` | `guildId`, `thresholdMs` | Defined by the protocol but never published by the current playback path. |
| `WebSocketClosedEvent` | `guildId`, `code`, `reason`, `byRemote` | Emitted by the WebSocket loop for protocol violations (`4001`, `4009`). The Discord voice path does not publish it. |
| `PlayerKillEvent` | `guildId` | A player is destroyed. |
| `playerUpdate` | `guildId`, `state`, `filters` | The player state changed. Sent as `"op": "playerUpdate"`. |

Example frames:

```json
{
  "op": "event",
  "type": "TrackStartEvent",
  "guildId": "123456789012345678",
  "track": {
    "encoded": "QAAA...base64...",
    "info": {
      "identifier": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
      "isStream": false,
      "title": "Example track",
      "author": "Example artist",
      "length": 213000,
      "isSeekable": true,
      "uri": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
      "sourceName": "youtube"
    },
    "pluginInfo": {
      "name": "youtube",
      "sourceName": "youtube"
    }
  }
}
```

```json
{
  "op": "event",
  "type": "TrackEndEvent",
  "guildId": "123456789012345678",
  "reason": "finished"
}
```

```json
{
  "op": "playerUpdate",
  "guildId": "123456789012345678",
  "state": {
    "track": null,
    "volume": 100,
    "position": 213000,
    "paused": false
  },
  "filters": {}
}
```

The node also sends a `stats` frame every five seconds:

```json
{
  "op": "stats",
  "uptime_ms": 42110,
  "playing_players": 1,
  "total_players": 1,
  "frames_sent": 10650,
  "frames_deferred": 0,
  "track_loads": 3,
  "average_track_load_ms": 412.5,
  "errors": 0
}
```

Note that the `stats` payload uses `snake_case` field names, unlike the `camelCase` used by the REST session statistics response.

## Building from source

```sh
git clone https://github.com/nexora/lavalink-rs
cd lavalink-rs
cargo build --release --locked
```

The release profile uses thin LTO, a single codegen unit, and symbol stripping.

Verify the build and the test suite:

```sh
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
```

## Docker

Build the image:

```sh
docker build -t lavalink-rs:local .
```

Run it with the repository's compose file:

```sh
LAVALINK_SERVER_PASSWORD=replace-me docker compose up -d
```

The compose file publishes port `2333`, mounts `application.yml` and `plugins/` read-only, and keeps logs in a named volume. The image itself runs as the non-root user `lavalink` (uid `10001`), declares a `HEALTHCHECK` against `/health`, and starts the node with `lavalink-rs start --config /app/application.yml`.

Kubernetes and systemd unit files are provided under `deployment/`.

## Project layout

```
.
├── application.yml              # Shipped default configuration
├── benches/
│   └── opus_encoding.rs         # Opus encoder throughput micro-benchmark
├── deployment/
│   ├── kubernetes.yaml
│   └── systemd/lavalink-rs.service
├── docs/
│   ├── architecture.md
│   ├── migration-v4.md
│   ├── openapi.yaml             # OpenAPI 3.0.3 description of the REST API
│   ├── performance.md
│   └── plugins.md
├── examples/
│   └── python_client.py
├── scripts/
│   ├── run.sh
│   └── setup.sh
├── src/
│   ├── api/
│   │   ├── mod.rs               # AppState: the shared application state
│   │   ├── server.rs            # Router, middleware stack, listener, shutdown
│   │   ├── rest/
│   │   │   ├── handlers.rs      # REST handlers
│   │   │   ├── middleware.rs    # Allowlist, authorization, rate limiting
│   │   │   ├── models.rs        # Request and response models
│   │   │   └── routes.rs        # Route table
│   │   └── ws/
│   │       ├── inbound.rs       # Inbound operation parsing
│   │       ├── outbound.rs      # ready / stats frames
│   │       ├── protocol.rs      # Identify and resume types
│   │       └── upgrade.rs       # WebSocket upgrade and event loop
│   ├── audio/
│   │   ├── decoder/             # Symphonia and Opus decoders
│   │   ├── encoder/opus.rs      # Opus encoder
│   │   ├── filters/             # DSP filter implementations
│   │   ├── pipeline.rs          # decode -> resample -> filter -> encode
│   │   ├── pipeline/buffer.rs   # Bounded PCM frame buffer
│   │   ├── pipeline/stages.rs   # Decode, filter, and encode stages
│   │   └── resampler.rs         # Rubato-based resampler
│   ├── config/                  # Layered YAML configuration
│   ├── events/                  # Event payloads, broadcaster, lifecycle hooks
│   ├── manager/                 # Node stats, Prometheus metrics, node registry
│   ├── plugin/                  # Plugin API, native loader, built-in plugins
│   ├── session/                 # Sessions, players, tracks, filters
│   ├── source/                  # Source managers and auto-detection
│   ├── util/                    # Auth, errors, validation, rate limiting, crypto
│   ├── voice/                   # Discord voice gateway, UDP, encryption, DAVE boundary
│   ├── lib.rs
│   ├── main.rs
│   └── playback.rs              # Playback orchestration and packet pacing
└── tests/                       # Integration tests
```

## Development

```sh
cargo fmt --all -- --check        # formatting check
cargo check --workspace --all-targets --locked
cargo test --workspace --locked   # unit and integration tests
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --release --locked
cargo bench                      # Opus encoder benchmark (harness = false)
```

`scripts/setup.sh` runs formatting, checking, testing, linting, and the release build in one go. CI runs the same sequence on push and pull requests using toolchain `1.100.0`.

The integration tests under `tests/` cover the REST surface, the WebSocket protocol flow, the track encoding codec, the audio primitives, and an end-to-end playback of a local WAV fixture.

## Documentation

| Document | Contents |
| --- | --- |
| [`docs/openapi.yaml`](docs/openapi.yaml) | OpenAPI 3.0.3 description of every REST route. |
| [`docs/architecture.md`](docs/architecture.md) | Module map, request flow, audio pipeline, voice state machine, plugin lifecycle. |
| [`docs/migration-v4.md`](docs/migration-v4.md) | Moving from a Lavalink v3 (Java) node to `lavalink-rs`. |
| [`docs/performance.md`](docs/performance.md) | Buffering, bitrate, filter cost, metrics, and profiling guidance. |
| [`docs/plugins.md`](docs/plugins.md) | Writing and loading a native plugin. |

## License

Apache License 2.0 — see [LICENSE](LICENSE).

## Status and limitations

`lavalink-rs` is an early implementation. The following capabilities are **not** implemented, and are documented here rather than advertised elsewhere:

- **DAVE / MLS end-to-end encryption.** `src/voice/dave.rs` defines the protocol version constant and a negotiation state machine, but `DaveSession::activate` returns `DaveError::NotImplemented`. The node is not DAVE interoperable.
- **Redis clustering and cross-node routing.** `cluster.*` is parsed and `NodeManager` can select the least-loaded node from an in-memory registry, but there is no Redis client and no session migration between nodes.
- **TLS termination.** The node speaks plain HTTP and `ws://`. TLS is expected to be terminated by a reverse proxy in front of it. `rustls` is only used for outbound HTTPS and the Discord voice gateway.
- **WASM plugins.** Only native shared libraries are loadable. There is no `wasmi` dependency and no WASM loader.
- **Dynamic plugin source and filter registration.** The native ABI v1 exposes a manifest and a command handler only. `PluginCapability::Source`, `Filter`, and `Metrics` are declared in the manifest format but not honoured by the loader, and `DynamicPlugin::on_event` is a no-op.
- **Queue and playlist APIs.** The player keeps an internal queue and the `LoadResult` enum can carry a playlist, but no REST or WebSocket route enqueues tracks and no source manager produces a playlist result.
- **Constant-memory streaming.** Media is downloaded and decoded into memory in full before packets are scheduled. The `FrameBuffer` bounds the retained PCM duration but is written and never drained during a run, so it saturates for long media.
- **Enforced configuration values.** `audio.decode.max-duration-seconds`, `server.max-players-per-ip`, `logging.file.*`, `metrics.sentry.*`, `plugins.youtube.enabled`, and `cluster.enabled` are parsed and validated as types but not acted upon by the running node.
- **`TrackStuckEvent` is never published**, and the `cpuUsage` and `memoryUsage` fields of the per-player statistics route are always `0.0` and `0`.
- **Incomplete request-field handling.** `restParams` (`seeksBack`, `noDecoding`, `decoderMode`), the `endTime` field of the `play` operation, and the `resumeKey` field of the `resume` operation are parsed but not applied.
- **Session statistics `uptime` is node-wide**, not per-session.
