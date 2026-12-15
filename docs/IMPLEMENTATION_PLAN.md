# Implementation Plan

## Operating rules

- Work only in `F:\Lavalink-Rust` for Rust implementation/docs. `F:\Lavalink` and
  G1 evidence remain untouched.
- Small, independently reviewable vertical slices. One owner edits a file at a
  time; no parallel edits to the same file.
- For each slice: inspect source/evidence -> document intended behavior ->
  independent review -> implement -> run tests -> review evidence -> fix
  confirmed issues -> update `PROGRESS.md`/decision log.
- If protocol behavior is ambiguous or evidence conflicts, stop that slice,
  record the ambiguity, and ask for a human decision. Do not guess silently.
- Never report a test as passing unless it ran. Never claim complete compatibility
  until the matrix is verified. No fabricated codec/runtime results.
- No real Discord credentials, production secrets, real user/guild IDs, real audio
  fixtures, plugin installation, voice/UDP/Opus/DSP/DAVE implementation or
  production deployment in the initial scope.
- The 23334 oracle is not stopped/restarted/reconfigured. The Rust default port
  is 23335.
- No git initialization/commit/push unless the human explicitly asks. The
  Slice 2 authorization explicitly requires the mandatory branch/push workflow
  (D-025); other repositories/commits remain under the human's authority.

## Phase A — Foundation (current, first slice complete and verified)

Status: 2026-12-15 — foundation plus the read-only slice are implemented and
verified: `cargo build`/fmt/clippy clean, 28 Phase A integration tests pass,
22/22 captured read-only cases pass in a live differential on isolated 23335,
and Slice 2 adds 29 `session_player` integration tests and 2
  `session_store` unit tests (59/59 workspace). This does not
claim complete Lavalink 4.3.0 compatibility. Slice 2 is implemented and
verified; the next work is Slice 3 (WebSocket lifecycle and events).

Goal: crate map, dependency graph, architecture, config/logging/error conventions,
deterministic test infrastructure, and a first small vertical slice.

Deliverables:

- `docs/ARCHITECTURE.md`, `CRATE_MAP.md`, `DEPENDENCY_GRAPH.md`.
- `docs/IMPLEMENTATION_PLAN.md`, `PROTOCOL_COMPATIBILITY.md`,
  `COMPATIBILITY_EXCEPTIONS.md`, `SECURITY_REVIEW.md`, `CODEC_SPECIFICATION.md`,
  `DECISION_LOG.md`, `EVIDENCE_RECONCILIATION.md`, `TEST_MATRIX.md`, `PROGRESS.md`.
- Buildable workspace with `lavalink-protocol`, `lavalink-config`,
  `lavalink-error`, `lavalink-server`.
- First slice: read-only REST contract with auth/headers/version/info/stats/
  route planner/loadtracks disabled/decode validation/stubs/404/405.
- Tests using `tower::ServiceExt::oneshot`; no live oracle dependency.
- `cargo fmt --check`, `cargo test --workspace`, `cargo clippy` if available.

Acceptance criteria:

- `cargo test --workspace` passes for implemented tests.
- Implemented read-only cases match captured statuses/messages/headers.
- Volatile fields are not asserted as fixed.
- Deferred/valid decode/valid route planner address return documented 501/deferred
  responses, not fake success.
- No password in logs/docs/responses; no evidence modification; 23334 untouched.
- `PROGRESS.md` and decision log updated with exact commands/results.

## Phase B — Core protocol

### Slice 2 — Sessions and players (in-memory, no voice) — implemented and verified

Status: 2026-12-15 — implemented and verified: `session_player` 29/29 plus
2/2 unit, full workspace 59/59, fmt/clippy/build clean, live 23335 smoke for route/error
paths. No complete-compatibility claim. Public REST has no session-create route
(WebSockets are out of scope); tests use the internal create seam. Real voice,
WebSocket replay, codec decode and real-track noReplace remain blocked/
unresolved.

- Add session store and player store; `PATCH /v4/sessions/{id}` returns 200 JSON
  with `resuming`/`timeout`; unknown session 404 `Session not found`.
