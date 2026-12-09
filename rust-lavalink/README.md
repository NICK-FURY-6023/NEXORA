# rust-lavalink

A production-ready, Lavalink v4 compatible audio streaming node for Discord written in Rust.

## Features

- **Lavalink v4 API Compatible**: REST API and WebSocket control API fully compatible with Lavalink v4
- **Discord Voice Protocol**: Full Discord voice gateway implementation with DAVE encryption (XSalsa20-Poly1305)
- **Audio Pipeline**: Decoding (MP3, AAC, FLAC, OGG, WAV, Opus), Opus encoding, real-time filters
- **Audio Filters**: Equalizer, Timescale, Tremolo, Vibrato, Rotation, Channel Mix, Low Pass, Distortion, Compression
- **Audio Sources**: YouTube, SoundCloud, Twitch, HTTP/HTTPS, Local files
- **Session Management**: Isolated player sessions per guild with timeout support
- **Plugin System**: Dynamic plugin loading with lifecycle hooks
- **Metrics**: Prometheus metrics endpoint
- **Security**: Basic Auth, TLS 1.3, rate limiting, SSRF protection
- **Deployment**: Docker, Docker Compose, systemd, Kubernetes ready

## Architecture

```
┌─────────────────┐      ┌─────────────────┐
│   Discord Bot   │      │   Discord Bot   │
└────────┬────────┘      └────────┬────────┘
         │ WebSocket/REST          │ WebSocket/REST
         ▼                         ▼
┌─────────────────────────────────────────┐
│         rust-lavalink Node              │
│  ┌─────────────┐  ┌─────────────────┐   │
│  │ REST API    │  │ WebSocket API   │   │
│  └─────────────┘  └─────────────────┘   │
│  ┌─────────────┐  ┌─────────────────┐   │
│  │ Session Mgr │  │ Source Manager  │   │
│  └─────────────┘  └─────────────────┘   │
│  ┌─────────────┐  ┌─────────────────┐   │
│  │ Audio       │  │ Voice Gateway   │   │
│  │ Pipeline    │  │ (Discord DAVE)  │   │
│  └─────────────┘  └─────────────────┘   │
└─────────────────────────────────────────┘
```

## Quick Start

### 1. Clone and Build

```bash
git clone https://github.com/nexora/rust-lavalink.git
cd rust-lavalink
cargo build --release
```

### 2. Configure

Copy the default configuration and edit it:

```bash
cp application.yml application.yml
# Edit application.yml with your settings
```

### 3. Run

```bash
./target/release/rust-lavalink
```

Or with a custom config:

```bash
./target/release/rust-lavalink --config /path/to/config.yml
```

### 4. Validate Configuration

```bash
./target/release/rust-lavalink --validate --config application.yml
```

## Configuration

The configuration file is in YAML format, compatible with Lavalink v4's `application.yml`.

### Server Configuration

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `server.host` | string | `"0.0.0.0"` | Bind address |
| `server.port` | integer | `2333` | Bind port |
| `server.address` | string | `""` | Public address for clustering |
| `server.password` | string | `"youshallnotpass"` | Authentication password |
| `server.ssl.enabled` | bool | `false` | Enable SSL/TLS |
| `server.cors.enabled` | bool | `true` | Enable CORS |
| `server.rate-limit.enabled` | bool | `true` | Enable rate limiting |

### Lavalink Configuration

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `lavalink.sources.youtube` | bool | `true` | Enable YouTube source |
| `lavalink.sources.soundcloud` | bool | `true` | Enable SoundCloud source |
| `lavalink.sources.twitch` | bool | `true` | Enable Twitch source |
| `lavalink.sources.http` | bool | `true` | Enable HTTP source |
| `lavalink.sources.local` | bool | `true` | Enable local file source |

### Player Configuration

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `player.default-volume` | integer | `100` | Default volume (0-1000) |
| `player.opus-bitrate` | integer | `128` | Opus bitrate in kbps (64-512) |
| `player.frame-buffer-ms` | integer | `5000` | Frame buffer duration in ms |
| `player.player-timeout-seconds` | integer | `300` | Player timeout in seconds |

