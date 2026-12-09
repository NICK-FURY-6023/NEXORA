# Architecture

## Request path

1. Axum receives a REST request or WebSocket upgrade.
2. Security middleware applies the public-route exception, IP allowlist,
   Basic authentication, and per-IP token bucket.
3. REST handlers mutate `SessionManager` state and publish typed events.
4. WebSocket operations are parsed into a strict inbound enum and then
   applied to the same session/player state.

## Playback path

1. `PlaybackManager` starts a generation-scoped task for a guild.
2. The encoded track is resolved through its registered source manager.
3. `AudioPipeline` decodes media, converts it to stereo 48 kHz PCM, applies
   filters, and encodes 20 ms Opus packets.
4. The scheduler honors cancellation, pause, and seek state and sends packets
   through `VoiceTransport` with bounded backpressure.
5. Completion clears the current track or launches the next queued track.

Every player owns a monotonically increasing generation. A stale task cannot
modify a newer track after cancellation or replacement.

## Voice path

1. The bot sends Discord voice session data to the WebSocket `voice` op.
2. `VoiceManager` opens the Discord Voice gateway WebSocket.
3. The node identifies, selects Opus/UDP, receives an allocation and RTP key,
   and starts a UDP sender.
4. `RtpSender` writes Discord RTP headers and encrypts payloads with
   XSalsa20-Poly1305 before transmission.

## Concurrency model

- Tokio owns all network and playback tasks.
- DashMap stores sessions, players, and active playback tasks.
- Parking-lot mutexes protect individual player state.
- Broadcast channels fan out events to WebSocket clients.
- A bounded voice packet channel prevents unbounded memory growth when
  Discord's UDP path cannot keep up.

## Extension points

- `AudioSource` registers a source manager.
- `VoiceTransport` allows an alternative packet sink.
- `Plugin` receives lifecycle events and commands.
- `EventHandler` observes typed node events.
- Configuration and metrics are injected into `AppState`.
