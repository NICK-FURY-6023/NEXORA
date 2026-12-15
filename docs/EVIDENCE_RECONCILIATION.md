# G1 Evidence Reconciliation

## Sources

- `F:/Lavalink-Oracle-4.3.0/reports/G1_EXECUTION_REPORT.md` — 23333 oracle,
  35 top-level scenarios (5 CODEC, 18 REST, 12 WS), final runs 7/8; 31 PASS /
  3 UNVERIFIED / 1 BLOCKED; oracle PID 1692 recorded and stopped.
- `F:/Lavalink-Oracle-4.3.0/reports/G1_EXECUTION_REPORT_claude.md` — 23334
  oracle, 54 scenarios (13 P, 30 R, 11 W), three runs, report claims 54/54
  stable excluding volatile headers; its own PID 1160.
- `manifests/capture_run_20261215T072825Z.json`,
  `...073017Z.json`, `...073027Z.json` — 54 scenarios each, JAR SHA-256
  `bb1f0deb2439fa61d13fd7ac2eaf30ce4efa1f4d8cc622d5cacebdae019219ca`,
  Temurin 17.0.21.1+2, isolated-loopback profile.
- `captures/normalized/20261215T072825Z`, `...073017Z`, `...073027Z` — 54
  normalized scenario files each.
- `captures/normalized/20261215T073412Z/resume_flow.json` — three-step resume
  flow W10-W12 with proper `ready.resumed:true` and the same session ID.
- `captures/run-8/` — 35 scenario directories plus `run-manifest.json`; contains
  `WS-07_resume_success`, `WS-08_resume_timeout`, `WS-09_event_ordering_filter_update`,
  `REST-16_noreplace_no_track`, `CODEC-02`, `CODEC-04`, etc.
- `manifests/oracle.pid` — contains 4120 (not running).
- `manifests/oracle_claude.pid` — contains 1160 (live 23334 Java process per
  netstat/tasklist).
- `F:/Lavalink` HEAD `cb2b3b4ad3a302f2c0f511d5ec04788657e2d133`, tag 4.3.0,
  only the three 0-byte untracked files; no tracked modifications.

## Reconciliation method

This is a read-only review. No report, manifest, capture or oracle was changed.
The 54-run status matrix was recomputed from the three normalized directories:
every one of the 54 scenarios had the same HTTP/handshake status in all three
runs (0 mismatches). Body hashes are not all equal across runs for scenarios
with volatile fields (timestamps, uptime, memory/CPU, session IDs, dates); the
report's claim of stability excluding `Date`/`Sec-WebSocket-Accept` was not
independently re-verified field-by-field in this review. Status stability is
verified; semantic body stability is inferred from the captured normalized
content and should be re-checked if a stricter claim is required.

The 35-run matrix was inspected via `run-8/result.json` files. It retains the
report's 31 PASS / 3 UNVERIFIED / 1 BLOCKED summary:
`CODEC-02` and `CODEC-04` UNVERIFIED (observed but not asserted), `WS-03`
UNVERIFIED (close code not captured), `CODEC-05` BLOCKED.

## Key reconciliations

### 1. 54/54 statuses stable; bodies vary where volatile

- 54/54 scenarios had identical statuses across `072825Z`, `073017Z`, `073027Z`.
- Body hashes differ for scenarios with volatile fields. Examples:
  - `P02_player_unknown` body hash differs across runs (session/error context
    or volatile fields); status 404 stable.
  - `P03_player_patch_volume_create` differs (created player/session state or
    timestamp); status 200 stable.
  - `P04_player_get_side_effects` differs because the player `state.time`
    changes; status 200 and stable body shape/values except time.
  - `P10_player_patch_voice_unreachable` differs by timestamp; status 500 and
    message stable.
  - `P13_stats_with_player` differs by uptime/memory/CPU; status 200 and
    `frameStats:null`/counts stable.
  - `R05_get_stats` differs by uptime/memory/CPU; status 200 and shape stable.
- Conclusion: use status + semantic fields for assertions, not raw body hash.

### 2. WS-03 / nonnumeric User-Id is resolved by W04

- 23333 `WS-03_nonnumeric_user_id` was UNVERIFIED because the close code was
  not captured.
- 23334 `W04_ws_user_non_numeric` captures handshake 101 and a
  `ConnectionClosedError`: received 1011 (internal error), then sent 1011.
- Source: `HandshakeInterceptorImpl` accepts non-numeric non-zero User-Id;
  `SocketServer.afterConnectionEstablished` calls `toLong()`, throws
  `NumberFormatException`, and the connection closes 1011.
