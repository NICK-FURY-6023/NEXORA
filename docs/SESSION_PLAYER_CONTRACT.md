# Session and Player REST Contract — Slice 2

Status: implemented and tested in Slice 2 on `feature/lavalink-rust-migration`.
Scope: in-memory sessions/players only. No WebSocket, voice/UDP/Opus/DSP/DAVE,
source loading, codec decoding or plugin integration in this slice.

## 1. Evidence and source of truth

Primary runtime captures:

- `F:/Lavalink-Oracle-4.3.0/captures/normalized/20261215T073017Z/P01..P15`
- `F:/Lavalink-Oracle-4.3.0/captures/normalized/20261215T073027Z/R12..R16`
- `F:/Lavalink-Oracle-4.3.0/captures/normalized/20261215T073412Z/resume_flow.json`
- `F:/Lavalink-Oracle-4.3.0/reports/G1_EXECUTION_REPORT.md` and
  `G1_EXECUTION_REPORT_claude.md`

Source paths in `F:/Lavalink` (read-only):

- `LavalinkServer/src/main/java/lavalink/server/io/SessionRestHandler.kt`
- `LavalinkServer/src/main/java/lavalink/server/player/PlayerRestHandler.kt`
- `LavalinkServer/src/main/java/lavalink/server/io/SocketContext.kt`
- `LavalinkServer/src/main/java/lavalink/server/io/SocketServer.kt`
- `LavalinkServer/src/main/java/lavalink/server/util/util.kt`
- `LavalinkServer/src/main/java/lavalink/server/player/LavalinkPlayer.kt`
- `protocol/src/commonMain/kotlin/dev/arbjerg/lavalink/protocol/v4/player.kt`
- `protocol/src/commonMain/kotlin/dev/arbjerg/lavalink/protocol/v4/session.kt`
- `protocol/src/commonMain/kotlin/dev/arbjerg/lavalink/protocol/v4/filters.kt`
- `protocol/src/commonMain/kotlin/dev/arbjerg/lavalink/protocol/v4/omissible.kt`

Compatibility classifications used below:

- PRESERVE: observed behavior the Rust implementation must reproduce.
- FIX: intentionally changed only after explicit human approval.
- UNRESOLVED: insufficient evidence; no compatibility claim.
- SOURCE-DERIVED: source/inference only, no runtime capture; not an oracle claim.

**400 envelope decision:** the target is the 23334 five-key envelope with
`message` (`{timestamp,status,error,message,path}`), used by P08/P09. The
23333 captures/report show a four-key envelope without `message`; that is
recorded as provenance-affected/different-build, not reconciled. Tests assert
the 23334 shape; the 23333 difference remains a compatibility exception.

## 2. Session model

There is no REST endpoint that creates a session. Sessions are created by the
WebSocket handshake in the reference (`SocketServer.afterConnectionEstablished`).
WebSocket is explicitly out of scope for Slice 2. The Rust store therefore
exposes an internal `create`/`create_with_id` path used by tests and reserved
for the future WebSocket handler; no public REST create route is added.

Observed/reference session facts:

| Behavior | Evidence | Decision |
|---|---|---|
| New session defaults | `SocketContext` fields `resumable=false`, `resumeTimeout=60`; P12 returns `{"resuming":false,"timeout":60}` after `{"timeout":60}` | PRESERVE |
| `PATCH /v4/sessions/{id}` updates only supplied fields | `SessionRestHandler` uses `ifPresent` for `resuming` and `timeout` | PRESERVE |
| Response is 200 JSON `{"resuming":bool,"timeout":seconds}` | P12, REST-10 | PRESERVE (despite any annotation) |
| Unknown session PATCH | `socketContext` throws 404 `Session not found`; R13 | PRESERVE |
| `timeout <= 0` | `SessionRestHandler` throws 400 `Timeout must be greater than 0` | PRESERVE |
| Malformed session PATCH body | Spring/JSON parse failure; P08 analog is 400 `Bad Request` | PRESERVE for malformed JSON |
| Resume requires prior PATCH `{"resuming":true}` | `G1_EXECUTION_REPORT_claude.md` §7, `resume_flow.json` | PRESERVE for the flag; WebSocket handshake deferred |
| Resume timeout starts on WebSocket close, not on PATCH | `SocketServer.afterConnectionClosed` -> `SocketContext.pause` | PRESERVE as state model; WS close deferred |
| Expired resumable session is removed and players destroyed | `SocketServer.onSessionResumeTimeout` -> `context.shutdown()`; `SocketContext.shutdown` destroys players | PRESERVE in store/reaper |
| Non-resumable close destroys session/players immediately | `SocketServer.afterConnectionClosed` else branch | PRESERVE in `pause`/shutdown |
| Session PATCH `resuming=false` on an already paused session | Source does not cancel the existing timer; documented edge | UNRESOLVED (not captured) |

