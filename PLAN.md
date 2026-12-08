# ROLE: You are a Senior Rust Systems Engineer with expertise in audio streaming, Discord protocols, and real-time network services.

# TASK: Build a complete, production-ready clone of Lavalink v4 (Java-based audio streaming node for Discord) in Rust. The project must be 100% feature-equivalent and API-compatible with Lavalink v4, including WebSocket-based control API, REST endpoints, audio pipeline, and Discord voice gateway handling.

# SCOPE: Build EVERYTHING from scratch - folder structure, modules, protocols, audio encoding/decoding, Discord voice protocol, filters, plugins, configuration system, REST API, WebSocket API, session management, and deployment setup.

# ARCHITECTURE REQUIREMENTS:

## 1. Core System Architecture
- Standalone audio streaming node (separate process from Discord bot)
- Multi-guild support: single node handles 1000+ concurrent guilds
- WebSocket-based real-time control API (Lavalink protocol compatible)
- REST API for player control, track loading, and session management
- Session-based architecture: each guild gets isolated player session
- Player lifecycle management: create, destroy, pause, resume, move, destroy
- Event system: real-time events for track end, exception, player pause/resume, WebSocket close/kill

## 2. Full Folder & Module Structure (MUST IMPLEMENT EXACTLY)

rust-lavalink/ ├── Cargo.toml ├── application.yml (configuration file) ├── src/ │ ├── main.rs │ ├── lib.rs │ ├── config/ │ │ ├── mod.rs │ │ ├── server.rs (server.host, server.port, server.password, server.address) │ │ ├── plugins.rs (plugin loading, youtube-oauth, plugins.youtube.enabled) │ │ ├── lavalink.rs (lavalink.server.sources.youtube, lavalink.server.sources.http, lavalink.server.sources.twitch) │ │ ├── metrics.rs (sentry, sentry.dsn, sentry.environment) │ │ └── logging.rs (logging.file, logging.logback, file.timeout, file.max-size) │ ├── api/ │ │ ├── mod.rs │ │ ├── rest/ │ │ │ ├── mod.rs │ │ │ ├── routes.rs (GET/POST/PUT/PATCH/DELETE endpoints) │ │ │ ├── handlers.rs (player operations, session management) │ │ │ ├── models.rs (request/response JSON models) │ │ │ └── middleware.rs (auth middleware, rate limiting) │ │ └── ws/ │ │ ├── mod.rs │ │ ├── upgrade.rs (WebSocket upgrade handler) │ │ ├── protocol.rs (client identification, versioning, resume key) │ │ ├── inbound.rs (operation parsing, voice update, play, stop, pause, volume percent, volume, seek, state, etc.) │ │ └── outbound.rs (event dispatch: TrackStartEvent, TrackEndEvent, TrackExceptionEvent, TrackStuckEvent, TrackExceptionEvent, WebSocketClosedEvent, PlayerKillEvent) │ ├── audio/ │ │ ├── mod.rs │ │ ├── pipeline.rs (decode → decode → filter → encode → send) │ │ ├── pipeline/stages.rs (decode stage, filter stage, encode stage) │ │ ├── pipeline/buffer.rs (frame buffer manager, 5000ms buffer) │ │ ├── decoder/ │ │ │ ├── mod.rs │ │ │ ├── ffmpeg.rs (FFmpeg wrapper for audio decoding: MP3, AAC, FLAC, OGG, WAV, etc.) │ │ │ ├── opus.rs (Opus encoder using libopus/cirrus crate, encoding quality level 10) │ │ │ └── resampler.rs (high-precision resampling using cubeb or rodio) │ │ ├── filters/ │ │ │ ├── mod.rs │ │ │ ├── equalizer.rs (5-band parametric EQ implementation) │ │ │ ├── timescale.rs (pitch shift, rate, speed without pitch change) │ │ │ ├── tremolo.rs (tremolo effect with frequency + depth) │ │ │ ├── vibrato.rs (vibrato effect) │ │ │ ├── distortion.rs (distortion filter chain) │ │ │ ├── channel_mix.rs (audio channel mixing: mono, stereo, karaoke) │ │ │ ├── low_pass.rs (low pass filter) │ │ │ ├── rotation.rs (rotational speaker effect) │ │ │ └── compression.rs (dynamic range compression) │ │ └── volume.rs (volume control, 1000% max) │ ├── voice/ │ │ ├── mod.rs │ │ ├── discord.rs (Discord voice gateway client) │ │ ├── udp.rs (UDP socket for audio packet sending) │ │ ├── udp/send.rs (audio packet sender, 50 packets/sec timing) | │ ├── encryption.rs (Discord voice encryption: AEAD_XSALSA20_POLY1305, DAVE protocol end-to-end encryption) │ │ �select.rs (Voice state update: channel_id, self_mute, self_deaf, self_video, suppress, session_id, token, endpoint_port) | │ ├── select.rs (endpoint resolution via Discord Gateway) | │ └── protocol.rs (Discord voice WebSocket protocol: identify, resume, select_protocol, select_protocol_ack, ready, heartbeat_ack, client_disconnect, heartbeat, resume, resumed, hello, session_description, session_description) | ├── source/ │ │ ├── mod.rs │ │ ├── manager.rs (source manager: auto-select source based on URL/identifier) │ │ ├── youtube.rs (YouTube source: API v3 integration, signature deciphering, stream extraction) | │ ├── soundcloud.rs (SoundCloud source: API integration, stream extraction) | │ ├── local.rs (local file source: MP3, AAC, FLAC, OGG, etc.) | │ ├── http.rs (HTTP/HTTPS direct stream source, supports Range requests) | │ ├── twitch.rs (Twitch source: GQL API integration, stream extraction) | │ ├── twitch_live.rs (Twitch live stream handling) | │ ├── twitch_vod.rs (Twitch VOD source) | │ ├── stream.rs (generic stream source with metadata) | │ └── manager.rs (source auto-detection from identifier) | ├── session/ | │ ├── mod.rs | │ ├── manager.rs (session manager: create, get, destroy sessions) | │ ├── player.rs (player state: guild_id, voice_state, volume, filters, track, position, paused) | │ ├── track.rs (track data: encoded, identifier, uri, author, duration, source_name, plugin_info) | │ └── event.rs (event dispatch system) | ├── events/ | │ ├── mod.rs | │ ├── dispatcher.rs (event dispatcher: broadcast events to WebSocket clients) | │ ├── types.rs (all event types with exact Lavalink v4 JSON schema) | │ └── handler.rs (event handlers: track_end, track_start, track_exception, track_stuck, etc.) | ├── manager/ | │ ├── mod.rs | │ ├── node.rs (node manager for multi-node setups: load balancing, failover) | │ ├── stats.rs (node stats: playing_players, uptime, frames_sent, frames_deferred, playing_players) | │ └── player.rs (global player registry) | ├── util/ | │ ├── mod.rs | │ ├── json.rs (JSON serialization/deserialization matching Lavalink v4 schema exactly) | │ ├── crypto.rs (crypto utilities: AES, SHA, base64) | │ ├── time.rs (time utilities, position tracking) | │ └── error.rs (error types with exact Lavalink schema: severity, message, exception) | └── plugin/ | ├── mod.rs | ├── loader.rs (dynamic plugin loading using libloading or WASM) | ├── api.rs (plugin API: source registration, command handling, event hooks) | └── builtin.rs (built-in sources: youtube, soundcloud, twitch, etc.) |── tests/ │ ├── api_test.rs (REST API endpoint tests) │ ├── ws_test.rs (WebSocket protocol tests) │ ├── audio_test.rs (audio pipeline tests) │ └── integration_test.rs (full integration: load track → play → filters → end) └── docker/ ├── Dockerfile ├── docker-compose.yml └── scripts/ ├── setup.sh └── run.sh
## Core Requirements:

