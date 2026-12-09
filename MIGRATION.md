# Migration from Lavalink v4

`lavalink-rs` is intended to be a drop-in audio node for bots that already
speak the Lavalink v4 REST and WebSocket protocols.

## Endpoint mapping

The commonly used Lavalink v4 routes are available under the same paths:

- `GET /v4/loadtracks`
- `GET /v4/decodetrack`
- `GET|POST /v4/sessions/{sessionId}`
- `GET|PATCH|DELETE /v4/sessions/{sessionId}/players/{guildId}`
- `POST /v4/sessions/{sessionId}/players/{guildId}/play`
- `POST /v4/sessions/{sessionId}/players/{guildId}/stop`
- `POST /v4/sessions/{sessionId}/players/{guildId}/pause`
- `POST /v4/sessions/{sessionId}/players/{guildId}/seek`
- `POST /v4/sessions/{sessionId}/players/{guildId}/volume`
- `POST /v4/sessions/{sessionId}/players/{guildId}/filters`
- `GET /v4/websocket`

The static OpenAPI contract is `docs/openapi.yaml`.

## Authentication

Set `server.password` in `application.yml`. Clients continue to send the
same HTTP Basic authorization header used with Lavalink v4. `/version` and
`/health` remain public; `/v4/info`, `/metrics`, and control routes require
authentication when a password is configured.

## Track identifiers

Tracks use Lavalink's opaque base64 track format. A track contains:

- source-manager name;
- provider identifier;
- metadata;
- optional user data.

Clients should treat `track.encoded` as opaque and send it back unchanged in
the WebSocket `play` operation or REST `track` field.

## Snowflakes

Incoming `guildId` and `channelId` values may be strings or numbers. Outbound
Lavalink events serialize `guildId` as a string.

## Voice sequence

1. Send the Discord voice-state update to the node with `op: "voice"`.
2. Wait for the voice gateway/UDP connection to become ready.
3. Send the encoded track with `op: "play"`.
4. Handle `TrackStartEvent`, `PlayerUpdate`, `TrackEndEvent`, and
   `TrackExceptionEvent` frames.

The voice payload should include the Discord user ID, voice session ID,
token, and endpoint. Incomplete voice state is reported through node logs and
playback failure events.

## Operational differences

- DAVE/MLS is not yet interoperable. The node uses Discord's standard RTP
  encryption path and explicitly marks DAVE MLS activation as unsupported.
- Sources are decoded in memory. Deployments with very large tracks must set
  conservative `audio.decode.max-file-size-mib` and
  `audio.decode.max-duration-seconds` values.
- TLS should be terminated by a reverse proxy or service mesh.
- Provider extraction logic is independent of the Lavalink protocol and may
  require updates when public provider APIs change.

## Health and metrics

Use `GET /health` for liveness/readiness checks. Use `GET /metrics` for
Prometheus scraping. The node exposes player/session gauges, HTTP request
counters, track-load latency, error counters, and audio frame counters.
