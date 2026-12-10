# Lavalink v4 → Rust-native audio node: research, specification and rebuild plan

**Prepared:** 10 December 2026  
**Target:** an independently implemented Rust audio node with measured Lavalink v4 wire compatibility  
**Working assumption:** NEXORA is the project workspace; existing files are preserved until a reviewed migration plan is approved.

---

## 0. Executive decision

Build a **Rust-native reimplementation**, not a Java-plugin loader and not a mechanical translation of the Java/Kotlin source tree.

The target has two distinct goals:

1. **Protocol compatibility:** existing Lavalink v4 clients can connect without changing their normal node calls. This requires exact REST paths, JSON shape, HTTP statuses, WebSocket handshake/outbound messages, session behaviour and track encoding.
2. **Engine parity:** the Rust node actually implements the responsibilities Lavalink delegates to Lavaplayer, Koe, DSP libraries and its plugin API: provider resolution, demux/decode, buffering, filter processing, Discord voice transport, encryption, player scheduling, session recovery, plugins and operations.

Do not claim “100% feature parity” from a compiling binary or a handful of successful play tests. Parity is a checklist backed by golden fixtures and differential tests against a pinned Lavalink build.

### The four constraints are architecture decisions

- **No JVM plugin JAR loading.** Rust plugins use a new, versioned Rust-native API. They are designed in Phase 8. Existing Java/Kotlin JARs are not compatible and are not loaded.
- **Do not reinvent codecs or cryptography.** Use established implementations such as Symphonia for media demux/decode, libopus bindings for Opus, and a maintained DAVE/MLS implementation such as `davey` behind an adapter. Own the Lavalink-specific orchestration, state, protocol, DSP chain, scheduling, source registry and server integration.
- **Phase 0 is mandatory.** Run a pinned real Lavalink node, capture its behaviour, and create `SPEC/` plus golden fixtures before building the replacement control plane.
- **Study prior art, do not blindly copy it.** Inspect Rustalink/Kairo, Hearth and Songbird. Review the license of every repository and dependency before copying any code. Treat upstream README claims as claims until reproduced by tests.

---

## 1. Research findings and prior-art decision

### 1.1 Official Lavalink

The upstream repository is the reference implementation. Its current project is split into three Gradle projects:

- `LavalinkServer`: application, REST/WebSocket server, player and voice integration, configuration, plugin bootstrapping, metrics and runtime operations.
- `protocol`: v4 wire models and serializers.
- `plugin-api`: extension interfaces exposed to plugins.

The server uses Kotlin/Java and delegates audio and voice work to other libraries, notably Lavaplayer and Koe. A Rust rewrite therefore has to replace responsibilities, not just translate the visible server classes.

The upstream project is MIT licensed. Keep the notice if any upstream code is copied; for this project, prefer implementing from the protocol specification and observed behaviour rather than copying server internals.

**Reference to pin:** the GitHub Releases API returned Lavalink `4.2.2` as the latest release during this research. Before Phase 0, check `https://github.com/lavalink-devs/Lavalink/releases/latest` again and record the exact tag and commit SHA in `SPEC/upstream-lock.json`. Do not let an agent silently switch versions half-way through implementation.

Official references:

- Repository: https://github.com/lavalink-devs/Lavalink
- Documentation: https://lavalink.dev/
- REST API: https://lavalink.dev/api/rest
- WebSocket API: https://lavalink.dev/api/websocket
- Plugin API: https://lavalink.dev/api/plugins
- Configuration: https://lavalink.dev/configuration/config/file
- v4 changelog: https://lavalink.dev/changelog/v4

### 1.2 Rustalink / current Bongo Devs work (Kairo)

The research trail contains an older Rustalink-labelled README and a currently accessible Bongo Devs project named **Kairo**. Do not assume every old Rustalink URL, branch or package is the same revision as Kairo without checking redirects/history.

What was verified in the accessible Kairo repository:

- It describes itself as a standalone Rust audio node that implements the Lavalink v4 REST and WebSocket protocol.
- Its visible root separates `config`, `node`, `protocol`, `rest`, `routeplanner`, `session`, `sponsorblock` and utility modules.
- Its Cargo manifest depends on separate `player`, `sources`, `voice` and `lyrics` Git repositories/submodules.
- The checked release endpoint returned Kairo `v4.8.8`, published 8 December 2026.
- The root `LICENSE` is MIT and `NOTICES.md` includes the Lavalink MIT protocol notice.
- Its README says building from source requires access to the separate `lyrics`, `player` and `sources` repositories. The Git submodule list also includes `voice`.

Important limitation: the top-level MIT license is **not a complete license audit of all separate submodules and transitive dependencies**. The underlying code for the private/separately hosted components could not be fully inspected in the public root. Do not copy those components or assume their licenses. Inspect each exact repository, commit and dependency license first.

Kairo also contains compatibility settings that its own configuration comments mark as accepted but unused (for example, `bufferDurationMs` and `nonAllocatingFrameBuffer`). Its protocol filter model contains the plugin-filter field, but its conversion comments say some plugin filter names remain on the wire while being ignored by the engine. These are exactly the kinds of details that make a README-level “drop-in compatible” claim insufficient proof of full semantic parity.

Use Kairo to study:

- a Rust-native control-plane layout;
- `Omissible` request-field semantics;
- session parking/resume design;
- route-planner structure;
- config mapping and player update handling;
- how a separate voice crate can be integrated.

Do **not** use it as the only parity oracle, and do not copy its code before the full component-level license and source-access audit.

