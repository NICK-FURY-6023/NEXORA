# Slice 3 — WebSocket Lifecycle: Independent Hermes Review

- Project: `F:\Lavalink-Rust`
- Reference source: `F:\Lavalink` (read only)
- Oracle evidence: `F:\Lavalink-Oracle-4.3.0` (read only)
- Branch: `feature/lavalink-rust-migration`
- Scope: proposed Slice 3 architecture documents and the existing Slice 2 store/handlers/router. No Rust WebSocket implementation exists.
- Constraints honored: no Rust source edits, no Cargo/Cargo.lock edits, no dependency or test additions, no architecture-document edits, no server/oracle start/stop/reconfigure, no Kotlin/G1 evidence edits, no commit or push.

## 0. Bottom line

The proposed direction is sound: one writer task per WebSocket, an owner/generation model, a single atomic resume claim, and no socket writes outside the writer. That is the right shape for the documented resume/pause and concurrent-write races.

The proposed documents are not implementable as written. The Slice 2 `SessionStore` cannot simply be reused:

- `patch_session` changes session state and re-arms expiry timers on a `Resumable` session. The Kotlin REST handler only changes `resumable` and `resumeTimeout`; it does not resurrect or re-arm. This can orphan a paused session and make a valid resume return a new session.
- `stats()` counts every entry in `sessions`, including `Resumable` entries, while the reference counts only live `contexts`. Paused players can therefore be over-reported.
- There is no `owner_connection` and no live/resumable separation. D-026 proposes ownership but does not specify the data-model change needed to enforce it atomically against `patch_session`, `pause`, `resume`, and `expire`.
- The state machine contains two source-attribution errors: line 78 calls the stale-close case “SOURCE ordering comment” when the Kotlin source has no owner guard, and line 80 says a `Resumable` PATCH timeout re-arms “SOURCE + Slice 2 implemented” when neither the Kotlin nor the intended behavior does that.
- The test plan contains a false/weak stale-close test (WT-16), a stats test that cannot detect the paused-session bug (WT-21), a weak inbound-text test (WT-13), a unit-only write test (WT-18), and a shutdown test with no player (WT-20).

Independent verdict: **APPROVE WITH CONDITIONS** — approve the ownership/single-writer direction, but do not implement from D-026/state machine/test plan until conditions 1–10 below are met. This is not a rejection of the architecture, and it is not approval of the current documents.

## 1. Evidence and scope

Evidence classes used below:

- `SOURCE VERIFIED` — read directly from `F:\Lavalink` Kotlin sources.
- `RUNTIME CONFIRMED` — captured from the oracle under `F:\Lavalink-Oracle-4.3.0`.
- `TECHNICAL INFERENCE` — reasoned from source/framework behavior, not directly captured.
- `RUNTIME VERIFICATION REQUIRED` — no capture; must be checked or accepted as a gap.
- `UNRESOLVED` — unknown; no invented value.
- `NEEDS EVIDENCE` — this review cannot settle it from the available artifacts.

Key evidence:

- Kotlin: `LavalinkServer/src/main/java/lavalink/server/io/SocketServer.kt`, `SocketContext.kt`, `HandshakeInterceptorImpl.kt`, `SessionRestHandler.kt`, `StatsCollector.kt`, `ShutdownHandler.kt`, `WebsocketConfig.kt`.
- Oracle captures: `captures/run-8/WS-01..WS-12`, `captures/normalized/20261215T073027Z/W01..W09`, `captures/normalized/20261215T073412Z/resume_flow.json`.
- Rust: `crates/lavalink-server/src/session_store.rs`, `handlers.rs`, `router.rs`, `state.rs`, `main.rs`, `tests/session_player.rs`.
- Proposed docs: `docs/WEBSOCKET_CONTRACT.md`, `docs/WEBSOCKET_STATE_MACHINE.md`, `docs/WEBSOCKET_TEST_PLAN.md`, `docs/DECISION_LOG.md` D-026/D-027/D-028, `docs/TEST_MATRIX.md`, `docs/COMPATIBILITY_EXCEPTIONS.md` §22.

What exists:

- There is no WebSocket route in the Rust router. `router.rs` only registers REST routes; `docs/PROGRESS.md` says Slice 3 is preparation only, and D-026 says “Not implemented.”
- The Slice 2 store has `SessionState { Open, Resumable }`, `generation`, players, and media placeholders, but no owner/connection ID and no separate live/resumable map (`session_store.rs:100-131`).
- The Kotlin reference has `sessions` and `resumableSessions` as separate `ConcurrentHashMap`s, but the close/resume operations are not atomic (`SocketServer.kt:53-54, 93-113, 147-182`).

Evidence limitations:

- No runtime WebSocket evidence exists for the Rust implementation because no WebSocket code exists.
- No oracle was started, stopped, or reconfigured for this review.
- The exact “old A closes after B resumed” scenario is not demonstrated by a normal single close callback in the Kotlin flow; see §4. Duplicate/stale close callbacks and the close-vs-resume publication window are the real risks.
- W04 (23334) is the runtime evidence for non-numeric `User-Id` → 101 then 1011. WS-03 (23333) did not capture the close code; its client-side `1000` is not a server close. WS-11 is a client-sent 1001, not a server shutdown close.
- WS-07’s handshake capture omits `Session-Id` from `request_headers`, but its `resume.json` shows the same ID first/second; `resume_flow.json` is the cleaner resume-success evidence.
- Server shutdown 1001, 60-second stats cadence, binary/fragmented/oversized behavior, and PATCH-while-paused behavior are not captured. They are source inferences or unresolved, not runtime-confirmed.

## 2. Findings summary

| ID | Area | Finding | Severity | Verdict against proposed architecture |
|---|---|---|---|---|
| F-01 | 2, 7 | PATCH on a `Resumable` session changes state/re-arms timer in Rust; Kotlin only changes fields | High | DISAGREE with D-026/state machine reuse and “SOURCE + Slice 2 implemented” |
| F-02 | 6 | `stats()` counts `Resumable` sessions; reference counts live contexts only | Medium | DISAGREE with “reuses Slice 2 store” for stats |
| F-03 | 4 | No owner/atomically-closed close path; stale/duplicate close can pause a resumed session; exact Kotlin reachability is NEEDS EVIDENCE | High (potential Critical) | AGREE with owner concept; DISAGREE with source-attribution claims; NEEDS EVIDENCE |
| F-04 | 1, 2 | `Session-Resumed` is probed before the claim; simultaneous resumes can advertise the wrong value | Medium | DISAGREE with literal pre-probe; AGREE with contract; NEEDS EVIDENCE for reference race |
| F-05 | 1, 7 | State machine implies User-Id validation before upgrade; non-numeric must upgrade then close 1011 | High | AGREE with contract/compatibility #8; DISAGREE with state machine line 38 if read literally |
| F-06 | 5, 6 | Stats task can be scheduled before `ready`; writer must guarantee ready-first ordering | Medium | AGREE with contract; implementation condition; NEEDS EVIDENCE under stress |
| F-07 | 7, 9 | State machine claims the reader ignores binary; contract says binary/fragmented/oversized are UNRESOLVED | Medium | AGREE with text ignore; DISAGREE with binary-ignore claim; NEEDS EVIDENCE |
| F-08 | 10 | WT-16 is not a valid stale-close test; normal single-close cannot produce old-A-after-B-resume | Medium | AGREE with owner need; DISAGREE with WT-16 as written; NEEDS EVIDENCE for stale/duplicate callbacks |
| F-09 | 10 | WT-13/18/21/22 are weak, unit-only, or wrong; missing PATCH-while-paused and stats-after-pause cases | Medium | AGREE with plan structure; DISAGREE with specific tests; add WT-23..WT-28 |
| F-10 | 9 | D-026 does not bound the writer channel, connections, frames, idle time, or auth attempts; unbounded mpsc is a DoS risk | Medium (High if unbounded) | DISAGREE with an unbounded-mpsc assumption; NEEDS EVIDENCE for reference limits; require design/tests |
| F-11 | 3 | Slice 2 generator uses mixed-case BASE62; contract/D-026 require 16 lowercase `[a-z0-9]` | Medium | AGREE with contract; DISAGREE with D-026 “reuses Slice 2 store” |
| F-12 | 8 | WT-20 only connects and shuts down; it does not seed a player or verify cleanup; 1001 remains source-only | Low | AGREE with source-only 1001; DISAGREE with WT-20 as sufficient; NEEDS EVIDENCE for runtime shutdown |

