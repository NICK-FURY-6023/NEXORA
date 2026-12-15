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
