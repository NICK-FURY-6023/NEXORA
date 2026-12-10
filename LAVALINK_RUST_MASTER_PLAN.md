# Lavalink → Rust: Full Rewrite Master Plan

Target: a from-zero Rust implementation of the **Lavalink v4.2.x** server (protocol-compatible, DAVE-ready), mirroring Lavalink's module/folder structure and every documented feature.
Working name: `lavarust` (rename freely). Prepared 2026-12-10 from lavalink.dev docs, the Lavalink GitHub README, the youtube-source README and prior-art research.

---

## 0. TL;DR

1. Lavalink = **Lavaplayer** (JVM audio engine) + **Koe** (JVM Discord voice, now with DAVE) + **Spring Boot** (REST/WS/config/plugins). Rust rewrite = replace all three.
2. Existing clients (lavalink-client, Wavelink, Shoukaku, Lavalink4NET, ...) must work unchanged, so the **wire protocol, JSON shapes, track base64 format and `application.yml` keys must match byte-for-byte / key-for-key**.
3. "From zero" = new repo, old code deleted. But do **not** hand-write Opus, MLS/DAVE crypto, MP3/FLAC decoders. Use proven crates behind trait boundaries. Everything Lavalink-specific is written fresh.
4. Build order: protocol → server skeleton → audio engine → voice → filters → sources → routeplanner → plugins → ops → conformance. A usable MVP exists after Phase 4.
5. Hardest/most volatile parts: YouTube (cipher/poToken/OAuth arms race), DAVE (moving spec), timescale filter (needs a real time-stretch algorithm), plugin system (JVM jars cannot load in Rust).
6. Prior art to study (not copy blindly, check licenses): **Rustalink** (Lavalink-v4-compatible, Rust, Tokio+Axum+Symphonia; docs at bongodevs.github.io/Rustalink) and **Hearth** (Rust LavaLink alternative, not protocol-compatible, lacked filters/events at time of writing).

---

## 1. Scope and parity target

| Item | Decision |
|---|---|
| Protocol version | Lavalink **v4** REST + WS (`/v4/...`), plus unprefixed `GET /version`. v3 routes are out of scope (removed upstream in v4.0.0). |
| Upstream version to track | v4.2.x (first release with DAVE, `voice.channelId`, `soundcloudFilterOutPreviewTracks`). |
| Voice | Discord voice gateway v8, UDP, encryption, **DAVE (MLS E2EE)**. |
| Config | Same `application.yml` keys, same env-var names, same defaults. |
| Plugins | Rust-native plugin API mirroring `plugin-api` (see Phase 8). JVM plugin jars are impossible; document this loudly. |
| Platforms | linux x86_64/aarch64/armv7, linux-musl, windows x86_64, macOS x86_64/aarch64. |
| License note | Lavalink is MIT, Lavaplayer is Apache-2.0. Re-implementing from docs/behavior is fine; if any code is ported, keep attribution headers. Check Rustalink/Hearth licenses before borrowing anything. |

---

## 2. Component map: what Lavalink is made of → Rust replacement

| Lavalink piece | Role | Rust replacement |
|---|---|---|
| `protocol` module (Kotlin, serialization, `Omissible`) | Wire models | crate `protocol` (serde; custom `Omissible<T>` = absent vs null vs value) |
| `plugin-api` module | Interfaces for plugins | crate `plugin-api` (traits) |
| `LavalinkServer` (Spring Boot) | REST, WS, auth, sessions, config, logging, metrics, plugin manager | crates `server`, `config`, `metrics`, `plugin-host`, binary `lavarust` |
| Lavaplayer | Source managers, container probing, decoding, filter chain, Opus encode, frame buffer | crates `sources`, `containers`, `audio-core`, `filters` |
| Koe (+ libdave-jvm) | Discord voice gateway + UDP + DAVE | crate `voice` (see decision D2) |
| JDA-NAS | Native audio send system: dedicated timing so GC pauses don't break 20 ms frames | dedicated high-priority audio pump thread(s) in `audio-core` (`bufferDurationMs`) |
| youtube-source plugin | Multi-client InnerTube YouTube source | crate `source-youtube` (built-in, same config under `plugins.youtube.*`) |
| Lavalink Config Server | Optional Spring Cloud config | out of scope initially; optional later |
| Prometheus / Sentry / Logback | Observability | `metrics-exporter-prometheus` or `prometheus`, `sentry`, `tracing` + `tracing-appender` |

---

## 3. Key decisions (record in `docs/adr/`)