## 3. Detailed findings

### F-01 — PATCH on a Resumable session resurrects or re-arms it in Rust; Kotlin only changes fields

- Severity: High
- Area: 2 (session creation/resume/expiry), 7 (invalid/malformed PATCH), 10 (test coverage)
- Evidence:
  - Kotlin `SessionRestHandler.kt:23-34` resolves the session, then only assigns `context.resumable` and `context.resumeTimeout`; it does not touch `sessionPaused`, the timeout `ScheduledFuture`, or `resumableSessions`.
  - Kotlin `SocketContext.kt:140-146` starts the expiry timer in `pause()` with the then-current `resumeTimeout`; `:180-182` cancels that timer only through `stopResumeTimeout()`, which is called by `canResume()` during a WebSocket resume, not by REST PATCH.
  - Rust `session_store.rs:322-365`: if `resuming == true` and state is `Resumable`, it sets `state = Open` and increments generation (`:334-340`); if `timeout` is present and state is `Resumable`, it increments generation and spawns a new timer (`:341-358`).
  - `docs/WEBSOCKET_STATE_MACHINE.md:80` says a Resumable PATCH timeout “rearm[s] with new generation | SOURCE + Slice 2 implemented.” That is false for the Kotlin source and false for the reference behavior; the Rust code does it, but it is not source-faithful.
  - `crates/lavalink-server/tests/session_player.rs:206-219` (`session_resume_after_pause`) pauses, PATCHes `resuming:true`, waits 350 ms, PATCHes `{}`, and checks only HTTP 200. It never reconnects over WebSocket and never asserts that the session remains paused/resumable, so it passes with the bug.
- Expected Lavalink 4.3.0 behavior:
  - A REST PATCH on a paused/resumable session only changes the exposed `resuming`/`timeout` fields. It does not resume the session and does not replace the armed expiry timer. The old timer still fires at its original deadline.
  - A WebSocket reconnect with the old ID before the old deadline should resume the same session with the same players; after the old deadline it should create a new session.
  - A PATCH with `resuming:true` while paused should not by itself make the session live; a WebSocket resume is still the operation that moves it live.
  - A combined `{"resuming":true,"timeout":0}` on a paused session should return 400 after the source-order field assignment and leave the session paused/resumable with its original timer.
- Proposed Rust design:
  - Split the store API: `patch_session_metadata(id, resuming, timeout)` must only update `resumable`/`resume_timeout`, never `state`, generation, or timers. WebSocket operations need separate `close/detach` and `resume_claim` methods that move the entry between live and resumable maps and set the owner.
  - Keep a separate live map and resumable map (or an explicit live flag/owner). PATCH must not move entries between maps.
  - If the team deliberately wants PATCH-timeout re-arming, it must be documented as a deviation from 4.3.0 and given its own test; the current contract says PRESERVE and defines PATCH only “while the session is live” (`WEBSOCKET_CONTRACT.md:204-206`).
- Required test:
  - WT-23a: create resumable with timeout 1, close, wait 500 ms, PATCH `{"timeout":10}`, wait 2 s, reconnect with old ID. Expected: `resumed:false`, new ID (old timer expired at 1 s). Current Rust: re-armed to 10 s, so `resumed:true`/same ID → fail.
  - WT-23b: create resumable, close, PATCH `{"resuming":true}` while paused, wait 500 ms, reconnect with old ID. Expected: `resumed:true`, same ID, players retained. Current Rust: state Open, so resume fails and a new session is created → fail.
  - WT-23c: paused session, PATCH `{"resuming":true,"timeout":0}` → 400, then reconnect with old ID before the old deadline. Expected: still resumable/same ID. Current Rust: already Open/orphaned → fail.
  - Add a store-level assertion after PATCH that `state == Resumable`, the original generation/timer deadline is unchanged, and a WS resume still succeeds.
- Verdict: **DISAGREE** with D-026 “reuses the Slice 2 store” and with state-machine line 80’s “SOURCE + Slice 2 implemented” re-arm claim. **AGREE** with the contract’s “PATCH while live” limitation and PRESERVE classification. Runtime capture for PATCH-while-paused is unavailable; this is SOURCE INFERENCE, so mark the runtime confirmation NEEDS EVIDENCE, but the source is sufficient to reject the current design.

### F-02 — `stats()` counts Resumable sessions; reference stats count live contexts only

- Severity: Medium
- Area: 6 (player updates and stats event behavior), 10 (WT-21)
- Evidence:
  - Kotlin `StatsCollector.kt:140-148` iterates `socketServer.contexts`; `SocketServer.kt:93-94` defines `contexts` as `sessions.values`. Paused contexts are moved out of `sessions` into `resumableSessions` in `SocketServer.kt:147-160`, so they are excluded from `players`/`playingPlayers`.
  - Rust `session_store.rs:430-447` `stats()` iterates every value in `sessions`, including entries with `state == Resumable`, and sums all players and all players with a track and `!paused`.
  - `SocketContext.kt:140-146` `pause()` does not pause audio players; it only sets `sessionPaused` and arms the timer. So a resumable session can still have a playing track while excluded from reference stats.
- Expected Lavalink 4.3.0 behavior:
  - `/v4/stats` and the per-connection `stats` frame count live sessions only. A paused/resumable session and its players are not counted until it is resumed; after resume they count again.
  - `frameStats` remains null in Slice 3 because there is no audio pipeline; the count fields should match the live-session rule.
- Proposed Rust design:
  - Separate live and resumable collections, or add an explicit live/owner flag, and make both REST `/v4/stats` and WS stats use the same live-only calculation. Do not reuse the current `stats()` for WS.
  - Ensure `playingPlayers` uses the same definition as the reference live `playingPlayers` (track present and not paused), but only for live sessions.
  - Add a store-level test that pauses a session with a seeded track and asserts stats drop to the pre-pause live count, then resumes and asserts they return.
- Required test:
  - WT-27: seed a player with a track in a live session; record stats; close/pause it resumably; GET `/v4/stats` and WS stats; expected `players`/`playingPlayers` exclude the paused session. Resume; expected include it. Current Rust: includes the paused session → fail.
  - Replace WT-21 with this live/resumable test; WT-21’s “two sessions, 0/0” cannot detect the bug because it has no players and does not pause anything.
