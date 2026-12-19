# Compatibility Exceptions and Quirks

This file is the working register for behavior that differs from a clean
"ideal" implementation or that lacks a normative contract. Classification:

- `PRESERVE` — observed behavior the Rust implementation must reproduce.
- `FIX` — intentionally changed only after explicit human approval. No item in
  this slice is approved as a FIX.
- `UNRESOLVED` — insufficient evidence or intentionally deferred.

Each row records source evidence and G1 evidence. "First slice" means whether the
current Rust code implements it, defers it, or only tests its validation path.

## 1. Player PATCH returns 200 JSON, not the annotated 204

- Observation: `PATCH /v4/sessions/{id}/players/{guild}` returns `200 OK` with a
  `Player` JSON body. The handler method is annotated `@ResponseStatus(NO_CONTENT)`,
  but it returns `ResponseEntity.ok(player.toPlayer(...))`; the explicit response
  entity status overrides the annotation.
- Source: `F:/Lavalink/LavalinkServer/src/main/java/lavalink/server/player/PlayerRestHandler.kt:52-59`
  and the return at `:237`; `:240-244` for DELETE (204).
- G1: `REST-12_player_patch_create_volume`, `REST-13_player_patch_filters`,
  `REST-16_noreplace_no_track` (no-track case) all observe 200 JSON.
- Classification: `PRESERVE`.
- Decision: implement player PATCH as 200 JSON in the player slice. Do not "fix"
  it to 204 without explicit human approval.
- Slice 2: implemented as 200 JSON in the player slice; no 204.

## 2. Session PATCH returns 200 JSON

- Observation: `PATCH /v4/sessions/{id}` returns `200 OK` with
  `{"resuming":true,"timeout":60}` for `{"resuming":true}`.
- Source: `SessionRestHandler.kt:18-37`; returns `ResponseEntity.ok(Session(...))`.
- G1: `REST-10_session_update`, `P12_player_patch_session_update`.
- Classification: `PRESERVE`.
- Decision: implement 200 JSON in the session slice. Not 204.
- Slice 2: implemented as 200 JSON in the session slice; not 204.

## 3. Route planner status 204, free endpoints disabled 500, malformed address 400

- Observation: `GET /v4/routeplanner/status` -> `204` empty when no planner.
  `POST /v4/routeplanner/free/all` -> `500` with
  `Can't access disabled route planner`. `POST /v4/routeplanner/free/address`
  with malformed JSON -> `400 Bad Request`.
- Source: `RoutePlannerRestHandler.kt`; status handler returns 204 when the
  planner is null, and free endpoints throw 500 when the planner is disabled.
  Malformed JSON is rejected by Spring before the handler.
- G1: `R17_routeplanner_status`, `R18_routeplanner_free_all`,
  `R19_routeplanner_free_address_malformed`.
- Classification: `PRESERVE` for the captured cases. Valid address input is
  `UNRESOLVED`/deferred.
- Decision: implement 204 and disabled 500, malformed 400. Valid address is a
  documented deferred case (500 for syntactically valid JSON, not proven).
- First slice: implemented for captured cases.

## 4. Invalid base64 on `/v4/decodetrack` returns 500 with a Java exception message

- Observation: `GET /v4/decodetrack?encodedTrack=notbase64` -> `500` with
  `message` = `Request processing failed: java.lang.IllegalArgumentException: Last unit does not have enough valid bits`.
- Source: `AudioLoaderRestHandler.getDecodeTrack` calls `decodeTrack`; the Java
  `Base64.getDecoder().decode` throws `IllegalArgumentException`, which Spring
  wraps into the 500 envelope.
- G1: `CODEC-02_decodetrack_invalid_base64` (our 35-run matrix, UNVERIFIED
  because status was not asserted against a contract) and `R08_decodetrack_invalid`
  (54-run matrix, 500 stable across three runs). W04 is unrelated.
- Classification: `PRESERVE` for the observed invalid-base64 behavior; the
  normative intent of the 500 remains `UNRESOLVED`.
- Decision: reproduce the captured status and message for the captured invalid
  fixture. Do not claim all invalid base64 strings produce the same Java text.
- First slice: implemented for the captured fixture; other invalid inputs are
  not asserted.

## 5. `/v4/loadtracks` with all sources disabled returns 200 empty

- Observation: with all source managers disabled, safe identifiers and URLs return
  `200 {"loadType":"empty","data":null}`, not 404/500.