- **D1 – Reference-first.** Clone `lavalink-devs/Lavalink` (and `lavaplayer`, `youtube-source`, `lavadsp`, `koe`) into `reference/` (read-only, git-ignored). The Kotlin/Java source is the source of truth wherever the docs are silent. A conformance harness runs the real Lavalink next to ours (Phase 10).
- **D2 – Voice stack.** Option A (fastest): use `songbird` driver feature standalone (it supports driver-only use with a `ConnectionInfo` from any gateway). Option B (full control): own `voice` crate (gateway v8 + UDP + AEAD modes) + `davey` (MIT, built on openmls) for DAVE. **Verify before committing** whether current songbird has DAVE; the `dave` crate on crates.io is AGPL-3.0, `davey` is MIT. Hide whichever choice behind a `VoiceConnection` trait so it can be swapped.
- **D3 – Decode/encode.** `symphonia` (pure Rust demux/decode), `audiopus`/libopus (encode), `rubato` (resample; map LOW/MEDIUM/HIGH to rubato quality presets).
- **D4 – Timescale filter.** Needs a real pitch/tempo algorithm. Candidates: Signalsmith Stretch (`ssstretch` bindings or `cute-dsp` pure Rust port), `timestretch` crate (WSOLA/phase-vocoder, EDM-tuned), or a SoundTouch port. Benchmark quality + CPU, behind a `Timescale` trait.
- **D5 – Plugin system.** Compile-time registry (`inventory`/feature flags) first; optional dynamic loading later via WASM (wasmtime component model) or `abi_stable` cdylib. Plugin config stays under `plugins:` in `application.yml`.
- **D6 – GC-related Lavalink options.** `gc-warnings`, `nonAllocatingFrameBuffer` have no meaning in Rust: accept the keys, log "ignored (no GC)". Memory stats map to process RSS/available memory.
- **D7 – No panics in hot paths.** `#![forbid(unsafe_code)]` everywhere except an audited `unsafe` allowlist (FFI, socket options).

---

## 4. Repository layout (mirrors Lavalink: protocol / plugin-api / server / docs / branding)

```
lavarust/
├─ Cargo.toml                    # workspace
├─ CLAUDE.md / AGENTS.md         # rules for AI tools (Part B)
├─ application.yml.example       # byte-for-byte equivalent of Lavalink's example
├─ CHANGELOG.md  LICENSE  README.md  rust-toolchain.toml  deny.toml  clippy.toml
├─ reference/                    # git-ignored, read-only clones of upstream
├─ SPEC/                         # extracted specs the AI works from (Phase 0)
│  ├─ rest.md  websocket.md  config.md  filters.md  sources.md
│  ├─ track-format.md  routeplanner.md  plugins.md  voice-dave.md  metrics.md
├─ crates/
│  ├─ protocol/                  # Track, TrackInfo, Playlist, LoadResult, Player, VoiceState,
│  │   └─ src/{track,player,filters,events,stats,session,routeplanner,error,omissible}.rs
│  ├─ plugin-api/                # traits: SourceManager, ContainerProbe, RestInterceptor,
│  │                             #  PluginInfoModifier, PluginFilter, EventHandler, SocketServerApi
│  ├─ track-codec/               # Lavaplayer-compatible base64 track encode/decode (golden tests)
│  ├─ audio-core/                # PCM frame types, mixer/pump, frame buffer, seek ghosting,
│  │                             #  resampler, opus encoder, player state machine
│  ├─ containers/                # probes: mp3, flac, wav, mkv/webm, ogg, mp4/aac, adts, m3u/pls, hls
│  ├─ filters/                   # volume, equalizer, karaoke, timescale, tremolo, vibrato,
│  │                             #  distortion, rotation, channel_mix, low_pass, plugin chain
│  ├─ sources/                   # http, local, soundcloud, bandcamp, vimeo, twitch, nico
│  ├─ source-youtube/            # clients: MUSIC WEB MWEB WEBEMBEDDED ANDROID ANDROID_MUSIC
│  │                             #  ANDROID_VR IOS TV TVHTML5_SIMPLY; oauth; poToken; remote cipher
│  ├─ voice/                     # gateway v8, UDP, encryption modes, DAVE, reconnect, close codes
│  ├─ routeplanner/              # RotatingIp, NanoIp, RotatingNanoIp, BalancingIp + failing-address store
│  ├─ config/                    # application.yml + env (Spring-style relaxed names) + defaults
│  ├─ metrics/                   # prometheus collector, stats sampler (cpu/mem/frames)
│  ├─ plugin-host/               # plugin loading, config injection, /v4/info plugin list
│  ├─ server/                    # axum REST + WS, auth, sessions, resuming, request logging, errors
│  └─ lavarust/                  # binary: boot, banner, shutdown, CLI
├─ tests/
│  ├─ golden/                    # track-codec vectors, JSON fixtures captured from real Lavalink
│  ├─ conformance/               # side-by-side harness vs real Lavalink (Docker)
│  └─ audio/                     # reference WAVs + spectral comparison helpers
├─ docker/                       # Dockerfile (distroless + alpine/musl), compose
├─ systemd/lavarust.service
└─ docs/                         # mkdocs mirror of lavalink.dev + migration guide + ADRs
```

---

## 5. Parity checklist ("no feature missed")

Tick every box with a test. Source: lavalink.dev docs (REST, WebSocket, Config, RoutePlanner, Plugins, API guidelines, v4 changelog) + README.