- Verdict: **DISAGREE** with D-026/state machine “reuses Slice 2 store” for stats. **AGREE** with the reference live-only semantics. Source inference; runtime capture of paused stats is not present, so the runtime confirmation is NEEDS EVIDENCE.

### F-03 — No owner/atomically-closed close path; stale or duplicate close can pause a resumed session; exact Kotlin reachability is NEEDS EVIDENCE

- Severity: High (potential Critical if a stale/duplicate close callback is reachable)
- Area: 4 (connection ownership and stale-close races), 2, 8, 10 (WT-16)
- Evidence:
  - Kotlin `SocketServer.kt:147-169` `afterConnectionClosed` removes `sessions[sessionId]` by ID and, if `context.resumable`, pauses it and re-publishes it to `resumableSessions`. It does not compare a connection/owner ID and does not generation-check the closing connection. A stale or duplicate close callback for the old connection would remove the current live context and pause it.
  - Kotlin `SocketServer.kt:99-113` resumes by removing from `resumableSessions` and inserting the same `SocketContext` into `sessions`; it does not clear `resumable` or record an owner.
  - Rust `session_store.rs:100-131` has no owner/connection ID. `pause()` (`:367-392`) and `resume()` (`:394-407`) take the mutex separately and do not know which connection is closing. `patch_session` can also move a Resumable entry to Open (`:334-340`), as F-01 describes.
  - `docs/WEBSOCKET_STATE_MACHINE.md:78` says the superseded-close case is “SOURCE ordering comment”; `:86-91` says the close handler calls `detach(id, conn_id_A)` and that this “matches the reference’s ‘pause before publishing’ intent.” The Kotlin comment at `SocketServer.kt:158` says “pause before publishing, so a fast resume can’t be overridden by a late pause(),” but the code has no owner check and does not implement that guarantee.
  - `docs/WEBSOCKET_CONTRACT.md:172-173` says a client close while the session is already Open and has been resumed by a new connection is ignored. The Kotlin source does not implement that rule.
- Exact scenario analysis:
  - In the simple Kotlin flow, a new B can enter `resumableSessions` only after A’s `afterConnectionClosed` has published A. Therefore the same single close callback cannot normally run after B has resumed A. The literal “old A closes after B successfully resumed” is not demonstrated by one close event; marking it as SOURCE-VERIFIED would be wrong.
  - A stale/duplicate close callback (for example a duplicate `afterConnectionClosed`, a transport error path, or a future async close implementation) would satisfy all conditions: A is the current `sessions` entry, `context.resumable` is true, and there is no owner check. That would pause B’s live session. The exact occurrence is NEEDS EVIDENCE; the absence of a guard is source-verified.
  - There is also a close-vs-resume publication window: A removes itself from `sessions` before publishing to `resumableSessions`; a concurrent B resume can see no resumable entry, create a new session, and then A publishes the old entry. This can leave the old ID resumable with old players alongside a new ID, or otherwise create duplicate/orphan state. It is not the same-session hijack, but it is a real atomicity gap.
- Expected Lavalink 4.3.0 behavior:
  - At most one live connection owns a session ID. A stale/duplicate close from a superseded connection must not pause, expire, or resurrect the current owner’s session.
  - The contract’s “ignored” rule is the intended behavior; the Kotlin source does not implement it, so either the Rust design fixes it as a documented deviation or the review must mark the reference behavior as unresolved. The current review cannot claim the source proves the ignore rule.
- Proposed Rust design:
  - Add `owner_connection: Option<u64>` (or a `LiveSession` handle) and separate live/resumable maps.
  - Make `close/detach(id, conn_id)` and `resume_claim(id, conn_id)` atomic under one store mutex: close checks that the recorded owner is still the closing connection; resume flips `Resumable → Open`, sets the new owner, and bumps generation in one operation. Do not split into `get` + `resume`.
  - On stale/duplicate close, no-op and stop that connection’s tasks; on successful close, move live → resumable (and arm timer) or remove if non-resumable, and shut down old writer/ticker tasks.
  - Ensure the close publication and resume claim cannot interleave: either close holds the lock through removal/publication, or resume and close use the same critical section. The current separate `pause`/`resume` calls are insufficient.
- Required test:
  - WT-16 revised, deterministic: unit/store-level test with fake A and B: A live → B resumes → inject a stale A close callback after B resume → assert B remains live/Open, players remain, no new expiry timer, and a subsequent B close behaves normally. Also test stale close before B resume and after B close/resume to C.
  - WS-level: A closes, B resumes, assert B ready/players; then exercise the stale-close path through a test hook. Do not rely on a natural second close, which is not reachable in the simple flow.
  - WT-26: close-vs-resume publication/concurrency stress with barriers or a deterministic store seam; assert one winner, no duplicate/orphan session, header matches actual claim, and no paused B.
  - Add a test for duplicate close callbacks if the transport/harness can produce them; otherwise document that the production path cannot and the unit test is the guard.
- Verdict: **AGREE** with the owner/generation concept. **DISAGREE** with state-machine line 78’s “SOURCE ordering comment” and line 86-91’s claim that the source proves the late-pause scenario. **NEEDS EVIDENCE** for the exact stale/duplicate close and close-vs-resume reference behavior; the Kotlin source has no owner guard, so the proposed owner fix is a deviation/defense-in-depth, not a source-verified rule.

### F-04 — `Session-Resumed` is probed before the claim; simultaneous resumes can advertise the wrong value

- Severity: Medium
- Area: 1 (handshake), 2 (resume), 10 (WT-17)
- Evidence:
  - Kotlin `HandshakeInterceptorImpl.kt:48-51` calls `socketServer.canResume(sessionId)` and adds `Session-Resumed` before `afterConnectionEstablished`; `SocketServer.kt:99-110` removes the resumable entry and resumes later.
  - `canResume` both checks presence and cancels the timeout (`SocketServer.kt:182`). Two simultaneous handshakes can both see true and both get header `true`; one wins the `resumableSessions.remove`, the other creates a new session. The loser can therefore have header `true` but `ready.resumed:false` and a new ID.
  - Contract `WEBSOCKET_CONTRACT.md:151-158` says `session-resumed:true` when an existing resumable session was resumed and `false` otherwise; `:199-201` says a resume claims atomically and a second simultaneous resume sees non-resumable and gets a new one. WT-17 expects one true/one new but does not explicitly require the header to match.
- Expected Lavalink 4.3.0 behavior:
  - The header should reflect the actual claim outcome. In a simultaneous-resume race, one request resumes and gets `true`/same ID; the other creates a new session and should get `false`/new ID. The reference’s pre-probe behavior in this exact race is not captured; mark it NEEDS EVIDENCE.
- Proposed Rust design:
  - Perform the claim after the upgrade and set `Session-Resumed` from the claim result. Do not use the pre-handshake `canResume` probe as the final header. If a probe is kept to avoid upgrading a known-dead session, it must not determine the header; the atomic claim must.
  - If the team decides to preserve the reference pre-probe quirk, document it explicitly and adjust WT-17; but that would conflict with the contract’s normative “true when resumed” wording.
