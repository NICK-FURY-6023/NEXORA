# WebSocket Test Plan (Slice 3, proposed) — revised 2026-12-16

Status: **plan only** — no tests written, no dependencies added. Requires human
approval before implementation. Contract: `WEBSOCKET_CONTRACT.md`; model:
`WEBSOCKET_STATE_MACHINE.md`. Revised after
`docs/reviews/slice3-hermes-independent-review.md` (F-08/F-09/F-12).

## Harness

- In-process axum server on `127.0.0.1:0` (ephemeral port) with a
  `tokio::sync::oneshot` shutdown, so tests never touch the 23334 oracle and
  never depend on its credentials.
- WS client: `tokio-tungstenite` as a **dev-dependency** (new dependency,
  approval required). `axum` must enable the `ws` feature (dependency change,
  approval required).
- Existing `TestCtx` pattern (`tests/session_player.rs`) is reused for config,
  store seeding and REST calls.
- Seeded tracks: REST cannot load tracks (501). WT-13/15/19/27 use the internal
  `SessionStore` seam (doc-hidden, like `create_with_id`, D-023).
- Determinism: store-level tests call the public store API directly with
  explicit `ConnId`s (`detach(id, conn)`, `reserve_resume(id, conn)`,
  `commit_resume`, `expire`); no production test hook is added for WT-25.
  WT-26 enumerates every serial order of the competing operations and adds a
  `std::sync::Barrier`-driven stress in the test itself.
- Time-dependent tests use `PATCH timeout: 1` and bounded wall-clock waits;
  no tokio paused clock (would need `test-util`).
- Assertions: status, `session-resumed` header, frame presence by `op`, stable
  fields only (`sessionId` shape, `resumed`, `players`, `frameStats: null`).
  Never assert volatile uptime/memory/cpu, close reason text, replay content,
  or cross-frame ordering beyond `ready` first and `stats` immediately after.
- No 60-second waits: liveness is proven with a known frame (seeded-track
  `playerUpdate`, ~5 s interval) as in WT-13.

## Tests

