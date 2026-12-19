# Progress

## Phase A — first read-only REST slice

Status: build green; see the Slice 2 section for current test counts (52
workspace tests). Not a complete-compatibility
claim. Scope is the 23334 R01–R30 read-only contract plus the 23333 compatible
cases where they agree.

### Files present

- Workspace: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (1.100.0),
  `crates/{lavalink-protocol,lavalink-config,lavalink-error,lavalink-server}`.
- Server: `auth.rs`, `headers.rs`, `router.rs`, `handlers.rs`, `state.rs`,
  `main.rs`, `lib.rs`.
- Tests: `crates/lavalink-server/tests/api_parity.rs` (10 tests) and
  `tests/rest_compat.rs` (18 tests).
- Docs: architecture, crate map, dependency graph, protocol compatibility,
  compatibility exceptions, security review, codec specification, decision log,
  evidence reconciliation, implementation plan, Hermes review, `TEST_MATRIX.md`.

### Modules implemented

- Exact raw `Authorization` comparison: missing → 401 empty; wrong/empty/Bearer
  → 403 empty; `/error` bypass.
- `Lavalink-Api-Version: 4` on every response, including 401/403/404/405.
- `GET /version`, `/v4/info`, `/v4/stats` (shape; `frameStats: null`).
- Route planner: status 204 empty; `free/all` 500; malformed `free/address` 400.
- `/v4/loadtracks` disabled-source `{"loadType":"empty","data":null}`; missing
  identifier 400.
- `/v4/decodetrack` missing 400, invalid base64 500 with captured message;
  `/v4/decodetracks` malformed/empty 400. Valid decode returns 501 deferred.
- `/` and `/v3/websocket` 200 empty; `/metrics` and unknown paths 404 envelope;
  wrong method 405 with `Allow`.
- JSON error envelope `{timestamp,status,error,message,path}`; `message` presence
  is reconciled in `EVIDENCE_RECONCILIATION.md` §11.

### Tests executed

`cargo test --workspace` (2026-12-15):

- `api_parity`: 10 passed, 0 failed.
- `rest_compat`: 18 passed, 0 failed.
- Unit/doc tests: 0.
- `cargo build --workspace`: success.

Volatile fields (timestamp, uptime, memory, CPU) are shape-checked only.
Expected bodies/messages are transcribed from
`F:/Lavalink-Oracle-4.3.0/captures/normalized/20261215T073027Z/`.

### Live differential against 23334 (2026-12-15)

Started the built server on `127.0.0.1:23335` with synthetic password
`test-password-123`, replayed 22 captured read-only cases (R01–R11, R17–R19,
R21–R22, R25–R30; R04/R05/R06/R07 etc. as applicable), compared status/body/
headers and excluded volatile timestamp/uptime/memory/CPU fields.

Result: **22/22 cases passed**. The 23335 server was stopped afterward. The
23334 oracle was not touched. Scratch script:
`E:/C_Drive_Migrated/hermes/cache/scratch/diff_g1.py`.

### Corrected during verification

- `/version` Content-Type was `text/plain; charset=utf-8`; the capture is
  `text/plain;charset=ISO-8859-1`. Fixed and covered by a test.

### Unresolved / blocked

- Valid encoded-track decode and codec parity: BLOCKED (no safe Lavaplayer 2.2.7
  corpus; no invented fixtures).
- Valid `routeplanner/free/address`: UNRESOLVED (not captured with a planner).
- Sessions/players: implemented in Slice 2 with an in-memory store and media
  placeholder model. WebSocket ready/stats/resume/close and real voice remain
  deferred; evidence recorded in `PROTOCOL_COMPATIBILITY.md`.
- Player GET media-connection side effect: modeled as an explicit placeholder
  in Slice 2; external voice/gateway state remains UNRESOLVED.
- 23333 vs 23334 envelope `message` difference: explained by config, recorded
  as inference where the launch command is missing.