- Source: `AudioLoaderRestHandler.loadTracks` maps a null loaded item to
  `LoadResult.NoMatches()` and returns `ResponseEntity.ok`.
- G1: `CODEC-04_loadtracks_no_sources` (our matrix, UNVERIFIED because no
  normative expectation was asserted) and `R06/R07` (54-run matrix, 200 stable).
- Classification: `PRESERVE` for the disabled-source observed behavior; normative
  intent is unresolved.
- Decision: implement the disabled-source empty result. Do not fabricate tracks.
- First slice: implemented when the config has all sources disabled.

## 6. `/v4/stats` and WebSocket stats have `frameStats: null` without a context/players

- Observation: `/v4/stats` returns `"frameStats":null`; WS `stats` also has
  `frameStats:null` when there are no usable player counters.
- Source: `StatsCollector.retrieveStats(context: SocketContext? = null)` only
  builds `FrameStats` when a context is supplied and at least one playing player
  has usable data. `/v4/stats` calls it with no context.
- G1: `R05_get_stats`, `P13_stats_with_player`, `W05_ws_ready` (stats frame).
- Classification: `PRESERVE`.
- Decision: include `frameStats: null` explicitly; do not omit it. The player
  slice may populate it when a real context/player exists, subject to the source
  conditions.
- First slice: implemented as null with zero players.

## 7. Resume requires PATCH `{"resuming":true}` before the WebSocket reconnect

- Observation: after a close, a new WebSocket with the old `Session-Id` receives
  `ready.resumed:false` and a new session ID unless the session was made
  resumable via PATCH. The dedicated resume flow enables resuming, closes, then
  reconnects with `Session-Id` and receives `ready.resumed:true`, the same
  session ID, replayed events and player updates.
- Source: `SocketRestHandler`/source `SocketContext.resumable` and
  `SocketServer.canResume`/`afterConnectionClosed`/`resume`.
- G1: `REST-10_session_update`, run-8 `WS-07_resume_success` (PASS),
  `WS-08_resume_timeout` (PASS), and `normalized/20261215T073412Z/resume_flow.json`
  (W10-W12 proper resume). The 54-run matrix's `W08_ws_resume` and
  `W09_ws_resume_unknown_session` show new-session ready events, not a resume;
  they are mislabeled/failed for that purpose. The dedicated flow is the
  resume evidence.
- Classification: `PRESERVE`.
- Decision: implement the resume state machine in the session/WebSocket slice.
  Slice 2 implements the store half (`pause` -> `Resumable`/timeout,
  `resume` -> Open with generation bump, expiry cleanup, non-resumable close);
  the WebSocket handshake/ready replay remains Slice 3.
- First slice: deferred.

## 8. Nonnumeric User-Id: 101 handshake, then 1011 close

- Observation: a WebSocket with `Authorization` correct and `User-Id: abc` gets
  HTTP `101`, then the connection closes with `1011` (internal error) both
  received and sent. Missing/empty/zero `User-Id` gets HTTP `400` empty body.
- Source: `HandshakeInterceptorImpl.kt:39-44` rejects null/empty/zero with 400
  but accepts non-numeric; `SocketServer.afterConnectionEstablished.kt:98` calls
  `toLong()` and throws `NumberFormatException`, which Spring/Undertow surfaces
  as 1011.
- G1: `W02_ws_missing_user` (400), `W03_ws_user_zero` (400),
  `W04_ws_user_non_numeric` (101 then 1011), and our earlier
  `WS-03_nonnumeric_user_id` (UNVERIFIED because close code was not captured).
  W04 resolves the close code.
- Classification: `PRESERVE`.
- Decision: implement the same handshake validation and post-handshake 1011
  behavior in the WebSocket slice. Do not reject non-numeric User-Id during the
  handshake with 400; that would change the observed 101/1011 sequence.
- First slice: deferred; WebSocket not implemented.

## 9. GET/PATCH player serialization creates a media connection

- Observation: `GET /v4/sessions/{id}/players/{guild}` returns a stable player
  body, but the serialization path calls `LavalinkPlayer.toPlayer` ->
  `SocketContext.getMediaConnection(this)`, which creates a Koe media connection
  if none exists. PATCH with voice/track also creates/uses a media connection.
  The REST body does not expose the created connection; the side effect is
  externally visible in voice/gateway state, not in the JSON body.