### 1. Architecture & Protocol
- Standalone audio node (NOT a Discord bot client)
- REST API server (HTTP/WebSocket hybrid)
- Discord Voice Gateway protocol implementation
- DAVE (Discord Audio Voice Encryption) protocol support
- Audio source: URL-based streaming, local files, YouTube, Twitch, SoundCloud, Spotify (via plugins)
- Lavalink v4 compatible REST API endpoints (full compatibility)
- Session-based player management
- Multi-guild, multi-player support per node

### 2. REST API Endpoints (Lavalink v4 Compatible)
Implement all these endpoints with exact same request/response format:

**Player Management:**
- GET /v4/sessions/{sessionId} - Get session info
- GET /v4/sessions/{sessionId}/stats - Get session stats
- GET /v4/sessions/{sessionId}/players - List all players
- GET /v4/sessions/{sessionId}/players/{guildId} - Get specific player
- GET /v4/sessions/{sessionId}/players/{guildId}/stats - Player stats

**Player Control:**
- PATCH /v4/sessions/{sessionId}/players/{guildId} - Update player (volume, filters, etc)
- POST /v4/sessions/{sessionId}/players/{guildId}/connect - Connect to voice channel
- POST /v4/sessions/{sessionId}/players/{guildId}/disconnect - Disconnect from voice
- POST /v4/sessions/{sessionId}/players/{guildId}/destroy - Destroy player
- POST /v4/sessions/{sessionId}/players/{guildId}/changeSlider (deprecated but keep for compat)