- Required test:
  - WT-17: two simultaneous handshakes with the same resumable ID. Assert exactly one gets `ready.resumed:true` and the same ID; the other gets `ready.resumed:false` and a new ID. Assert `session-resumed` matches the actual ready outcome (or explicitly assert the documented reference quirk). Assert no duplicate players on either ID and the old session is not orphaned.
  - Add a deterministic barrier/test hook if natural simultaneity is flaky.
- Verdict: **DISAGREE** with a literal pre-probe implementation. **AGREE** with the contract’s actual-resume semantics. **NEEDS EVIDENCE** for the reference’s header value in the simultaneous race; the capture set does not include it.

### F-05 — State machine implies User-Id validation before upgrade; non-numeric must upgrade then close 1011

- Severity: High (implementation trap; if implemented literally, non-numeric returns 400 instead of the observed 101/1011)
- Area: 1 (handshake/auth), 7 (invalid User-Id), 10 (WT-03/04/05)
- Evidence:
  - Kotlin `HandshakeInterceptorImpl.kt:39-44` rejects null/empty/`toLongOrNull() == 0` with HTTP 400; a non-numeric value passes because `toLongOrNull()` is null, not zero.
  - Kotlin `SocketServer.kt:98` then calls `!!.toLong()` in `afterConnectionEstablished`; the thrown `NumberFormatException` surfaces as 1011 after the upgrade. `WEBSOCKET_CONTRACT.md` non-numeric section and `COMPATIBILITY_EXCEPTIONS.md` §8 say do not reject non-numeric during the handshake with 400; implement 101 then 1011 with no ready.
  - `docs/WEBSOCKET_STATE_MACHINE.md:38` draws “HTTP request ──► Auth/User-Id check ──► 401/400” before 101, which is ambiguous and, if read literally, would reject non-numeric before upgrade.
- Expected Lavalink 4.3.0 behavior:
  - Missing/empty/`0` `User-Id`: HTTP 400, empty body, `lavalink-api-version: 4`, no `session-resumed`.
  - Non-numeric `User-Id`: HTTP 101, `session-resumed:false`, then close 1011 with no `ready` frame. Close reason text is UNRESOLVED/empty; do not invent one.
  - Do not return 400 for non-numeric; that would change the observed sequence.
- Proposed Rust design:
  - Pre-upgrade: check Authorization (401 for missing/wrong), then check User-Id null/empty/parsed-zero (400). Do not parse non-numeric as a rejection.
  - Post-upgrade: parse User-Id as i64; if it fails or is zero/invalid in a way that reaches the handler, close 1011 with no ready. Ensure the writer/cleanup path does not enqueue ready first.
  - Keep the close reason empty/unresolved unless the oracle later captures text.
- Required test:
  - WT-03 missing User-Id → 400; WT-04 `User-Id: 0` → 400; WT-05 `User-Id: abc` → 101 then close 1011, no ready. Assert the 101 headers/status and the 1011 close; do not assert a 400 for `abc`.
  - Add a variant `User-Id: +123`/overflow only if the oracle defines it; otherwise leave unresolved.
- Verdict: **AGREE** with the contract and COMPATIBILITY #8. **DISAGREE** with state-machine line 38 if it is read as pre-upgrade rejection of non-numeric. No NEEDS EVIDENCE for the core behavior; W04 provides the 1011 code.

### F-06 — Stats task can be scheduled before `ready`; writer must guarantee ready-first ordering

- Severity: Medium
- Area: 5 (concurrent writes/single writer), 6 (stats/player updates), 10 (WT-06)
- Evidence:
  - Kotlin `SocketContext.kt:98-100` schedules the stats task with 0 delay in the context initializer; `SocketServer.kt:118-132` constructs the context, inserts it, then sends `ready`. The stats task can therefore fire before ready is enqueued. Captures show ready then stats, but the source scheduling is racy.
  - Contract `WEBSOCKET_CONTRACT.md:101-107` and `:195-198` require ready first and stats immediately after; D-026 says immediate frame after ready.
  - `docs/WEBSOCKET_TEST_PLAN.md` WT-06 expects first frame ready, second stats.
- Expected Lavalink 4.3.0 behavior:
  - `ready` is the first frame on every connection; `stats` follows immediately. The observed captures support this; the source task scheduling is a race, so the implementation must enforce order rather than rely on the executor.
- Proposed Rust design:
  - Enqueue `ready` before starting the stats ticker; make the writer FIFO. If using a ticker, gate it on a “ready queued” flag or start it after the ready enqueue. Do not let a periodic task send before ready.
  - Ensure no other task (player update, replay) can enqueue before ready; ready is the first item.
- Required test:
  - WT-06 repeated stress: 100+ new connections (and some resumed connections), assert first frame is always `ready` and second is `stats`; no stats/playerUpdate before ready. Use a barrier/high connection rate to expose the race.
  - If a stats frame precedes ready, fail; do not “fix” it by reordering assertions.
- Verdict: **AGREE** with the contract. Implementation condition: the writer/ticker design must enforce this; the current proposal only says “enqueue ready, stats,” which is not sufficient without a start-order guarantee. NEEDS EVIDENCE under stress; captures show the expected order but do not prove the source race is absent.

### F-07 — State machine claims the reader ignores binary; contract says binary/fragmented/oversized are UNRESOLVED

- Severity: Medium
- Area: 7 (malformed frames), 9 (security/resource limits), 10 (WT-13/deferred)
- Evidence:
  - Kotlin `SocketServer.kt:172-175` implements only `handleTextMessage`; it logs and ignores text. There is no source-verified binary handler in the reviewed code.
  - `WEBSOCKET_CONTRACT.md:187-188` explicitly says binary frames, ping/pong, fragmented control handling, and maximum payload size are UNRESOLVED and “Do not assert them.”
  - `docs/WEBSOCKET_STATE_MACHINE.md:57-58` says the reader “ignores all text/binary content, logs a warning (mirrors handleTextMessage).” That overclaims binary parity.
  - D-026 says “Inbound text is logged and ignored” (text only, which is accurate).
- Expected Lavalink 4.3.0 behavior:
  - Text frames: ignored, warning logged, no close/reply. This is source/runtime-confirmed for the captured cases.
  - Binary/fragmented/oversized/invalid UTF-8: unresolved; do not claim ignore or a particular close code. Transport limits may be framework/container defaults, but they are not captured.
- Proposed Rust design:
  - Reader: text → log warning and ignore; do not parse/reply. Binary/fragmented/oversized: choose an explicit transport policy (close with a documented code, or ignore only if the oracle proves it), and set max message/frame/idle limits. Do not describe binary as “mirrors handleTextMessage.”
  - Keep the deferred list honest in docs/tests; if the implementation ignores binary, label it a deviation and test it explicitly rather than presenting it as source-verified.
- Required test:
  - WT-13 revised: send text/invalid JSON, prove liveness with a REST player update that produces a `playerUpdate` (or another known frame), and assert no text echo/close. Do not rely only on the 60-second stats tick.
  - Add an explicit binary/fragmented/oversized test only if oracle evidence is obtained; otherwise leave it deferred and do not assert “ignored.”
- Verdict: **AGREE** with text ignore. **DISAGREE** with the binary-ignore claim in the state machine. **NEEDS EVIDENCE** for binary/fragmented/oversized behavior and transport limits.

### F-08 — WT-16 is not a valid stale-close test; the normal single-close flow cannot produce old-A-after-B-resume