Implementation model:

- `SessionStore` holds one in-memory map keyed by session ID.
- Each session owns its player map and a set of media-connection placeholders.
- Session states: `Open` and `Resumable`. `Resumable` has an armed timeout and
  a generation counter.
- `pause(id)` simulates the WebSocket close path. If `resumable=false`, it
  destroys the session immediately. If true, it marks `Resumable`, records the
  current timeout and spawns a generation-checked timeout task.
- `resume(id)` marks the session `Open`, increments the generation so the old
  timer exits, and returns success. This is the store-level half of resume; the
  WebSocket handshake/ready replay remains Slice 3.
- `expire(id)` removes a still-`Resumable` session with the matching generation
  and destroys its players/media placeholders.
- `shutdown()` clears all sessions and players. The binary calls it from the
  SIGINT graceful-shutdown future before the server drain; tests call it
  directly.
Concurrent PATCHes serialize on the store mutex. The last successful write
wins. The source order assigns `resuming` before validating `timeout`, so a
combined `{"resuming":true,"timeout":0}` returns 400 but can leave
`resuming=true` (and can resume/reseed state before the 400); the Rust code
replicates this source-derived quirk, not an atomic FIX. PATCH timeout while
Resumable re-arms the timer with the new timeout; PATCH `resuming=false` while
Resumable does not cancel the armed timer, so the old deadline still expires.
Both edges are source-derived/unresolved and covered by tests where applicable.

No public route creates a session. Integration tests seed sessions through the
internal store and then exercise the real HTTP routes. This is a test seam, not
a protocol endpoint; it is documented as a Slice 2 limitation.

## 3. Player REST contract

Routes:

| Method/path | Success | Missing/invalid |
|---|---|---|
| `GET /v4/sessions/{id}/players` | 200 JSON array of players (`[]` when empty; P01) | unknown session 404 `Session not found` |
| `GET /v4/sessions/{id}/players/{guild}` | 200 player object | unknown session 404; unknown player 404 `Player not found` (P02, P15) |
| `PATCH /v4/sessions/{id}/players/{guild}` | 200 player object; creates the player if absent (P03); `?noReplace=true` is a query parameter | unknown session 404; malformed JSON 400 `Bad Request`; validation errors below |
| `DELETE /v4/sessions/{id}/players/{guild}` | 204 empty (P14); session must exist, otherwise 404 `Session not found` | unknown player in existing session still 204 (source removes absent key) |

The Java `@ResponseStatus(NO_CONTENT)` on PATCH is contradicted by runtime:
PATCH returns 200 with a player object. Preserve 200.

### 3.1 Player JSON shape

P03/P04 (P05/P06/P11 use volume 80 and `filters: {"volume":0.5}`):

```json
{
  "guildId": "1",
  "track": null,
  "volume": 50,
  "paused": false,
  "state": {"time": 1797319819913, "position": 0, "connected": false, "ping": -1},
  "voice": {"token": "", "endpoint": "", "sessionId": "", "channelId": null},
  "filters": {}
}
```

- `state.time` is current epoch millis at serialization and is volatile.
- `state.position` is the track position or 0 when no track.
- `state.connected`/`ping` are false/-1 without a voice gateway.
- `voice` is empty strings/null when no media connection has a voice server
  info. After a failed voice PATCH it remains empty (P11).