### Hermes review

`docs/HERMES_REVIEW.md` approves the foundation for this slice with changes and
explicitly does not approve a complete-compatibility claim.

### Next slice

Sessions and player REST contract against 23334 P01–P15 and 23333
REST-09..16, with the media-connection side effect documented before any
GET/PATCH implementation.

## Slice 2 — in-memory sessions and player REST

Status: implemented and verified on `feature/lavalink-rust-migration`; not a
complete-compatibility claim. 29 `session_player` integration tests and 2
`session_store` unit tests pass, plus the full workspace 59 tests (10
`api_parity`, 18 `rest_compat`, 29 `session_player`, 2 `session_store`). `cargo fmt --check`, `cargo clippy --workspace --all-targets
-- -D warnings`, `cargo build --workspace` and `cargo test --workspace` pass.
Live 23335 smoke passed `/version`, `/v4/stats`, `/v4/info`, 404/400/500 route
cases with a synthetic password.

### Files added/changed

- `crates/lavalink-protocol/src/{omissible,filters,player,session}.rs`: `Omissible`
  (omitted/present/null), filter DTOs, `Track`/`TrackInfo`, `VoiceState`,
  `Player`, `PlayerUpdate`, `SessionUpdate` and `Session` with camelCase JSON.
- `crates/lavalink-protocol/src/lib.rs`: module exports.
- `crates/lavalink-server/src/session_store.rs`: in-memory sessions, players,
  media placeholders, Open/Resumable states, generation-based expiry, timeout
  rearm, non-resumable pause, shutdown, stats counts, validation.
- `crates/lavalink-server/src/{handlers,main,lib}.rs`: session/player routes,
  stats from the store, `Allow` mapping, graceful shutdown.
- `crates/lavalink-server/tests/session_player.rs`: 29 integration tests
  plus 2 `session_store` unit tests (31 total).
- `docs/SESSION_PLAYER_CONTRACT.md`, `docs/MEDIA_CONNECTION_DESIGN.md`,
  `docs/TEST_MATRIX.md`, `docs/COMPATIBILITY_EXCEPTIONS.md`,
  `docs/IMPLEMENTATION_PLAN.md`, `docs/DECISION_LOG.md`.

### Behavior implemented

- Session lookup/PATCH 200 `{"resuming","timeout"}`; missing 404; timeout 0
  400; malformed JSON 400; `resuming=false` on Open unchanged; pause/resume
  store half, non-resumable immediate removal, generation-checked expiry, timeout
  restart, shutdown clears players.
- Player create/get/list/PATCH/DELETE: 200 JSON / 204 / 404 / 400 as captured;
  defaults (paused false, null track, empty filters/voice, volume 100
  INFERRED), volume/pause/position/filters/endTime, disabled-filter 400,
  malformed JSON 400, unknown fields ignored, `encodedTrack` rename, track/
  encoded/identifier exclusivity 400, track decoding 501, noTrack noReplace
  200, real-track noReplace source-shaped but untested.
- Media placeholder on player serialization; failed voice PATCH 500 and removes
  placeholder; GET after failure restores it; DELETE/expiry/shutdown cleanup.
  This is an explicit placeholder, not voice/UDP/Opus/DAVE.
- Stats reads `players`/`playingPlayers` from the store; `frameStats: null`.
- Invalid non-numeric guild IDs return 400 `Invalid guild id: {value}` (UNRESOLVED,
  no oracle capture).

### Verified gates

- 29/29 `session_player` + 2/2 unit; 59/59 workspace; fmt/clippy/build clean.
- Live 23335 smoke for route/error paths; stateful P01–P15, P17–P20 and the
  REST-16 provisional case covered by the 29 integration tests and 2 unit
  tests. Full-track
  noReplace, real voice, WebSocket and codec remain blocked/unresolved.
- No complete-compatibility claim; see `COMPATIBILITY_EXCEPTIONS.md` §20.

