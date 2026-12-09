# Migrating from Lavalink v3 (Java) to lavalink-rs v4

`lavalink-rs` implements the Lavalink **v4** protocol. This document describes what changes if you replace a Java Lavalink v3 node with `lavalink-rs`, what stays the same, and where the two are deliberately incompatible.

The short version: the v4 REST and WebSocket surfaces are close enough that most clients work with only a configuration change. The differences are concentrated in session resumption, the error envelope, and a handful of capabilities that Java Lavalink has and this node does not.

## Endpoint mapping

The node registers the following paths. This is the complete route table.

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/version` | Public. |
| GET | `/health` | Public. |
| GET | `/metrics` | Prometheus exposition. |
| GET | `/v4/info` | Node capabilities. |
| GET, POST | `/v4/loadtracks` | Query string or JSON body. |
| GET, POST | `/v4/decodetrack` | Query string or JSON body. |
| POST | `/v4/decodetracks` | Batch decoding. |
| GET, PATCH, DELETE | `/v4/sessions/{session_id}` | Session state. |
| GET | `/v4/sessions/{session_id}/stats` | Session statistics. |
| GET | `/v4/sessions/{session_id}/players` | Player list. |
| GET, PATCH, DELETE | `/v4/sessions/{session_id}/players/{guild_id}` | Player state. |
| GET | `/v4/sessions/{session_id}/players/{guild_id}/stats` | Player statistics. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/play` | Start playback. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/connect` | Connect to voice. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/disconnect` | Leave voice. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/destroy` | Destroy the player. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/stop` | Stop playback. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/pause` | Pause. Body optional. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/resume` | Resume. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/seek` | Seek. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/volume` | Set the volume. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/filters` | Replace filters. |
| POST | `/v4/sessions/{session_id}/players/{guild_id}/changeSlider` | v3-compatible volume alias. |
| GET | `/v4/websocket` | Control WebSocket. |

Notable route-level differences from Java Lavalink v3:

- The v3 `GET /v4/loadtracks` returned a bare track object for a single result and a wrapper object for search results. This node always returns the v4 `loadType`-tagged envelope described below.
- The v3 `PUT`/`PATCH` semantics for filters are not present. Filters are replaced wholesale with `POST .../filters` carrying `{ "filters": { ... } }`.
- The v3 `GET /v4/loadtracks` identifier parameter is still named `identifier`.

The complete machine-readable contract is [`openapi.yaml`](openapi.yaml).

## Session identifiers

Lavalink v3 derived the session identifier from the `sessionId` sent in `identify`, and clients that used the default `main` session worked unchanged. This node does the same:

- `identify.sessionId` names the session. The default `main` behaves as expected.
- The session identifier is validated: non-empty, at most 128 bytes, and only the characters `A-Z`, `a-z`, `0-9`, `-`, `_`, `:`, `.`. A session identifier containing a slash or a space is rejected with HTTP `400`.
- Every REST route uses the session identifier in the path, so the identifier must be URL-safe.
- The REST path parameter is named `session_id`, while the WebSocket field is `sessionId`. Both accept the same character set.

Sessions are created lazily. A `PATCH /v4/sessions/{session_id}` on an unknown identifier creates it; `GET` on an unknown identifier returns `404`.

## `resuming` and `timeout`

Java Lavalink v3 exposed two session flags:

- `resuming` — whether the session may be re-attached after a disconnect.
- `timeout` — how long the session survives without a WebSocket connection.

The v4 equivalents behave as follows:

- `identify` accepts `timeout` in milliseconds (default `60000`) and `resumed` (default `false`). The node always enables `resuming` on the session when it handles an `identify`, regardless of the `resumed` flag.
- `identify.resumed` only controls the `resumed` flag in the `ready` frame. It is reported as `true` only when the client asked to resume **and** a session with that identifier already exists. Otherwise the `ready` frame reports `resumed: false`.
- The `resume` operation looks up the session by `sessionId` alone. The `resumeKey` field is accepted for protocol compatibility but is not validated or used for the lookup.
- A `resume` for an unknown session is answered with a `WebSocketClosedEvent` carrying code `4009` and the reason `session not found`, after which the socket is closed.
- Any operation other than `identify` or `resume` received before identification is answered with a `WebSocketClosedEvent` carrying code `4001` and the reason `client must identify first`, after which the socket is closed.
- The session timeout is enforced by a cleanup loop that runs every 15 seconds. A session expires when `resuming` is enabled, no WebSocket is attached, and the configured timeout has elapsed since the last activity.
- `PATCH /v4/sessions/{session_id}` accepts `{ "resuming": bool, "timeout": number }` in milliseconds. A timeout below 1 millisecond is raised to 1 millisecond.
- `GET /v4/sessions/{session_id}` returns `{ "id", "resuming", "timeout" }` with `timeout` in milliseconds.

Java Lavalink v3 clients that treat a lost WebSocket as fatal and reconnect with a fresh `identify` continue to work. Clients that rely on `resumeKey` validation, or that expect a session to be discarded immediately on disconnect, will notice a difference: the session is retained for the configured timeout.

## Authorization header

Both nodes accept the Lavalink password in the `Authorization` header. This node accepts **both** conventions:

```sh
# Raw password
curl -H "Authorization: replace-me" http://127.0.0.1:2333/v4/info

