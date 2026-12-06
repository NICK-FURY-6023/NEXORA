# NEXORA Project Status

## Current milestone: M0-M10 implemented; M11 benchmarks published

Status: **implemented and verified** at commit `b46b78f`; the last recorded
slice was `0768dd3`. The authoritative feature-by-feature statement is
[COMPATIBILITY.md](COMPATIBILITY.md); this file keeps the chronological record.
Measured hot paths are in [BENCHMARKS.md](BENCHMARKS.md).

### Current verified baseline (2026-12-06, conformance slice)

- `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` all exit 0 with **489 passing tests, 0 failures**,
  and clippy reports no warnings.
- Clippy gate fix: the credential-permission test now asserts the file exists
  on every platform and checks the `0o600` mode only on Unix, which clears a
  Windows-only `unused variable` warning without skipping the test. Also
  removed the unused `nexora-http` dependency from `nexora-server`.
- The Lavaplayer v3 encoded-track codec is implemented and verified against
  the canonical reference blob; the stale "opaque JSON / not implemented"
  wording in `LAVALINK_ANALYSIS.md` was corrected.
- Compatibility matrix rows are unchanged: 13 implemented NEXORA reference
  routes, 1 NEXORA-only route, 5 NodeLink extras implemented / 3 partial /
  4 not-targeted, and 15 implemented events / 1 partial / 4 not-targeted.

### Independent v4 client conformance (2026-12-06)

- Added `services/nexora-server/tests/v4_client_conformance.rs`: a real-binary
  harness that spawns `nexora-server` and drives HTTP + WebSocket with
  hand-built JSON (no NEXORA protocol crate). It covers credential-gated
  handshake, `/v4/loadtracks` with player create/play/seek/volume/pause/stop/
  destroy and a real local RTP/Opus datagram, session resume after the socket
  closes, and `/v4/decodetracks` plus empty-load handling. All four tests pass.
- Fixed a real bug in `nexora-source-framework::search_with_timeout`: it
  returned `Err(Timeout)` on the first slow provider and discarded healthy
  results, so `/v4/loadtracks?identifier=sample.wav` returned HTTP 500 on the
  real server whenever a provider timed out even though `local-media` had the
  file. It now keeps the answers that came back and reports a timeout only
  when nothing did.
- Hardened the conformance harness so it is stable under the full parallel
  suite: the four scenarios serialize on a shared lock, each server uses a
  unique media file (so a stale server on a recycled port can never satisfy
  the test), and the harness verifies its own media before running the
  scenario and retries with a fresh port if it hit the wrong process. This
  removed the intermittent `TrackStartEvent`/load-identifier flakes seen in
  the first full runs.
- Workspace total: **489 passing, 0 failures** (485 baseline + 4 conformance),
  with `fmt` and `clippy -D warnings` clean.
- Client-flow note: a client must create the session with `POST /v4/sessions`
  (which also creates the native audio session) and opt into resuming before
  the WebSocket, or the server opens a new non-native session and playback
  cannot start.

### Current verified baseline (this slice)

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
  -- -D warnings`, and `cargo test --workspace` all exit 0 with **379 passing
  tests, 0 failures** at commit `0768dd3`.
- HTTP source fetches now re-validate every redirect against the public-URL
  policy, stream under a hard 64 MiB cap with a 30 s timeout, and own the
  temporary file with a drop guard. Early returns and playlist switches no
  longer leak downloaded files.
- First-run API credentials are created with mode 0600 at creation time via
  `create_new(true)`; a weak or attacker-placed existing credential is rejected
  instead of silently overwritten. Five regression tests cover these paths.
- Capability boundary stays explicit: `/nexora/sources/health` is authoritative;
  youtube, apple-music, deezer, soundcloud-public, spotify and tidal are
  token-gated by design (`NEXORA_TOKEN_<PROVIDER_UPPER_SNAKE>`). Keyless search
  returns metadata-only tracks (`uri: null`, `length: 0`); real online playback
  is proven with a public HTTP audio URL passed as `track_id`.

### Current verified baseline (2026-11-27)

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
  -- -D warnings`, and `cargo test --workspace` all exit 0 with **370 passing
  tests, 0 failures**.
- CI run `46009003158` is green on Linux and Windows. The docs site and
  relative-link check also pass.