- Reconciliation: WS-03/ W04 is `PRESERVE` for 101 then 1011. The 23333 UNVERIFIED
  status is superseded by the 23334 runtime evidence for the close code; the
  normative intent of the 1011 remains an observed quirk.

### 3. 54-run W08/W09 are not resume evidence

- `W08_ws_resume` and `W09_ws_resume_unknown_session` show a new `ready` with
  `resumed:false` and new session IDs, not `resumed:true`/same ID.
- The dedicated `20261215T073412Z/resume_flow.json` shows W10-W12: enable
  resuming, close, reconnect with `Session-Id`, handshake
  `Session-Resumed: true`, `ready.resumed:true` and same session ID.
- run-8 `WS-07_resume_success` PASS (resumed true, same ID) and
  `WS-08_resume_timeout` PASS (resumed false, new ID after timeout) are the
  stronger 23333 resume/timeout evidence.
- Reconciliation: use the dedicated resume flow and run-8 WS-07/08 for resume;
  do not use 54-run W08/W09 as resume proof. The 54 matrix's W08/W09 names are
  misleading relative to their frames.

### 4. Player GET side effect: body stable, source proves connection creation

- `P04_player_get_side_effects` returns 200 with a stable body shape; the note
  calls it a "GET serialization side-effect probe". The body has
  `state.connected:false`, `state.ping:-1`, empty voice fields.
- `P11_player_get_after_voice_fail` returns 200 with volume 80/filter volume
  0.5, connected false, empty voice.
- Source `util.kt:91-114` and `SocketContext.kt:118-126` show `toPlayer` calls
  `getMediaConnection`, which creates a Koe connection if absent. The REST body
  does not expose the created connection; the external voice/gateway side effect
  is not captured in P04/P11.
- Reconciliation: the body is `PRESERVE`; the side effect is source-verified but
  the voice/gateway observation is deferred/UNRESOLVED without a voice harness.
  The next player slice must not implement a read-only GET/PATCH that skips the
  side effect, or must record an explicit exception.

### 5. Voice unreachable behavior

- `P10_player_patch_voice_unreachable` returns 500 with
  `Failed to connect to voice server`; timestamp differs, status/message/path
  stable.
- `P11_player_get_after_voice_fail` returns 200 with the player's volume/filter
  state and empty/connected-false voice.
- Reconciliation: 500 on failed voice PATCH and 200 on subsequent GET are
  `PRESERVE` observed behavior; the player/voice slice must preserve them or
  record an exception. Real voice transport is deferred.

### 6. Stats and frameStats

- `R05_get_stats` and `P13_stats_with_player` return `frameStats:null`;
  players/playing counts vary with state; uptime/memory/CPU volatile.
- `W05_ws_ready` includes a stats frame with `frameStats:null`, players 0,
  playingPlayers 0.
- Reconciliation: null frameStats without a usable context/player is
  `PRESERVE`; exact volatile values are not compatibility assertions.

### 7. Route planner / decode validation

- `R17` 204; `R18` 500 `Can't access disabled route planner`;
  `R19` malformed address JSON 400 `Bad Request`.
- `R08` invalid base64 500 with the captured Java message;
  `R09/R11/R27` malformed/no body/wrong types 400 `Bad Request`;
  `R10` empty array 400 `No tracks to decode provided`;
  `R25/R26` missing identifier/track 400 with their messages.
- Reconciliation: these are the first slice's core PRESERVE cases. Valid decode
  and valid route planner address remain UNRESOLVED/BLOCKED.

### 8. HEAD, root, metrics, 404/405

- `R30_head_info` 200 with empty body and JSON content-type.
- `R20_root` and `R23_v3_websocket_get` 200 with `Content-Length: 0`.
- `R24_metrics_disabled` 404 `No endpoint GET /metrics.`.
- `R21_unknown_route` 404 `No endpoint GET /does-not-exist.`.
- `R22_wrong_method` 405 `Method 'PUT' is not supported.` with `Allow: GET`.
- Reconciliation: these are implemented in the first slice; HEAD/empty/404/405
  behavior is covered by the test matrix.

### 9. PID/provenance inconsistency

- G1 report: active PID 1692 on 23333, stopped at close.
- `manifests/oracle.pid`: 4120, not running per tasklist.
- `manifests/oracle_claude.pid`: 1160; netstat shows 127.0.0.1:23334 LISTENING
  on PID 1160 and tasklist shows `java.exe` 1160.
- Reconciliation: PIDs are stale/not stable. Use JAR hash, port, profile,
  manifest timestamp and capture hash. The 23334 oracle is live and must not be
  stopped/restarted/reconfigured. The 23333 oracle is stopped per the G1 report.