# HTTP Basic, as Lavalink v3 clients send
curl -u "lavalink:replace-me" http://127.0.0.1:2333/v4/info
```

For the Basic form, the password is the part after the **first** `:` in the decoded credential, so a password containing a colon still works.

Details:

- When `server.password` is unset or empty, authentication is disabled entirely and the header is ignored.
- The comparison is constant-time.
- A missing header produces `401 missing Authorization header`; a wrong one produces `401 invalid authorization credentials`.
- `/health` and `/version` are public and never require the header. `OPTIONS` preflight requests skip the check.
- Java Lavalink v3 also used the `Authorization` header for the `/v4/info` route and the WebSocket upgrade, so no client change is needed.

## `loadType` values

`GET`/`POST /v4/loadtracks` returns an object tagged with `loadType`:

| `loadType` | `data` payload | When it is produced |
| --- | --- | --- |
| `track` | A track object. | The identifier resolved to a single track. |
| `playlist` | `{ tracks: [...], playlistInfo: { name, selectedTrack } }`. | Defined by the protocol, but no source manager currently produces it. |
| `search` | `{ tracks: [...] }`. | The identifier was a search query, or a fallback search ran. |
| `empty` | An empty object. | Nothing matched. |
| `error` | `{ code, message, severity }`. | The source failed. |

The values are lowercase. A v3 client that expects the v4 envelope sees no change here.

Search prefixes recognised by this node:

| Prefix | Source |
| --- | --- |
| `ytsearch:` | YouTube |
| `ytmsearch:` | YouTube |
| `scsearch:` | SoundCloud |

Identifier routing for everything else:

| Identifier | Source |
| --- | --- |
| Starts with `http://` or `https://` | `http` |
| Contains `youtube.com/` or `youtu.be/` | `youtube` |
| Contains `twitch.tv/` or starts with `twitch:` | `twitch` |
| Contains `soundcloud.com/` | `soundcloud` |
| An existing file on disk | `local` |
| Anything else | `http` |

Two behavioural notes:

- A source failure is **not** an HTTP error. The route returns HTTP `200` with `loadType: error` and `code: 400`.
- An empty or over-long (over 2048 characters) identifier *is* an HTTP `400`.

## Encoded track format

Tracks are exchanged as opaque base64 strings in `track.encoded`. Clients must treat the value as opaque and send it back unchanged.

Internally the decoded payload is a JSON object:

```json
{
  "version": 3,
  "source": "youtube",
  "identifier": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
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
  "user_data": null
}
```