**Track Management:**
- POST /v4/sessions/{sessionId}/players/{guildId}/stop - Stop playback
- POST /v4/sessions/{sessionId}/players/{guildId}/pause - Pause playback
- POST /v4/sessions/{sessionId}/players/{guildId}/resume - Resume playback
- POST /v4/sessions/{sessionId}/players/{guildId}/seek - Seek to position
- POST /v4/sessions/{sessionId}/players/{guildId}/volume - Update volume
- POST /v4/sessions/{sessionId}/players/{guildId}/filters - Update filters

**Load Tracks:**
- GET /v4/loadtracks?identifier={query} - Load tracks (search/stream)

**System:**
- GET /version - Version info
- GET /v4/info - Node info (resumable, session timeout, etc)

### 3. WebSocket Events (Real-time)
Implement event publishing for:
- TrackStartEvent, TrackEndEvent, TrackStuckEvent, TrackExceptionEvent
- PlayerUpdateEvent (volume, filters, position changes)
- WebSocket message format must be Lavalink v4 compatible

### 4. Audio Pipeline
- Opus encoding (libopus, 48kHz, stereo, bitrate configurable 64-512kbps)
- Audio decoding: MP3, AAC, FLAC, ALAC, WAV, OGG Vorbis, Opus native
- PCM conversion pipeline
- Real-time audio filters:
  * Volume boost/cut
  * Equalizer (2-band, 5-band, 15-band - Lavalink compatible)
  * Timescale (speed/pitch/tempo)
  * Tremolo
  * Vibrato
  * Rotation
  * Ringtone (ring effect)
  * Distortion
  * Karaoke
  * Low-pass / High-pass filters
  * Channel mixer (mono/stereo)
  * Compression/Limiter
  * 8D audio effect
  * Reverse audio
  * Custom filter chains

- Audio resampling (high-quality, configurable interpolation)
- Frame buffering (configurable, default 5000ms)
- Non-allocating frame buffers for immediate filter feedback
- Zero-copy audio pipeline where possible

### 5. Source Handlers
- **HTTP/HTTPS Stream Handler**: Direct URL streaming with range requests, gzip support
- **Local File Handler**: MP3, FLAC, etc with metadata reading (FFmpeg/lofty crate)
- **YouTube Plugin System**: 
  * Signature deciphering (yt-cipher compatible)
  * Multi-client fallback (Music, Android, iOS, TV, Web)
  * OAuth2 authentication support
  * Rate limit handling with exponential backoff
  * Plugin interface for custom source handlers

- **Twitch**: Stream extraction with HLS support
- **SoundCloud**: Stream URL extraction
- **Spotify**: Metadata via Web API, audio via plugins (requires SDK)

### 6. Discord Voice Protocol
- Voice Gateway WebSocket connection
- IP discovery, UDP endpoint selection
- UDP audio transmission with AEAD/XTCP header
- Discord DAVE protocol (end-to-end encryption)
- Voice state updates
- Speaking payload handling
- Opus packet scheduling
- Redis/sentinel for voice state (optional, for clustering)