| ID | Scenario | Setup / action | Assertion | Finding / evidence |
|---|---|---|---|---|
| WT-01 | missing password | connect `/v4/websocket` without Authorization | 401, empty body, `lavalink-api-version: 4`, no `session-resumed` | W01 |
| WT-02 | wrong password | wrong Authorization | 401 (not 403) | W01, WS-01 |
| WT-03 | missing/empty User-Id | valid auth; no header, then `User-Id:` empty | both -> 400, empty body, no `session-resumed` | W02, WS-02; F-05 |
| WT-04 | User-Id `0` | valid auth, `User-Id: 0` | 400 | W03; F-05 |
| WT-05 | non-numeric User-Id | `User-Id: abc` | 101 with headers, then close `1011`, **no** `ready`; do not assert reason text; explicitly **not** 400 | W04, WS-03; F-05 |
| WT-06 | new session ready + ordering stress | valid auth + User-Id; repeat with ≥100 sequential connections and a barrier batch | 101, `session-resumed:false`; first frame `ready{resumed:false}` with id `^[a-z0-9]{16}$`; second frame `stats` with `frameStats:null`; never stats/playerUpdate before ready | W05, WS-12; F-06, F-11 |
| WT-07 | reconnect without resume | open, close, reconnect (no Session-Id) | new `sessionId` (regex), `resumed:false`, `session-resumed:false` | W07, WS-06 |
| WT-08 | resume not enabled | open, close, reconnect with `Session-Id` (no PATCH) | 101, `session-resumed:false`, new id; old session not mutated | W08 |
| WT-09 | resume unknown id | reconnect with random `Session-Id`/`Resume:true` | 101, `session-resumed:false`, new session; `Resume` ignored; no 404 | W09 |
| WT-10 | resume success | seed player with track -> `PATCH {"resuming":true}` -> close -> reconnect with `Session-Id` | 101, `session-resumed:true`, `ready{resumed:true,same id}`, players present, no duplicate players on the old id | WS-07, resume_flow; F-04 |
| WT-11 | resume default timeout | `PATCH {"resuming":true}` only | REST returns `{"resuming":true,"timeout":60}` | resume_flow, WS-07 |
| WT-12 | resume timeout expiry | `PATCH {"resuming":true,"timeout":1}`, close, wait >1 s, reconnect | `resumed:false`, new id | WS-08 (pre-close PATCH only; post-pause PATCH is WT-23) |
| WT-13 | inbound text ignored | open -> send `"hello"` and invalid JSON; seed track so a `playerUpdate` proves liveness | `playerUpdate` arrives within one interval; no echo, no close, no non-protocol frame; binary/oversized remain deferred | WS-10, W06; F-07/F-09 |
| WT-14 | non-resumable close removes session | open, close, REST `GET /v4/sessions/{id}/players` | 404 `Session not found`; store entry gone; no resumable timer (reconnect with old id -> new session) | SOURCE; WS-06 |
| WT-15 | resumable close keeps players | seed player with track (position, volume); PATCH resuming; close; resume | same ids; players/position/volume retained; stats after resume covered by WT-27 | SOURCE (SocketContext.pause keeps players) |
| WT-16 | — **retired** (was: late pause via "second close") | — | replaced by WT-25 (deterministic stale/duplicate close) and WT-26 (concurrency); a natural second close with the old owner id is not a real wire operation | F-08 |
| WT-17 | concurrent resume claim + header | barrier: two clients send `Session-Id` for the same Resumable session; repeat N times | exactly one gets `session-resumed:true` + `ready.resumed:true` + same id; the other `false` + new id; header matches `ready` on both; no duplicate players; no orphaned session | SOURCE claim rule; F-04; reference race header NEEDS EVIDENCE |
| WT-18 | serialized writes | unit: writer preserves enqueue order; integration: real WS with two producer tasks (stats ticker, playerUpdate ticker) plus REST-induced frames | every frame parses as valid JSON with a known `op`; no interleaving/corruption; enqueue order preserved per writer channel; `ready`/`stats` first on a fresh connection | SOURCE requirement; F-09 |
| WT-19 | playerUpdate presence + pause suppression | seed track; connect -> playerUpdate within interval; close resumably -> no playerUpdate for >1 interval; resume -> playerUpdate resumes | presence, suppression while paused, resume | WS-09; F-09 |
| WT-20 | graceful shutdown with seeded player | seed player with track; connect; trigger graceful shutdown | client observes close `1001`; REST players 404 after; store empty; no writer/ticker tasks remain; `1001` marked RUNTIME VERIFICATION REQUIRED (WT-20 evidence is a Rust test, not a reference capture) | SOURCE only; F-12 |
| WT-21 | — **retired** (was: two sessions, stats 0/0) | — | replaced by WT-27; had no players and could not detect the paused-session over-report | F-02/F-09 |
| WT-22 | REST PATCH timeout <= 0 | PATCH `{"timeout":0}` on live session | 400 `Timeout must be greater than 0` | Slice 2 regression only — not WS coverage |
| WT-23 | REST PATCH while resumable returns 404 without re-arming | close resumably with `timeout:1`; `PATCH {"timeout":10}` while paused -> 404 `Session not found`; wait past original 1 s deadline; reconnect -> `resumed:false`, new id. Store assertion: state stays `Resumable`, generation unchanged | REST live-only resolution; original timer fires | DEF-01 |
| WT-24 | REST PATCH while resumable returns 404 and does not resurrect | close resumably; `PATCH {"resuming":true}` and combined `{"resuming":true,"timeout":0}` while paused -> 404; state stays `Resumable`; GET players -> 404; resume -> `resumed:true`, same id, player retained; live combined 400 source-order covered in `session_player` | REST live-only; no resurrection | DEF-01 |
| WT-25 | deterministic stale/duplicate close | store-level with explicit conn ids: A live (conn 1); reserve+commit B (conn 2); `detach(id, 1)` | B stays `Live` owner 2; players intact; no resumable timer; subsequent `detach(id, 2)` behaves normally (pauses/removes per flag). Variants: stale close before B's reserve (claim fails, new session; A's close pauses A normally); stale close after B->C resume; duplicate `detach(id, 2)` twice -> second no-op. WS-level: A closes/paused, B resumes, then exercise the guard path through the store, not a fabricated wire close | F-03/F-08; reference reachability NEEDS EVIDENCE |
| WT-26 | close-vs-resume atomicity / concurrent claims | (a) enumerate serial orders of `detach(A)`, `reserve_resume(B)`, `commit_resume(B)` and `expire`; assert exactly one defined outcome per order (A close wins -> Resumable and B claim false; B claim wins -> Live owner B and A detach no-op). (b) barrier-driven 2-thread stress (≥1000 rounds); assert never both "A paused" and "B live" for the same id, no duplicate/orphan session, reserve result matches final owner. WS-level variant covered by WT-17 | F-03/F-04 |
| WT-27 | live/resumable REST and WS stats | seed player with track in live session; record REST `/v4/stats` and WS `stats` (1/1); PATCH resuming; close resumably; REST + WS stats -> 0/0 (paused session and its players excluded); resume; stats return 1/1 | both REST and WS use the live-only count; playingPlayers = track present and not player-paused, live only | F-02 |
| WT-28 | session ID alphabet/length/uniqueness | create ≥1000 sessions sequentially; 8 threads × 100 concurrent; regex per id; unit test on the generator alphabet | every id matches `^[a-z0-9]{16}$`; no uppercase; all unique; concurrent creation terminates (bounded collision retry); generator documented as non-cryptographic (CSPRNG would need an approved dependency) | F-11 |