- Source: `util.kt:91-114` (`toPlayer` calls `getMediaConnection`),
  `SocketContext.kt:118-126` (`getMediaConnection` creates a Koe connection and
  registers `WsEventHandler`), `PlayerRestHandler.kt:114-145` and `:228-233`.
- G1: `P04_player_get_side_effects` (200, stable body, note "GET serialization
  side-effect probe"), `P11_player_get_after_voice_fail` (200, connected false,
  empty voice), and source inspection. The probe did not capture the external
  voice/gateway side effect; it only proves the body is stable.
- Classification: `PRESERVE` (source-verified side effect; the external voice
  observation is deferred/UNRESOLVED without a voice harness).
- Decision: do not implement a read-only player GET/PATCH that skips media
  connection creation. Slice 2 implements the explicit placeholder model:
  `SessionEntry.media_connections` ensures a placeholder on player serialization
  and removes it on failed voice/DELETE/expiry/shutdown. Real voice transport
  is deferred and remains UNRESOLVED.
- Slice 2: placeholder implemented; real voice transport deferred.
- First slice: deferred; no player store. This is why the first slice is
  read-only only.

## 10. Event ordering can vary

- Observation: after a player update, WS event order can be
  `ready → playerUpdate → stats` or `ready → stats → playerUpdate`; both runs
  emitted `playerUpdate`. The reference sends player updates from multiple
  paths/timers, so exact interleaving is timing-sensitive.
- Source: `SocketContext.send`/`SocketServer.sendPlayerUpdate`/player update
  timer; no global ordering lock.
- G1: run-7 `WS-09_event_ordering_filter_update` and run-8
  `WS-09_event_ordering_filter_update` (different order, both PASS because the
  assertion is playerUpdate presence after patch).
- Classification: `PRESERVE` as timing-sensitive behavior; tests must not assert
  a fixed order.
- Decision: implement concurrent update emission and assert required events,
  not a fixed sequence. Document that exact ordering is not guaranteed.
- First slice: deferred.

## 11. Real-track noReplace is blocked; no-track noReplace passes

- Observation: `PATCH` with `noReplace=true` and no track returns 200 and skips
  playback. Full real-track `noReplace` verification was blocked in the earlier
  matrix because no safe real track fixture was available.
- Source: `PlayerRestHandler.kt:185-191` checks `noReplace && player.track != null`
  and returns the current player before playing.