- Severity: Medium
- Area: 4, 10 (WT-16)
- Evidence:
  - `docs/WEBSOCKET_TEST_PLAN.md:43` says: “trigger the old connection’s close path via a second close with the old owner id (unit-level store test if not reachable over the wire).” The owner ID is not exposed to the test client; a “second close with the old owner id” is not a real WebSocket operation. The normal flow does not produce old-A-close-after-B-resume because B’s resume requires A’s close handler to publish A to `resumableSessions` (`SocketServer.kt:147-160, 99-113`).
  - The Kotlin close handler has no owner/generation check (`SocketServer.kt:147-169`), so a stale/duplicate callback is the actual risk; the test must inject that condition or use a deterministic store seam.
  - `docs/WEBSOCKET_STATE_MACHINE.md:78, 86-91` asserts the race from a source comment; the comment does not prove a stale callback or the exact ordering.
- Expected Lavalink 4.3.0 behavior:
  - The intended rule is: a superseded connection’s close must not pause the current owner. The reference implementation lacks the guard; the exact stale/duplicate callback behavior is NEEDS EVIDENCE. A test must target the guard, not an unreachable “second close.”
- Proposed Rust design:
  - Unit/store-level deterministic test with two fake connection IDs and an injectable close/detach call: A live → B resumes → stale A detach → assert B live/players intact/no timer. Also test stale close before B resume and after B resumes C.
  - WS-level test for the reachable A-close-before-B-resume path, plus a concurrency stress for close-vs-resume. Do not claim a natural second close proves it.
- Required test:
  - WT-16 revised as above; WT-26 for the publication/concurrency race. Add assertions for owner ID, generation, timer cancellation, and player survival.
- Verdict: **AGREE** that an owner guard and deterministic stale-close test are required. **DISAGREE** with WT-16 as written. **NEEDS EVIDENCE** for the exact stale/duplicate/close-vs-resume reference behavior; the current capture set does not contain it.

### F-09 — WT-13/18/21/22 are weak, unit-only, or wrong; missing PATCH-while-paused and stats-after-pause cases

- Severity: Medium
- Area: 10 (WT-01..WT-22), 2, 6, 8
- Evidence:
  - WT-13 (`WEBSOCKET_TEST_PLAN.md:40`) waits for the “stats tick window” but does not use a known liveness frame; the 60-second stats cadence is deferred/not captured, so a short absence does not prove the text was ignored rather than the connection being dead. It should use a REST player update that produces a `playerUpdate` as a liveness probe.
  - WT-18 (`:45`) is a unit enqueue test; it does not prove a real socket writer serializes frames from concurrent tasks or that frames are not interleaved. It needs an integration test with two producer tasks and a real WS client.
  - WT-21 (`:48`) connects two sessions with no players and asserts REST stats 0/0; it cannot test WS stats, live/resumable counts, or the paused-session over-report bug (F-02).
  - WT-20 (`:47`) starts a server, connects, and triggers shutdown without seeding a player; it cannot verify player cleanup or that 1001 is a server shutdown close rather than a client close. WS-11 is client-sent 1001, not server shutdown.
  - WT-22 (`:49`) duplicates Slice 2’s PATCH timeout test and is not a new WebSocket lifecycle case; keep it only as a regression.
  - WT-17 (`:44`) does not assert the `session-resumed` header, duplicate players, or orphaned sessions; WT-19 (`:46`) does not test playerUpdate suppression while paused; WT-14/15 need a seeded track via the internal store seam because REST track loading returns 501.
  - Missing cases: PATCH timeout/re-arm while resumable (F-01), PATCH resuming true while resumable (F-01), stats after resume/pause (F-02), stale/duplicate close (F-03/F-08), close-vs-resume publication (F-03/F-04), binary/oversized (F-07), and session-ID generator concurrency/alphabet (F-11).
- Expected Lavalink 4.3.0 behavior:
  - Tests should assert captured behavior and the documented invariants, not inferred timing. `ready`-first/stats-immediate are the only strict initial order; later ordering is timing-dependent. Tests must not use 60-second waits for a text-ignore case if a known liveness frame is available.
- Proposed Rust design/test plan:
  - Revise the plan:
    - WT-13: send text/invalid JSON, then PATCH a player volume (which emits playerUpdate) to prove liveness; assert no text echo/close; optionally wait for a known periodic frame only if the cadence is captured.
    - WT-18: integration test with two tasks enqueuing ready/stats/playerUpdate/replay; parse frames; assert valid JSON, no interleaving, FIFO per producer.
    - WT-21: replace with live/resumable stats (WT-27): seed tracks, pause/resume, compare counts.
    - WT-20: seed a player, trigger graceful shutdown, assert client close 1001 and REST 404/player cleanup; mark runtime verification required.
    - WT-22: label as Slice 2 regression, not a WS coverage item.
    - WT-17: assert header matches actual claim and no duplicate/orphan players.
    - WT-19: add paused suppression and resume playback if feasible; otherwise document scope.
  - Add WT-23 (PATCH timeout re-arm/no re-arm), WT-24 (PATCH resuming true while resumable), WT-25 (stale/duplicate close), WT-26 (close-vs-resume/concurrent claims), WT-27 (live/resumable stats), WT-28 (session ID alphabet/uniqueness/concurrency).
- Required test:
  - The revised WT-13/18/20/21/22 plus WT-23..WT-28; use the internal store seam for seeded tracks; no 60-second waits unless explicitly testing the deferred cadence.
- Verdict: **AGREE** with the plan’s overall structure and deferred list. **DISAGREE** with WT-13/18/21/22 as written. **NEEDS EVIDENCE** for 60-second cadence, binary/oversized, and shutdown runtime; those remain deferred or required runtime checks.

### F-10 — D-026 does not bound the writer channel, connections, frames, idle time, or auth attempts; unbounded mpsc is a DoS risk

- Severity: Medium (High if the implementation uses an unbounded channel/unlimited connections)
- Area: 9 (security, resource limits, DoS), 5 (concurrent writes), 7 (malformed frames)
- Evidence:
  - D-026 (`docs/DECISION_LOG.md:410-422`) specifies one writer and an `mpsc` channel but no capacity, maximum connections, frame/message size, idle timeout, auth-attempt rate limit, or replay-queue bound.
  - The Kotlin source reviewed has no explicit application limits in `SocketServer`/`SocketContext`; transport/container defaults are not captured. `SocketContext.kt:154-160` queues payloads in `resumeEventQueue` while paused, and `SocketServer.kt:172-175` ignores inbound text but still consumes the connection.
  - An unbounded writer channel plus a stalled/slow client can grow memory without bound; unlimited handshakes/connections can exhaust threads/fds/CPU; oversized frames can exhaust memory before any application logic.
- Expected Lavalink 4.3.0 behavior:
  - The reference has no documented application-level limits in the reviewed source; do not invent a compatibility contract. However, the Rust server should have explicit resource bounds and fail closed/close cleanly when exceeded. Exact reference defaults (if any) are NEEDS EVIDENCE.