## Deferred / not asserted

- 60-second periodic stats cadence (long-running; immediate stats only).
- Resume replay queue content (no track events exist; Slice 3 queues none).
- Binary, fragmented, oversized, and invalid-UTF-8 frames — reference behavior
  UNRESOLVED. Approved hardening: binary frame -> close 1003 (asserted by
  `hardening_binary_frame_closes_1003`); oversized limits enforced by axum
  max_message_size/max_frame_size. Fragmented/invalid-UTF-8 remain unasserted.
- 1011 close reason text (UNRESOLVED).
- Reference `session-resumed` value in a simultaneous-resume race
  (NEEDS EVIDENCE; Rust asserts its own atomic-claim contract).
- Exact reference resource limits (NEEDS EVIDENCE); load/resource tests for
  the proposed bounds are a separate approved task.
- Track events, real `connected`/`ping`, voice, codec.
- Live differential (2026-12-17): run against an isolated oracle instance on
  127.0.0.1:23336 started in a temp directory (existing 23334 untouched) and
  the Rust server on 23335; 27/27 handshake/lifecycle cases matched. Binary,
  fragmented, oversized frames and slow-client behavior were not diffed.
- Server sends periodic Ping frames (default 30 s); client Ping/Pong frames
  are ignored without closing.

## Gates for the slice

`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo build --workspace`, `cargo test --workspace`, plus a manual 23335 smoke
with a real WS client. All existing 59 tests must stay green. Store-level tests
(WT-23b/25/26/27-store/28-unit) must run without the WS dev-dependency.

## Defect-correction tests (2026-12-17)

| ID | Requirement | Test anchors |
|---|---|---|
| WT-29 | REST Live vs Resumable vs Claimed access | `wt29_rest_access_is_live_only`, `wt23_wt24_rest_access_is_live_only`, `session_patch_while_resumable_returns_404` |
| WT-30 | REST position/filter `playerUpdate` incl. trackless | `wt30_rest_filter_update_trackless_emits_player_update`, `wt30_rest_position_update_emits_player_update_only_with_track` |
| WT-31 | Resume frames: ready, retained players incl. trackless, no immediate stats | `wt31_resume_emits_all_retained_players_without_immediate_stats`, `wt31_resume_without_players_sends_only_ready`, `wt10_wt15_resume_retains_players` |
| WT-32 | Stale sender rejection after detach/resume | `event_registry_rejects_stale_sender_and_keeps_new_owner`, `dispatch_absent_for_resumable_and_claimed`, WT-31 dispatch-after-resume step |
| WT-33 | Claim lapse / failed commit | `claim_guard_drop_restores_resumable_and_failed_commit_does_not_go_live`, `claim_guard_commit_returns_player_snapshot`, `rollback_and_claim_lapse_restore_resumable` |
| WT-34 | Config zero/extreme validation | `defaults_and_zero_or_extreme_values`, `top_level_env_validation_rejects_zero_and_extreme` |
| WT-35 | Auth-failure map pruning/cardinality | `auth_failures_prune_expired_and_bound_cardinality` |
| WT-36 | Concurrent writer byte-budget | `enqueue_byte_budget_is_atomic_under_concurrency` |
| WT-28 | Session ID shape/uniqueness (concurrency unchanged) | `wt06_new_session_ready_first_and_id_shape`, `wt28_session_id_shape_and_uniqueness` |