- `filters` is an object containing only configured filters that are present;
  default is `{}` (P03/P04). PATCH filters replaces the whole filter set
  (`FilterChain.parse` builds a new chain from the request), so P06 yields
  `{"volume":0.5}` while retaining player volume 80.
  Missing nested fields use the Kotlin filter defaults (for example tremolo
  `2.0`/`0.5`, channelMix `1/0/0/1`, lowPass `20`, equalizer gain `1.0`); a
  PATCH with `{"filters":{"tremolo":{}}}` therefore stores the full default
  object. Explicit null on non-nullable `volume`/`equalizer` is rejected with
  400 during deserialization; explicit null on a nullable nested filter (for
  example `"tremolo":null`) clears that filter. The null-clearing behavior is
  an implementation decision from the nullable `Omissible` shape, not
  oracle-captured.

### 3.2 PATCH semantics implemented

Binding and validation order:

0. Request binding happens before the handler/session lookup: malformed JSON or
   wrong types -> 400 `Bad Request`; a non-numeric or negative guild ID -> 400
   `Invalid guild id: {value}` (implementation choice; no oracle capture). A
   missing session then returns 404 `Session not found`.
1. `track` plus top-level `encodedTrack`/`identifier` -> 400
   `Cannot specify both track and encodedTrack/identifier`.
2. A `track` object with both `encoded` and `identifier` -> 400
   `Cannot specify both encodedTrack and identifier`.
3. Disabled filters present in `filters` -> 400
   `Following filters are disabled in the config: {names joined by ", "}`.
4. Voice present with blank/missing token, endpoint, sessionId or channelId ->
   400 `token, endpoint, sessionId and channelId must be provided in voice state`.
5. `endTime` present and <= 0 -> 400 `End time must be greater than 0`
   (P09; checked before track decoding).
6. Unknown JSON fields are ignored (P07).

Then, for a PATCH that creates the player, the player is created with observed
defaults (paused false, empty track, empty filters/empty voice) before field
application. P03 with `{"volume":50}` returns volume 50 and the other defaults
observed by the oracle. The default volume when a PATCH supplies no volume is
not captured by P01–P15 and is UNRESOLVED. The implementation uses `100` as
the Lavaplayer `AudioPlayer` default (source/dependency inference, labeled
INFERRED); this is not an oracle-observed compatibility claim.

Field rules:

- `volume`: applied to the player volume; independent of filter volume.
- `paused`: applied when no track replacement is requested. For a track
  replacement, the final pause is the request value or false. On the
  `encoded:null` stop, the current code applies the request `paused` value or
  false; that stop behavior is source-inferred, not oracle-captured.
- `position`: applied only when no track replacement is requested; with a track
  it is applied to the new track. With no track it is ignored.
- `endTime`: validation always runs; with no track it is a no-op. With a
  track replacement it is not modeled: Slice 2 has no track replacement path,
  so it has no observable effect and no end marker is stored. This is a narrow
  inference gap, not an oracle-observed behavior.
- `filters`: replaces the whole filter set and is always applied.
- `track`/`encodedTrack`/`identifier`: track replacement. Precedence and
  atomicity:
  1. `endTime <= 0` -> 400.
  2. `track` plus top-level `encodedTrack`/`identifier`, or nested both
     `encoded` and `identifier` -> 400.
  3. `track: {"encoded": null}` (or top-level `encodedTrack: null`) with no
     identifier -> 200 stop: track becomes null, paused becomes the request
     value or false; this does not decode.
  4. Encoded track (including valid base64) -> 501
     `Not Implemented` / `Encoded-track decoding is not implemented; codec
     parity is blocked`. Slice 2 has no decoder, so no valid track is fabricated.
     The player PATCH does not distinguish invalid base64 from valid base64;
     `/v4/decodetrack` separately returns the captured 500 for invalid base64.
  5. Voice/volume/filters are applied before the track block. A 501 therefore
     leaves the old track but applies the new volume/filters (reference order);
     the `encoded:null` stop clears the track and applies paused/volume/filters.
     The 501 is not atomic for volume/filters. The earlier plan text claiming a
     501 returns before volume/filters was source-wrong; the implementation and
     test now assert the reference order.