- Proposed Rust design:
  - Bounded mpsc with a documented capacity; on overflow, close the connection with a defined code/log rather than blocking the writer or growing memory. A single writer should not block on a slow client.
  - Configurable max connections, max frame/message size, idle timeout, and auth-failure rate limit (or explicit deployment-only controls if the project chooses not to add them). Clean up tickers/tasks on close.
  - Bound or drop the replay queue; do not allow unbounded growth while paused. In Slice 3 there are no track events, but the architecture must not promise unbounded queues.
  - Document any deviation from the reference and keep the deferred list honest.
- Required test:
  - Load/resource tests: N concurrent connections, slow/stalled writer, inbound flood, auth-failure flood, oversized frame, idle timeout. Assert no unbounded memory growth, no task/connection leaks, defined close/status behavior, and recovery after shutdown.
  - Because exact reference limits are not captured, mark the expected values NEEDS EVIDENCE or label them Rust hardening/deployment decisions, not compatibility assertions.
- Verdict: **DISAGREE** with an implicit unbounded-mpsc design. **NEEDS EVIDENCE** for reference transport/application limits. **AGREE** that explicit bounds/cleanup are required; whether they are compatibility or hardening is a human deployment decision.

### F-11 — Slice 2 session-ID generator is mixed-case BASE62; contract/D-026 require 16 lowercase `[a-z0-9]`

- Severity: Medium
- Area: 3 (session ID generation compatibility), 10 (WT-06/28)
- Evidence:
  - Kotlin `SocketServer.kt:57, 85-90` uses `charPool = ('a'..'z') + ('0'..'9')` and 16 characters; all runtime samples match 16 lowercase `[a-z0-9]`.
  - `docs/WEBSOCKET_CONTRACT.md:88-90` and `WEBSOCKET_STATE_MACHINE.md:115` require 16 lowercase `[a-z0-9]` and explicitly say the Slice 2 mixed-case generator must be corrected.
  - Rust `session_store.rs:28` defines `BASE62` with `0-9A-Za-z`; `:259-277` generates 16 characters from that alphabet and an LCG/time/counter mix. D-026 says “Reuses the Slice 2 store,” which would retain uppercase.
- Expected Lavalink 4.3.0 behavior:
  - New session IDs are 16 characters from `[a-z0-9]`. The reference generator is not cryptographic (Java `ThreadLocalRandom`), so a non-cryptographic Rust generator is not inherently a compatibility failure; the alphabet/length and uniqueness are.
- Proposed Rust design:
  - Add a dedicated lower-case generator (or change the constant/alphabet) with a uniqueness loop under the store lock. If a CSPRNG is desired, that requires a new dependency/approval (D-027 currently proposes only axum `ws` and `tokio-tungstenite` dev-dependency); otherwise document the non-cryptographic generator and its entropy/quality limit.
  - Do not expose uppercase IDs; ensure `create_with_id`/tests do not accidentally use uppercase in production paths.
- Required test:
  - WT-06 asserts the new ID regex `^[a-z0-9]{16}$`; WT-28 generates many IDs concurrently and asserts uniqueness/length/alphabet. Include a test that no generated ID contains uppercase and that collision retries terminate.
  - If the generator is changed, rerun Slice 2 tests (all use fixed IDs, so they should remain green) and any ID-format assertions.
- Verdict: **AGREE** with the contract/D-028 evidence rule. **DISAGREE** with D-026 “reuses the Slice 2 store” for ID generation. No NEEDS EVIDENCE for the alphabet; source/runtime samples are clear.

### F-12 — WT-20 only connects and shuts down; it does not seed a player or verify cleanup; 1001 remains source-only

- Severity: Low
- Area: 8 (cleanup/shutdown/termination), 10 (WT-20)
- Evidence:
  - `docs/WEBSOCKET_TEST_PLAN.md:47` WT-20 starts a server, connects, triggers graceful shutdown, and expects close 1001; it does not seed a player, check REST 404/player cleanup, or distinguish server shutdown from a client-sent close.
  - Kotlin `ShutdownHandler.kt` closes each context with 1001 but does not clear the store; the process is shutting down. `WEBSOCKET_CONTRACT.md:174-175` marks 1001 SOURCE VERIFIED only, RUNTIME VERIFICATION REQUIRED. WS-11 is a client-sent 1001, not a server shutdown close.
  - `WEBSOCKET_STATE_MACHINE.md:82` says close each socket with 1001 then clear store; race 6 accepts in-flight REST mutations after clear.
- Expected Lavalink 4.3.0 behavior:
  - Server shutdown closes live sockets with 1001; players/session state are torn down with the process/store. The exact ordering against queued frames and in-flight REST is unresolved/source-inference. A runtime capture is required; WS-11 does not provide it.
- Proposed Rust design:
  - Graceful shutdown: stop accepting, close each live socket with 1001, stop tickers/tasks, drain/clear the store, and wait for writers to exit. Define behavior for in-flight REST (accepted shutdown window) and queued frames.
  - Test with a seeded player and a real WS client; assert 1001, REST 404/player cleanup, no leaked tasks, and deterministic close ordering if the design drains.
- Required test:
  - WT-20 revised: seed a player, connect, trigger graceful shutdown, assert client close 1001 and REST 404/player cleanup; optionally a second case for in-flight REST/queued frames if the design claims draining. Mark runtime verification required.
- Verdict: **AGREE** that 1001 is source-only. **DISAGREE** that WT-20 as written is sufficient. **NEEDS EVIDENCE** for runtime shutdown/cleanup behavior.

## 4. Race analysis: old WebSocket disconnect after a new connection resumed the same session

This is the highest-attention area. The review’s conclusion is nuanced:

1. **Simple single-close flow:** A opens, closes; `afterConnectionClosed` removes A from `sessions`, sees `resumable`, pauses A, and publishes A to `resumableSessions`. Only then can B send `Session-Id` and resume A. Therefore the same A close callback cannot normally run after B’s resume. The literal “old A disconnects after B successfully resumed” is not demonstrated by one close event. The state machine’s “SOURCE ordering comment” claim is too strong.

2. **Stale/duplicate close callback:** If a second/stale `afterConnectionClosed` for A arrives after B resumed, the Kotlin code removes the current `sessions[id]` (which is A, now B’s live context), sees `context.resumable` still true, pauses it, and re-publishes it. There is no owner/generation check. This would pause B’s session. The exact occurrence is NEEDS EVIDENCE; the absence of a guard is source-verified. The proposed `detach(id, owner)` is the correct guard.

3. **Close-vs-resume publication window:** A removes itself from `sessions` before publishing to `resumableSessions`. A concurrent B resume can see no resumable entry, create a new session, and then A publishes the old entry. This can leave the old ID resumable with old players alongside a new ID, or otherwise duplicate/orphan state. It is not a same-session hijack, but it is a real atomicity gap. The store must make close publication and resume claim atomic (or at least have close check the owner and not publish after a successful claim).

4. **PATCH interaction:** PATCH on a Resumable session can move it to Open (F-01), which is another path that can orphan/resurrect a paused session and defeat the owner/generation model. The store API must separate metadata patching from WS lifecycle transitions.

Required design invariants:

- One owner per live session ID; owner is a monotonic connection ID or a `LiveSession` handle.
- Resume claim and close/pause publication use the same store critical section; neither can observe half-published state.
- Stale/duplicate close is a no-op if the owner is not the closing connection; it must not arm a timer or clear players.
- Generation checks expiry; resume bumps generation; old timers no-op.
- Old connection tasks are shut down on detach; no old ticker writes to the new owner’s socket.
- PATCH never changes state/timer/owner; it only updates metadata.