### 5.1 REST (all `Authorization: <password>`; routes prefixed `/v4`)
- [ ] `GET /version` (unprefixed, plain text semver)
- [ ] `GET /v4/info` → `version{semver,major,minor,patch,preRelease,build}`, `buildTime`, `git{branch,commit,commitTime}`, `jvm`*, `lavaplayer`*, `sourceManagers[]`, `filters[]`, `plugins[{name,version}]` (*keep fields; fill with Rust toolchain / engine versions, document the deviation)
- [ ] `GET /v4/stats` (never includes `frameStats`)
- [ ] `GET /v4/loadtracks?identifier=` → `loadType` ∈ `track|playlist|search|empty|error`; `data` shapes per type; `data:null` for empty; Exception object for error
- [ ] Search prefixes: `ytsearch:`, `ytmsearch:`, `scsearch:` (+ plugin-defined prefixes); disabled source ⇒ prefix useless
- [ ] `GET /v4/decodetrack?encodedTrack=` and `POST /v4/decodetracks` (array of strings)
- [ ] `GET /v4/sessions/{sessionId}/players`
- [ ] `GET /v4/sessions/{sessionId}/players/{guildId}`
- [ ] `PATCH /v4/sessions/{sessionId}/players/{guildId}?noReplace=bool` — fields: `track{encoded|identifier,userData}`, deprecated `encodedTrack`/`identifier`, `position`, `endTime` (nullable resets), `volume` 0–1000, `paused`, `filters` (overrides all previous), `voice{token,endpoint,sessionId,channelId}`; `encoded:null` stops; `identifier` resolving to non-single track ⇒ HTTP 400; creates player if absent; `encoded`+`identifier` mutually exclusive
- [ ] `DELETE /v4/sessions/{sessionId}/players/{guildId}` → 204
- [ ] `PATCH /v4/sessions/{sessionId}` → `{resuming, timeout}` (default timeout 60 s)
- [ ] `GET /v4/routeplanner/status` (204 when disabled), `POST /v4/routeplanner/free/address`, `POST /v4/routeplanner/free/all` (204)
- [ ] Error body: `{timestamp,status,error,trace?,message,path}`; `?trace=true` adds stack/backtrace
- [ ] Plugin-added routes + `RestInterceptor`-style hooks
- [ ] `GET /metrics` (Prometheus, configurable endpoint)
- [ ] Insomnia collection (docs asset) reproduced in `docs/`

### 5.2 WebSocket `/v4/websocket`
- [ ] Handshake headers: `Authorization`, `User-Id`, `Client-Name` (`NAME/VERSION`), optional `Session-Id`; response header `Session-Resumed: true|false`
- [ ] Reject bad/missing auth like upstream (capture exact status/close behavior from real server)
- [ ] OP `ready` `{resumed, sessionId}`
- [ ] OP `playerUpdate` every `playerUpdateInterval` s: `{guildId,state{time,position,connected,ping(-1 if not connected)}}`
- [ ] OP `stats` every minute: players, playingPlayers, uptime, memory{free,used,allocated,reservable}, cpu{cores,systemLoad,lavalinkLoad}, frameStats{sent,nulled,deficit}|null (expected 3000 frames/min/player)
- [ ] OP `event` with `type`: `TrackStartEvent`, `TrackEndEvent` (reason: finished, loadFailed, stopped, replaced, cleanup; may-start-next semantics), `TrackExceptionEvent` (exception{message?,severity common|suspicious|fault,cause,causeStackTrace}), `TrackStuckEvent{thresholdMs}`, `WebSocketClosedEvent{code,reason,byRemote}`; all track events carry the full Track object
- [ ] Client→server WS messages are **not** supported in v4 (everything is REST)
- [ ] Resuming: disabled ⇒ voice connections closed immediately on client disconnect; enabled ⇒ playback continues, events queued while paused, replayed on resume; session timeout; `Session-Id` header resume

### 5.3 Track binary format (critical for client compat)
- [ ] Lavaplayer-compatible base64 `encoded`: 4-byte header (top 2 bits flags, low 30 bits body size), version byte, Java `writeUTF`-style strings (u16 length + modified UTF-8), title, author, length (i64), identifier, isStream, nullable uri, (v3: nullable artworkUrl, nullable isrc), sourceName, source-specific payload, position (i64)
- [ ] Decode v2 and v3, encode v3. Golden-test against the docs example (`QAAAjQIAJVJpY2sgQXN0bGV5...` decodes to Rick Astley / dQw4w9WgXcQ / youtube, v2) and against vectors captured from a live Lavalink
- [ ] Per-source encode/decode of source-specific data (e.g. HTTP source stores probe info, local stores path)
- [ ] `pluginInfo` and `userData` objects always serialized

### 5.4 Player behavior
- [ ] Volume 0–1000 % (player) + volume filter 0.0–5.0
- [ ] Seek incl. while paused; **seek ghosting** (`useSeekGhosting`)
- [ ] `endTime` auto-stop; `position` update; pause/resume
- [ ] Track stuck detection (`trackStuckThresholdMs`)
- [ ] Frame buffer (`frameBufferDurationMs`), audio pump buffer (`bufferDurationMs`, ≤0 disables, min 40 ms)
- [ ] Opus encode quality 0–10, resampling quality LOW/MEDIUM/HIGH
- [ ] Opus passthrough when source is Opus and no filters/volume (saves CPU)
- [ ] Voice `ping`, `connected` state, deafened voice connection (lowers inbound traffic)
- [ ] Players removed when session dies (resuming off), kept when on