- The payload version is `3`. A track whose payload version is not `3` is rejected with HTTP `400 unsupported encoded track version <n>`.
- The encoding is standard base64 of the UTF-8 JSON bytes, matching the Lavalink v3 track format.
- `pluginInfo` is derived from the `source` field on decode; it is not part of the encoded payload.

REST `track` fields are forgiving: `play` and `PATCH .../players/{guild_id}` accept a bare encoded string, `{"encoded": "..."}`, or a full track object.

## Event names and payload keys

Outbound event frames carry `"op": "event"` and a `"type"` discriminator, with one exception: the player-update frame uses `"op": "playerUpdate"` and has no `type` field.

| `type` | Payload keys |
| --- | --- |
| `TrackStartEvent` | `guildId`, `track` |
| `TrackEndEvent` | `guildId`, `reason` |
| `TrackExceptionEvent` | `guildId`, `track`, `exception` |
| `TrackStuckEvent` | `guildId`, `thresholdMs` |
| `WebSocketClosedEvent` | `guildId`, `code`, `reason`, `byRemote` |
| `PlayerKillEvent` | `guildId` |
| *(player update)* | `guildId`, `state`, `filters` — sent as `op: "playerUpdate"` |

Key-name rules:

- `guildId` is always serialised as a **string** in outbound events, matching Lavalink.
- Inbound snowflakes may be strings or numbers; both are accepted.
- `TrackEndEvent.reason` is one of `finished`, `loadFailed`, `stopped`, `replaced`, `cleanup`.
- The WebSocket `stats` frame uses **snake_case** keys: `uptime_ms`, `playing_players`, `total_players`, `frames_sent`, `frames_deferred`, `track_loads`, `average_track_load_ms`, `errors`. This is unlike the camelCase used everywhere else, including the REST session statistics response.

## Inbound operation names

| `op` | v3 equivalent | Notes |
| --- | --- | --- |
| `identify` | `identify` | `timeout` defaults to `60000`. |
| `resume` | `resume` | Lookup by `sessionId` only. |
| `play` | `play` | `track` is also accepted as `encodedTrack`. |
| `stop` | `stop` | |
| `pause` | `pause` | `paused` defaults to `true`. |
| `volume` | `volume` | |
| `seek` | `seek` | |
| `filters` | `filters` | Replaces the whole chain. |
| `voice` | `voiceStateUpdate` | Carries the full voice payload. |
| `voiceStateUpdate` | `voiceStateUpdate` | Only the local mute/deaf state. |
| `destroyPlayer` | `destroyPlayer` | |

The v3 `voiceStateUpdate` operation carried the whole voice payload in Lavalink v3 clients' usage; this node splits it: `voice` establishes the connection (channel, session, token, endpoint), and `voiceStateUpdate` only updates `selfMute`/`selfDeaf`. Send `voice` first.

## Error envelope

This is the one response shape that genuinely differs.

Lavalink v3 returns:

```json
{
  "error": {
    "severity": "common",
    "message": "...",
    "type": "..."
  }
}
```

This node returns:

```json
{
  "error": {
    "severity": "common",
    "message": "..."
  }
}
```

`severity` is `common`, `suspicious`, or `fault`. There is **no `type` field**; an optional `cause` field carries the root cause when one is available. Clients that read `error.type` will get `undefined` and should read `error.message` instead.

Status code mapping:

| Status | Cause |
| --- | --- |
| `400` | Malformed request, invalid identifier, unsupported encoded-track version, volume above `1000`, invalid session id. |
| `401` | Missing or incorrect `Authorization` header. |
| `403` | Client IP is not on the allowlist, or could not be determined. |
| `404` | Unknown session, unknown player, or a disabled `/metrics` endpoint. |
| `409` | Conflict with the current resource state. |
| `429` | Per-IP rate limit exceeded. |
| `500` | Internal failure. |

## Deliberate incompatibilities

These are capabilities that Java Lavalink v3 has, or that the v4 protocol defines, and that this node does not provide.