## REST API Endpoints

### System

| Method | Endpoint | Description |
|--------|----------|-------------|
| GET | `/version` | Version information |
| GET | `/v4/info` | Node information |

### Session Management

| Method | Endpoint | Description |
|--------|----------|-------------|
| GET | `/v4/sessions/{sessionId}` | Get session info |
| GET | `/v4/sessions/{sessionId}/stats` | Get session stats |
| GET | `/v4/sessions/{sessionId}/players` | List all players |
| GET | `/v4/sessions/{sessionId}/players/{guildId}` | Get player info |

### Player Control

| Method | Endpoint | Description |
|--------|----------|-------------|
| PATCH | `/v4/sessions/{sessionId}/players/{guildId}` | Update player (volume, filters) |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/connect` | Connect to voice channel |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/disconnect` | Disconnect from voice |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/destroy` | Destroy player |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/stop` | Stop playback |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/pause` | Pause playback |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/resume` | Resume playback |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/seek` | Seek to position |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/volume` | Update volume |
| POST | `/v4/sessions/{sessionId}/players/{guildId}/filters` | Update filters |

### Track Loading

| Method | Endpoint | Description |
|--------|----------|-------------|
| GET | `/v4/loadtracks?identifier={query}` | Load tracks |

## WebSocket API

Connect to `ws://host:port/v4/websocket` for real-time control.

### Client Identification

```json
{
  "op": "identify",
  "serverId": "node-1",
  "sessionId": "main",
  "timeout": 30000,
  "resumed": false
}
```

### Inbound Operations

| Op | Description |
|----|-------------|
| `play` | Start playing a track |
| `stop` | Stop playback |
| `pause` | Pause/resume playback |
| `volume` | Set volume |
| `seek` | Seek to position |
| `filters` | Update audio filters |
| `voice` | Update voice state |
| `destroyPlayer` | Destroy player |

### Outbound Events

| Event | Description |
|-------|-------------|
| `TrackStartEvent` | Track started playing |
| `TrackEndEvent` | Track ended |
| `TrackExceptionEvent` | Track error |
| `TrackStuckEvent` | Track stuck |
| `WebSocketClosedEvent` | WebSocket connection closed |
| `PlayerKillEvent` | Player killed |

## Docker Deployment

```bash
docker-compose up -d
```

## Development

### Run Tests

```bash
cargo test
```

### Run Clippy

```bash
cargo clippy -- -D warnings
```

### Format Code

```bash
cargo fmt
```

## Project Structure

```
rust-lavalink/
├── src/
│   ├── main.rs              # Entry point
│   ├── lib.rs               # Library root
│   ├── config/              # Configuration modules
│   ├── api/                 # REST & WebSocket API
│   ├── audio/               # Audio pipeline
│   ├── voice/               # Discord voice protocol
│   ├── source/              # Audio sources
│   ├── session/             # Session & player management
│   ├── events/              # Event system
│   ├── manager/             # Node & stats management
│   ├── plugin/              # Plugin system
│   ├── metrics/             # Prometheus metrics
│   └── util/                # Utilities (crypto, json, time)
├── tests/                   # Integration tests
├── docker/                  # Docker files
├── examples/                # Example configs and plugins
├── plugins/                 # Plugin directory
├── Cargo.toml
├── application.yml
└── README.md
```

## Performance

- Target: <50MB RAM per player
- Target: <5% CPU per player
- Supports 1000+ concurrent players per node
- Sub-100ms latency for player control operations
- Sub-200ms latency for track loading

## Security

- Basic Auth with constant-time comparison
- TLS 1.3 support
- Rate limiting (token bucket)
- IP whitelisting
- SSRF protection
- Input validation on all endpoints

## License

MIT License

## Migration from Lavalink v4

rust-lavalink is designed to be a drop-in replacement for Lavalink v4. All REST API endpoints and WebSocket operations are compatible. Configure your Discord bot to point to this node instead of your Lavalink v4 instance.

Key differences:
- Written in Rust (single binary, no JVM required)
- Lower memory and CPU usage
- Same API endpoints and WebSocket protocol
- Same configuration format (YAML)