### 5.5 Filters (each toggleable via `lavalink.server.filters.*`)
- [ ] `volume` (0.0–5.0)
- [ ] `equalizer`: 15 bands (25, 40, 63, 100, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 16000 Hz), gain −0.25…1.0
- [ ] `karaoke`: level, monoLevel, filterBand (Hz), filterWidth
- [ ] `timescale`: speed, pitch, rate (all ≥ 0, default 1.0)
- [ ] `tremolo`: frequency > 0, depth (0, 1]
- [ ] `vibrato`: frequency (0, 14], depth (0, 1]
- [ ] `rotation`: rotationHz
- [ ] `distortion`: sinOffset, sinScale, cosOffset, cosScale, tanOffset, tanScale, offset, scale
- [ ] `channelMix`: leftToLeft, leftToRight, rightToLeft, rightToRight (0–1)
- [ ] `lowPass`: smoothing (≤ 1.0 disables)
- [ ] `pluginFilters` map `{pluginName: config}`
- [ ] Response serializes full filter values even when defaults (upstream bug fixed in 4.1.0)
- [ ] Port algorithms from Lavaplayer's filter package / lavadsp (read `reference/`), compare spectrally against real Lavalink output

### 5.6 Sources (each toggleable via `lavalink.server.sources.*`)
- [ ] `youtube` (via built-in youtube-source parity; legacy built-in flag stays `false` by default)
- [ ] `soundcloud` (+ `soundcloudSearchEnabled`, `soundcloudFilterOutPreviewTracks`)
- [ ] `bandcamp`, `vimeo`, `twitch` (live streams, HLS), `nico` (Niconico)
- [ ] `http` (warn about IP exposure without proxy), `local` (default off)
- [ ] Stream playlists M3U / PLS; HLS
- [ ] `youtubePlaylistLoadLimit` (pages × 100), `youtubeSearchEnabled`
- [ ] Legacy `youtubeConfig{email,password}` accepted (deprecated)
- [ ] `httpConfig{proxyHost,proxyPort,proxyUser,proxyPassword}` applies to all outbound HTTP
- [ ] `timeouts{connectTimeoutMs,connectionRequestTimeoutMs,socketTimeoutMs}` (default 3000 each)

### 5.7 Container formats / codecs
- [ ] MP3, FLAC, WAV, Matroska/WebM (AAC, Opus, Vorbis), OGG (Opus/Vorbis), MP4/M4A (AAC), ADTS-AAC, plus `MediaContainerProbe` extension point
- [ ] Opus-in-WebM direct passthrough path

### 5.8 YouTube (youtube-source parity)
- [ ] Clients in configured order with fallback: `MUSIC`, `WEB`, `MWEB`, `WEBEMBEDDED`, `ANDROID`, `ANDROID_MUSIC`, `ANDROID_VR`, `IOS`, `TV`, `TVHTML5_SIMPLY`
- [ ] Per-client capability flags (`playback`, `videoLoading`, `playlistLoading`, `searching`), `allowSearch`, `allowDirectVideoIds`, `allowDirectPlaylistIds`
- [ ] Videos, playlists, mixes, live streams, search (`ytsearch:`, `ytmsearch:`)
- [ ] OAuth (device flow, refresh token, `skipInitialization`, client-supplied `oauth-token` via track `userData`)
- [ ] `pot{token,visitorData}` (poToken, WEB/WEBEMBEDDED only)
- [ ] Remote cipher server (`remoteCipher{url,password,userAgent}`, yt-cipher API) **and** a local cipher implementation
- [ ] Plugin REST routes: `POST /youtube`, `GET /youtube`, `GET /youtube/stream/{videoId}` (`itag`, `withClient`), `GET /youtube/oauth/{refreshToken}`
- [ ] Clients without Opus formats ⇒ transcode; live streams always transcode
- [ ] Route planner integration (IP rotation applies to YouTube requests)

### 5.9 Voice + DAVE
- [ ] Voice gateway **v8**; heartbeat, ready, session description, speaking, resume, reconnect
- [ ] UDP IP discovery, RTP packetization, Discord-supported AEAD encryption modes (verify current list in Discord docs)
- [ ] 20 ms frame cadence with silence frames, no drift
- [ ] Close codes surfaced as `WebSocketClosedEvent` (4xxx = usually bad; 4006 invalid session, etc.)
- [ ] **DAVE** E2EE: external sender, key package, proposals, commit/welcome, prepare/execute transition, epoch handling, passthrough windows, Opus frame encryption (verify op codes against daveprotocol.com)
- [ ] Voice state consumed from `PATCH ... voice{token,endpoint,sessionId,channelId}`; `channelId` required for DAVE

### 5.10 RoutePlanner / IPv6
- [ ] `RotatingIpRoutePlanner` (strategy `RotateOnBan`): switch IP on ban; IPv4 or IPv6 blocks smaller than /64
- [ ] `BalancingIpRoutePlanner` (`LoadBalance`): random address per request
- [ ] `NanoIpRoutePlanner` (`NanoSwitch`): offset by nanosecond clock in a ≥ /64 block
- [ ] `RotatingNanoIpRoutePlanner` (`RotatingNanoSwitch`): nano switch + next /64 block on ban (needs ≥ 2 × /64)
- [ ] Combined CIDR blocks; `excludedIps`; `searchTriggersFail`; `retryLimit` (−1 default, 0 infinite, >0 count)
- [ ] Failing-address tracking with timestamps, status `details` per planner type, unmark one/all
- [ ] Outbound sockets bound to chosen local address (`socket2` + IP_FREEBIND / AnyIP on Linux)
- [ ] Docs for IPv6 setups (Tunnelbroker, Ubuntu/Debian, Hetzner, Contabo, DigitalOcean) ported to `docs/`