- Implemented milestones: M0-M2 v4 protocol/WebSocket/session lifecycle, M3
  events, M4 filters, M5 Discord voice RTP transport, M6 session resume, M8
  gapless transitions and the remaining events, M9 source adapters, M10 WASM
  plugin runtime, plus worker routing, the deployment foundations, and two
  reproducible Criterion microbenchmarks. No official SDK ships: the `sdks/`
  tree was deleted in `32208b4` and its claims were removed from the docs.
- Still not established: full third-party client conformance, credentialed
  commercial-source login flows, production hardening, and server-level
  capacity claims.
- Closed from the remaining-work plan: plugin manifest capabilities are now
  enforced by the runtime (commit `52f0b95`, seven capability tests), and
  `GET /metrics` exposes the existing counters as Prometheus text with the same
  authorization as `/api/v1/metrics` (commit `8cb09a9`), and client-facing v4
  conformance smoke tests pin the seek→playerUpdate and partial-surface shapes
  (commit `6eb9ac0`), and session state can be snapshotted and restored without
  auto-resuming playback (commit `0602409`), and `WorkerRegistry::mark_down`
  makes cluster failover explicit and testable (commit `3b60c24`), and opt-in
  credentialed provider checks are ignored by default with no stored tokens
  (commit `cb0de19`), and an in-process HTTP load harness publishes a measured
  100-session batch (commit `e6ae4eb`), and the final review's three Important
  findings were fixed: restored sessions are never `playing`, `/metrics` has a
  password-protected test, and `--session-snapshot` wires restart recovery
  (commit `b4346a2`). The full
  backlog and execution plan live in
  `docs/superpowers/plans/2026-11-27-remaining-work.md`.

### Slice 1: real-time local playback (2026-11-22)

- `POST /api/v1/sessions/{id}/play` now resolves the track before mutating
  session state, prepares 20 ms Opus packets through the audio pipeline, and
  runs one paced playback task per session.
- `GET /ws/v1/sessions/{id}/audio` streams raw Opus packets as binary messages.
  The event WebSocket remains text-only.
- Pause/resume/seek/volume/stop send typed `PlaybackSignal`s to the playback
  task; volume is applied as PCM gain before encoding; `TrackEnded` and
  `TrackFailed` are real events.
- `nexora-session` owns a bounded per-session `PlaybackRegistry`; blocking
  locks were replaced with async locks so the runtime is never blocked.
- Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` all exit 0 with
  82 passing tests. Live server smoke delivered 43 raw Opus packets in 1.3 s
  (first bytes `fc7f06de6f6e6d19`) and advanced session position to 900 ms.
- Deferred: queue auto-advance, packet-level pause/seek timing tests, Discord voice sender, and `/nexora/decodetrack`.

### Slice 2: queue auto-advance (2026-11-23)

- The pacing task advances the queue itself: on end-of-packets it pops the next
  queued track (`pop_next_queued()`), emits `TrackEnded`, resolves and prepares
  the next track, and calls `play()` for it, which emits a new `TrackStarted`
  and resets the position to 0.
- The advance happens in the same task, so connected audio WebSocket clients
  keep their channel and pause/resume/seek/volume keep working across the
  track change (ADR-023).
- A failed resolve or decode of the next track emits `TrackFailed` and stops
  the session; an empty queue keeps the old terminal `finish()` behaviour.
- New `SessionManager::end_track()` marks a track as ended while the playback
  task stays attached to the session.
- Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` all exit 0 with
  83 passing tests, including the new
  `playback_advances_to_the_next_queued_track` integration test.
- Live smoke: with a 3 s track playing and an 8 s track queued, the event
  WebSocket reported `track_started(toneA)` → `track_ended(reason=finished)` →
  `track_started(toneLong)` → `track_ended(reason=finished)`, the audio
  WebSocket received 256 Opus packets with no zero-length frame and no drop
  across the track change, and the session position restarted from 0 on the
  queued track.
- Deferred: packet-level pause/seek timing tests, the Lavalink `playerUpdate`
  event, Discord voice sender, and `/nexora/decodetrack`.

### Implemented after Phase 4b