References:

- Repository: https://github.com/bongodevs/Kairo
- Latest release: https://github.com/bongodevs/Kairo/releases/latest
- Cargo manifest: https://github.com/bongodevs/Kairo/blob/master/Cargo.toml
- Protocol module: https://github.com/bongodevs/Kairo/tree/master/src/protocol
- REST router: https://github.com/bongodevs/Kairo/blob/master/src/rest/mod.rs

### 1.3 Hearth

Hearth is an older Rust Lavalink alternative with a materially different design:

- It separates scheduler and worker roles.
- It uses Kafka for inter-process job distribution and worker communication.
- A worker runs a guild job and receives control messages for pause/seek/resume.
- Its README explicitly says the project was pre-release and not production-ready.
- The inspected source uses older Rust dependencies and an older Serenity/Songbird setup. Its roadmap listed effects and SoundCloud as future work.
- The Hearth, Charcoal and hearth-interconnect repositories inspected here declare MIT licensing, but any code reuse still requires checking the exact files and all dependencies.

Use Hearth as a reference for a future **distributed scheduler / worker topology**, not as the baseline implementation for Lavalink v4 protocol parity. Do not introduce Kafka, Redis or a multi-process cluster in the first working node. Start with a correct single-node engine and add clustering only after the single-node state model is stable.

References:

- Hearth: https://github.com/HearthAudio/Hearth
- Architecture: https://github.com/HearthAudio/Hearth/blob/master/ARCHITECTURE.md
- Getting started: https://github.com/HearthAudio/Hearth/blob/master/GETTING_STARTED.md
- Charcoal client: https://github.com/HearthAudio/Charcoal
- hearth-interconnect: https://github.com/HearthAudio/hearth-interconnect

### 1.4 Songbird and Discord voice prior art

Songbird is useful for its separation of Discord Gateway coordination from the voice driver. Its architecture document explains why audio mixing/encoding/encryption should run on dedicated synchronous audio threads rather than blocking Tokio executor workers. It also describes bounded task communication, 20 ms mixer ticks, lazy input creation, track handles, event handling, and Opus passthrough where possible.

Songbird is a **library**, not a Lavalink server. Reuse its architecture ideas and assess its standalone connection facilities; do not couple the public REST/control-plane design to Songbird's internal types.

Reference: https://github.com/serenity-rs/songbird/blob/current/ARCHITECTURE.md

### 1.5 Prior-art comparison

| Project | Main value | Verified limitation / caution | Decision |
|---|---|---|---|
| Lavalink v4 | Authoritative protocol and behaviour oracle | Java/Kotlin internals and third-party audio/voice libraries must be replaced | Pin and differential-test |
| Rustalink / Kairo | Existing Rust node design and likely useful control-plane patterns | Older Rustalink trail vs current Kairo naming; Kairo's core crates are separate repos; public README claims do not prove every semantic edge case | Study, do not blindly copy |
| Hearth | Scheduler/worker distribution model | Pre-release; older dependencies; not established as exact v4 wire-compatible node | Later cluster reference only |
| Songbird | Discord voice-driver and realtime task architecture | Voice library, not Lavalink API server | Study voice separation and realtime scheduling |

---

## 2. Correct the existing NEXORA plan before using it

The `NICK-FURY-6023/NEXORA` default `main` tree inspected during this research exposed `PLAN.md` but no Rust source tree. That does not prove there is no local/untracked code or another branch; it means the checked remote default branch is not currently a source-code baseline. Have the coding agent inspect the actual local working directory and all branches before making changes.

The existing `PLAN.md` contains useful product intent, but several protocol assumptions must be corrected:

1. **Lavalink v4 WebSocket is outbound-only for application messages.** The client supplies handshake headers (`Authorization`, `User-Id`, `Client-Name`, and optional `Session-Id`). The server emits `ready`, `playerUpdate`, `stats` and `event`. Do not implement the old v3-style JSON `identify`, `play`, `pause`, `seek`, `volume`, `filters` or `voiceUpdate` inbound WebSocket commands.
2. **Playback control is REST-based in v4.** Player mutations use `PATCH /v4/sessions/{sessionId}/players/{guildId}`. Player removal uses `DELETE` on that path. Session resume configuration uses `PATCH /v4/sessions/{sessionId}`.
3. **Track loading is `GET /v4/loadtracks?identifier=...`**, not a new `POST /v4/loadtracks` endpoint. Bulk track decoding is `POST /v4/decodetracks`.
4. **Do not invent separate `/pause`, `/resume`, `/seek`, `/volume`, `/filters`, `/connect`, `/disconnect` or `/destroy` routes.** Those mutations belong in the player update payload or the documented player DELETE route.
5. **The route planner routes are `/v4/routeplanner/status`, `/v4/routeplanner/free/address` and `/v4/routeplanner/free/all`.** The old plan's `/v4/routes/global/...` and `/v4/routes/guild/...` paths are not the documented v4 routes.
6. **`/version` is separate from `/v4/info`.** Do not invent `/v4/info?version` as a version endpoint.
7. **A Lavalink session ID comes from the successful WebSocket `ready` response.** It is not an arbitrary client-provided `sessionId` in an `identify` JSON body.
8. **`PlayerKillEvent` and custom player events are not substitutes for the documented v4 event set.** Implement the documented event payloads first; extensions must not change standard event shapes.
9. **Discord live voice output is Opus audio over the Discord voice transport.** It is not accurate to say an Ogg Vorbis container is the only audio format Discord accepts. Ogg is a container; Opus is the encoded voice payload format. Input containers/codecs and the voice packet format are different layers.
10. **Old XSalsa20 voice encryption modes are not a modern compatibility target.** Implement the current Discord voice transport modes from the current Discord docs and separately implement DAVE E2EE. Do not conflate transport encryption with DAVE.
11. **Lavalink's standard filter set is not a generic collection of every audio effect.** The v4 standard fields are `volume`, `equalizer` (15 bands), `karaoke`, `timescale`, `tremolo`, `vibrato`, `distortion`, `rotation`, `channelMix` and `lowPass`, plus plugin filters. Extra compressor, high-pass, reverse or ringtone effects may be optional extensions, not replacements for exact standard behaviour.
12. **A target of “1000+ players” is a benchmark goal, not a design assertion.** It needs measured CPU, RSS, frame deficit, packet send timing, queue depth and latency under a stated workload.