### 5.11 Configuration (`application.yml`, env vars override file)
- [ ] `server.{port=2333,address=0.0.0.0,http2.enabled=false}`
- [ ] `plugins:` (per-plugin free-form maps) and `lavalink.plugins[]{dependency,repository,snapshot}`, `lavalink.pluginsDir=./plugins`, `defaultPluginRepository`, `defaultPluginSnapshotRepository` (map to Rust plugin loading, see Phase 8)
- [ ] `lavalink.server.password=youshallnotpass`
- [ ] `lavalink.server.sources.*` and `lavalink.server.filters.*` (listed above)
- [ ] `nonAllocatingFrameBuffer=false`, `bufferDurationMs=400`, `frameBufferDurationMs=5000`, `opusEncodingQuality=10`, `resamplingQuality=LOW`, `trackStuckThresholdMs=10000`, `useSeekGhosting=true`, `youtubePlaylistLoadLimit=6`, `playerUpdateInterval=5`, `youtubeSearchEnabled=true`, `soundcloudSearchEnabled=true`, `soundcloudFilterOutPreviewTracks=false`, `gc-warnings=true`
- [ ] `ratelimit{ipBlocks,excludedIps,strategy,searchTriggersFail,retryLimit}`
- [ ] `youtubeConfig{email,password}`, `httpConfig{proxy*}`, `timeouts{...}`
- [ ] `metrics.prometheus{enabled=false,endpoint=/metrics}`
- [ ] `sentry{dsn,environment,tags{...}}`
- [ ] `logging{file.path=./logs/, level.root=INFO, level.lavalink=INFO, request{enabled=true,includeClientInfo=true,includeHeaders=false,includeQueryString=true,includePayload=true,maxPayloadLength=10000,beforeRequest=false}, logback.rollingpolicy{max-file-size=1GB,max-history=30}}`
- [ ] **Env var mapping** (Spring-style relaxed binding): `LAVALINK_SERVER_BUFFER_DURATION_MS` ↔ `lavalink.server.bufferDurationMs`, `SERVER_PORT`, `METRICS_PROMETHEUS_ENABLED`, `SENTRY_TAGS_SOME_KEY`, `LAVALINK_PLUGINS_0_DEPENDENCY`, ... The docs list a typo (`..._SEARCH_TRIGGERS_FAIK`); accept both spellings. Write a generic mapper + a test that round-trips every key listed in the docs
- [ ] Env takes precedence over file
- [ ] Debug log file at `logs/debug.log` equivalent

### 5.12 Observability / ops
- [ ] Prometheus: JVM-style metrics replaced by process metrics + Lavalink custom collector (players, playing players, frame stats, ...). **Extract exact metric names from `reference/`** and keep them
- [ ] Sentry integration + tags
- [ ] Request logging filter (all flags above)
- [ ] Graceful shutdown closes sessions cleanly
- [ ] Plugin update check on start (4.1.0 feature) → equivalent for Rust plugins (optional)
- [ ] Docker images (distroless + alpine/musl), systemd unit, release binaries per platform

### 5.13 Plugin API parity (Rust analogues of upstream)
- [ ] Add a `SourceManager` (upstream: provide a Lavaplayer `AudioSourceManager` bean)
- [ ] Add a `ContainerProbe` (upstream: `MediaContainerProbe`)
- [ ] `RestInterceptor` (intercept/modify REST)
- [ ] `PluginInfoModifier` (upstream: `AudioPluginInfoModifier`) for `pluginInfo` on tracks/playlists
- [ ] Custom REST endpoints, custom config properties, custom filters (`pluginFilters`), session access (`ISocketServer` equivalent, added upstream in 4.0.5), event handlers
- [ ] `/v4/info` lists plugins

---

## 6. Crate map (verify latest versions with `cargo add`)

| Need | Crate(s) |
|---|---|
| Async runtime | `tokio` |
| HTTP/WS server | `axum` (+ `tower`, `tower-http`), `hyper`; HTTP/2 via rustls/h2 |
| HTTP client | `reqwest` (rustls) with per-request `local_address`, proxy support; `socket2` for freebind |
| JSON/YAML | `serde`, `serde_json`, `serde_yaml`/`figment`; custom env mapper |
| Decode | `symphonia` (enable: mp3, aac, isomp4, alac, flac, vorbis, ogg, mkv, wav, adpcm) |
| Opus | `audiopus` / `opus` (libopus) |
| Resample | `rubato` |
| Voice | `songbird` (driver) or own crate + `tokio-tungstenite`, `xsalsa20poly1305`/`aes-gcm`/`chacha20poly1305`; DAVE: `davey` |
| Time-stretch | `ssstretch`, `cute-dsp`, `timestretch` (benchmark) |
| FFT/DSP helpers | `rustfft`, own biquad/LFO utilities |
| HLS / playlists | `m3u8-rs`, own PLS parser |
| Scraping | `scraper`, `regex`, `serde_json` (embedded JSON blobs) |
| CIDR/IP math | `ipnet`, `ipnetwork` |
| Concurrency | `dashmap`, `parking_lot`, `crossbeam`, `tokio-util` |
| Metrics/Obs | `prometheus` or `metrics` + `metrics-exporter-prometheus`, `sentry`, `tracing`, `tracing-subscriber`, `tracing-appender`, `sysinfo` |
| Misc | `base64`, `bytes`, `thiserror`, `anyhow` (binary only), `clap`, `uuid`/`rand` for session ids |
| Testing | `insta` (snapshots), `proptest`, `criterion`, `wiremock`, `cargo-fuzz`, `cargo-nextest` |