Required tests: WT-16 (deterministic stale/duplicate close), WT-26 (close-vs-resume/concurrent claims), plus a concurrency stress with A close/B resume/C resume. The tests should assert B remains live, players survive, no new timer, header matches actual claim, and no duplicate/orphan session. Natural timing alone is not sufficient; use barriers/injected close callbacks or a deterministic store seam.

## 5. Areas 1–10 coverage

1. **WebSocket handshake and authentication.** Reviewed auth 401 vs 403, missing/wrong password, missing/empty/zero User-Id, non-numeric 1011, `Session-Resumed` header, `Resume` header ignored, and API-version headers. Findings F-04, F-05, F-10. The core 401/400/1011 behavior is source/runtime-supported; the header pre-probe and DoS limits need work.
2. **Session creation, resume and expiration.** Reviewed new-session creation, resume claim, failed-resume new session, resumable close/non-resumable close, timeout expiry, and PATCH metadata. Findings F-01, F-02, F-03, F-11. The Kotlin `pause`/`resume`/expiry generation logic is a good base, but the Rust `patch_session` state/timer mutation and stats map behavior must be split/fixed.
3. **Session ID generation compatibility.** Reviewed 16-character alphabet, Kotlin `charPool`, runtime samples, Rust BASE62/LCG, and D-026 reuse. Finding F-11. The current Rust generator violates the lowercase alphabet; a dedicated generator is required.
4. **Connection ownership and stale-close races.** Reviewed `afterConnectionClosed`, resume claim, generation/timers, PATCH-during-close, and the exact old-A-after-B-resume scenario. Findings F-03, F-08. The source has no owner; the exact stale/duplicate/close-vs-resume behavior is NEEDS EVIDENCE; the proposed owner/atomic-claim design is necessary.
5. **Concurrent writes and single-writer architecture.** Reviewed D-026 writer/mpsc, ready/stats ordering, stats/player-update tickers, and the writer-stop/close drop behavior. Findings F-06, F-10. Single-writer is correct; ordering/bounds/start-order need enforcement.
6. **Player updates and stats event behavior.** Reviewed stats live vs resumable counting, playerUpdate cadence/seeding, replay queue, and WS-09 ordering. Findings F-02, F-06, F-09. The reference counts live contexts only; Rust `stats()` over-reports paused sessions. PlayerUpdate tests need a seeded track via the store seam and paused-suppression coverage.
7. **Invalid User-Id and malformed frames.** Reviewed 400 vs 1011, non-numeric post-upgrade close, text ignore, invalid JSON, and unresolved binary/fragmented/oversized. Findings F-05, F-07. The core 400/1011 behavior is clear; the state machine’s pre-upgrade wording and binary-ignore claim are wrong/overbroad.
8. **Cleanup, shutdown and connection termination.** Reviewed non-resumable removal, resumable pause/expiry, shutdown 1001, store clearing, and WT-14/20. Findings F-12, F-09. 1001 is source-only; WT-20 needs a seeded player and cleanup assertions. Stale/duplicate cleanup is covered by F-03/F-08.
9. **Security, resource limits and denial-of-service risks.** Reviewed auth comparison/rate limiting, connection/frame limits, idle timeouts, unbounded channels/queues, and replay queue. Findings F-07, F-10. The proposal has no explicit bounds; exact reference limits are NEEDS EVIDENCE; Rust hardening/load tests are required.
10. **WT-01 through WT-22 coverage.** Reviewed every planned test against captures/source. Findings F-08, F-09, F-12 plus the detailed table below. The plan covers the main flows but has false/weak tests and missing cases; WT-23..WT-28 are recommended.

## 6. WT-01 through WT-22 coverage and required revisions

| ID | Planned assertion | Assessment | Required change |
|---|---|---|---|
| WT-01 | missing password → 401 empty/api-version/no session-resumed | Adequate; matches W01/WS-01 | Keep; assert no body/session-resumed. |
| WT-02 | wrong password → 401 not 403 | Adequate; matches W01/WS-01 | Keep; ensure exact 401 not 403. |
| WT-03 | missing User-Id → 400 | Adequate; W02 | Add empty-string variant if desired; keep 400 empty. |
| WT-04 | User-Id 0 → 400 | Adequate; W03 | Keep. |
| WT-05 | non-numeric → 101 then 1011, no ready | Adequate in intent; W04 is the 1011 evidence; WS-03 close code unverified | Assert 101 headers then 1011; do not assert reason text; do not use WS-03’s client 1000 as server close. |
| WT-06 | new session 101, false, ready first, 16 lowercase ID, stats frameStats null | Mostly adequate; ready-first ordering needs stress; ID alphabet currently fails F-11 | Repeat/stress ready-first; assert regex; after generator fix; second frame stats. |
| WT-07 | reconnect without resume → new ID/false | Adequate; W07/WS-06 | Keep; assert old session not reused and new ID format. |
| WT-08 | Session-Id without resuming → false/new | Adequate; W08 | Keep; assert old session not mutated/orphaned. |
| WT-09 | unknown Session-Id/Resume:true → false/new | Adequate; W09 | Keep; assert `Resume` ignored and no 404. |
| WT-10 | resume success → true/same ID | Adequate; WS-07/resume_flow | Add B/stale-close assertions (WT-16/25); assert no duplicate players; header matches. |
| WT-11 | default timeout 60 from PATCH | Adequate; resume_flow/WS-07 | Keep; maybe assert 60 not 0/default ambiguity. |
| WT-12 | timeout 1 → expiry → new ID | Adequate for pre-close timeout; does not cover PATCH re-arm while paused (F-01) | Add WT-23 for post-pause PATCH timeout; keep WT-12 as before-close. |
| WT-13 | inbound text ignored; wait for stats tick window | Weak: 60 s stats not a reliable short liveness probe; binary overclaim in state machine | Use REST player update/playerUpdate as liveness; assert no text echo/close; keep binary/oversized deferred; see F-07. |
| WT-14 | non-resumable close → REST 404 | Adequate source/WS-06 new ID; runtime 404 not captured but reasonable | Keep; add assertion players gone and no resumable timer. |
| WT-15 | resumable close keeps players; resume lists them | Adequate source; needs seeded track via store seam | Seed track; assert players/position/volume retained; WT-27 stats after resume. |
| WT-16 | late pause ignored via second close/old owner ID | Invalid as written; normal single close cannot produce old-A-after-B-resume; no owner ID exposed | Replace with deterministic stale/duplicate close test (WT-25) and close-vs-resume stress (WT-26); see F-03/F-08. |
| WT-17 | two concurrent resumes → one true/one new | Adequate claim test; missing header/duplicate players/orphan assertions | Assert header matches actual ready, no duplicate players, old session not orphaned; see F-04. |
| WT-18 | unit enqueue N frames from two tasks | Unit-only; does not prove real socket writer | Replace/augment with integration test over real WS; parse frames, no interleaving, FIFO per producer; see F-09. |
| WT-19 | playerUpdate within ~5 s with seeded track | Adequate presence test; no paused suppression/resume | Seed track via store seam; add paused suppression and resume; do not assert exact order with stats. |
| WT-20 | shutdown → 1001 | Too weak: no player/cleanup; WS-11 is client-sent 1001, not server shutdown | Seed player, trigger graceful shutdown, assert 1001 and REST 404/cleanup; runtime required; see F-12. |
| WT-21 | two WS sessions → REST stats 0/0 unchanged | Wrong/irrelevant: no players, no paused case, does not test WS stats | Replace with live/resumable stats test (WT-27); see F-02/F-09. |
| WT-22 | PATCH timeout 0 on live → 400 | Adequate Slice 2 regression; not a new WS lifecycle case | Keep as regression only; do not count toward WS coverage. |