Official contract references:

- REST: https://lavalink.dev/api/rest
- WebSocket: https://lavalink.dev/api/websocket
- v4 breaking changes: https://lavalink.dev/changelog/v4

---

## 3. Target feature matrix

Every row must exist in `SPEC/feature-matrix.md` with a status (`NOT_STARTED`, `SPEC_CAPTURED`, `IMPLEMENTED`, `TESTED`, `PARITY_VERIFIED`, `DEFERRED`, `BLOCKED`) and an evidence link/test name.

### 3.1 Protocol and node interface

- Lavalink v4 REST routes, methods, query parameters, headers, response bodies and error bodies.
- WebSocket upgrade at `/v4/websocket` with required handshake headers.
- `ready` response with session ID and resume status.
- Outbound `playerUpdate` at the configured interval.
- Outbound `stats` at the documented cadence.
- Track/player events with exact event names, end reasons, severity and field names.
- Session resumption, configured timeout, event backlog/replay semantics and disconnect cleanup.
- `/v4/info`, `/version`, `/v4/stats`.
- Route planner status and unmark-failed-address endpoints.
- Authentication, request error JSON, API version response header, request logging and metrics exception rules.

### 3.2 Player lifecycle

- Create on first player read/update where Lavalink does so.
- Read one player and list all players for a session.
- Track start, pause, resume, stop, replace, no-replace update.
- Seek and end-time marker handling.
- Volume update and filter update.
- Voice state update, voice connection, reconnect and teardown.
- Delete/destroy player.
- Track start/end/exception/stuck and voice-closed events.
- Player update position, connection state and ping.
- Player cleanup after idle / session timeout.

Implement this as an explicit state machine, not scattered booleans and `Option` fields with undocumented combinations.

### 3.3 Track and load-result contract

- `Track`: `encoded`, `info`, `pluginInfo`, `userData`.
- `TrackInfo`: identifier, seekability, author, duration, stream flag, position, title, URI, artwork URL, ISRC and source name, where the source supports them.
- Playlist info and selected track.
- `loadType`: `track`, `playlist`, `search`, `empty`, `error`.
- Single decode and bulk decode endpoints.
- Versioned source-specific payloads in the encoded track string.
- Backward-compatible decoder for previously issued Rust node track strings.

### 3.4 Standard filters

Implement standard wire types and behaviour for:

- Volume filter (separate from the player's output volume).
- 15-band equalizer (band indices 0–14).
- Karaoke.
- Timescale (speed, pitch and rate).
- Tremolo.
- Vibrato.
- Distortion.
- Rotation / stereo panning (often called 8D).
- Channel mix.
- Low-pass.
- Plugin filter map.

Keep parsing/validation and DSP execution separate. The REST layer must reject invalid settings with the same contract as the oracle. DSP tests need measured signal output, not only “the code returned Ok”.

### 3.5 Sources and providers

Start with:

1. HTTP/HTTPS direct stream (timeouts, redirect policy, range/seek when supported, content-type probing, bounded buffering).
2. Local files (disabled by default, explicit allowed roots, path traversal protection).
3. A generic source registry that can register built-in or plugin providers by identifier prefix and URL matcher.
4. Search results and playlist/album/artist metadata models.
5. Source-specific track codec and source metadata.

Then add individually versioned source adapters, prioritised by product needs: YouTube, SoundCloud, Bandcamp, Twitch, Vimeo and other providers. Spotify/Apple Music/Tidal-like metadata-only sources need a clearly documented playable-provider/mirroring policy; metadata access does not imply the service grants direct audio stream rights.

**YouTube isolation rule:** place all YouTube-specific request logic in its own adapter/service boundary. Keep it out of the player engine, protocol and source manager. Maintain provider contract tests and a compatibility changelog because upstream behaviour changes frequently. Use supported, authorized access paths and respect the provider's terms and access restrictions; do not design the node around bypassing access controls.

---

## 4. Recommended Rust workspace

Use a Cargo workspace with clean boundaries. The shape below is a starting point; Phase 0 may refine names, but it must not mix protocol DTOs, player state and audio processing in one giant module.

```text
nexora-audio-node/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── rustfmt.toml
├── clippy.toml
├── application.yml
├── README.md
├── CHANGELOG.md
├── LICENSE
├── THIRD_PARTY_NOTICES.md
├── SECURITY.md
├── SPEC/
│   ├── README.md
│   ├── upstream-lock.json
│   ├── feature-matrix.md
│   ├── rest-api.md
│   ├── websocket.md
│   ├── track-format.md
│   ├── player-state-machine.md
│   ├── filters.md
│   ├── audio-pipeline.md
│   ├── discord-voice.md
│   ├── dave-compatibility.md
│   ├── configuration.md
│   ├── plugin-contract.md
│   ├── deployment.md
│   └── fixtures/
│       ├── rest/
│       ├── websocket/
│       ├── track-codec/
│       ├── filters/
│       ├── configuration/
│       └── errors/
├── apps/
│   └── node/
│       └── src/main.rs
├── crates/
│   ├── protocol/          # Exact Lavalink v4 wire types and serializers
│   ├── config/            # YAML + env parsing, validation, redaction
│   ├── core/              # Node state, registries, lifecycle, shutdown
│   ├── session/           # Session ownership, resumption, event backlog
│   ├── player/            # Player state machine and commands
│   ├── track/              # Track model, source data, encoded-track codec
│   ├── source-api/         # Object-safe source/search provider contracts
│   ├── sources/            # HTTP/local and built-in source adapters
│   ├── audio-engine/       # Demux/decode/resample/buffer/encode pipeline
│   ├── audio-dsp/          # Lavalink-compatible filter chain
│   ├── voice-transport/    # Discord voice WS, UDP/RTP, pacing, transport crypto
│   ├── dave-adapter/       # DAVE/MLS dependency boundary; no custom crypto
│   ├── rest-api/           # Axum handlers, auth, routing, errors
│   ├── websocket/          # Upgrade, session attach/resume, outbound queue
│   ├── plugin-api/         # Versioned source/filter/event/plugin contracts
│   ├── plugin-host/        # WASM component host and capability enforcement
│   ├── observability/      # Metrics, tracing, health, runtime stats
│   └── cli/                # start, validate, version, doctor
├── plugins/
│   └── examples/
├── tests/
│   ├── contract/
│   ├── integration/
│   ├── voice/
│   ├── providers/
│   └── load/
├── benches/
├── fuzz/
├── docker/
│   ├── Dockerfile
│   ├── compose.yml
│   └── entrypoint.sh
├── deploy/
│   ├── systemd/
│   └── kubernetes/
└── docs/
    ├── architecture.md
    ├── operations.md
    ├── plugin-development.md
    ├── provider-development.md
    └── migration-from-lavalink.md
```

### Boundary rules

- `protocol` cannot depend on Axum, Tokio runtime state, audio or Discord libraries.
- `player` owns playback state and emits typed commands/events; it does not decode media itself.
- `audio-engine` consumes a source reader and produces timed audio frames. It does not know about REST requests.
- `voice-transport` accepts encoded Opus frames and connection information; it does not know about YouTube, playlist metadata or Lavalink JSON.
- `dave-adapter` wraps a tested dependency behind a small trait so the rest of the node is not tied to a crate's unstable API.
- `rest-api` and `websocket` translate protocol messages to domain commands/events; they do not own the state machine.
- `plugin-api` is versioned independently and is the only supported extension boundary.
- No crate should use a global mutable singleton for node/player/session state.

---

## 5. Audio and Discord voice architecture

### 5.1 Pipeline

```text
Source identifier
    ↓
Source registry / provider resolver
    ↓
Track metadata + source-specific encoded payload
    ↓
HTTP/file/media reader
    ↓
Container demux (Symphonia)
    ↓
Codec decode to PCM (f32 internal representation)
    ↓
Channel mapping + resampling
    ↓
Lavalink-compatible DSP chain
    ↓
Frame buffer / position clock / end-time marker
    ↓
Opus encoder (libopus binding)
    ↓
Discord packet scheduler
    ↓
Voice transport encryption + DAVE frame transform
    ↓
RTP/UDP send
```

Do not confuse a media container (MP4, WebM, Ogg) with a codec (AAC, FLAC, Opus, Vorbis, MP3) or with Discord's live voice packet format. Keep each layer explicit.

### 5.2 Libraries and ownership

| Responsibility | Preferred approach | What the project still owns |
|---|---|---|
| Demux + decode | Symphonia | Format probing, source readers, seek mapping, error handling, backpressure |
| Opus encode/decode | libopus through a maintained Rust binding | Encoder lifecycle, bitrate/complexity config, frame scheduling, packet accounting |
| DAVE / MLS | `davey` behind `dave-adapter`; evaluate official `libdave` Rust bindings as a fallback | Voice gateway state-machine integration, negotiation lifecycle, epoch transition orchestration and compatibility tests |
| Resampling | A maintained Rust resampler such as Rubato | Sample-rate/channel negotiation and realtime integration |
| Async control plane | Tokio + Axum + Serde | Node/session/player semantics and exact API compatibility |
| Metrics | Prometheus-compatible exporter + tracing | Metric definitions, labels/cardinality controls and node-specific measurements |

`davey` is a Rust DAVE implementation using OpenMLS, but the docs.rs page inspected during research showed sparse usage documentation. Keep it isolated and test it against current Discord DAVE behaviour. `libdave_rs` is another candidate described as safe Rust bindings over Discord's `libdave`; it brings native build/link dependencies. Make the decision with a proof-of-compatibility spike, not by assuming one crate is automatically production-ready.

### 5.3 Realtime scheduler

Do not run CPU-heavy decode, DSP, Opus encoding or encryption on ordinary Tokio executor tasks.

Use:

- Tokio for REST, WebSocket, provider requests, session timers and orchestration.
- A bounded command channel from the async control plane to the audio worker.
- Dedicated audio worker threads (or a carefully measured bounded blocking pool) for realtime frame processing.
- A fixed frame deadline based on the actual voice packet cadence.
- Bounded queues and explicit backpressure policies. Never allow unlimited decoded PCM to accumulate.
- Per-player counters for frames produced, sent, missed/nulled, queue depth, decode stalls, DSP time and send jitter.
- No blocking locks held while calling user/plugin code or doing network I/O.

### 5.4 Discord voice and DAVE

The bot/client still obtains voice state through the Discord Gateway and sends the voice connection data to the audio node through the Lavalink player `voice` update. The node then manages the voice connection to the Discord voice server. This is not the same thing as running the whole bot's normal Discord Gateway client inside the audio node.

DAVE is a separate E2EE layer, not a synonym for RTP transport encryption. Discord's developer documentation states that E2EE support became required for eligible calls starting 1 March 2026. It is therefore a mandatory compatibility requirement for a modern node, not a “later maybe” feature.

Build the voice subsystem in these layers:

1. Voice connection state and reconnect lifecycle.
2. Voice WebSocket protocol adapter and heartbeat/session state.
3. UDP/RTP transport and timing.
4. Current transport encryption modes.
5. DAVE protocol adapter with negotiation, group/epoch transitions and frame encryption/decryption.
6. Player-facing event and ping/stat reporting.

Never implement custom cryptographic primitives. Pin and test dependencies, use official Discord protocol materials, and test the full voice lifecycle against a controlled test bot.

References:

- Discord voice connections and DAVE: https://github.com/discord/discord-api-docs/blob/main/developers/topics/voice-connections.mdx
- DAVE protocol: https://github.com/discord/dave-protocol
- Discord libdave: https://github.com/discord/libdave
- davey crate: https://docs.rs/davey/latest/davey/
- libdave-rs: https://docs.rs/libdave-rs/latest/libdave_rs/

---

## 6. Plugin architecture (Phase 8)

### 6.1 No Java plugin compatibility

Lavalink's plugin ecosystem is JVM/Spring-oriented. Rust cannot load those `.jar` files as native Rust plugins. Do not build a fake compatibility layer that claims otherwise.

Create a Rust-specific plugin ABI with an explicit semantic version and host capability model.

### 6.2 Plugin categories

- **Source provider:** URL matching, identifier prefixes, search, track/playlist/album/artist resolution and source-specific track encode/decode.
- **Filter:** filter config schema, validation and audio-frame processing.
- **Event subscriber:** observe node/session/player/track/voice events.
- **Metadata modifier:** add namespaced `pluginInfo` fields.
- **REST extension:** register namespaced routes only if the host enables the capability.
- **WebSocket extension:** emit namespaced extension events without altering standard Lavalink event shapes.
- **Configuration extension:** declare a validated namespaced config subtree.

### 6.3 Recommended isolation model

Prefer **WASM Component Model / Wasmtime** for third-party or untrusted plugins:

- WIT defines the stable interface.
- Explicit capabilities control filesystem, network and host calls.
- Per-plugin memory, fuel/time and concurrency limits.
- Versioned manifest (`plugin.toml`) and compatibility declaration.
- Hash/signature or trusted-source policy for installed artifacts.
- A crashed/slow plugin must not bring down the node or miss the audio frame deadline.

If native dynamic libraries are added later, use a carefully versioned C ABI or an established ABI-stability layer. Do not expose Rust compiler-specific trait object layouts across a dynamic-library boundary. Native plugins should be opt-in and trusted only.

### 6.4 Minimum manifest

```toml
[plugin]
id = "example.source"
name = "Example Source"
version = "0.1.0"
api_version = "1"
kind = ["source"]
entry = "example_source.wasm"

[capabilities]
network = ["api.example.invalid"]
filesystem = []
rest_routes = []
```

The example domain is intentionally non-routable. Real source plugins must declare the minimum network domains they need.

---

## 7. Phased delivery plan and exit gates

Do not let an AI agent implement the full system in one unreviewed pass. Every phase ends with code, tests, a short report and an explicit gate.

### Phase 0 — Reference clone, specification and golden fixtures (**mandatory first**)

**Goal:** make the specification an artifact, not a memory of what an AI thinks Lavalink does.

Tasks:

1. Check and pin the latest intended Lavalink v4 release tag and commit SHA.
2. Clone the upstream repository to `reference/upstream-lavalink/` or a separate git worktree. Keep it read-only.
3. Build/run the pinned reference using the official example config and Docker or the documented build.
4. Capture its route list, config keys, filter schema, event names, error responses and player/session lifecycle.
5. Run a small compatible test client against it. Capture sanitized HTTP request/response pairs and server-to-client WebSocket messages.
6. Capture track encode/decode round trips for at least one known source and one synthetic/test source where possible. Do not store credentials, cookies, auth headers or private tokens in fixtures.
7. Build `SPEC/feature-matrix.md`, `SPEC/rest-api.md`, `SPEC/websocket.md`, `SPEC/track-format.md`, `SPEC/filters.md`, `SPEC/configuration.md`, `SPEC/discord-voice.md` and `SPEC/dave-compatibility.md`.
8. Create golden fixtures under `SPEC/fixtures/` and tests that can load them.
9. Record all uncertainty as `UNKNOWN` with the test needed to resolve it. Never make up an endpoint or event.

**Exit gate:** another engineer can implement the contract from `SPEC/` without guessing. No audio-node production code is started before the fixture set and feature matrix are reviewed.

### Phase 1 — Protocol crate and exact serialization

- Build v4 request/response/event DTOs.
- Implement optional-field semantics that distinguish **missing**, **null** and **present value** (often called an “omissible” field).
- Implement track and load-result serialization.
- Add golden tests for every model and error response.
- Add validation for invalid field ranges and unknown enum values.

**Exit gate:** all captured protocol fixtures round-trip and match the expected JSON shape, including omission/null behaviour.

### Phase 2 — Control plane, session manager and player state machine

- Node state and registry.
- WebSocket handshake and session attach.
- Session resume timeout, parked-session limit and event backlog.
- Player creation/update/get/delete.
- Typed command/event channels.
- `ready`, `playerUpdate`, `stats` and lifecycle event serialization.
- REST authentication, API version header and error middleware.

Use a fake audio engine at this stage. Test that all player state transitions and events work before real media decoding is introduced.

**Exit gate:** existing Lavalink clients can connect, create/read/update/delete players and resume sessions against the fake engine with protocol fixtures passing.

### Phase 3 — Source API, track registry and basic loading

- Define the source-provider trait and provider registry.
- Implement HTTP and local sources with safe URL/path policies.
- Implement metadata models, search/playlist result mapping and source-specific track data.
- Implement stable, versioned track encoding and decoding.
- Add a migration decoder for any legacy NEXORA track format only if such a format is found in the actual repository.

**Exit gate:** supported tracks resolve, serialize, decode and can be exchanged with a reference Lavalink node where the source type supports interoperability.

### Phase 4 — Audio engine and basic DSP

- Symphonia reader/demux/decode integration.
- PCM internal format and channel mapping.
- Resampler integration.
- Bounded frame buffer and accurate playback clock.
- Volume and 15-band EQ first; then the remaining standard filters.
- Opus encoder integration via libopus binding.
- Stuck detection, seek ghosting and track-end marker handling.

**Exit gate:** deterministic audio tests pass; sample output is within defined tolerances; no unbounded buffers; the engine runs for long-duration synthetic media without drift/leak.

### Phase 5 — Discord voice transport and DAVE

- Voice connection lifecycle.
- Voice WebSocket and UDP/RTP transport.
- Current transport encryption modes.
- DAVE adapter and protocol negotiation/epoch lifecycle.
- 20 ms pacing and packet/frame counters.
- Reconnect, remote-close and voice-server update handling.

**Exit gate:** a controlled test bot can join, play a test stream, pause, seek, resume, disconnect and reconnect on current Discord voice. DAVE negotiation and encrypted frame interoperability are verified. A “connect succeeded” log alone is not sufficient.

### Phase 6 — Full v4 parity and operational settings

- Finish all standard filters and error semantics.
- Route planner strategies and endpoints.
- All configuration keys documented by the pinned Lavalink release, including which are truly implemented versus compatibility-only.
- Environment variable override rules.
- Request logging and redaction.
- Prometheus metrics and node stats.
- Cleanup and graceful shutdown.

**Exit gate:** feature matrix is `PARITY_VERIFIED` for every non-provider core feature, or explicitly lists any divergence.

### Phase 7 — Hardening, compatibility and performance

- Differential tests against the pinned reference node.
- API and track-codec fuzzing.
- Property tests for serialization, seeking and filter parameter boundaries.
- Concurrency tests for many independent guilds.
- Load tests for queue saturation, provider stalls, reconnect storms and slow consumers.
- Linux x86_64 and ARM64 builds; Windows/macOS only when actual CI coverage exists.
- Docker non-root, systemd unit, health/readiness and upgrade instructions.

**Exit gate:** publish measured results with machine specs, workload definition, RSS, CPU, frame deficit, p50/p95/p99 API latency and track-load latency. Do not advertise a player-capacity number without reproducible evidence.

### Phase 8 — Rust-native plugin SDK and host

- Finalise plugin manifest, API versioning, capability model and error taxonomy.
- WASM component host and WIT interfaces.
- Source, filter, metadata and event plugin examples.
- Plugin install/disable/upgrade/rollback path.
- Plugin crash isolation, timeouts, memory/fuel limits and compatibility tests.

**Exit gate:** third-party plugin examples build independently and cannot mutate internal node state except through documented host interfaces.

### Phase 9 — Volatile and premium provider integrations

- YouTube adapter maintained as a separately testable module.
- SoundCloud, Twitch, Bandcamp and other providers one at a time.
- Metadata-only/mirroring providers with a transparent source attribution and rights policy.
- Provider capability matrix and fixtures with no secrets.

**Exit gate:** each source has independent resolver, error, rate-limit and regression tests. Provider breakage cannot crash the player engine.

### Phase 10 — Optional distributed mode

Only after single-node parity:

- Node registration and health.
- Scheduler/load balancer.
- Shared session or migration design.
- Optional Redis/Kafka adapter if a measured requirement justifies it.
- Cross-node player migration semantics.

Do not make Kafka or Redis mandatory for a single-node Lavalink-compatible deployment.

---

## 8. Testing and acceptance checklist

### Protocol contract

- [ ] Every documented REST route, method, query and status code captured.
- [ ] JSON field casing, optional fields, nulls and defaults match fixtures.
- [ ] Error JSON matches the reference shape.
- [ ] WebSocket handshake headers validated.
- [ ] No old client-to-server v3 op messages are expected in v4.
- [ ] `ready`, `playerUpdate`, `stats` and all standard event fixtures match.
- [ ] Session resume succeeds and expires at the configured timeout.

### Audio

- [ ] MP3/AAC/FLAC/WAV/Ogg/Opus and other enabled formats have explicit test coverage, according to actual Symphonia feature flags.
- [ ] Resampling and channel conversion tests.
- [ ] Opus frame size, bitrate and encoder reset tests.
- [ ] Every standard filter has deterministic input/output tests.
- [ ] Filter changes take effect at the correct frame boundary.
- [ ] Seek accuracy and seek ghosting tests.
- [ ] Stuck-track and end-time tests.
- [ ] Long-running stream tests for clock drift, buffer growth and memory leaks.

### Voice and DAVE

- [ ] Voice state update → voice connection → ready → media send.
- [ ] Current supported transport-encryption modes.
- [ ] DAVE protocol negotiation and transitions.
- [ ] Disconnect, reconnect and expired voice-server update handling.
- [ ] Correct event payloads for remote close and failed connections.
- [ ] Timing/jitter/frame deficit metrics.

### Security and operational

- [ ] Constant-time password comparison where appropriate.
- [ ] Rate limit and request-size limits.
- [ ] SSRF protection for HTTP source URLs (loopback, link-local, private and metadata IP policy).
- [ ] Local source filesystem allowlist and path traversal checks.
- [ ] Sensitive header/cookie/token redaction in logs and fixtures.
- [ ] Plugin sandbox capabilities and resource limits.
- [ ] Graceful shutdown drains or terminates sessions according to documented policy.
- [ ] Config validation fails clearly on invalid values.

### Performance reporting

Benchmark these separately: idle node; one stream; 10, 100 and 1000 players; filters off/on; mixed source formats; provider throttling; reconnect; slow consumer; CPU-bound filter chain. Report hardware, OS, compiler, release flags and exact test duration. Do not write “zero-copy” or “sub-millisecond” unless the benchmark measures it.

---

## 9. Repository safety and clean-slate strategy

“Zero se rebuild” should mean **new implementation from a clean architecture**, not destructive deletion of the only source tree.

Mandatory agent procedure before touching files:

1. `pwd`, `git status --short --branch`, `git branch --all`, `git log -5 --oneline`, `find`/tree inventory.
2. Identify tracked, untracked, ignored and generated files. Inspect nested Git repositories and submodules.
3. Record current remote URL, branch and commit SHA.
4. Create a preservation branch/tag or a separate git worktree before any restructure.
5. Create the new Rust workspace in a new branch/worktree or a clean directory. Keep old code under `legacy/` only if reviewed and approved.
6. Never run destructive commands (`rm -rf`, `git clean -xfd`, broad file deletion, history rewrite) without a specific file list and explicit approval.
7. Never force-push. Never push to NEXORA until the user explicitly approves implementation and publication.

The remote NEXORA default branch inspected for this research showed only `PLAN.md`; local/untracked files or another branch may differ. The agent must inspect the actual working copy rather than deleting anything based on the remote tree snapshot.

---

## 10. Master prompt for Claude Code / other coding agents

Paste this as the project-level instruction after opening the correct repository. The agent must work in small, reviewable phases.

```text
ROLE
You are the lead Rust systems engineer building an independent, Rust-native audio node with measured Lavalink v4 wire compatibility. You are responsible for protocol accuracy, audio correctness, Discord voice interoperability, reliability, test coverage, security and maintainability.

MANDATORY FIRST ACTIONS
1. Discover and read the installed `rust-anything` skill. Check the actual local skill paths used by this tool (for example `.claude/skills/rust-anything/SKILL.md`, `~/.claude/skills/rust-anything/SKILL.md`, or the agent's configured skill directory). Do not invent a path. If the skill is unavailable, state that and use current official Rust documentation and crate documentation instead.
2. Inspect the entire repository and Git state before editing. Record `pwd`, branch, HEAD, `git status`, tracked/untracked files, submodules, toolchain, Cargo workspace and existing tests.
3. Read `SPEC/README.md`, `SPEC/upstream-lock.json` and the current feature matrix. If they do not exist, do Phase 0 only.
4. Do not delete, overwrite or move existing code. Do not run destructive Git/filesystem commands. Preserve the old project with a branch/tag or separate worktree. Do not push or publish without explicit user approval.

PROJECT RULES
- Implement Lavalink v4 semantics, not a guessed or obsolete v3 protocol.
- v4 WebSocket uses handshake headers and server-to-client messages; playback mutations are REST calls.
- Keep protocol DTOs, player state, audio engine, voice transport, DAVE, providers and plugin host isolated.
- Use Symphonia for demux/decode, libopus bindings for Opus, a maintained resampler, and a maintained DAVE/MLS library behind an adapter. Do not write codecs, Opus, MLS or cryptographic primitives from scratch.
- Do not load JVM `.jar` plugins. Design a Rust-native versioned plugin API in Phase 8.
- Treat YouTube as a volatile provider adapter, isolated from the core. Respect provider terms and access restrictions.
- Treat Rustalink/Kairo, Hearth and Songbird as prior-art references. Do not copy code until the exact source and license of each copied file and dependency have been checked. Never assume a top-level MIT license covers private submodules.
- Do not add Kafka, Redis or other distributed infrastructure before a correct single-node implementation exists.
- No placeholder implementations, fake success responses, unimplemented endpoints hidden behind `200 OK`, or comments claiming features that do not work.
- Never claim 100% compatibility without passing the differential contract suite.

ENGINEERING METHOD
For every task:
1. State the narrow phase/task and acceptance criteria.
2. Inspect current code and relevant `SPEC/` fixtures.
3. Propose the smallest coherent design change.
4. Implement production code plus unit/contract/integration tests in the same task.
5. Run `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, and the relevant integration/fixture tests. If a command is unsupported by the current workspace, explain why and do not fabricate success.
6. Review for async lock misuse, unbounded channels, allocations on realtime paths, panic paths, stale task handles, secret leakage and untested error cases.
7. Report files changed, tests run, results, remaining gaps and next acceptance gate.

PHASE GATE
Do not skip Phase 0. Do not implement audio or provider features until the API contract, golden fixtures and player state machine are documented and reviewed. Work only on the currently authorised phase; do not silently advance into a broad rewrite.

OUTPUT STYLE
Be exact. Separate verified facts, assumptions and open questions. Cite the upstream docs or local SPEC fixture that justifies protocol decisions. Keep the feature matrix updated. Never say “done” when a test was not run.
```

### First task prompt — Phase 0 only

```text
Execute Phase 0: reference clone, specification and golden fixtures. Do not implement the new server yet.

1. Verify the latest intended Lavalink release and record its exact tag and commit SHA in SPEC/upstream-lock.json.
2. Clone the reference repository and run the pinned version in an isolated directory/container.
3. Enumerate every v4 REST route and schema; every WebSocket handshake header, outbound op and event; session resume semantics; track/load-result types; standard filter schemas; config keys; auth/error behaviour; stats and routeplanner endpoints.
4. Use a compatible test client to capture sanitized golden request/response and WebSocket fixtures. Redact all credentials and personal IDs. Include fixtures for missing/null/present fields and common errors.
5. Build the SPEC files described in the rebuild plan and a feature matrix with a test/evidence reference per row.
6. Compare the current NEXORA PLAN.md to the reference. Produce a correction report listing invalid endpoints, obsolete WebSocket assumptions, incorrect events and incorrect filter/audio assumptions.
7. Inspect Kairo and Hearth as prior art. Record exact commit/tag, folder map, features visibly implemented, unverified claims, license files and inaccessible/private submodules. Do not copy any code.
8. Stop at the Phase 0 exit gate and present the SPEC tree, fixture count, source pin, unresolved questions and review checklist.

Do not delete or modify existing NEXORA source files. Do not push to GitHub.
```

### Implementation task prompt — use only after Phase 0 review

```text
Implement only the next authorised phase from SPEC/feature-matrix.md.
Before coding, list the exact feature rows and fixtures covered by this task. Respect the workspace boundaries and crate dependency direction. Add the implementation and tests, run the required checks, update SPEC/feature-matrix.md, and stop at the phase exit gate. Do not jump ahead to providers, plugins or clustering. Do not delete legacy code or push changes.
```

---

## 11. Key risks and mitigations

| Risk | Why it matters | Mitigation |
|---|---|---|
| Protocol drift | AI-generated code can invent endpoints or use v3 semantics | Phase 0 pinned oracle + golden differential tests |
| Track codec mismatch | Existing clients may decode/play a track on one node but not another | Versioned codec, cross-node round-trip fixtures |
| DAVE integration | Modern Discord voice compatibility depends on correct DAVE support | Dependency spike, adapter boundary, current Discord protocol tests |
| Realtime jitter | Tokio tasks blocked by DSP/encoding can make every guild stutter | Dedicated audio workers, bounded channels, deadline metrics |
| Provider breakage | YouTube and other providers change independently of Lavalink | Separate adapters, fixtures, provider contract tests, isolated releases |
| Plugin ABI instability | Rust compiler ABI is not a stable dynamic plugin contract | Versioned WASM/WIT ABI; optional native ABI only later |
| Unreviewed third-party code | Top-level license may not describe submodules/dependencies | Per-repository/per-file license inventory and notices |
| Premature clustering | Distributed complexity hides local state bugs | Single-node parity first; cluster later |
| Destructive rewrite | Existing code or uncommitted work could be lost | Preservation branch/worktree; no broad deletion commands |

---

## 12. Research source list

Primary sources reviewed:

- Lavalink repository: https://github.com/lavalink-devs/Lavalink
- Lavalink REST API: https://lavalink.dev/api/rest
- Lavalink WebSocket API: https://lavalink.dev/api/websocket
- Lavalink v4 changelog: https://lavalink.dev/changelog/v4
- Lavalink plugins: https://lavalink.dev/api/plugins
- Kairo repository: https://github.com/bongodevs/Kairo
- Kairo Cargo manifest: https://github.com/bongodevs/Kairo/blob/master/Cargo.toml
- Hearth repository: https://github.com/HearthAudio/Hearth
- Hearth architecture: https://github.com/HearthAudio/Hearth/blob/master/ARCHITECTURE.md
- Songbird architecture: https://github.com/serenity-rs/songbird/blob/current/ARCHITECTURE.md
- Discord voice connections: https://github.com/discord/discord-api-docs/blob/main/developers/topics/voice-connections.mdx
- Discord DAVE protocol: https://github.com/discord/dave-protocol
- Discord libdave: https://github.com/discord/libdave
- davey crate: https://docs.rs/davey/latest/davey/
- libdave-rs crate: https://docs.rs/libdave-rs/latest/libdave_rs/

**Research boundary:** public repositories and documentation were inspected, including the visible root of Kairo and Hearth. Private Kairo submodules were not audited. A complete license and dependency-security audit remains a Phase 0 deliverable before any code reuse or release.