### 7. Configuration
- YAML configuration file (Lavalink v4 format)
- Environment variable overrides
- Hot-reload configuration support
- Server configuration:
  * host, port, address
  * Password authentication (Basic Auth)
  * SSL/TLS support (Let's Encrypt auto-renewal)
  * CORS configuration
  * Rate limiting per IP
  * Max players per IP
- Lavalink server config:
  * plugins block
  * logging levels
  * metrics (Prometheus)
  * sentry (optional)
- Player defaults:
  * default volume, opus encoding bitrate
  * frame buffer duration
  * player timeout

### 8. Plugin System
- Dynamic plugin loading (WASM or dynamic library)
- Plugin lifecycle hooks:
  * onPluginLoad, onPluginEnable, onPluginDisable
  * onServerStarted, onServerStopped
  * onPlayerCreate, onPlayerDestroy
  * onTrackStart, onTrackEnd, onTrackException, onTrackStuck
  * onTrackStuckThreshold
- Source loading plugin interface
- Filter plugin interface
- Event listener plugins
- Example plugins to implement:
  * YouTube source plugin
  * Twitch source plugin
  * Local file plugin
  * Metrics plugin (Prometheus)

### 9. Metrics & Observability
- Prometheus metrics endpoint (/metrics)
- Key metrics:
  * Active players count
  * Active sessions count
  * CPU usage per player
  * Memory usage
  * Network I/O (bytes sent/received per player)
  * Track load times
  * Filter operations count
  * Error counts by type
- OpenTelemetry tracing support
- Structured logging (JSON format)
- Log levels: TRACE, DEBUG, INFO, WARN, ERROR
- Request/response logging (optional)

### 10. Performance Requirements
- Async runtime: tokio (multi-threaded)
- Zero-copy where possible
- Minimal allocations in hot paths
- Audio thread priority (real-time scheduling)
- Frame buffer management with backpressure
- Connection pooling for HTTP sources
- Memory efficient (target <50MB RAM per player)
- CPU efficient (target <5% CPU per player on modern hardware)
- Support for 1000+ concurrent players per node
- Sub-100ms latency for player control operations
- Sub-200ms latency for track loading
- Graceful shutdown (drain connections, finish playback)

### 11. Security
- Basic Auth (username:password) with constant-time comparison
- TLS 1.3 support
- Rate limiting (token bucket algorithm)
- IP whitelisting
- Input validation on all endpoints
- Sanitize track identifiers
- Prevent SSRF in URL loading
- Secure random session IDs
- Optional Discord token validation (for bot integration)

### 12. Session Management
- Session-based player grouping
- Default session ID: "main"
- Custom session IDs via Authorization header
- Session timeout (configurable, default 30s)
- Player resume support (store paused players)
- Session stats tracking
- Session destroy on timeout

### 13. Cluster Support (Optional but implement interface)
- Session sharing via Redis
- Player state serialization
- Node discovery
- Load balancing metrics
- Cross-node player migration (future-ready)

### 14. CLI & Deployment
- CLI binary with subcommands:
  * lavalink-rs start --config config.yml
  * lavalink-rs --version
  * lavalink-rs validate --config config.yml
- Docker support:
  * Multi-stage Dockerfile
  * Alpine-based image (minimal size)
  * Non-root user
  * Health check endpoint
  * Volume mounts for config and plugins
- Docker Compose example
- Systemd service file
- Kubernetes deployment manifests (optional)

### 15. Documentation
- README.md with:
  * Quick start guide
  * Configuration reference
  * API documentation
  * Plugin development guide
  * Architecture diagram
- OpenAPI/Swagger spec for REST API
- Example client implementations (Rust, Python, JavaScript)
- Migration guide from Lavalink v4
- Performance tuning guide

## Technical Stack:
- Rust (latest stable, 2021 edition)
- tokio async runtime
- axum or actix-web for HTTP server
- tokio-tungstenite for WebSocket
- symphonia for audio decoding
- rodio or cpal for audio (if needed)
- opus/opus3 for encoding
- lofty for metadata reading
- reqwest for HTTP client
- serde for serialization
- tracing for logging
- prometheus for metrics
- config for YAML parsing
- clap for CLI

## Code Quality Requirements:
- 80%+ test coverage
- Unit tests for all modules
- Integration tests for API endpoints
- Async test support with tokio::test
- Property-based testing for audio pipeline
- Fuzzing for input parsing
- No unsafe code unless absolutely necessary (documented)
- clippy warnings must be clean
- rustfmt formatted
- GitHub Actions CI (test, clippy, fmt, build)
- Semantic versioning
- CHANGELOG.md

## Project Structure:
```
lavalink-rs/
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── api/
│   │   ├── mod.rs
│   │   ├── routes.rs
│   │   ├── handlers/
│   │   └── middleware/
│   ├── audio/
│   │   ├── mod.rs
│   │   ├── decoder/
│   │   ├── encoder/
│   │   ├── filters/
│   │   ├── pipeline.rs
│   │   └── buffer.rs
│   ├── voice/
│   │   ├── mod.rs
│   │   ├── gateway.rs
│   │   ├── udp.rs
│   │   ├── dave.rs
│   │   └── protocol.rs
│   ├── player/
│   │   ├── mod.rs
│   │   ├── manager.rs
│   │   ├── session.rs
│   │   └── state.rs
│   ├── source/
│   │   ├── mod.rs
│   │   ├── http.rs
│   │   ├── youtube.rs
│   │   ├── twitch.rs
│   │   ├── soundcloud.rs
│   │   └── local.rs
│   ├── config/
│   │   ├── mod.rs
│   │   ├── server.rs
│   │   ├── player.rs
│   │   └── plugins.rs
│   ├── plugin/
│   │   ├── mod.rs
│   │   ├── loader.rs
│   │   └── hooks.rs
│   ├── metrics/
│   │   ├── mod.rs
│   │   └── prometheus.rs
│   └── utils/
│       ├── mod.rs
│       ├── auth.rs
│       ├── ratelimit.rs
│       └── validation.rs
├── tests/
│   ├── api_tests.rs
│   ├── audio_tests.rs
│   └── integration/
├── examples/
│   ├── config.yml
│   └── plugins/
├── plugins/
│   └── .gitkeep
├── Cargo.toml
├── README.md
├── CHANGELOG.md
├── LICENSE
├── Dockerfile
├── docker-compose.yml
└── .github/
    └── workflows/
        └── ci.yml
```

## Deliverables:
1. Complete Rust source code with all modules
2. Working build with cargo build --release
3. Full test suite (unit + integration)
4. Docker setup
5. Documentation
6. Example configuration
7. Performance benchmarks
8. Migration notes from Lavalink v4

Start with the project structure and Cargo.toml, then implement module by module with tests for each.
```

---

Yeh prompt bilkul comprehensive hai aur isme sab kuch hai:
- **Exact API compatibility** - Lavalink v4 ke endpoints same rahenge
- **Full audio pipeline** - Decoding, encoding, filters sab
- **Discord voice protocol** - DAVE encryption included
- **Plugin system** - Extensible architecture
- **Production-ready** - Metrics, security, deployment sab

Aap is prompt ko kisi bhi AI coding assistant mein paste kar sakte hain ya developer ko de sakte hain.Bhai, aap chahte ho ki ek **Lavalink ka full clone Rust mein banao** - sab kuch, folder structure, protocol, features, A to Z. Toh main aapko ek **detailed prompt** likh deta hoon jo aap kisi bhi AI tool mein paste kar sakte ho ya khud developer ko de sakte ho.

---

## **BEST PROMPT FOR LAVALINK CLONE IN RUST**

```text
# ROLE: You are a Senior Rust Systems Engineer with expertise in audio streaming, Discord protocols, and real-time network services.

# TASK: Build a complete, production-ready clone of Lavalink v4 (Java-based audio streaming node for Discord) in Rust. The project must be 100% feature-equivalent and API-compatible with Lavalink v4, including WebSocket-based control API, REST endpoints, audio pipeline, and Discord voice gateway handling.

# SCOPE: Build EVERYTHING from scratch - folder structure, modules, protocols, audio encoding/decoding, Discord voice protocol, filters, plugins, configuration system, REST API, WebSocket API, session management, and deployment setup.

# ARCHITECTURE REQUIREMENTS:

## 1. Core System Architecture
- Standalone audio streaming node (separate process from Discord bot)
- Multi-guild support: single node handles 1000+ concurrent guilds
- WebSocket-based real-time control API (Lavalink protocol compatible)
- REST API for player control, track loading, and session management
- Session-based architecture: each guild gets isolated player session
- Player lifecycle management: create, destroy, pause, resume, move, destroy
- Event system: real-time events for track end, exception, player pause/resume, WebSocket close/kill

## 2. Full Folder & Module Structure (MUST IMPLEMENT EXACTLY)
```

rust-lavalink/
├── Cargo.toml
├── application.yml (configuration file)
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── config/
│   │   ├── mod.rs
│   │   ├── server.rs (server.host, server.port, server.password, server.address)
│   │   ├── plugins.rs (plugin loading, youtube-oauth, plugins.youtube.enabled)
│   │   ├── lavalink.rs (lavalink.server.sources.youtube, lavalink.server.sources.http, lavalink.server.sources.twitch)
│   │   ├── metrics.rs (sentry, sentry.dsn, sentry.environment)
│   │   └── logging.rs (logging.file, logging.logback, file.timeout, file.max-size)
│   ├── api/
│   │   ├── mod.rs
│   │   ├── rest/
│   │   │   ├── mod.rs
│   │   │   ├── routes.rs (GET/POST/PUT/PATCH/DELETE endpoints)
│   │   │   ├── handlers.rs (player operations, session management)
│   │   │   ├── models.rs (request/response JSON models)
│   │   │   └── middleware.rs (auth middleware, rate limiting)
│   │   └── ws/
│   │       ├── mod.rs
│   │       ├── upgrade.rs (WebSocket upgrade handler)
│   │       ├── protocol.rs (client identification, versioning, resume key)
│   │       ├── inbound.rs (operation parsing, voice update, play, stop, pause, volume percent, volume, seek, state, etc.)
│   │       └── outbound.rs (event dispatch: TrackStartEvent, TrackEndEvent, TrackExceptionEvent, TrackStuckEvent, TrackExceptionEvent, WebSocketClosedEvent, PlayerKillEvent)
│   ├── audio/
│   │   ├── mod.rs
│   │   ├── pipeline.rs (decode → decode → filter → encode → send)
│   │   ├── pipeline/stages.rs (decode stage, filter stage, encode stage)
│   │   ├── pipeline/buffer.rs (frame buffer manager, 5000ms buffer)
│   │   ├── decoder/
│   │   │   ├── mod.rs
│   │   │   ├── ffmpeg.rs (FFmpeg wrapper for audio decoding: MP3, AAC, FLAC, OGG, WAV, etc.)
│   │   │   ├── opus.rs (Opus encoder using libopus/cirrus crate, encoding quality level 10)
│   │   │   └── resampler.rs (high-precision resampling using cubeb or rodio)
│   │   ├── filters/
│   │   │   ├── mod.rs
│   │   │   ├── equalizer.rs (5-band parametric EQ implementation)
│   │   │   ├── timescale.rs (pitch shift, rate, speed without pitch change)
│   │   │   ├── tremolo.rs (tremolo effect with frequency + depth)
│   │   │   ├── vibrato.rs (vibrato effect)
│   │   │   ├── distortion.rs (distortion filter chain)
│   │   │   ├── channel_mix.rs (audio channel mixing: mono, stereo, karaoke)
│   │   │   ├── low_pass.rs (low pass filter)
│   │   │   ├── rotation.rs (rotational speaker effect)
│   │   │   └── compression.rs (dynamic range compression)
│   │   └── volume.rs (volume control, 1000% max)
│   ├── voice/
│   │   ├── mod.rs
│   │   ├── discord.rs (Discord voice gateway client)
│   │   ├── udp.rs (UDP socket for audio packet sending)
│   │   ├── udp/send.rs (audio packet sender, 50 packets/sec timing)
|   │   ├── encryption.rs (Discord voice encryption: AEAD_XSALSA20_POLY1305, DAVE protocol end-to-end encryption)
│   │   �select.rs (Voice state update: channel_id, self_mute, self_deaf, self_video, suppress, session_id, token, endpoint_port)
|   │   ├── select.rs (endpoint resolution via Discord Gateway)
|   │   └── protocol.rs (Discord voice WebSocket protocol: identify, resume, select_protocol, select_protocol_ack, ready, heartbeat_ack, client_disconnect, heartbeat, resume, resumed, hello, session_description, session_description)
|   ├── source/
│   │   ├── mod.rs
│   │   ├── manager.rs (source manager: auto-select source based on URL/identifier)
│   │   ├── youtube.rs (YouTube source: API v3 integration, signature deciphering, stream extraction)
|   │   ├── soundcloud.rs (SoundCloud source: API integration, stream extraction)
|   │   ├── local.rs (local file source: MP3, AAC, FLAC, OGG, etc.)
|   │   ├── http.rs (HTTP/HTTPS direct stream source, supports Range requests)
|   │   ├── twitch.rs (Twitch source: GQL API integration, stream extraction)
|   │   ├── twitch_live.rs (Twitch live stream handling)
|   │   ├── twitch_vod.rs (Twitch VOD source)
|   │   ├── stream.rs (generic stream source with metadata)
|   │   └── manager.rs (source auto-detection from identifier)
|   ├── session/
|   │   ├── mod.rs
|   │   ├── manager.rs (session manager: create, get, destroy sessions)
|   │   ├── player.rs (player state: guild_id, voice_state, volume, filters, track, position, paused)
|   │   ├── track.rs (track data: encoded, identifier, uri, author, duration, source_name, plugin_info)
|   │   └── event.rs (event dispatch system)
|   ├── events/
|   │   ├── mod.rs
|   │   ├── dispatcher.rs (event dispatcher: broadcast events to WebSocket clients)
|   │   ├── types.rs (all event types with exact Lavalink v4 JSON schema)
|   │   └── handler.rs (event handlers: track_end, track_start, track_exception, track_stuck, etc.)
|   ├── manager/
|   │   ├── mod.rs
|   │   ├── node.rs (node manager for multi-node setups: load balancing, failover)
|   │   ├── stats.rs (node stats: playing_players, uptime, frames_sent, frames_deferred, playing_players)
|   │   └── player.rs (global player registry)
|   ├── util/
|   │   ├── mod.rs
|   │   ├── json.rs (JSON serialization/deserialization matching Lavalink v4 schema exactly)
|   │   ├── crypto.rs (crypto utilities: AES, SHA, base64)
|   │   ├── time.rs (time utilities, position tracking)
|   │   └── error.rs (error types with exact Lavalink schema: severity, message, exception)
|   └── plugin/
|       ├── mod.rs
|       ├── loader.rs (dynamic plugin loading using libloading or WASM)
|       ├── api.rs (plugin API: source registration, command handling, event hooks)
|       └── builtin.rs (built-in sources: youtube, soundcloud, twitch, etc.)
|── tests/
│   ├── api_test.rs (REST API endpoint tests)
│   ├── ws_test.rs (WebSocket protocol tests)
│   ├── audio_test.rs (audio pipeline tests)
│   └── integration_test.rs (full integration: load track → play → filters → end)
└── docker/
    ├── Dockerfile
    ├── docker-compose.yml
    └── scripts/
        ├── setup.sh
        └── run.sh

# CORE PROTOCOL REQUIREMENTS:

## 3. WebSocket Control API (Lavalink v4 Compatible)

### Connection Flow:
1. Client connects to `ws://host:port/v4/websocket` (or wss://)
2. Client sends identification payload:
```json
{
  "op": "identify",
  "serverId": "node-1",
  "sessionId": "session-uuid",
  "timeout": 30000,
  "resumed": false
}
```
3. Server responds with ready event containing session_resumed, session_id, last_position, op_cache_size, last_position

### Inbound Operations (MUST SUPPORT ALL):
- `{"op": "play", "guildId": "123", "track": "encoded_track", "volume": 100}`
- `{"op": "stop", "guildId": "123"}`
- `{"op": "pause", "guildId": "123", "paused": true}`
- `{"op": "volume", "guildId": "123", "volume": 80}`
- `{"op": "seek", "guildId": "123", "position": 50000}`
- `{"op": "filters", "guildId": "123", "equalizer": [...], "timescale": {...}, "tremolo": {...}, "vibrato": {...}, "rotation": {...}, "tremolo": {...}, "channelMix": {...}`
- `{"op": "voice", "guildId": "123", "token": "voice_token", "channelId": "456", "sessionId": "sess-id"}`
- `{"op": "destroyPlayer", "guildId": "123"}`

### Outbound Events (MUST SUPPORT ALL):
- `{"op": "stats", "op": "player", "op": "event", "playedTrack": {...}, "encoded": "...", "guildId": "..."}`
- `{"op": "event", "type": "TrackStartEvent", "guildId": "123", "track": {...}, "op": "player"}`
- `{"op": "event", "type": "TrackEndEvent", "type": "TrackEndReason", "reason": "finished" | "loadFailed" | "stopped" | "replace" | "cleanup"}`
- `{"op": "event", "type": "TrackExceptionEvent", "guildId": "123", "track": {...}, "exception": {"message": "...", "severity": "common"}}`
    - `{"op": "event", "type": "TrackStuckEvent", "guildId": "123", "thresholdMs": 20}`
- `{"op": "event", "type": "WebSocketClosedEvent", "guildId": "123", "code": 4015, "reason": "Voice server suggested reconnect", "byRemote": true}`
- `{"op": "event", "type": "PlayerKillEvent", "op": "player"}`

## 4. REST API Endpoints (MUST MATCH LAVALINK v4 EXACTLY)

### Player Management:
- `GET /v4/sessions/{guildId}` - Get session info
- `GET /v4/sessions/{guildId}/players` - List players
- `GET /v4/sessions/{guildId}/players/{guildId}` - Get player info
- `POST /v4/sessions/{guildId}/players/{guildId}/rooms` - Update voice state
- `PATCH /v4/sessions/{guildId}/players/{guildId}/equalizer` - Update equalizer
- `POST /v4/sessions/{guildId}/players/{guildId}/rooms` - Update player properties
- `PATCH /v4/sessions/{guildId}/players/{guildId}` - Update player properties (volume, filters, etc.)
- `DELETE /v4/sessions/{guildId}/players/{guildId}` - Destroy player

### Track Loading:
- `POST /v4/loadtracks` - Load tracks (search query or direct URL)
- `POST /v4/loadtracks` - Load tracks with restParams (restParams: {seeksBack: noDecoding: false, decodermode: true})

### Session Info:
- `GET /v4/info` - Get server info (version, resumption: true, resumption_timeout: 60, encodingEncoder newName: "new", git: {commit, branch}, build_time, jvm: false)
- `GET /v4/info?version` - Get version info

### Route Planner:
- `GET /v4/routes/global/set` - Global routeplanner/planner mode
- `GET /v4/routes/global/resolvers` - Global resolver info
- `GET /v4/routes/guild/{guildId}/server` - Server discovery
- `GET /v4/routes/guild/{guildId}/server` - Server discovery

### Session Management:
- `POST /v4/info` - Update info
- `GET /v4/info` - Get info
- `GET /v4/controllers/source/{guildId}/manager` - Source manager info
```

Yeh prompt aapko **complete architecture, folder structure, protocols, features, REST API, WebSocket API, audio pipeline, filters, sources, plugins, events, session management** sab kuch de raha hai.

Ab agar aap chahein toh main isse aur bhi detailed bana sakta hoon ya kisi specific part ka **implementation code** bhi likh sakta hoon. Kya aapko **Cargo.toml** bhi chahiye?

```json
{
  "dependencies": [
    "tokio",
    "axum",
    "serde",
    "serde_json",
    "reqwest",
    "tracing",
    "tracing-subscriber",
    "rodio",
    "opus",
    "symphonia",
    "lewton",
    "rubato",
    "rubato-simd",
    "ffmpeg-next",
    "opus2",
    "sodiumoxide",
    "ring",
    "uuid",
    "chrono",
    "bytes",
    "futures",
    "async-trait",
    "dashmap",
    "thiserror",
    "anyhow",
    "toml",
    "figment",
    "validator",
    "tracing-appender",
    "tower",
    "tower-http",
    "secrecy",
    "strum",
    "strum_macros",
    "url",
    "base64",
    "hex",
    "rand",
    "parking_lot",
    "once_cell",
    "lazy_static",
    "async-stream",
    "async-recursion",
    "async-channel",
    "tokio-util",
    "tokio-stream",
    "hyper",
    "hyper-util",
    "rustls",
    "rustls-pemfile",
    "tokio-tungstenite"
  ]
}
```