- No existing evidence was modified to correct PIDs.

### 10. Matrix coverage is not a superset

23333 (35) coverage includes CODEC-01..05, REST-01..18, WS-01..12, including
resume success/timeout, close 1001, inbound text ignored, noReplace no-track,
and player GET/PATCH/DELETE. 23334 (54) includes P01..P15, R01..R30, W01..W09,
including additional edge cases (head, metrics, bearer/empty auth, malformed
decodetracks, route planner free/address, voice unreachable, stats with player).
The 54 omits some 23333 coverage and has mislabeled/failed resume W08/W09.
The 23333 matrix has stronger resume/noReplace/close coverage; the 23334 matrix
has more edge cases. Neither is a complete compatibility suite.

## Coverage map for the first slice

| Area | 23333 evidence | 23334 evidence | First slice status |
|---|---|---|---|
| Auth 401/403/Bearer/empty | REST-01/02/28/29; WS-01 | R01/R02/R28/R29; W01 | Implemented |
| `/version`, `/v4/info`, `/v4/stats` | REST-03/04/05 | R03/R04/R05 | Implemented (constants/shape; volatile not exact) |
| Route planner 204/500/malformed 400 | REST-17/18? (older IDs) | R17/R18/R19 | Implemented for captured cases |
| Loadtracks missing/disabled | CODEC-04; REST-06? | R06/R07/R25 | Implemented for disabled/missing |
| Decode missing/invalid/empty/malformed | CODEC-01/02/03; REST-08 | R08/R09/R10/R11/R26/R27 | Error paths implemented; valid deferred 501 |
| Player 200/204/noReplace/voice 500 | REST-09/12/13/16; P10/P11 | P03/P05/P06/P09/P10/P11/P14/P15 | Deferred (player slice) |
| Session PATCH 200 | REST-10 | P12 | Deferred (session slice) |
| WebSocket ready/stats/close/resume | WS-04..12; run-8 WS-07/08/09/11 | W01..W09; resume_flow | Deferred (WebSocket slice) |
| Codec valid/parity | CODEC-05 BLOCKED | (no safe corpus) | UNRESOLVED/BLOCKED |
| Real-track noReplace | REST-16 no-track PASS; real track blocked | (no safe fixture) | UNRESOLVED/BLOCKED |

## Limitations

- The 54-run status stability is verified; field-by-field semantic body
  normalization was not exhaustively re-run in this review.
- W06 invalid frame shows only ready/stats frames; it does not capture a close
  or error, so invalid-frame close behavior remains not proven by that file.
- W08/W09 are not resume evidence; use the dedicated flow/run-8.
- P04/P11 do not capture the external voice/gateway side effect; source inspection
  is the evidence for connection creation.
- No safe positive/negative codec corpus exists; CODEC-05 remains BLOCKED.
- Real-track noReplace and valid route planner address remain unresolved.
- PIDs are stale; 23333/23334 are separate profiles. The 23334 oracle is live.
- The 23333 and 23334 reports have different scenario counts/names; do not merge
  them into a single 89-scenario suite without deduplication.

## Conclusion

The evidence is sufficient to implement and test the first read-only slice with
clear PRESERVE cases and explicit deferred/BLOCKED gaps. It is not sufficient to
claim complete Lavalink 4.3.0 compatibility. The next slice should add session/
player coverage, a safe codec corpus, and a WebSocket resume/close matrix, with
new manifests/captures rather than editing existing evidence.

## 11. Error envelope `message` field: config-dependent, not two protocols

- 23334 R08/R09/R19/R21/R22/R24/R25/R26/R27 bodies have five keys including
  `message`; 23333 run-8 REST-06/REST-07/REST-17 have four keys and no `message`.
- Both runs bind the same JAR SHA-256. The bundled
  `LavalinkServer/src/main/resources/application.yml` sets
  `server.error.include-message: ALWAYS`, and Spring emits `message` only when
  that property is set. 23334 therefore shows the product default.
- 23333's run manifest binds `config/application.redacted.yml`, which contains
  no `server.error` keys. If that profile was passed with
  `--spring.config.location` (replacement, not merge), the bundled resource was
  displaced and `message` suppressed. The 23333 launch command was not captured,
  so this part is TECHNICAL INFERENCE, not runtime-proven.
- Decision: the Rust slice preserves the product default — five fields with
  `message` — because 23334 and the bundled configuration both show it. The
  23333 four-key bodies are recorded as a harness-config deviation. Byte parity
  with a config lacking `include-message` would be a configurable variant and
  requires a new capture, not a guess.