Recommended additions (not a claim that the current plan has them):

- WT-23: PATCH timeout while resumable does not re-arm; reference expectation is old deadline; current Rust re-arms (F-01).
- WT-24: PATCH resuming true while resumable does not resurrect; reference stays paused/timer; current Rust sets Open (F-01).
- WT-25: stale/duplicate close after B resume is a no-op; B stays live, players survive, no timer; unit/store deterministic plus WS hook (F-03/F-08).
- WT-26: close-vs-resume publication/concurrent claim race; one winner, header matches actual, no duplicate/orphan (F-03/F-04).
- WT-27: stats exclude resumable and include live; pause/resume counts (F-02).
- WT-28: session ID `^[a-z0-9]{16}$`, uniqueness/concurrency, no uppercase (F-11).

## 7. Security and resource limits

Reviewed:

- Password comparison is exact string equality, not constant-time; this is a residual timing side channel. For a local synthetic harness it is low risk; for public deployment it should be addressed or accepted with a documented risk. The reference also uses simple equality; this is not a Slice 3-specific deviation.
- No auth-attempt rate limiting or connection cap in the reviewed source. The reference also has no explicit limit; the Rust proposal does not add one. This is a DoS/brute-force surface, especially if the password is weak or leaked.
- No origin policy/TLS in the reviewed WebSocket config. The reference has no origin policy; the Rust proposal should not invent one unless the deployment requires it. Behind a proxy/TLS is a deployment control.
- Inbound text is ignored but still consumes bandwidth/CPU; binary/fragmented/oversized behavior is unresolved. Without frame/message/idle limits, a client can exhaust resources.
- An unbounded writer channel or per-connection tickers/queues can grow memory with a slow client or paused session. D-026’s `mpsc` is unspecified; this is the main resource-risk gap.
- Replay queue growth while paused is a source behavior; Slice 3 has no track events, but the architecture must not rely on an unbounded queue.
- Session IDs are bearer-ish for resume; the current mixed-case/LCG generator is a compatibility/quality issue (F-11). Lowercase 16 chars is the reference shape; cryptographic randomness is optional but should be a documented decision.

Recommended controls (subject to human/deployment approval):

- Bounded writer channel with overflow close; max connections; max frame/message; idle timeout; auth-failure rate limit; ticker/task cleanup; replay-queue bound.
- Load/resource tests and a documented deviation list. Do not claim these are 4.3.0 compatibility unless captured; label them Rust hardening.

## 8. Data-model and architecture changes required before implementation

1. **Separate live and resumable state.** Use a live map (owner/connection handle) and a resumable map (paused entry/timer), or an explicit `LiveSession`/`ResumableSession` enum with a single atomic transition. This fixes stats (F-02), prevents PATCH resurrection (F-01), and makes ownership explicit.
2. **Owner/generation.** Add `owner_connection: Option<u64>` (or a live handle) and keep generation for expiry. `resume_claim` and `close/detach` must be atomic under one mutex; `patch_session_metadata` must not change state/timer/owner.
3. **Atomic close/resume.** Close publication and resume claim cannot interleave; stale/duplicate close no-ops if owner differs; old tasks shut down on detach. Add deterministic tests (WT-25/26).
4. **Stats live-only.** Both REST `/v4/stats` and WS stats use the live collection; paused/resumable excluded; resume included. Add WT-27.
5. **PATCH metadata only.** `resuming`/`timeout` fields only; no state/timer/generation changes. Document the reference quirk that PATCH while paused does not re-arm/resurrect; add WT-23/24. If a deliberate deviation is chosen, record it in COMPATIBILITY_EXCEPTIONS/DECISION_LOG and test it.
6. **Header after claim.** Set `Session-Resumed` from the atomic claim result; do not use the pre-handshake probe as final. Add WT-17 header assertion (F-04).
7. **User-Id ordering.** Pre-upgrade 401/400 for missing/empty/zero; post-upgrade 1011 for non-numeric with no ready. Add WT-05 and a regression that `abc` is not 400 (F-05).
8. **Ready-first ordering.** Enqueue ready before starting the stats ticker; writer FIFO; stress test (F-06).
9. **Inbound/transport policy.** Text ignored; binary/fragmented/oversized explicit/unresolved; set limits and do not claim parity (F-07/F-10).
10. **Session ID generator.** Lowercase `[a-z0-9]`, 16 chars, unique; dedicated generator or approved dependency; WT-06/28 (F-11).
11. **Shutdown/cleanup.** 1001 close, stop tickers, clear/drain store, test with a player; source-only until captured (F-12).
12. **Test plan revision.** Replace/augment WT-13/16/18/21/22; add WT-23..WT-28; use store seam for seeded tracks; no 60-second waits for text-ignore; mark runtime-required items (F-08/F-09/F-12).

## 9. Conditions before implementation

1. Split the store into live/resumable (or an explicit live handle) and separate `patch_session_metadata` from `resume_claim`/`close`; fix F-01/F-02 before any WS handler is written.
2. Add owner/generation and atomic resume/close; implement stale/duplicate close no-op and close-vs-resume publication safety; add WT-25/26 (F-03/F-08).
3. Set `Session-Resumed` after the atomic claim; add the WT-17 header/no-duplicate-player assertion (F-04).
4. Implement the User-Id pre/post-upgrade split exactly: 400 for missing/empty/zero, 101 then 1011/no ready for non-numeric (F-05).
5. Enforce ready-first/stats-immediate ordering in the writer/ticker design; add stress coverage (F-06).
6. Define text vs binary/fragmented/oversized behavior and resource bounds (bounded channel, connections, frames, idle, auth rate limit, replay queue); document what is reference vs hardening; add load/resource tests (F-07/F-10).
7. Replace the mixed-case generator with 16 lowercase `[a-z0-9]`; add WT-28; decide CSPRNG/dependency or document non-cryptographic (F-11).
8. Revise the test plan: fix WT-13/16/18/20/21/22, add WT-23..WT-28, use the store seam for seeded tracks, and mark runtime-required cases (F-08/F-09/F-12).
9. Re-run this independent review after the design/data-model changes; do not treat the current D-026/state machine/test plan as approved.
10. Human approval is required before implementation. No Rust source, Cargo, tests, architecture docs, oracle, or Kotlin/G1 evidence was modified by this review; no commit/push was made.

## 10. Independent verdict

**APPROVE WITH CONDITIONS.**

The single-writer, owner/generation, atomic-claim direction is the right architecture and should be kept. The current D-026/state-machine/test-plan package is not approved as written because it reuses a store that mutates state/timers on PATCH, counts paused sessions in stats, lacks an owner/atomic close path, misattributes two source claims, and contains tests that cannot detect the bugs they claim to cover. Implement only after conditions 1–10; then re-review the diff and the new tests before any merge or deployment.

Wait for human approval before implementation.