### Next slice

WebSocket handshake/resume/ready replay and the real media-connection transport
(Slice 3), after explicit approval; no codec/voice/UDP/Opus/DSP/DAVE.

## Slice 3 — WebSocket lifecycle (preparation only)

Status: **architecture/test documents revised 2026-12-16 per the Hermes
review (F-01..F-12); no source, dependency, test or evidence changes.**
Awaiting explicit human approval to implement.

### Scope reconciliation (2026-12-17) — discrepancy, no change applied

A pasted "NEXORA Hermes Slice 3 report reconciliation" prompt was received. It
references `NexoraSessionManager`, `/nexora/websocket`, a "global event
broadcast", and a player/voice routing fan-out finding, and says the complete
report is in the conversation. Scope verification against this repository:

- Branch `feature/lavalink-rust-migration`, HEAD `1d6a86a`; working tree
  contains only the 2026-12-16 doc revisions plus the untracked review file.
- `docs/reviews/` holds exactly one report:
  `slice3-hermes-independent-review.md` (F-01..F-12). It does not mention
  Nexora, `NexoraSessionManager`, `/nexora/websocket`, global event
  broadcast, cross-session fan-out, or memory units.
- `NexoraSessionManager`, `/nexora/websocket` and `nexora` code identifiers
  exist nowhere in the Rust or Kotlin tree; `NEXORA` appears only as the
  author tag `NICK-FURY-6023/NEXORA` in `DECISION_LOG.md:399`.
- No WebSocket implementation exists in Rust (`axum` has no `ws` feature,
  no WS route), so a global-fan-out defect cannot be confirmed against an
  implementation target here. The Kotlin reference routes socket sends
  through per-session contexts.

Conclusion: the pasted prompt describes a different service/report and is
not reconciled into these documents. The authoritative traceability table
above (F-01..F-12) stands unchanged. Awaiting the actual report if one
exists.

### Deliverables (revised 2026-12-16)

- `docs/reviews/slice3-hermes-independent-review.md` — independent review;
  preserved unchanged (F-01..F-12, conditions 1–10, APPROVE WITH CONDITIONS).
- `docs/WEBSOCKET_CONTRACT.md` — revised per F-01..F-12 (User-Id ordering,
  atomic-claim header, metadata-only PATCH, live-only stats, inbound policy,
  resource policy as PROPOSED HARDENING).
- `docs/WEBSOCKET_STATE_MACHINE.md` — revised: `Live/Claimed/Resumable` +
  `ConnId` ownership, `detach`, `reserve/commit/rollback/lapse`, races.
- `docs/WEBSOCKET_TEST_PLAN.md` — revised: WT-01..WT-28 (WT-16, WT-21 retired).
- `docs/DECISION_LOG.md` D-030; `docs/TEST_MATRIX.md`;
  `docs/COMPATIBILITY_EXCEPTIONS.md` §22/§23.

### Hermes F-01..F-12 traceability