---

## 7. Phases (each ends with green tests; commit per phase)

### Phase 0 — Reset & bootstrap (day 1)
- Archive old code to a tag/branch `legacy-attempt`, then delete from `main`. Fresh `cargo new --lib`, workspace, CI (fmt, clippy `-D warnings`, nextest, cargo-deny).
- Clone references into `reference/`: Lavalink, lavaplayer, youtube-source, lavadsp, koe, plus the docs repo content (`Lavalink/docs`).
- **Spec extraction pass**: AI reads `reference/` + lavalink.dev and writes `SPEC/*.md` (every endpoint, field, default, error string, metric name, log line that clients can observe). Humans skim and correct. This is the contract for all later phases.
- Write `CLAUDE.md` (Part B).
- Capture **golden fixtures**: run official Lavalink in Docker, hit every endpoint/WS flow, save raw JSON + headers into `tests/golden/`.
- Exit: `cargo test` runs; SPEC complete; fixtures captured.

### Phase 1 — `protocol` + `track-codec`
- All serde models with `Omissible<T>` semantics (absent ≠ null; e.g. `endTime: null` resets, absent leaves alone).
- Track encode/decode (v2 read, v3 read/write) + per-source payload hooks.
- Exit: every golden JSON round-trips byte-identical (field order irrelevant, values identical); docs sample track decodes correctly; property tests for codec.

### Phase 2 — `config` + `server` skeleton
- Config loader: defaults → `application.yml` → env (precedence rule), full key set, typed errors, unknown-key tolerance (plugins).
- axum app: auth middleware (password), error body shape (`timestamp,status,error,message,path`, `trace=true`), request logging filter, all REST routes with in-memory fake backend, WS handshake, session registry, `ready` op, `Session-Resumed` header, resume queue + timeout, graceful shutdown.
- Exit: golden REST/WS fixtures pass against fake backend; a real client library can connect, get `ready`, call `/v4/info`.

### Phase 3 — `audio-core` + `sources(http, local)` + `containers`
- Player state machine, frame pump (20 ms), frame buffer, seek ghosting, endTime, stuck detection, events (`TrackStart/End/Exception/Stuck`), `playerUpdate`, `stats`.
- symphonia decode → f32 48 kHz stereo → (filters later) → volume → Opus encode; Opus passthrough.
- Exit: play a local file/HTTP stream to a **null sink** with exact timing tests (no drift over 10 min), seek tests, stuck tests.

### Phase 4 — `voice` (+ DAVE) → **MVP**
- Voice gateway v8, UDP, encryption, speaking, reconnect, close-code events, ping.
- DAVE session: external sender, key packages, proposals, commit/welcome, transitions, frame encryption.
- Exit: a real Discord bot (e.g. your VEYNOVA or the lavalink-client testbot) plays HTTP/SoundCloud audio through `lavarust` in a DAVE-enabled voice channel.

### Phase 5 — `filters`
- Implement each filter as `trait PcmFilter`, chain builder that only inserts active filters, toggles from config. Timescale per D4.
- Exit: per-filter spectral/RMS tests vs reference renders from real Lavalink (tolerances documented), clipping behavior documented, CPU benchmark per filter.

### Phase 6 — remaining sources
- Order: soundcloud → bandcamp → vimeo → twitch(HLS) → nico → stream playlists → **youtube**.
- Each source: URL regexes identical to upstream, search prefixes, playlist handling, error severities, track-info mapping (`artworkUrl`, `isrc`, `sourceName`), source-specific track payload.
- YouTube last, in slices: WEB/ANDROID_VR search+playback → playlists/mixes → live → OAuth → poToken → cipher (local + remote) → other clients → plugin REST routes.
- Exit: per-source contract tests with recorded fixtures (wiremock) + opt-in live tests behind a feature/env flag.

### Phase 7 — `routeplanner`
- All 4 strategies, failing-address store, 429 handling, status/unmark endpoints, integration with `reqwest` client factory so every outbound request picks an address.
- Exit: simulation tests with fake bans for each strategy; Linux integration test with an IPv6 /64 using freebind.

### Phase 8 — `plugin-api` + `plugin-host`
- Finalize traits (5.13), registry, config injection from `plugins:`, `/v4/info` plugin list, custom routes, filter registration, session access.
- Optional: dynamic loading (WASM/cdylib) + plugin directory + manifest (name, version, api-version).
- Exit: sample plugin crate (custom source + custom filter + custom route) built and loaded in CI.

### Phase 9 — observability & packaging
- Prometheus (metric names from reference), Sentry, rolling file logs, request logging, shutdown, `sysinfo`-based stats.
- Dockerfiles, systemd unit, release workflow for the platform matrix, `application.yml.example`.