- `noReplace=true` (query parameter, not a body field) with an existing track:
  skip the replacement after applying voice/volume/filters and preserve the
  current track/paused/position/endTime semantics described in the source; the
  source skips paused/position/endTime on a noReplace+track replacement. This
  path is covered by a unit test with a seeded synthetic track (old track
  preserved while volume/filters apply); a real encoded track remains
  BLOCKED/DEFERRED because no codec/valid fixture exists.
- `noReplace=true` with no existing track: apply the non-track fields
  (`REST-16_noreplace_no_track`, 23333 artifact; provisional/source-derived,
  not a clean 23334 P16 capture). `{"volume":300}` -> 200, volume 300,
  track null. With no track, `noReplace` is irrelevant; this is a negative
  control for the skip, not coverage of it.

Voice:

- A valid voice PATCH attempts a media connection BEFORE paused/volume/position/
  endTime/filters. Slice 2 has no voice/UDP implementation;
  `MediaConnection::connect` returns `VoiceNotImplemented`, so the request
  returns 500 `Failed to connect to voice server` (P10 shape) and applies none
  of the preceding fields. A mixed PATCH such as `{"volume":300,"voice":{...}}`
  leaves the prior volume/filters intact (tested).
- A player may be created before the failed voice PATCH and left behind with
  defaults; that is reference-accurate. P10/P11 use an existing player, so they
  do not show this case.
- P10 is reproduced; reachable-voice behavior is UNRESOLVED and recorded in
  `COMPATIBILITY_EXCEPTIONS.md`. This is an explicit abstraction, not a fake
  successful voice connection.
- A failed voice PATCH leaves the player's prior non-voice state intact and
  destroys any placeholder/media connection for that guild (P11 shows volume
  80/filters volume 0.5 and empty voice after the failed voice PATCH). A later
  GET/PATCH re-creates the placeholder.

### 3.3 Track replacement and noReplace limits

- Valid encoded-track decode/play is BLOCKED by the no-codec/no-fixture rule.
  PATCH with a track returns the defined 501 blocked response; it does not claim
  decode/play parity.
- `track: {"encoded": null}` with no identifier is a stop: 200, track null, and
  the current code applies paused=false unless the request says otherwise. This
  is source-inferred (PlayerRestHandler.kt:185-234) and is now tested, but it
  is not an oracle-captured capture.
- Invalid base64 or valid base64 returns 501 and is atomic for volume/filters
  (tested: a prior volume survives). The player PATCH's 501 for invalid base64
  differs from `/v4/decodetrack`'s captured 500; the difference is documented
  and not presented as an oracle claim.
- noReplace with a real track requires a real valid encoded track. No such
  fixture is fabricated. The implementation contains the source-shaped skip,
  but the test coverage is limited to no-track noReplace, which is a negative
  control (no track, so the skip is irrelevant); full-track noReplace is
  BLOCKED/DEFERRED.

## 4. Stats and cleanup