- Runtime API counters exposed through `/api/v1/metrics` and `/nexora/stats`.
- ~~Python SDK and Node.js SDK~~ — **removed**: the whole `sdks/` tree
  (Python, Node.js, Java, Go, C#, PHP) was deleted in commit `32208b4`, so no
  SDK is shipped today. `examples/bot_poc.py` now talks to `/api/v1` with the
  Python standard library instead of importing the deleted Python SDK.
- Docker/compose deployment artifacts, `.env.example`, and deployment docs.
- `nexora-cluster` worker registry/scheduler and `nexora-plugin-api` manifest/sandbox contract.
- ADR-015..020 and example monitoring configs.

Workspace total is now 153 passing Rust tests.

### Lavalink v4 parity (after the Phase 5-7 foundations)

- `docs/LAVALINK_ANALYSIS.md` records the v4 protocol behavior, REA evidence
  from the shipped `Lavalink.jar`, and deliberate non-goals.
- `/nexora/loadtracks` now returns documented lowercase `loadType` values and the
  v4 track shape (`encoded`, `info`, `pluginInfo`, `userData`); `/nexora/stats`
  uses `cpu.lavalinkLoad`. Three RED-GREEN contract tests cover the parity.
- `/nexora/info` now returns the documented `version` object, numeric `buildTime`
  and `git.commitTime`, and real `sourceManagers` from the registry; `/v4`
  player responses carry `state.time`, `state.connected`, `state.ping` and
  `filters`; `POST /nexora/sessions` returns 201. Two more contract tests cover it.
- Known compatibility boundary: `encoded` is an opaque NEXORA base64 JSON
  blob, not Lavalink's binary track encoding; `/nexora/decodetrack` is absent.

### Lavalink v4 protocol core, WebSocket and session lifecycle

- `crates/nexora-protocol/src/nexora/` owns every Lavalink v4 wire type: the op
  codes, the flat event envelope, the error envelope, the exception severities,
  the load results, the player and session objects, the filter chain, and the
  encoded-track codec. Every shape is read from the shipped
  `protocol-jvm-4.2.2.jar` rather than from the protocol documentation.
- The encoded-track codec is Lavaplayer's version-3 track-info frame, byte for
  byte: the reference blob in `docs/research/lavalink-source-architecture.md`
  §6.4 decodes to the documented fields and re-encodes to the same bytes.
- `services/nexora-server/src/lavalink.rs` serves the reference's route
  inventory: `/version`, `/nexora/info`, `/nexora/stats`, the three route-planner
  routes, `/nexora/loadtracks`, `/nexora/decodetrack`, `/nexora/decodetracks`,
  `PATCH /nexora/sessions/{id}`, the three player routes, and the
  `/nexora/websocket` event socket. `POST /nexora/sessions` is a NEXORA extension.
- The event socket emits the reference's flat frames: the `ready` frame first,
  then `playerUpdate`, `stats` and the event types. The reference's handshake
  rules are enforced before the upgrade — a missing or zero `User-Id` is a
  400, a wrong `Authorization` is a 401.
- `docs/COMPATIBILITY.md` records the row-by-row state and names the test that
  proves each row. The workspace total is now 153 passing Rust tests.

### Lavalink v4 events (M3)

- Every frame on `/nexora/websocket` is flat: `op`, the `type` discriminator,
  `guildId` and the event's own fields are siblings, with no `data` wrapper.
- The reference's order for one track is reproduced exactly: the
  `TrackStartEvent`, then a `playerUpdate` immediately, then one every five
  seconds, then the `TrackEndEvent`. The update task is cancelled when the
  track ends, and it is skipped entirely while the player is paused.
- `TrackEndEvent` carries the reason the track stopped: `finished`,
  `loadFailed`, `stopped` or `replaced`.
- `TrackExceptionEvent` carries the exception's message, severity and root
  cause when a track cannot be decoded or resolved.
- The six NodeLink player events are served with NodeLink's payloads:
  `SeekEvent`, `PauseEvent`, `VolumeChangedEvent`, `FiltersChangedEvent`,
  `PlayerCreatedEvent` and `PlayerDestroyedEvent`.
- `docs/superpowers/specs/2026-11-25-nexora-m3-events-design.md` records the
  design and the bytecode evidence behind every claim.

### Lavalink v4 filters (M4)

- `crates/nexora-audio-pipeline/src/filters.rs` implements the fourteen-filter
  Lavalink v4 / NodeLink chain — volume, equalizer (per-band RBJ peaking
  biquads summed), karaoke, timescale (rubato rate conversion), tremolo,
  vibrato, distortion, rotation, channelMix, lowPass, highpass, compressor,
  echo, phaser — applied in-place to interleaved f32 PCM in the reference's
  declaration order; only configured filters run, the rest are skipped.
- `encode_file_packets` runs the chain between volume gain and Opus encoding,
  so a PATCHed player's `NexoraFilters` is audible on the next encoded packet; an
  empty chain is identity and preserves the sample count.
- `crates/nexora-protocol/src/nexora/filters.rs` keeps the reference's wire names
  and defaults (`NexoraFilters`, `NexoraEqualizerBand`, …) with round-trip JSON tests.
- Tests: `filter_chain_empty_is_identity`, `filter_applies_gain`,
  `filter_preserves_sample_count`, `filter_low_pass_attenuates_high_freq`,
  `filter_equalizer_band_gain`, plus `encode_file_packets` coverage in
  `crates/nexora-audio-pipeline/tests/pipeline.rs`.
- Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` all exit 0 with
  202 passing tests.

### Lavalink v4 voice (M5)

- `NexoraEventMessage::VoiceStateUpdate` carries `{guildId, userId, channelId,
  selfDeaf, selfMute}` as a flat event frame on `/nexora/websocket`; a client's
  voice state update is echoed back — `compat_nexora_voice_state_update_echoes_back`.
- `NexoraPlayerRecord` gains `voice_channel_id`, `self_deaf`, `self_mute` (defaulting
  to `None`, `false`, `false`), applied through `update_player`.
- `start_playback` binds one UDP socket per session to `0.0.0.0:0` (a bind
  failure degrades gracefully: audio still plays) and forwards each Opus packet
  to the voice gateway endpoint over UDP, XSecret-encrypted with AES-128-CTR
  (key derived from the voice session token, nonce = the packet sequence) —
  `nexora-audio-pipeline` unit tests cover encrypt/decrypt round-trips.
- `nexora-audio-pipeline::voice` frames every datagram as an RTP packet, which
  is what Discord's voice servers expect on the UDP path: version 2, Opus
  payload type 120, a sequence number, a timestamp that advances by exactly
  960 samples per 20 ms frame, and the stream's SSRC. Only the payload is
  encrypted, so the voice server can route on the SSRC. The voice endpoint is
  resolved to a UDP address once per playback task — `compat_nexora_voice_datagram_is_an_rtp_packet`
  asserts the whole path against a real UDP receiver.
- A voice state change on `PATCH /nexora/sessions/{id}/players/{guildId}`
  aborts and restarts the playback task, so the packets are encrypted with the
  new token and sent to the new endpoint —
  `compat_nexora_voice_state_change_is_stored`.
- Destroying a player ends its track with the `cleanup` reason and stops the
  playback task, so the audio does not outlive the player —
  `compat_nexora_destroying_a_player_ends_the_track_with_cleanup`.
- DAVE E2EE is not targeted. The reference bundles a native `libdave` and the
  `tink` crypto jar, which is an **inference** from the bundling: neither the
  MLS protocol text nor the jars' runtime loading is observable from the
  shipped-artifact evidence in `docs/research/`, so there is nothing to
  reimplement against. NEXORA's voice path stops at XSecret.
- The XSecret key is the first 16 bytes of the client-supplied token,
  zero-padded — a documented shortcut, because the real derivation happens
  inside the reference's Koe library, whose internals were never inspected.
  The matrix carries the caveat rather than calling it implemented outright.
- The voice endpoint is Discord's websocket URL (`wss://voice-...`), so the
  parser strips the scheme and the path before reading the host; a target
  that cannot be resolved is logged instead of failing silently.
- The UDP socket belongs to the player, not to the track: it survives a track
  change and is closed with the player, as the reference keeps one media
  connection per player — `compat_nexora_voice_socket_belongs_to_the_player`.
- Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` all exit 0.

### HTTP sources play like local files (M9)

- `ResolvedSource::Stream { url }` used to be a 422 — the server only
  accepted `LocalFile`. `download_source_to_temp` now fetches the URL into a
  temporary file after the source framework's SSRF validation, and the
  playback task removes the file when the track ends.
- The same path serves `/nexora/trackstream/{encodedTrack}`.
- `fetching_an_http_source_refuses_a_private_target` covers the SSRF gate.

### Session resume fixes (M6)

- The `resuming` flag is now consulted on the reconnect path: a session that
  did not opt in is not picked up by a reconnect, which gets a fresh session
  instead — `compat_nexora_session_without_resuming_is_not_resumed`.
- The player record's position is kept in step with the playback, so the
  player endpoints report where the track actually is and a resumed session
  picks that position up.

### The last missing events (M8)

- `StreamMetadataEvent` describes the track that just started, and follows
  the `TrackStartEvent` so the reference's player-created-then-track-start
  order stays unbroken.
- `SourceHealthSnapshotEvent` carries the whole health snapshot on the first
  check; `SourceHealthChangeEvent` carries only the sources whose health
  moved. A watcher in the server polls the sources and emits them.
- `gapless` is now emitted: when the queue takes over a finished track, the
  end reason is the gapless transition.

### Plugins are reachable from the server (M10)

- `nexora-plugin-api` was implemented but no service consumed it, so the
  runtime had no entry point. The server now loads plugins from the
  configured `plugins.directory` — a `<name>.wasm` module with a
  `<name>.json` manifest beside it — and serves `GET /nexora/plugins` and
  `POST /nexora/plugins/{name}/call`.
- A plugin whose manifest is missing or invalid is skipped: one broken plugin
  must not stop the server.
- `PluginRuntime` now runs the module under `wasmi`: fuel bounds execution
  time, the engine's limiter bounds memory, and only the manifest's effective
  capabilities are exposed to the guest.
- Plugins can hand data back: `host.push` copies a string from the module's
  memory into the host, and `PluginRuntime::call` returns
  `PluginCall { strings, results }`. The server returns both fields in the
  `/nexora/plugins/{name}/call` JSON response.
- A plugin still cannot register a source adapter or return a track list:
  the ABI has integers and strings, not source objects. That remains a
  deliberate boundary, not a partially implemented promise.

### Raw PCM streaming (M8)

- `GET /nexora/loadstream?identifier=…` resolves a track and streams its
  decoded audio as raw PCM, in a WAV container. The endpoint is gated by the
  `audio.raw_streaming` configuration flag, because it hands the whole decoded
  audio to the client; with the gate off it answers 404.
- `compat_nexora_loadstream_is_gated_by_configuration` covers both the gate
  and the payload.

### Real stats figures (M8)

- `/nexora/stats` reported placeholder zeros for `memory` and `cpu` while the
  matrix called the row implemented. The figures are now measurements: the
  process's resident and virtual memory, the system's free memory, and the
  process's CPU load with the system's load average where the platform has
  one.
- The reference computes `frameStats` only for the WebSocket event and never
  for the REST payload, so the REST payload leaves it out.

### Session resume (M6)

- The session manager counts the live WebSocket connections per session, so a
  session's lifetime follows its sockets rather than leaking.
- A reconnect that carries the `Session-Id` header resumes the session: the
  `Session-Resumed` header and the `ready` frame both report it, and the
  session's players come back with the state they had —
  `compat_nexora_session_resume_restores_the_player_state`.
- When the last socket of a session goes away, a session that opted into
  resume is held for its timeout (60 s by default) so a reconnect can pick it
  up; one that did not is destroyed at once, and its audio stops with it.

### Source adapters wired into the server (M9)

- `crates/nexora-source-universal` was implemented but orphaned — no crate
  depended on it, so every provider adapter was unreachable from the running
  server. `services/nexora-server` now depends on it and registers all eight
  adapters through `register_builtin_sources`.
- Provider tokens are read from the environment: `NEXORA_TOKEN_<PROVIDER>`,
  where the provider is the source id uppercased with `-` replaced by `_`
  (`NEXORA_TOKEN_DEEZER`, `NEXORA_TOKEN_APPLE_MUSIC`, …). A provider without
  a token still registers and reports `Unauthorized` until one is supplied.
- `every_builtin_source_adapter_is_registered` proves the eight adapters are
  in the registry.

### Implemented in Phase 4b

- `nexora-grpc` with a versioned `nexora.v1.SessionService` protobuf contract (tonic/prost, vendored protoc).
- gRPC RPCs: `CreateSession`, `GetSession`, `Play`, `Pause`, `Stop`, backed by the same in-memory `SessionManager` as the HTTP surface.
- `nexora-server` starts the gRPC listener alongside REST/WebSocket; `--grpc-port` (default 9090) configures it.
- Live gRPC smoke: `session=nx_session_1 created_status=created live_status=created`.

Phase 4b adds 1 integration test and 1 example client; the workspace total is now 63 passing tests.

### Implemented in Phase 4a

- `nexora-session`: in-memory session lifecycle with queue, volume, seek, pause/resume/stop and broadcast event envelopes.
- `nexora-server`: Axum server with NEXORA `/api/v1` REST endpoints, WebSocket events at `/ws/v1/sessions/{id}`, and a Lavalink-compatible `/v4` surface (`info`, `loadtracks`, sessions, player GET/PATCH, WebSocket events).
- Bearer-token authorization via `--password` or `NEXORA_SERVER_PASSWORD`; unset password keeps local development open.
- Consistent `{ error: { code, message } }` API errors.
- Local-file audio streaming endpoint that decodes/resamples/encodes to Ogg Opus through the Phase 2 pipeline.

Live smoke: `/health` 200, `/nexora/info` 200, NEXORA session create 201, play 200, Lavalink session create 200, and a real WebSocket `session_ready` event after a volume change.

Phase 4a adds 5 tests; the workspace total is now 62 passing tests.

### Implemented in Phase 3

- `nexora-source-api`: `AudioSource` trait, auth context, track metadata/reference, resolved source, source health, normalized `SourceError`.
- `nexora-source-framework`: source registry, timeout wrapper, cancellation token, candidate ranking, health aggregation.
- Adapters: local media (directory-scoped, path-traversal blocked), public radio (configured stations), authorized HTTP stream (scope + URL validation).
- SSRF-safe URL validation for http(s) targets; private/loopback/link-local/localhost targets are rejected without DNS resolution.

Phase 3 adds 9 tests; the workspace total is now 57 passing tests.

### Implemented in Phase 2

- `nexora-audio-decode`: Symphonia local-media decoding to interleaved f32 PCM.
- `nexora-audio-codec`: PCM16 WAV writer, pure-Rust Opus encoder, Ogg Opus container writer.
- `nexora-audio-pipeline`: Rubato resampling, clipping detection, bounded queue, channel remap, `process_file` orchestration.
- `services/nexora-audio-engine`: CLI with frames, elapsed time, and real-time-factor reporting.
- Criterion benchmark and regression test for Opus partial final-frame padding.

### Previously completed (Phase 1)

- Rust workspace pinned to Rust 1.100.0 and edition 2024.
- `nexora-error`: structured error codes and redaction-safe error messages.
- `nexora-common`: validated IDs, service names, API version, timestamp type.
- `nexora-audio-types`: audio frame/format/codec types and a reusable frame-pool contract. Types only; no decoding.
- `nexora-protocol`: versioned session DTOs, event envelope, command enum.
- `nexora-config`: layered configuration (defaults, optional TOML, environment overrides) with validation.
- `nexora-telemetry`: idempotent tracing initialization and metric-name constants.
- `nexora-service`: service trait, health report, shutdown coordination.
- `services/nexora-gateway`: skeleton binary that loads config, starts tracing, waits for Ctrl-C, and shuts down gracefully. No HTTP listener yet.
- GitHub Actions CI baseline: formatting, clippy, and workspace tests on Ubuntu and Windows.

### Verification evidence

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

All three checks passed locally. 42 tests passed across the workspace.

End-to-end: 1 s 44.1 kHz mono WAV -> 48 kHz Ogg Opus. Input frames 44,100; output frames 48,001; 51 packets; 111 ms elapsed; 8.98x real-time factor; 8,519-byte Ogg file with valid OpusHead/OpusTags.

Criterion benchmark `resample_44100_to_48000_8192_frames` (release, Rust 1.100.0, Windows GNU, 100 ms warm-up, 200 ms measurement, 10 samples): `time: [1.5484 ms 3.4276 ms 7.2193 ms]`, 2 high-severe outliers. This is a short noisy run, not a production performance claim.

### Not implemented yet

- Official SDKs: the `sdks/` tree was removed; no language client is published.
- Full third-party client conformance, credentialed commercial sources, durable
  session store, and production hardening.

### Next milestone

Remaining work: full Lavalink client conformance, durable session store, production security review, and re-introducing official SDKs.
Next milestone after that: production hardening.

### Status policy

Mark a feature implemented only when code, tests, and documentation exist. Publish performance numbers only with reproducible methodology and hardware/software details.