### Phase 10 — conformance, soak, hardening
- Side-by-side harness: same scripted client against real Lavalink and `lavarust`; diff JSON (ignoring timestamps/ids), diff event sequences, diff audio (spectral).
- Run 3+ real client libraries end-to-end. Soak: 500+ players for hours, watch `frameStats.deficit`, memory, FD leaks. Fuzz codec, JSON, container probes. `cargo-deny`, `cargo-audit`.

### Phase 11 — docs & migration
- Mirror lavalink.dev docs structure in `docs/`, add "Differences from Lavalink" (JVM fields, plugins, GC options), migration guide (drop-in swap steps).

---

## 8. Conformance strategy (how you know it's really "Lavalink")

1. **Golden fixtures** from real Lavalink for every REST response and WS message type.
2. **Differential testing**: one scripted client, two servers, diff outputs.
3. **Real clients**: lavalink-client testbot + at least two other libraries.
4. **Audio checks**: RMS/spectral comparison, not bit-exact (resamplers/encoders differ). Define tolerances per filter in `tests/audio/README.md`.
5. **Timing checks**: frame cadence jitter budget (e.g. p99 < 2 ms) measured at the sink.

---

## 9. Risks and honest notes

- **Size**: Lavaplayer + Koe + Lavalink is years of work. Realistic plan = phases above, MVP at Phase 4, "feature complete" only after Phase 10. Don't skip the spec/golden phase; that is what makes AI-generated code converge instead of drift.
- **YouTube** breaks regularly (cipher, poToken, client lifecycle). Treat `source-youtube` as a living component with a remote-cipher escape hatch. Using it is subject to YouTube's terms; that's the operator's responsibility.
- **DAVE** is new; the Rust ecosystem options differ in maturity and licenses (`davey` MIT vs `dave` AGPL-3.0). Re-verify op codes and requirements against daveprotocol.com and Discord docs when you reach Phase 4.
- **JVM-isms** (`jvm` field in `/v4/info`, GC warnings, Spring log format, Maven plugin download) can't map 1:1. Keep the JSON keys, document deviations.
- Behavior documented in docs is a subset of real behavior. Whenever docs and `reference/` source disagree, the source + captured fixtures win.
- GitHub tree pages were not machine-readable during research, so the exact upstream Kotlin/Java package layout was **not** verified here; Phase 0's clone of `reference/` settles it.

---

# PART B — Prompts for Claude Code / other AI tools (use with your `rust-anything` skill)

I don't know the exact contents of your `rust-anything` skill, so these prompts are written tool-agnostic. Start each session with the skill, then paste the prompt.

## B1. `CLAUDE.md` / `AGENTS.md` (put at repo root)

```markdown
# lavarust — Lavalink v4 protocol-compatible server in Rust

## Source of truth (in this order)
1. SPEC/*.md (derived from lavalink.dev + upstream source)
2. tests/golden/* (captured from real Lavalink)
3. reference/* (read-only upstream clones: Lavalink, lavaplayer, youtube-source, lavadsp, koe)
Never invent wire formats, defaults, error strings or metric names. If SPEC is silent, read reference/, then update SPEC in the same commit.

## Rules
- Workspace layout in LAVALINK_RUST_MASTER_PLAN.md §4 is binding. Don't add crates without an ADR in docs/adr/.
- `#![forbid(unsafe_code)]` except audited allowlist (FFI, socket opts) with `// SAFETY:` comments.
- No `unwrap`/`expect`/`panic!` in non-test code. Errors: `thiserror` in libs, `anyhow` only in the binary.
- JSON field names exactly as Lavalink (camelCase), `Omissible<T>` for absent-vs-null.
- Hot paths (audio pump, filters, voice send) are allocation-free per frame; add a criterion bench when touching them.
- Every feature = tests first: golden/contract test, then implementation. A checkbox in plan §5 is done only when a test names it.
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run` must pass before you say "done".
- Small commits, conventional messages, one phase item per PR.
- Do not touch `legacy-attempt` branch contents.

## Workflow per task
1. Restate the task + which SPEC/golden files apply.
2. Write/adjust tests. 3. Implement. 4. Run fmt/clippy/tests. 5. Update CHANGELOG + plan checkboxes.
6. Report: what changed, what's still unchecked, any SPEC gaps found.
```

## B2. Phase 0 prompt (spec extraction)

```text
Use the rust-anything skill.

Goal: bootstrap a fresh Rust workspace "lavarust" that reimplements Lavalink v4.2.x. Old code is archived on branch `legacy-attempt`; start from an empty main.

Do this:
1. Create the workspace and crate skeletons exactly as in LAVALINK_RUST_MASTER_PLAN.md §4, with CI (fmt, clippy -D warnings, nextest, cargo-deny).
2. Clone into ./reference (git-ignored): lavalink-devs/Lavalink, lavalink-devs/lavaplayer, lavalink-devs/youtube-source, natanbc/lavadsp (or the fork Lavalink uses), KyokoBot/koe. Read-only.
3. Read reference/Lavalink (LavalinkServer, protocol, plugin-api, docs) and write SPEC/*.md files: rest.md, websocket.md, config.md (every key, default, env var), filters.md (per-filter algorithm + parameter ranges from source), sources.md, track-format.md (exact byte layout from Lavaplayer encode/decode), routeplanner.md, plugins.md, metrics.md (exact Prometheus names/labels), logging.md. Include exact error messages and HTTP statuses.
4. List every place the docs and the source disagree in SPEC/DISCREPANCIES.md.
5. Do NOT write implementation code yet.
Deliver a summary of SPEC coverage and open questions.
```