### No DAVE / MLS end-to-end encryption

`src/voice/dave.rs` defines the protocol version constant and a negotiation state machine, but activating a DAVE session returns `DaveError::NotImplemented`. The node uses Discord's standard RTP path with XSalsa20-Poly1305 payload encryption. A voice channel that requires DAVE will not negotiate successfully.

### No Redis clustering

`cluster.enabled`, `cluster.redis-url`, and `cluster.node-id` are parsed from the configuration, and a `NodeManager` can pick the least-loaded node from an in-memory registry, but there is no Redis client and no cross-node session migration. Every node is standalone.

### No TLS termination

The node listens on plain HTTP and `ws://`. Put a reverse proxy in front of it for TLS. The `rustls` dependency is used only for outbound HTTPS (source fetching) and the Discord voice gateway (`wss://`).

### No WASM plugins

Only native shared libraries are loadable, through a C ABI v1 exposed by `libloading`. There is no `wasmi` dependency and no WASM loader. Java Lavalink v3's JavaScript plugin ecosystem has no equivalent here.

### No dynamic plugin source or filter registration

The native ABI v1 exposes a manifest and a command handler only. `PluginCapability::Source`, `Filter`, and `Metrics` appear in the manifest format but are not honoured by the loader, and a dynamically loaded plugin's `on_event` hook is a no-op. Sources and filters are compiled in.

### No queue or playlist API

The player keeps an internal queue and the `LoadResult` enum can carry a playlist, but no REST or WebSocket route enqueues tracks and no source manager produces a `loadType: playlist` result. The v3 `addTrack`/`addTrackToQueue` style operations do not exist.

### Not constant-memory streaming

Media is downloaded and decoded into memory in full before packets are scheduled. The `FrameBuffer` bounds the retained PCM duration but is written and never drained during a run, so it saturates for long media. `audio.decode.max-file-size-mib` is enforced; `audio.decode.max-duration-seconds` is parsed but not enforced.

### Fields that are parsed but not applied

| Field | Status |
| --- | --- |
| `restParams.seeksBack`, `restParams.noDecoding`, `restParams.decoderMode` | Parsed, not applied to the load path. |
| `play.endTime` | Parsed, not applied to playback. |
| `resume.resumeKey` | Parsed, not validated or used for lookup. |
| `PlayerStats.cpuUsage`, `PlayerStats.memoryUsage` | Always `0.0` and `0`. |
| `sessionStats.uptime` | Node-wide uptime, not per-session. |
| `TrackStuckEvent` | Never published by the playback path. |
| `lavalink_http_requests_total` | Never incremented; the counter stays empty. |

### Configuration keys that are parsed but not enforced

`audio.decode.max-duration-seconds`, `server.max-players-per-ip`, `logging.file.*`, `metrics.sentry.*`, `plugins.youtube.enabled`, and `cluster.enabled` are read and type-checked but have no effect at runtime.

The shipped `application.yml` also nests the YouTube OAuth block under `lavalink.plugins.youtube`, while the code reads the top-level `plugins.youtube.oauth`. Move OAuth credentials to the top-level `plugins` key for them to take effect.

## Suggested migration steps

1. Build and start the node with an `application.yml` that sets `server.password` and `lavalink.server.sources.*` to match your previous setup.
2. Point the bot at the new node's host and port. The REST paths and the WebSocket path are the same.
3. Keep sending the `Authorization` header. Both the raw and Basic forms work.
4. Replace any reliance on `error.type` with `error.message`.
5. Send `op: "voice"` for the connection payload and reserve `op: "voiceStateUpdate"` for mute/deaf changes.
6. If the bot depends on queueing, playlist loading, DAVE, or clustering, those features need a different node or a client-side workaround.
7. Run `curl http://<host>:2333/health` and `curl -H "Authorization: <password>" http://<host>:2333/v4/info` to confirm the node is reachable and the source managers are registered.