| Finding | Status | Documents | Tests |
|---|---|---|---|
| F-01 PATCH resurrection / timer re-arm | RESOLVED IN DESIGN | CONTRACT §PATCH; STATE_MACHINE Store API + race 3 | WT-23, WT-24 |
| F-02 stats count live only | RESOLVED IN DESIGN | CONTRACT §stats; STATE_MACHINE `stats_live` | WT-27 |
| F-03 live/resumable ownership, close/resume atomicity | RESOLVED IN DESIGN (owner guard is deliberate hardening; reference reachability NEEDS EVIDENCE) | STATE_MACHINE `detach`, races 1–2; COMPAT §23 | WT-25, WT-26 |
| F-04 `Session-Resumed` header | RESOLVED IN DESIGN (atomic pre-upgrade claim; reference simultaneous-race value NEEDS EVIDENCE) | CONTRACT §reservation; STATE_MACHINE §Handshake reservation | WT-17, WT-26 |
| F-05 User-Id splitting | RESOLVED IN DESIGN (400 pre-upgrade; 101/1011 post-upgrade) | CONTRACT handshake table | WT-03, WT-04, WT-05 |
| F-06 ready-first / stats-second | RESOLVED IN DESIGN (single writer; ready enqueued before tickers) | CONTRACT frames; STATE_MACHINE ordering | WT-06, WT-19 |
| F-07 binary frames | PARTIALLY RESOLVED (unsupported claims removed; policy REQUIRES HUMAN DECISION) | CONTRACT inbound frames | deferred |
| F-08 weak/invalid tests | RESOLVED IN DESIGN (WT-16/WT-21 retired; WT-25/WT-26 added) | TEST_PLAN | WT-25, WT-26 |
| F-09 missing coverage | RESOLVED IN DESIGN | TEST_PLAN | WT-23..WT-28 |
| F-10 resource bounds | PARTIALLY RESOLVED (bounds proposed; values REQUIRE HUMAN APPROVAL, not 4.3.0 behavior) | CONTRACT resource policy; COMPAT §23 | n/a |
| F-11 session id alphabet | RESOLVED IN DESIGN (mixed-case generator replaced) | CONTRACT, STATE_MACHINE | WT-28 |
| F-12 shutdown tests | RESOLVED IN DESIGN (seeded player + cleanup assertions) | TEST_PLAN | WT-20 |

### Implementation plan (awaiting approval)

1. Enable `axum/ws`; add `tokio-tungstenite` dev-dependency (only Cargo change).
2. Replace the session store: `Live/Claimed/Resumable` + explicit `ConnId`
   owners, `detach`, `reserve/commit/rollback/lapse`, `stats_live`; replace
   the ID generator with 16-char `[a-z0-9]`.
3. REST PATCH becomes metadata-only; REST and WS stats use `stats_live`.
4. WS upgrade handler: 401/400 pre-checks, atomic reservation decides the
   header, ready then stats, bounded writer, owner-guarded detach, shutdown
   1001, proposed resource bounds pending approval.