- G1: `REST-16_noreplace_no_track` PASS (200, "noReplace without a track;
  full track noReplace is BLOCKED/DEFERRED").
- Classification: no-track behavior `PRESERVE`; real-track behavior
  `UNRESOLVED`/BLOCKED.
- Decision: Slice 2 implements the noTrack/noReplace semantics and the
  source-shaped real-track skip, applying voice/volume/filters before the skip
  as the source does. A seeded synthetic-track unit test covers the skip and
  confirms the old track is preserved; real encoded-track noReplace remains
  BLOCKED until a safe fixture exists. No track is fabricated.
- First slice: deferred.

## 12. Codec parity and valid encoded-track decoding are blocked

- Observation: `/v4/decodetrack` invalid base64 is a 500; valid base64 decoding
  was not captured with a safe corpus. `CODEC-05_full_codec_blocked` is
  BLOCKED. There is no approved positive/negative codec fixture set.
- Source: `AudioLoaderRestHandler` and `util.decodeTrack` use Lavaplayer 2.2.7
  `MessageInput`/`MessageOutput`; the byte format is not reimplemented here.
- Classification: valid decode `UNRESOLVED`/BLOCKED; invalid-base64 500
  `PRESERVE` for the captured fixture.
- Decision: return 501 for valid base64 in the first slice, with a clear
  deferred message. Do not invent encoded payloads or claim codec parity.
  Later slices need a real corpus and cross-runtime tests.
- Slice 2: valid path remains 501; captured invalid-base64 500 and malformed
  400/empty/wrong-type 400 behavior remain implemented.
- First slice: error paths implemented; valid path deferred/501.

## 13. PID/provenance inconsistency

- Observation: the G1 report records active PID 1692 on 23333 and states it was
  stopped. `manifests/oracle.pid` contains 4120, which is not running;
  `manifests/oracle_claude.pid` contains 1160, which is the live 23334 Java
  process per `netstat`/`tasklist`. The 23333 and 23334 runs are separate
  isolated profiles. PIDs are stale/not stable evidence.
- G1: `G1_EXECUTION_REPORT.md` section 4/Appendix C; `manifests/oracle.pid`,
  `manifests/oracle_claude.pid`; current `netstat`/tasklist.
- Classification: evidence/provenance issue, not a protocol behavior.
- Decision: do not use PIDs as identity. Use JAR hash, port, profile, manifest
  timestamp and capture hash. Record stale PIDs as stale. The 23334 oracle is
  left running and untouched.
- First slice: no effect; documented in `EVIDENCE_RECONCILIATION.md`.

## 14. Two different G1 matrices, not a superset

- Observation: the 23333 matrix has 35 top-level scenarios (5 CODEC, 18 REST,
  12 WS) with 31 PASS / 3 UNVERIFIED / 1 BLOCKED. The 23334 matrix has 54
  scenarios (13 P, 30 R, 11 W) with stable statuses across three runs. The 54
  includes additional edge cases but omits some 23333 coverage (for example
  resume timeout, close 1001, inbound text, real-track noReplace, and some
  codec cases); its W08/W09 are not valid resume evidence. The 23333 matrix has
  stronger resume/noReplace/close coverage; the 23334 matrix has more edge cases
  and a dedicated resume flow.
- G1: both reports and normalized directories; run-8 results.
- Classification: evidence reconciliation issue.
- Decision: preserve both matrices and map coverage explicitly. Do not claim the
  54/54 run supersedes the 35/35 run or that either is a complete compatibility
  suite. Use the dedicated `resume_flow.json` for resume and run-8 for resume
  timeout/ordering.
- First slice: no effect; documented in `EVIDENCE_RECONCILIATION.md`.

## 15. Valid decodetrack / valid decodetracks not implemented

- Observation: the first slice returns 501 for valid base64/non-empty valid
  encoded arrays. The oracle would decode using Lavaplayer 2.2.7, but no safe
  corpus exists.
- Classification: `UNRESOLVED`/deferred (not a FIX; no oracle behavior was
  intentionally changed).
- Decision: keep 501 and a clear deferred message until codec parity is
  approved. Add a real fixture corpus before changing this.
- Slice 2: valid path remains 501 and documented blocked; noTrack noReplace
  and validation paths are implemented separately.
- First slice: implemented as a documented gap.

## 16. Valid route planner free/address not captured

- Observation: malformed JSON returns 400; valid address input is not captured.
  The source delegates to the route planner; with no planner it would be a
  disabled-planner 500, but that is inference for valid input.
- Classification: `UNRESOLVED` for valid input; malformed 400 and disabled
  free/all 500 are `PRESERVE`.
- Decision: first slice returns 500 for syntactically valid JSON, but this is
  not asserted as a proven valid-input compatibility claim. Add a valid-address
  fixture/approval before treating it as compatible.
- First slice: malformed implemented; valid deferred.

## 17. `/v4/decodetrack` both parameters

- Observation: source uses `encodedTrack ?: track`, so if both are present the
  encoded track wins. Not captured in G1.
- Classification: `UNRESOLVED` (source-verified inference, not runtime evidence).
- Decision: implement the source preference in the decode slice, with a test
  marked source-derived. Do not claim runtime compatibility.
- First slice: not implemented (valid path deferred).

## 18. `/metrics` and `/error` auth exemptions

- Observation: the reference auth interceptor exempts `/error` and the configured
  metrics endpoint. Metrics disabled means `/metrics` is not exempt and returns
  404 with auth required in the captures.
- Source: `RequestAuthorizationFilter.kt:17-24`.
- Classification: `PRESERVE` for the disabled-metrics/404 case; `/error` behavior
  is deferred/not routed in the first slice.
- Decision: implement `/metrics` 404 with auth; leave `/error`/metrics exemptions
  for the full slice. Do not expose metrics in the first slice.
- First slice: `/metrics` 404 implemented; `/error` deferred.

## 19. First slice verification (2026-12-15)

- Implemented/verified against captured evidence: R01–R11, R17–R19, R21–R22,
  R25–R30 (and R04/R05/R06/R07 where applicable), including exact 401/403 auth,
  `/version` Latin-1 content type, `/v4/info` profile/filter order, `/v4/stats`
  camelCase `systemLoad`/`lavalinkLoad` and `frameStats:null`, route planner
  204/500/400, disabled-source loadtracks 200 empty, decodetrack missing/invalid
  400/500, decodetracks malformed/empty/wrong-type 400, 404/405/Allow, and
  HEAD `/v4/info` 200 empty JSON.
- Verification: `cargo build`, `cargo fmt --check`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test --workspace` (28 passed
  / 0 failed), and live replay of 22/22 captured read-only cases on isolated
  23335. The 23335 server was stopped; 23334 was untouched; no G1 evidence was
  modified.
- Deferred/UNRESOLVED/BLOCKED remain: sessions/players (P01–P15, P17–P20,
  REST-16 provisional; REST-09..18 overlap),
  WebSocket (W01–W09, WS-01..12), valid encoded-track decode/codec parity
  (CODEC-05 BLOCKED), valid route planner free/address (UNRESOLVED), P04 media
  side effect, W04 101/1011, real-track noReplace, concurrency/soak.
- `TEST_MATRIX.md` records the per-case status and the distinction between
  implemented/verified and deferred/unverified.

## 20. Slice 2 verification (2026-12-15)

- Implemented: in-memory `SessionStore` (Open/Resumable, generation-based
  expiry, timeout rearm, non-resumable pause, shutdown) and player REST
  create/get/list/update/destroy with volume/pause/position/filters/endTime,
  track/noReplace validation, media placeholders, session association and
  cleanup. No public session-create route (WebSocket out of scope); tests use
  the internal create seam.
- `tests/session_player.rs`: 29 integration tests plus 2 `session_store`
  unit tests (31 total), all passing. They cover P01–P15 and
  P17–P20 plus the REST-16 provisional case,
  concurrency, invalid guild IDs, media placeholders/failed voice, stats,
  expiry/shutdown, combined-session partial mutation, the
  `resuming:false`-while-paused timer quirk, filter defaults/null semantics,
  unknown-session 404 precedence, and the player-created-before-
  failed-voice case. Full workspace: 59 tests (10 api_parity, 18 rest_compat,
  29 session_player, 2 session_store).
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo build --workspace` pass. Live 23335 smoke passed `/version`,
  `/v4/stats`, `/v4/info`, 404/400/500 route cases with a synthetic password.
- 400 envelope: target is the 23334 five-key envelope with `message`
  (`timestamp,status,error,message,path`); the 23333 four-key no-message
  difference is recorded as provenance-affected/different-build and remains
  an exception, not a reconciled claim. Tests assert the 23334 shape.
- Track PATCH: valid base64 -> 501; invalid base64 -> 501 in the player PATCH
  (while `/v4/decodetrack` invalid base64 is captured 500); `encoded:null`
  stop -> 200; 501 is atomic for volume/filters (tested). Full-track
  noReplace remains BLOCKED/DEFERRED; the 23333 REST-16 noTrack noReplace
  artifact is provisional/source-derived, not a clean 23334 P16 capture, and
  does not exercise the skip.
- Session PATCH: source order assigns `resuming` before validating `timeout`,
  so `{"resuming":true,"timeout":0}` is 400 but can leave `resuming=true`
  (tested); `resuming:false` while Resumable leaves the timer armed and the
  old deadline still expires (tested). PATCH timeout while Resumable re-arms
  (tested).
- Media: explicit per-session/per-guild placeholder set, not a voice connection;
  PATCH/GET create it, failed voice/DELETE/expiry/shutdown removes it. A failed
  voice PATCH leaves prior non-voice state intact and can leave a newly created
  player with defaults if the player did not exist. Real voice/gateway state,
  `connected=true`, ping and audio remain UNRESOLVED.
- Default volume 100 is INFERRED (Lavaplayer AudioPlayer default), not
  oracle-observed. `endTime` with a track is not modeled because track
  replacement is BLOCKED; validation still returns 400 for <= 0.
- Remaining blockers: WebSocket handshake/resume replay, real voice/UDP/Opus/
  DSP/DAVE, codec decode and full-track noReplace, valid route planner
  address, and real-track playback. No complete-compatibility claim.

## 21. Reachable voice returns 500 (explicit abstraction)

- Observation: P10 uses an unreachable voice endpoint and returns 500
  `Failed to connect to voice server`. Slice 2 has no UDP/Opus/voice transport,
  so a reachable endpoint would also return 500 in the abstraction. This is
  not evidence that the reference would return 500 for a reachable endpoint;
  reachable-voice behavior is UNRESOLVED.
- Classification: UNRESOLVED/deliberate abstraction, not a captured
  compatibility claim.
- Decision: keep 500 for every voice PATCH in Slice 2 and record it here; do
  not synthesize `connected=true`/ping/audio. A future voice slice must add
  the transport and update this entry with real evidence.
- Cross-reference: `MEDIA_CONNECTION_DESIGN.md` §3/§5; P10/P11.

## 22. WebSocket handshake and lifecycle (Slice 3 preparation)

Revised 2026-12-16 per `docs/reviews/slice3-hermes-independent-review.md`;
see §23 for the deviations this revision records.

- Handshake: missing/wrong `Authorization` -> 401 empty (WS, unlike REST's
  403); missing/empty/`0` `User-Id` -> 400 empty **before** upgrade;
  non-numeric `User-Id` -> 101 then 1011 close with no `ready` (W04; reason
  text UNRESOLVED; 23333 WS-03's empty text frame treated as an Undertow
  artifact).
- Successful upgrade: `session-resumed: true|false`, `lavalink-api-version: 4`;
  `ready` first, then an immediate `stats` frame; periodic stats every 60 s is
  source-only. Resume is decided by the `Session-Id` header only; the
  `Resume` header is ignored. Failed/unknown resume creates a new session
  (W08/W09). `session-resumed` is computed by an atomic pre-upgrade claim
  (see §23); it cannot change once the 101 is sent.
- REST `PATCH /v4/sessions/{id}` changes metadata only: `resuming` and
  `timeout` never change lifecycle state, never resurrect a resumable session
  and never re-arm an expiry timer (F-01). Timeout is validated after the
  field assignment (source order preserved); 400 on invalid values.
- Resume requires `PATCH {"resuming":true}` before close; default timeout 60 s
  (resume_flow); expiry is silent and a later resume yields a new session
  (WS-08). Resumable close keeps players; non-resumable close removes them.
- `stats` (REST and WS) counts live sessions only, never resumable ones (F-02).
- Session ids are 16 chars `[a-z0-9]` non-cryptographic; the Slice 2
  mixed-case generator is a known deviation to fix in Slice 3 (source + all
  runtime samples).
- Server shutdown close 1001 is SOURCE VERIFIED only (no capture). Track
  events, `connected=true`/ping, replay queue content, binary/oversized-frame
  handling and frame size limits remain UNRESOLVED.
- Classification: PRESERVE for every captured WS behavior; no FIX approved.
- Cross-reference: `WEBSOCKET_CONTRACT.md`, `WEBSOCKET_STATE_MACHINE.md`,
  `WEBSOCKET_TEST_PLAN.md`, W01–W09, WS-01..12, `resume_flow.json`, D-030.

## 23. Recorded deviations from the Kotlin reference (Slice 3 design)

Hermes findings F-03/F-04/F-10 required behavior the reference source does not
show directly. These are deliberate Rust decisions, not evidence of 4.3.0
behavior; each needs human approval and RUNTIME VERIFICATION REQUIRED where
noted.

- **Atomic pre-upgrade claim decides `session-resumed` (F-04).** The reference
  probes `canResume` in the handshake interceptor before upgrading; the Rust
  design replaces the two-map probe with `reserve_resume` -> header ->
  `commit_resume` after 101 (rollback on failure). The reference's header
  value under a simultaneous race is NEEDS EVIDENCE. Trade-off: an
  uncommitted claim lapses after 10 s (PROPOSED HARDENING value).
- **Rollback re-arms the full resume timeout.** If the upgrade task fails
  after reservation, the session returns to `Resumable` with a fresh full
  timeout, longer than the reference would allow. Deliberate simplicity;
  revisit if runtime evidence shows a shorter contract.
- **`detach(id, conn)` owner guard (F-03).** A stale or duplicate close for a
  connection that no longer owns the session is a no-op. The reference's
  `afterConnectionClosed` has no such guard; whether the race is reachable in
  the reference is NEEDS EVIDENCE. Rust keeps the guard as hardening.
- **Resource bounds (F-10) are APPROVED HARDENING, not reference behavior:**
  bounded writer channel (256 messages / 1 MiB, atomic byte accounting),
  slow-client send deadline (10 s), max connections (256), max message
  (64 KiB), max frame (16 KiB), inbound idle timeout configured-but-inactive
  (0 = disabled), auth rate limit (10 failures per 300 s, pruned, bounded to
  1024 IPs), replay queue configured-but-inactive (128 events / 1 MiB; no
  producer), claim lapse (10 s). Server Ping every 30 s and binary frame close
  1003 are deliberate hardening. None are claimed as Lavalink 4.3.0 limits.

## Summary of decisions

- Preserve all captured quirks and status codes; do not silently correct PATCH
  200, session PATCH 200, route planner 204/500, empty loadtrack 200, null
  frameStats, 101/1011 nonnumeric User-Id, or the invalid-base64 500 message.
- Defer WebSocket/codec/voice until the side-effect and fixture models are
  explicit. Slice 2 implemented sessions/players with an explicit media
  placeholder; WebSocket/codec/real voice remain deferred.
- Return 501 for valid decode/valid route planner address only where the
  implementation has no path; label these deferred, not compatible.
- Record evidence/provenance issues separately; do not use stale PIDs or claim
  matrix completeness.
- First slice: 28 Rust tests and 22/22 live captured cases pass; no complete
  compatibility claim.
- Slice 2: 31 `session_player`/`session_store` tests and live 23335 smoke
  pass; full workspace 59 tests; no complete compatibility claim.

### Implemented Slice 3 deviations (2026-12-17)

- Deliberate hardening (approved): binary frame -> close 1003; connection cap
  -> 503; auth-failure window -> 429; writer-queue overflow -> close 1008;
  slow-client send deadline closes the socket; server-initiated 30 s Ping;
  message/frame size caps 64 KiB / 16 KiB.
- Configurable limits use approved values (256 connections, 256 messages /
  1 MiB queue, 10 s slow-client, 10 auth failures / 300 s, 10 s claim lapse,
  128 events / 1 MiB replay budget configured but unused).
- Claim failure after 101 closes 1011 with no ready frame.

### Slice 3 defect-correction milestone (2026-12-17)

- DEF-01 fixed: all REST session/player reads and mutations resolve live
  sessions only and return 404 for `Resumable` and `Claimed` sessions (matches
  4.3.0 `socketContext`); WS resume access unchanged.
- DEF-02 fixed: bounded per-live-session event dispatch registered on the
  single writer; REST `position` (tracked players only) and `filters`
  (trackless included) emit `playerUpdate`; resume emits `playerUpdate` for
  every retained player including trackless; stale connection senders are
  rejected by connection-id ownership checks.
- DEF-03 fixed: new-session frames are `ready(false)` then `stats`; resumed
  frames are `ready(true)`, empty replay queue, retained-player updates, with
  no immediate `stats`. Existing 60 s periodic stats schedule unchanged.
- DEF-06 fixed: docs corrected to 256 connections / 10 auth failures per
  300 s; 30 s Ping and binary close 1003 documented as deliberate hardening;
  replay queue and idle timeout marked configured-but-inactive; auth-failure
  entries pruned with a 1024-IP cap (fail closed); env config range-validated;
  writer queued-byte accounting made atomic; boundary tests added.
- DEF-07A fixed (D-032): 16-char `[a-z0-9]` OS-CSPRNG session IDs, rejection sampled, bounded collision retry, fail-closed (1011).
  for an OS-backed CSPRNG dependency (`getrandom`); no Cargo file changed.


### Defect-correction follow-up (2026-12-17)

- DEF-04A/B fixed: REST `PATCH /v4/sessions/{id}` rejects resume timeouts
  above 86400 seconds with 400 (hardening bound; reference accepts arbitrary
  `Long` seconds). Expiry and claim-lapse timer tasks store abort handles and
  are cancelled when the session transitions or is removed; direct timer
  arming also clamps to the bound, preventing timer overflow/panic and
  accumulation across repeated resume cycles. WT-37 added.
- DEF-06F integrated (D-033): configurable total/resumable session limits, store-mutex admission, no eviction, Claimed counted, fail-closed CapacityExhausted (WS close 1008); pre-upgrade 503 and detach-drop policy remain open decisions.
- DEF-07A fixed (D-032): CSPRNG session IDs, fail-closed create. QA-3 fixed: nested replacement track under `noReplace=true` emits no position update (WT-30b).

- QA-3/deviation (2026-12-19): failed encodedTrack/identifier replacement
  returns 501 atomically before applying voice/volume/filters/position. No
  runtime evidence shows the reference requires partial mutation; earlier
  partial-mutation behavior removed.
- DEF-06F/deviation (2026-12-19): at full retained capacity a disconnecting
  resumable session is discarded (DetachOutcome::DiscardedAtCapacity + warn
  log), never retained or reported as resumable; existing sessions never
  evicted.