- Add `GET /v4/sessions/{id}/players`, `GET /{guild}`, `PATCH /{guild}`,
  `DELETE /{guild}`. Player PATCH returns 200 JSON (not 204) despite the Java
  annotation. DELETE returns 204. Unknown player/session returns 404 with the
  correct message.
- Implement validation: track/encodedTrack/identifier exclusivity, disabled
  filters, voice required fields, endTime > 0, noReplace no-track semantics.
- Model the source-verified media-connection side effect on GET/PATCH with an
  explicit placeholder/deferred voice model, or record a human-approved
  exception. Do not silently make GET/PATCH purely read-only.
- Do not implement real voice/UDP/Opus/DSP/DAVE or source loading in this slice.
- Tests: 200/204/404/validation, body shapes, side-effect model behavior, no
  fake track/audio.

Acceptance: captured player/session statuses/messages; 200 PATCH; 204 DELETE;
404 messages; explicit side-effect decision (implemented placeholder model);
tests pass (29/29 Slice 2 + 2/2 unit, 59/59 workspace); docs updated. No complete-
compatibility claim; real voice/WebSocket/codec/real-track noReplace remain
blocked/unresolved.

### Slice 3 — WebSocket lifecycle and events

- Implement `/v4/websocket` handshake auth/User-Id rules: missing/empty/zero ->
  400; non-numeric -> 101 then 1011; successful -> 101 with
  `Session-Resumed`, `Lavalink-Api-Version: 4`.
- Implement new-session `ready`, periodic `stats`, player updates, inbound text
  ignored, close/timeout/shutdown.
- Implement resume only after PATCH `{"resuming":true}`; store paused context,
  replay queue, send `ready.resumed:true`, same session ID, player updates;
  default 60s timeout; unknown resume -> new session/ready.resumed:false.
- Tests: auth 401, missing/zero User-Id 400, nonnumeric 101/1011, ready/stats,
  resume success/timeout/unknown, close 1001, inbound text ignored, event
  presence not fixed order.
- Acceptance: run-8 WS-07/08/09-style behaviors and dedicated resume flow;
  no fixed order assertions; docs updated.

### Slice 4 — Codec interface and safe corpus (only with approval)

- Define `lavalink-audio` codec trait, errors and isolation.
- Obtain a safe synthetic/real corpus through an approved process; verify
  provenance. Do not fabricate.
- Implement decode/encode behind the trait; cross-runtime tests; preserve 500
  invalid-base64 captured message and 400 array/missing cases.
- Update codec spec/compatibility/test matrix. No parity claim until tests pass.

## Phase C — Audio contract and integrations (later, explicitly scoped)

- Voice/media connection model, UDP, Opus, DSP, DAVE, source managers, plugins.
- Each area needs a separate architecture/security review, fixture provenance and
  compatibility exceptions. No arbitrary Java plugin compatibility; future WASM
  is a separate decision.
- Do not start these in the initial implementation scope.

## Phase D — Compatibility and hardening

- Differential tests against captured G1 evidence and, if approved, live oracle
  read-only checks (never modifying evidence or reconfiguring 23334).
- Concurrency: session/player stores, WebSocket write serialization, shutdown,
  timeouts, resume races.
- Security: constant-time compare/rate limiting/TLS decision, secret scanning,
  dependency audit, input limits.
- Record every intentional difference in `COMPATIBILITY_EXCEPTIONS.md`.
- Final release readiness requires human review and a verified compatibility
  matrix; no blanket "complete" claim.

## Test matrix and evidence

`docs/TEST_MATRIX.md` maps every implemented endpoint/event to reference evidence,
test name, expected status/message, and status (PASS/UNVERIFIED/BLOCKED/DEFERRED).
Volatile fields are excluded from exact assertions. The matrix is updated after
each slice.

## Stop conditions / human decisions

Stop and record if:

- Evidence conflicts or a protocol behavior is ambiguous.
- A required fixture/corpus is unavailable or unsafe.
- A security issue (secret exposure, auth bypass, dependency vulnerability) appears.
- A slice would require a real voice/source/plugin integration or an unapproved FIX.
- The 23334 oracle needs stopping/restarting/reconfiguring, or evidence needs
  modification.

Human decisions: non-loopback/TLS/rate limiting, constant-time auth, public
deployment, voice/source/plugin scope, codec corpus approval, any FIX, release
readiness.