- `GET /v4/stats` returns the six-field shape: `frameStats` (null), `players`,
  `playingPlayers`, `uptime` (ms), `memory` (`free`, `used`, `allocated`,
  (`reservable`) and `cpu` (`cores`, `systemLoad`, `lavalinkLoad`). `playingPlayers`
    counts players with a track that are not paused. P13 asserts
    players 1 / playingPlayers 0; volatile memory/CPU/uptime are shape-checked or
    excluded. `frameStats` remains explicitly null.
- Deleting a player removes it and its media placeholder; deleting a session or
  shutting down removes all players.
- Session expiry removes the session and its players; the reaper is generation
  checked so a late timer cannot remove a resumed session. PATCH timeout while
  Resumable re-arms the timer with the new timeout (tested); PATCH
  `resuming:false` while Resumable does not cancel the armed timer, so the
  session still expires at the old deadline (source-derived quirk, not a FIX).
- Shutdown clears all sessions/players. The binary calls it from the SIGINT
  graceful-shutdown future before the server drain; SIGTERM is not handled, and
  spawned timeout tasks are not aborted (they later no-op by generation check).

## 5. Test seam and limitations

- No public session creation route. Tests seed through
  `AppState.sessions.create_with_id(id, user_id, client_name, resumable,
  resume_timeout)` / `create`; the seam is not routed and is reserved for the
  future WebSocket handler. It is a test-only path, not a protocol endpoint.
- No WebSocket, so a real WS-created session/resume handshake is not exercised.
- No voice/UDP/Opus, so voice success, real gateway state, `connected=true`,
  ping values and actual audio are UNRESOLVED.
- No codec, so valid track play/replace and full-track noReplace are BLOCKED.
- Invalid non-numeric or negative guild IDs are not covered by a G1 capture.
  Slice 2 returns a 400 `Bad Request` envelope with `Invalid guild id: {value}`
  and uses `u64`, so negative/non-numeric IDs are rejected; this is an
  implementation choice marked UNRESOLVED rather than an oracle claim. `get_players` orders players by
  numeric guild ID in the implementation; the reference array order is
  unspecified, so tests should not depend on order.
- Body/guild binding precedes session lookup: malformed JSON/wrong types or a
  non-numeric guild return 400 even for a missing session; a valid request for
  a missing session returns 404.
- Unknown query/form behavior, content-type edge cases and exact header sets for
  204 are not exhaustively captured.
- The implementation uses a global store mutex for PATCH/pause/resume/expire and
  clears the map on shutdown without aborting spawned timeout tasks. A future
  blocking voice connect under that mutex would stall all sessions; the current
  connect is immediate. Shutdown handles SIGINT only, not SIGTERM.

## 6. Acceptance for this slice

- Implemented routes return the captured P01–P15/R12–R16 shapes and statuses;
  the REST-16 noTrack noReplace artifact is documented as provisional/source-
  derived, not a clean 23334 P16.
- Tests cover create/get/list/update/delete, unknown session/player, validation,
  voice ordering and 501 volume/filter order, combined-session partial mutation, concurrency,
  timeout expiry/resume cleanup, shutdown and stats counts.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo build --workspace`, `cargo test --workspace` all pass: 29/29
  `session_player` + 2/2 unit, 59/59 workspace.
- No complete-compatibility claim; unresolved items remain documented.

## 7. Slice 2 evidence and notes

- `tests/session_player.rs` has 29 tests plus 2 `session_store` unit tests
  (31 total). The full workspace is 59 tests: 10 `api_parity`, 18 `rest_compat`
  (Phase A), 29 `session_player`, and 2 `session_store`.
- New regression tests: `voice_failure_preserves_prior_volume_and_filters`,
  `player_track_stop_and_501_volume_order`,
  `session_patch_combined_body_is_source_partial`,
  `session_resuming_false_while_paused_does_not_cancel_timer`, and
  `voice_failure_creates_player_before_500`.
- `media_connection_side_effect_on_patch_and_get` verifies the internal media
  placeholder count is 1 after PATCH/GET, 0 after failed voice PATCH, and 1
  again after GET (P11 recovery shape). `MEDIA_CONNECTION_DESIGN.md` records
  the placeholder model and the unresolved external voice behavior.
- The implementation uses `encodedTrack` for top-level replacement and
  `{"track":{"encoded":...}}` for nested replacement; both return 501 for a
  non-base64 fixture, and both return 400 when combined with `identifier`.
  `track: {"encoded": null}` returns 200 and stops; the invalid-base64 501 leaves
  volume/filters unchanged.
- A `noReplace` replacement with a real track is source-shaped but not tested
  because no valid fixture exists; noTrack noReplace is a negative control, not
  skip coverage. The 23333 REST-16 artifact is provisional/source-derived; no
  clean 23334 P16 capture exists.
- Default volume `100` is labeled INFERRED (Lavaplayer AudioPlayer default),
  not oracle-observed.
- Live smoke on 127.0.0.1:23335 with a synthetic password verified
  `/version`, `/v4/stats`, `/v4/info`, missing-session/player 404s, invalid
  guild 400, route-planner 500 and unknown-route 404. The stateful P01–P15
  cases are covered by the 28 integration tests and 2 unit tests.