## B3. Generic phase prompt template

```text
Use the rust-anything skill.

Phase: <N — name> from LAVALINK_RUST_MASTER_PLAN.md §7. Checklist items in scope: <paste items from §5>.
Read first: CLAUDE.md, SPEC/<files>, tests/golden/<files>, reference/<paths>.

Do:
1. Write failing tests (golden/contract/property) for each in-scope checklist item.
2. Implement in crates/<crate> only; keep public API minimal.
3. Run fmt, clippy -D warnings, nextest; fix everything.
4. If SPEC is wrong or incomplete, fix SPEC and note it in SPEC/DISCREPANCIES.md.
5. Update checkboxes in the plan and CHANGELOG.md.

Done means: all in-scope tests green, no new warnings, no unchecked in-scope items. Report remaining gaps honestly; don't claim parity you didn't test.
```

## B4. Example: Phase 1 prompt

```text
Use the rust-anything skill.

Phase 1 — protocol + track-codec. Implement crates/protocol and crates/track-codec.
- Models: Track, TrackInfo, PlaylistInfo, LoadResult (track|playlist|search|empty|error), Exception+Severity, Player, PlayerState, VoiceState(token,endpoint,sessionId,channelId), Filters (+all sub-filters, pluginFilters map), UpdatePlayer + UpdatePlayerTrack, UpdateSession, Stats(+Memory,Cpu,FrameStats), Info(+Version,Git,Plugin), RoutePlanner status/details/IpBlock/FailingAddress, WS messages (ready, playerUpdate, stats, event + 5 event types, TrackEndReason), ErrorResponse.
- Implement Omissible<T> (absent/null/value) with serde so PATCH semantics (endTime:null vs missing) are preserved.
- track-codec: decode v2+v3, encode v3, Java writeUTF-compatible strings, header flags/size, source-specific payload trait. Golden tests: the docs sample `QAAAjQIAJVJpY2sgQXN0bGV5IC0gTmV2ZXIgR29ubmEgR2l2ZSBZb3UgVXAADlJpY2tBc3RsZXlWRVZPAAAAAAADPCAAC2RRdzR3OVdnWGNRAAEAK2h0dHBzOi8vd3d3LnlvdXR1YmUuY29tL3dhdGNoP3Y9ZFF3NHc5V2dYY1EAB3lvdXR1YmUAAAAAAAAAAA==` plus every vector in tests/golden/tracks/.
- Property tests: encode(decode(x)) == x for generated tracks (unicode titles, null uri/artwork/isrc, streams).
Follow CLAUDE.md. Report coverage of SPEC/rest.md types.
```

## B5. Parallel-agent split (Claude Code subagents / multiple tools)

After Phase 2, these can run in parallel in separate worktrees because they only meet at traits:
- Agent A: `filters` (Phase 5), against `PcmFilter` trait + audio fixtures
- Agent B: `sources` soundcloud/bandcamp/vimeo/twitch/nico (Phase 6), against `SourceManager` trait + wiremock fixtures
- Agent C: `routeplanner` (Phase 7)
- Agent D: `voice` + DAVE (Phase 4), against `VoiceConnection` trait
- Agent E: `source-youtube`
Rule: one owner per crate; cross-crate API changes go through a short ADR and the trait crate (`plugin-api` / `audio-core`) first.

## B6. Review prompt (run after every phase, ideally in a *fresh* session)

```text
Use the rust-anything skill. Act as a skeptical reviewer, not the author.
Compare crates/<crate> against SPEC/<file> and tests/golden/*. List every behavior in SPEC with no test, every test that only checks the happy path, every `unwrap`/allocation in hot paths, and every place the implementation guessed instead of reading reference/. Output a table: item | evidence | verdict (OK/GAP/WRONG) | fix. Do not fix anything yet.
```

---

## Sources
- Lavalink docs home, REST, WebSocket, Plugins, Configuration, config file, RoutePlanner, API guidelines, v4 changelog: https://lavalink.dev/
- Lavalink repository README (features, DAVE, requirements): https://github.com/lavalink-devs/Lavalink
- youtube-source (clients, OAuth, poToken, remote cipher, REST routes): https://github.com/lavalink-devs/youtube-source
- Lavaplayer (sources/containers overview): https://github.com/lavalink-devs/lavaplayer
- Rustalink docs: https://bongodevs.github.io/Rustalink/introduction
- Hearth write-up: https://maxall41.github.io/posts/creating-hearth
- Songbird: https://github.com/serenity-rs/songbird
- DAVE crates: https://docs.rs/crate/davey/latest , https://docs.rs/crate/dave/latest ; protocol: https://daveprotocol.com
- Time-stretch crates: https://docs.rs/crate/timestretch/latest , https://docs.rs/ssstretch , https://docs.rs/crate/cute-dsp/latest