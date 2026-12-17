# WebSocket Contract (Lavalink 4.3.0 compatibility)

Status: **preparation only** — no WebSocket code exists in the Rust workspace.
This document records the behavior Slice 3 must reproduce, classified by
evidence. Nothing here authorizes source edits before human approval.

Revision: **2026-12-16** — revised in response to
`docs/reviews/slice3-hermes-independent-review.md` (F-01–F-12). The
finding→document→test traceability table is in `PROGRESS.md`.

## Evidence classes

- **SOURCE VERIFIED** — read directly from the Lavalink 4.3.0 Kotlin source in
  `F:\Lavalink` (commit `cb2b3b4`, tag `4.3.0`).
- **RUNTIME CONFIRMED** — captured from a running oracle:
  G1 run-8 on the 23333 oracle (`captures/run-8/WS-01..WS-12`) and the
  normalized 23334 runs (`captures/normalized/20261215T073027Z/W01..W09`,
  `20261215T073412Z/resume_flow.json`).
- **TECHNICAL INFERENCE** — follows from source plus framework behavior but is
  not directly captured.
- **RUNTIME VERIFICATION REQUIRED** — no capture; must be checked against the
  oracle or accepted as an explicit gap.
- **UNRESOLVED** — unknown; do not invent a value.
- **PROPOSED HARDENING** — a Rust resource/security decision that is **not**
  Lavalink 4.3.0 behavior and requires human approval (see § "Resource
  policy").

Source files: `io/SocketServer.kt`, `io/SocketContext.kt`,
`io/HandshakeInterceptorImpl.kt`, `config/WebsocketConfig.kt`,
`io/SessionRestHandler.kt`, `io/StatsCollector.kt`, `io/ShutdownHandler.kt`,
`player/EventEmitter.kt`, `player/LavalinkPlayer.kt`,
`protocol/v4/messages.kt`, `protocol/v4/session.kt`.

## Route

| Method/path | Behavior | Evidence |
|---|---|---|
| `GET /v4/websocket` upgrade | WebSocket endpoint | SOURCE + RUNTIME |
| `GET /` and `GET /v3/websocket` | 200, empty body (old-websocket stub, already in Rust) | SOURCE + RUNTIME |

## Handshake

Client request headers:

| Header | Required | Behavior | Evidence |
|---|---|---|---|
| `Authorization` | yes | Compared raw (no `Bearer`) to the configured password. Missing or different -> **401**, empty body, `lavalink-api-version: 4`. WS differs from REST: a present-but-wrong value is 401, not 403. | SOURCE + RUNTIME (W01, WS-01) |
| `User-Id` | yes | Pre-upgrade: missing, empty string, or parse-equals-zero -> **400**, empty body. Non-numeric passes this check (the reference uses `toLongOrNull()`, whose parse failure is `null`, not `0`) and fails after the upgrade; see below. | SOURCE + RUNTIME (W02, W03) |
| `Client-Name` | no | Stored on the session context; not serialized on the wire in any captured frame. | SOURCE |
| `Session-Id` | no | Resume request. If this id names a **Resumable** session, that session is resumed; otherwise a new session is created. | SOURCE + RUNTIME (W08, W09, WS-07, resume_flow) |
| `Resume` | no | Ignored by the server. Resume is decided by `Session-Id` alone. | SOURCE |

Handshake failure responses carry `lavalink-api-version: 4`, `content-length: 0`,
`connection: keep-alive`, and **no** `session-resumed` header
(RUNTIME: W01, W02, W03).

Successful upgrade response:

- Status `101`.
- `session-resumed: true` when this handshake atomically claimed an existing
  resumable session, `false` otherwise (including a `Session-Id` that could not
  be claimed).
- `lavalink-api-version: 4`.
- Other headers (`upgrade`, `connection`, `sec-websocket-*`, `date`) are
  transport headers. RUNTIME-confirmed on both oracles.

### `Session-Resumed` is decided by the atomic claim (F-04)

The header is part of the HTTP 101 response, so its value must be final before
the response is written. The reference probes `canResume(sessionId)` in the
handshake interceptor and adds the header there; the actual claim
(`resumableSessions.remove`) happens later in `afterConnectionEstablished`.
The reference probe is not atomic: two simultaneous handshakes can both see
`true` while only one later claims the session
(SOURCE-implied; the reference's header value in that race is
**NEEDS EVIDENCE** — no capture exists).

Rust contract: the header **must equal the actual claim outcome**. The design
is an atomic pre-upgrade reservation performed inside the upgrade handler,
before the 101 response is constructed:

1. Allocate a monotonic connection id at handshake entry.
2. Validate `Authorization` (401) and the `User-Id` pre-check (400) — never
   reject non-numeric here.
3. If `Session-Id` is present, `reserve_resume(id, conn)` under the store
   mutex. Its boolean result sets `session-resumed` (`true`/`false`).
4. Return the 101 response with that header; in the upgrade task,
   `commit_resume` the reservation and start the connection tasks.
5. If the upgrade never materializes, `rollback_resume` restores the session
   to Resumable; a claim-lapse guard bounds the reservation window
   (proposed 10 s, see § "Resource policy").

Detail, trade-offs and failure handling: `WEBSOCKET_STATE_MACHINE.md`
§ "Handshake reservation". A header is never modified after the 101 response
has been sent; it is decided before it.

### Non-numeric `User-Id`

SOURCE + RUNTIME: the handshake is accepted (101, `session-resumed: false`), then
the server closes the connection with **1011** (internal error) and sends no
`ready` frame.

- W04 (23334): `received 1011 (internal error); then sent 1011`.
- WS-03 (23333): 101, then an empty text frame and connection loss; the close
  code was not captured client-side (the recorded `1000` was the harness's own
  close, reason `g1-nonnumeric-close`).
- Close reason text: **UNRESOLVED** (not captured). Do not invent one; send an
  empty reason.

The 23333 empty text frame before the close is not reproduced in the 23334
capture and is treated as an Undertow artifact, not contract.

## Outbound frames

All frames are JSON text. Serialization order below matches the Kotlin
serializer and the raw captures.

### `ready`

```json
{"op":"ready","resumed":false,"sessionId":"9uh0gi09wywvfst9"}
```

- Sent immediately after every successful upgrade (new session or resume).
- `resumed` is `true` only when this handshake's reservation/claim of an
  existing resumable session succeeded; it matches the `session-resumed`
  header.
- 16-character session id, lowercase `[a-z0-9]` (SOURCE VERIFIED generator;
  all RUNTIME samples match). The Slice 2 Rust generator emits mixed-case
  base62 and **must be replaced** in Slice 3 (F-11; WT-06/WT-28).
- `ready` is the **first** frame on every connection, enforced by construction
  (enqueued before the stats ticker is started; F-06, WT-06).

### `stats`

```json
{"op":"stats","frameStats":null,"players":0,"playingPlayers":0,
 "uptime":2761622,
 "memory":{"free":21610896,"used":59129456,"allocated":80740352,"reservable":2086666240},
 "cpu":{"cores":4,"systemLoad":0.67,"lavalinkLoad":0.007}}
```

- RUNTIME CONFIRMED: a `stats` frame follows `ready` immediately (same
  millisecond in every captured session), before any client input.
- SOURCE VERIFIED: the stats task then runs every **60 seconds** per connection.
  The 60-second period itself is not captured (sessions are short-lived).
- `players`/`playingPlayers` count **live sessions only**. A paused/resumable
  session and its players are excluded until the session is resumed
  (SOURCE: `StatsCollector` iterates `contexts` = live `sessions.values`;
  paused contexts live in a separate map). The same live-only rule applies to
  REST `/v4/stats` (F-02; WT-27).
- `frameStats` is `null` when the session has no playing players
  (RUNTIME; Rust has no audio pipeline, so it is always `null` in Slice 3).
- `memory`, `cpu`, `uptime` are volatile; only shape and types are asserted.

### `playerUpdate`

```json
{"op":"playerUpdate","state":{"time":1797319828582,"position":0,
 "connected":false,"ping":-1},"guildId":"123456789012345678"}
```

- SOURCE VERIFIED cadence: emitted immediately when a track starts, then every
  `playerUpdateInterval` seconds (default 5) for that player until the track
  ends. Skipped while the session is paused (resumable, connection closed).
- RUNTIME: presence observed in run-8 WS-09 (`ready`, `playerUpdate`, `stats`);
  ordering versus `stats` is timing-dependent.
- `connected`/`ping` are `false`/`-1` in Slice 3: no real media connection.
- Slice 3 cannot reach this path from REST (track loading returns 501 for
  encoded tracks). Tests that need it must seed a player with a track through
  the internal store seam.

### Track events — deferred

`TrackStartEvent`, `TrackEndEvent`, `TrackExceptionEvent`,
`TrackStuckEvent`, `WebSocketClosedEvent` exist in the Kotlin protocol but
cannot be produced without track playback/codec. Out of scope for Slice 3; no
DTOs are added until a slice can emit them.

## Session behavior

### New session

- `ready(resumed: false, sessionId: <new id>)`, then `stats`.
- New connection without `Session-Id`, or with an id that is unknown, already
  open, claimed, or expired, creates a new session with a new id (RUNTIME:
  W07, W08, W09, WS-06).

### Resume

- Resume only works when the previous session had resuming enabled via
  `PATCH /v4/sessions/{id}` with `{"resuming": true}` before the socket closed
  (RUNTIME CONFIRMED: resume_flow, WS-07, WS-08; `COMPATIBILITY_EXCEPTIONS` #7).
- Default resume timeout is **60 seconds** (SOURCE; RUNTIME: PATCH with only
  `resuming: true` returns `{"resuming":true,"timeout":60}`).
- On a successful resume: 101, `session-resumed: true`,
  `ready(resumed: true, sessionId: <same id>)`. Any frames queued while the
  session was paused are flushed after `ready`, then a player update is sent
  for every player (SOURCE VERIFIED for the code path; replay content is not
  captured; Slice 3 queues no track events, so the replay set is empty or
  source-inferred only — do not assert it).
- On a resume attempt that fails (unknown id, live on another connection,
  claimed by a concurrent handshake, or expired): 101,
  `session-resumed: false`, and a fresh `ready(resumed: false)` with a new id.
  The handshake is never rejected because of a bad `Session-Id`
  (RUNTIME: W08, W09).
- After the resume timeout expires, the session is removed; a later resume
  attempt is indistinguishable from an unknown id (RUNTIME: WS-08: PATCH
  `timeout: 1`, wait, reconnect -> `resumed: false`, new id). No server close
  frame is involved: the old socket is already closed.

### REST `PATCH /v4/sessions/{id}` while paused (F-01)

SOURCE VERIFIED (`SessionRestHandler.kt:23-34`): PATCH resolves the session in
either state and only assigns `resumable` / `resumeTimeout` on the context.
It does **not** change the live/resumable state, does not resurrect a paused
session, and does not replace the armed expiry timer; the old deadline still
fires. This holds for both a live and a paused session.

- `PATCH {"timeout":10}` on a Resumable session: the response reports the new
  timeout, but the session stays Resumable and its **original** timer/deadline
  still expires it (WT-23). (The Slice 2 Rust `patch_session` re-arms
  Resumable sessions and resurrects them on `resuming:true`; both behaviors
  are wrong and must not be reused — F-01.)
- `PATCH {"resuming":true}` on a Resumable session: the flag is set for the
  future close; the session stays Resumable and only a WebSocket resume claim
  makes it live again (WT-24). It is not "resurrected" by the PATCH.
- Source assignment order is `resuming` first, then `timeout` validation, so
  `{"resuming":true,"timeout":0}` returns 400 after having set
  `resuming=true`; the session remains Resumable with its original timer
  (WT-24b; already tested at the store level in Slice 2).

### Disconnect

- Client close while `resumable == true`: the session becomes Resumable, its
  players are kept, and an expiry timer of `resumeTimeout` seconds is armed.
  Ordering in the reference: mark paused before publishing the session as
  resumable, so a fast resume cannot be overwritten by a late pause.
- Client close while `resumable == false`: the session and its players are
  destroyed immediately.
- A close callback whose connection is no longer the session's owner (a stale
  or duplicate close from a superseded connection) is **ignored**: it must not
  pause, expire, or clear a session now owned by a newer connection. The
  reference source has no owner check (`SocketServer.kt:147-169` removes by
  session id only), so the exact reachability of a stale/duplicate callback in
  the reference is **NEEDS EVIDENCE**; the rule itself is the contract, and
  the Rust owner guard implements it deliberately (F-03; WT-25/WT-26).
- Server-initiated close on process shutdown: `1001` (GOING AWAY) per
  `ShutdownHandler` — **SOURCE VERIFIED only; RUNTIME VERIFICATION REQUIRED**
  (WT-20). The 23333 `WS-11` capture shows a client-sent 1001, not a server
  close.

### Inbound frames

- Any **text** frame from the client is ignored; the server logs a warning
  ("Lavalink v4 does not support websocket messages. Please use the REST
  api.") and does not close or reply (SOURCE VERIFIED; RUNTIME: WS-10, W06 —
  no non-stats frame follows; the connection stays open). Liveness is proven
  with a known frame (seeded-track `playerUpdate`), not a long stats wait
  (WT-13).
- Invalid JSON is not parsed and does not close the connection
  (SOURCE: frames are only logged; RUNTIME: W06 no close within the capture
  window).
- Binary frames, ping/pong, fragmented control handling and maximum payload
  size are transport-level and not captured from 4.3.0 (the reference
  implements only `handleTextMessage`). **Deliberate Rust hardening** (not
  4.3.0 parity): inbound binary closes 1003; client Ping/Pong are ignored; the
  server sends a 30 s Ping; payload limits are enforced by axum/tungstenite
  (64 KiB message / 16 KiB frame defaults).

## Concurrency and ordering

- Writes to one connection are serialized in a single writer task; enqueue
  from any task and let the writer own the socket. The writer channel is
  **bounded** (F-10); overflow closes the connection instead of growing
  memory.
- New sessions: `ready(false)` is first, then immediate `stats`. Resumed
  sessions: `ready(true)`, the replay queue if populated (empty in Slice 3),
  then one `playerUpdate` per retained player (trackless included); there is
  no immediate `stats` frame on resume. Periodic `stats` stays on its
  existing 60 s schedule. Enforced by construction: initial frames are
  enqueued before tickers start and the writer is FIFO. Ordering between
  independently produced frames after the initial burst is timing-dependent:
  **assert presence, not a fixed order** (`COMPATIBILITY_EXCEPTIONS` #10).
- REST resolves live sessions only (`socketContext` in 4.3.0): session/player
  reads and mutations return 404 for `Resumable` and `Claimed` sessions.
- REST position updates on tracked players and REST filter updates (including
  trackless players) dispatch a bounded `playerUpdate` through the live
  session's single writer; paused/resumable sessions have no sender and
  receive no live events.
- A session is owned by at most one live connection at a time. Ownership is
  assigned by the atomic resume claim (pre-upgrade reservation), which also
  determines the `session-resumed` header; a second simultaneous resume
  cannot claim the session and creates a new one (WT-17/WT-26).
- Close (`detach`) and resume (`reserve`/`commit`) are single mutex-guarded
  store transitions; there is no separate "remove from live, then publish to
  resumable" window that a concurrent resume could observe (F-03/F-04).
- Session expiry is generation-checked so a timer armed before a resume cannot
  delete the resumed session.
- REST `PATCH /v4/sessions/{id}` never changes lifecycle state, ownership, or
  expiry timers; it resolves live sessions only (404 while `Resumable` or
  `Claimed`), and while live changes the resumable flag/timeout for the next
  close (F-01; reconciled with 4.3.0 `socketContext`).

## Resource policy — APPROVED HARDENING, not 4.3.0 behavior (F-10)

The reference has no application-level limits in the reviewed source; the
following are approved Rust hardening decisions and must not be documented or
tested as compatibility claims.

| Control | Implemented value | On exceed |
|---|---|---|
| Writer channel | bounded `mpsc`, 256 frames / 1 MiB queued bytes (atomic accounting) | close 1008 |
| Slow client | writer send deadline 10 s | close the connection; reader and tickers stop |
| Max connections | 256, configurable (`LAVALINK_WS_MAX_CONNECTIONS`) | reject before upgrade with 503 |
| Max message size | 64 KiB | transport close |
| Max frame size | 16 KiB | transport close |
| Ping / binary | server Ping every 30 s; inbound binary closes 1003 | deliberate Rust hardening |
| Inbound idle timeout | **none / configured-but-inactive** (`idle_timeout_secs`, default 0) | n/a |
| Auth failure rate limit | 10 failures per 300 s per source IP; expired entries pruned; map bounded to 1024 IPs (fail-closed when full) | 429 before upgrade |
| Replay queue | configured-but-inactive (128 events / 1 MiB; no event producer in Slice 3) | n/a |
| Claim-lapse (reservation) | 10 s | uncommitted pre-upgrade reservation rolls back to Resumable |
| Task cleanup | writer, reader, stats ticker, player-update ticker all stop on detach/shutdown; store entry removed or paused | covered by WT-20/WT-25 |

Environment values for all `LAVALINK_WS_*` and top-level `LAVALINK_*`
numeric variables are range-validated at startup; zero/extreme values that
would disable or overflow active limits are rejected.

## Explicitly out of scope for Slice 3

Codec/track loading, voice connections, UDP/Opus/DSP/DAVE, real
`connected`/`ping` values, track events, plugins, metrics, `/v4/stats`
changes beyond what exists, and any oracle run or evidence modification.