5. Implement WT-01..WT-28 with the documented harness.
6. Gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets --
   -D warnings`, `cargo build`, `cargo test`; update PROGRESS/TEST_MATRIX.

### Audit (2026-12-15)

- Branch `feature/lavalink-rust-migration`, working tree clean, HEAD
  `1d6a86a14265af0b8559d9bb64f965ebb05daaf9`, equal to
  `origin/feature/lavalink-rust-migration` (verified with `git ls-remote`).
- `cargo test --workspace` exit 0: 59 passed, 0 failed (10 `api_parity`,
  18 `rest_compat`, 29 `session_player`, 2 `session_store`), doc-tests 0.
- `F:\Lavalink` (Kotlin reference) untouched at `cb2b3b4`, tag `4.3.0`;
  23334 oracle not started/stopped/reconfigured; G1 evidence unmodified.
- Hermes review of the final Slice 2 commit: **not present**. `docs/reviews/`
  is empty and `docs/HERMES_REVIEW.md` covers only the foundation/first slice.
  Audit item 6 therefore answers "no recorded independent Hermes review of
  `1d6a86a`"; Slice 3 preparation includes a fresh Hermes architecture review.

Original 2026-12-15 deliverables are superseded by the revised list above.

### Findings that constrain implementation

- `axum` has no `ws` feature enabled; Slice 3 needs a feature/dependency change
  (`axum/ws`, `tokio-tungstenite` as a dev-dependency) — approval required
  before any edit.
- WS auth differs from REST: missing **or wrong** password is 401 (REST wrong is
  403). Non-numeric `User-Id`: 101 handshake, then 1011 close, no `ready`.
- Session ids must be 16 chars `[a-z0-9]`; the Slice 2 generator emits
  mixed-case base62 and must be corrected.
- Resume requires `PATCH resuming:true` before close; default timeout 60 s;
  failed/unknown resume silently creates a new session; expiry produces no
  close frame.
- `stats` is sent immediately after `ready` and then every 60 s (immediate
  frame runtime-confirmed; cadence source-only).
- Server shutdown 1001 is source-only; no runtime capture.
- Track events, playerUpdate cadence without a real track, binary/invalid-frame
  handling and the 1011 reason text remain UNRESOLVED/deferred.

### Next

Return the Slice 3 implementation plan and wait for explicit approval. No code,
no dependency change, no oracle run, no commit.


### Slice 3 implementation (2026-12-17)

- Implemented Milestones A-D on `feature/lavalink-rust-migration`: `axum/ws`
  enabled; `tokio-tungstenite =0.26.2` and companion `futures-util =0.3.34`
  added as dev-dependencies only; `WsConfig` with approved defaults and
  `LAVALINK_WS_*` overrides; atomic reserve/commit/rollback/lapse session
  claims, owner-guarded idempotent detach, expiry cancellation, metadata-only
  PATCH, live-only stats, 16-char `[a-z0-9]` session ids; `/v4/websocket`
  pre-upgrade auth/User-Id/rate-limit/connection-cap, `Session-Resumed` header
  fixed before 101 with RAII rollback if upgrade never runs, single socket
  writer with bounded message+byte queue, slow-client send deadline, ping
  heartbeat, idle timeout disabled, binary frame close 1003, non-numeric
  User-Id close 1011, shutdown 1001.
- Decisions taken inside approved bounds: connection cap 503 empty body;
  writer-queue overflow closes 1008; replay queue limits configured but no
  producer exists in Slice 3; failed post-101 claim commit closes 1011 with no
  `ready` so the header and ready frame cannot diverge; idle timeout setting is
  retained (0 = disabled) but inactive.
- Tests: 92 passed, 0 failed (`ws` unit 4, `websocket_store` 8,
  `websocket_slice3` 23, `session_player` 29, `rest_compat` 18, `api_parity`
  10; doc-tests 0). `cargo fmt --check`, clippy `-D warnings`, build pass.
- Live differential vs isolated oracle (fresh instance on 127.0.0.1:23336 in a
  temp directory; existing 23334 untouched; Rust on 23335; script
  `diff_ws.py` in temp): 27/27 cases matched — auth 401, User-Id 400, non-numeric
  101->close 1011, new-session 101/header false/ready then stats, PATCH
  resuming, resume header true/ready resumed true/same id, unknown Session-Id
  ignored, unknown-session PATCH 404. Both temp servers were stopped.
- Independent read-only review (subagent, not Hermes; Hermes agent unavailable
  in this harness) found header/ready divergence risk, vacuous WT-19
  assertion, WT-23 race, unused production rollback. Fixed in `28947c0`:
  rollback guard, claim-failure close 1011, tighter WT-19/WT-23 tests.
- Residual/known: slow-client deadline and writer-queue overflow to close are
  unit-tested at the queue level but not driven end-to-end; replay queue has no
  producer; `idle_timeout_secs` inactive; auth-failure map not pruned (bounded
  per-IP window entries); reserve does not bump generation; `create` retry loop
  is effectively unbounded; ping frames (30 s) are an intentional addition.

- Slice 3 defect-correction milestone (2026-12-17): DEF-01/02/03/06 fixed —
  REST session/player resolver is live-only (404 for Resumable/Claimed);
  bounded per-live-session event dispatch sends REST position (tracked only)
  and filter (trackless included) `playerUpdate` through the single writer;
  resume sends `ready(true)`, retained-player updates (trackless included),
  and no immediate stats while preserving the 60 s periodic schedule; stale
  senders rejected; config env ranges validated; auth-failure map pruned and
  capped at 1024 IPs; queued-byte accounting atomic; docs corrected (256
  connections, 10 failures/300 s, 30 s Ping and binary 1003 deliberate
  hardening, replay queue/idle timeout configured-but-inactive).
- Tests: 105 passed, 0 failed (config 2, server unit 10, `websocket_store` 8,
  `websocket_slice3` 28, `session_player` 29, `rest_compat` 18, `api_parity`
  10); `cargo fmt --check`, clippy `-D warnings`, build pass. DEF-07 open:
  LCG session IDs unchanged pending approval of an OS-backed CSPRNG
  dependency; no Cargo file changed.


- Slice 3 follow-up (2026-12-17): DEF-04A/B fixed — REST resume timeout is
  bounded to 86400 s (400 above) and expiry/claim-lapse timer tasks are
  cancellable via abort handles, removing overflow panic and timer
  accumulation; WT-37 covers the bound and timer cancellation. DEF-06F and
  DEF-07 remain open. Control plane published under `engineering/`.

- DEF-07A + QA-3 milestone (2026-12-18): `getrandom = "=0.3.4"` runtime dep;
  LCG removed; 16-char `[a-z0-9]` IDs via rejection sampling (reject >=252),
  256 bounded collision retries, fail-closed `SessionIdError`; WS new session
  closes 1011 before `ready`. DEF-04C fixed by bound. QA-3 fixed: nested
  `track` with encoded/identifier is a selector, so `noReplace=true` suppresses
  position update; filters still emit; WT-30b. No Codex capacity artifacts
  found; DEF-06F open. Tests: 109 passed, 0 failed (config 2, server unit 13,
  api_parity 10, rest_compat 18, session_player 29, websocket_slice3 29,
  websocket_store 8); fmt, clippy -D warnings, build pass. Integration/unit
  evidence only; independent review unavailable in harness.

- DEF-06F integration (2026-12-19): reviewed and integrated Codex's
  uncommitted capacity artifact on top of `f4278e9`. Limits:
  `LAVALINK_WS_MAX_SESSIONS` (default 10000) and
  `LAVALINK_WS_MAX_RESUMABLE_SESSIONS` (default 2000, <= total); atomic
  admission under the store mutex; Claimed counts against retained capacity;
  no eviction; CapacityExhausted fails closed (WS close 1008 after upgrade);
  capacity releases on remove/expire/shutdown. Integration review fix:
  reverted public `#[doc(hidden)]` test seams (`sessions()`,
  `create_with_generator`) to private, removed duplicate CSPRNG integration
  tests, rewrote concurrent-capacity test against public APIs. Contract:
  `engineering/DEF-06F_CONTRACT.md`. Tests: 113 passed, 0 failed (config 2,
  server unit 15, api_parity 10, rest_compat 18, session_player 29,
  websocket_slice3 29, websocket_store 10); fmt, clippy -D warnings, build
  pass. Integration/unit evidence only; no independent review claimed; open
  decisions: 503 vs 1008 and full-retained detach drop policy.

- DEF-06F/QA-3 reconciliation (2026-12-19): fixed wrong-owner connection ID in
  the retained-capacity unit test (create_with_id owner is 0); added explicit
  `DetachOutcome` (`NotOwner`, `LiveRemoved`, `Resumable`,
  `DiscardedAtCapacity`) with `detach_with_outcome`; WS logs a warning when a
  disconnecting live session is discarded at retained capacity and never
  treats it as retained; added WS close 1008 integration test. QA-3: failed
  encoded-track or identifier replacement returns 501 before voice/volume/
  filter/player mutation (`patch_player`); no runtime source evidence requires
  partial mutation, so atomic failure is documented as a deviation. Tests:
  WT-30b extended (filters), WT-30c added, `session_player` 501 ordering test
  updated. Verification: fmt, clippy -D warnings, build, `cargo test --workspace
  --all-targets` PASS � 116 tests (config 2, server unit 16, api_parity 10,
  rest_compat 18, session_player 29, websocket_slice3 31, websocket_store 10).
  No independent review claimed; Hermes review of the final SHA still required.

