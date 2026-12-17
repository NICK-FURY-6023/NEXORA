# Hermes Independent Review

## Scope and method

This is an independent architecture/security review of the proposed Phase A
foundation and the first read-only slice. It uses the pinned 4.3.0 source,
G1 reports/manifests/captures, the Rust toolchain and the compiled/tested slice
where available. It is read-only with respect to `F:\Lavalink` and G1 evidence.
No implementation was silently modified by this review; findings are recorded
and corrections are made through the normal slice workflow.

Classification key:

- `SOURCE VERIFIED` — read from the pinned Kotlin source.
- `TECHNICAL INFERENCE` — reasoned from source/evidence, not runtime-proven.
- `RUNTIME VERIFICATION REQUIRED` — needs execution/fixtures.
- `RECOMMENDATION` — proposed change/control.
- `HUMAN DECISION REQUIRED` — only the human can approve.

## A. Overall assessment

The proposed foundation is sound for a first read-only slice: internal crate
boundaries, explicit compatibility classifications, a read-only scope that avoids
fake player/voice behavior, and a plan to defer codec/voice/resume until evidence
exists. The first slice can be approved with changes: implement only the captured
read-only cases, make deferred valid-decode/route-planner-address behavior
explicit (501/deferred), and do not claim complete compatibility.

The project is not approved for a "complete Lavalink 4.3.0" claim. The evidence
matrices are different and incomplete, codec parity is blocked, and the player/
WebSocket side effects/fixtures are not fully captured.

## B. Critical weaknesses / risks

1. **Player GET/PATCH media-connection side effect is not body-visible.**
   `SOURCE VERIFIED`: `util.kt:91-114` calls `getMediaConnection`;
     `SocketContext.kt:118-126` creates a Koe connection. P04/P11 bodies are stable
   but do not expose the created connection. A read-only player implementation
   would silently differ externally. RECOMMENDATION: defer player slice until the
   side-effect model/placeholder is explicit; record a human-approved exception
   if real voice is deferred.
2. **Valid codec decoding is blocked.** `SOURCE VERIFIED`/G1: CODEC-05 BLOCKED;
   no safe corpus. Returning 501 is appropriate, but it is a gap, not parity.
   HUMAN DECISION: approve a safe corpus process before codec work.
3. **The 54-run matrix is not a superset.** `RUNTIME VERIFICATION`/evidence:
   W08/W09 show new-session ready, not resume; W06 invalid frame lacks a close;
   the 54 omits some 23333 coverage. RECOMMENDATION: use the dedicated resume
   flow and run-8 WS-07/08; preserve both matrices; do not merge/deduplicate
   silently.
4. **PID/provenance is inconsistent.** G1 report PID 1692/23333 stopped;
   `oracle.pid` 4120 not running; `oracle_claude.pid` 1160/live 23334.
   RECOMMENDATION: use hash/port/profile/manifest provenance; treat PIDs as stale.
5. **Auth is not constant-time and there is no rate limiting/TLS.** `TECHNICAL
   INFERENCE`: simple equality and loopback-only default. For a local synthetic
   harness this is acceptable; for public deployment it is insufficient.
   HUMAN DECISION: deployment controls.
6. **501 gaps could be mistaken for compatibility.** The first slice returns 501
   for valid decode/valid route planner address. RECOMMENDATION: label every 501
   as deferred in docs/tests and exclude it from "passing compatibility" claims.
7. **Exact `/v4/info` constants are profile data, not Rust runtime facts.**
   `SOURCE VERIFIED`/decision: buildTime/git/jvm/lavaplayer are captured oracle
   constants. RECOMMENDATION: keep them in a named compatibility profile and
   document that they are not dynamic Rust facts.

## C. Missing scenarios / coverage gaps

- Real-track noReplace (no-track PASS; real track blocked).
- Valid decodetrack/decodetracks positive fixtures and cross-runtime parity.
- Valid route planner free/address input (malformed 400 captured).
- WebSocket invalid-frame close/timeout (W06 lacks close; 23333 has close 1001
  and resume timeout).
- Exact event ordering (timing-sensitive; assert presence, not order).
- External voice/gateway side effect of GET/PATCH (not captured in P04/P11).
- `/error` auth exemption and metrics-enabled behavior (not first slice).
- HEAD behavior for all paths (only HEAD `/v4/info` captured).
- Concurrency/races: simultaneous PATCH/GET, resume race, shutdown with active
  players, WebSocket write interleaving.

## D. Rust architecture risks

- Keeping `/v4/info` constants in the server/profile is correct; moving them into
  the protocol crate would create false runtime claims.
- Error envelope construction must stay centralized; duplicated status/message
  logic risks drift. The current plan centralizes `ApiError` in `lavalink-error`
  and HTTP mapping in the server.
- Axum fallback/405 handling must produce the captured `Allow` header and exact
  messages; default axum 404/405 bodies would differ. RECOMMENDATION: explicit
  fallback/method-not-allowed handlers and tests.
- `sysinfo` for stats is acceptable for shape, but exact CPU/memory values are
  volatile; tests must not assert them.
- Future session/player state needs explicit ownership and locking; avoid a
  global mutable singleton. WebSocket writes must be serialized per connection.
- Codec isolation is critical: do not let base64/format details leak into REST
  error handling or protocol DTOs beyond opaque strings.

## E. Security findings

- Raw exact Authorization header, missing 401/wrong 403, empty bodies: matches
  captures. `Bearer` is 403. Good.
- Password from env, no default, no logging: correct design. Ensure no config
  dump/tracing field captures it.
- Loopback default and 23335 port: correct; 23334 untouched.
- Residual: non-constant-time compare, no rate limiting, no TLS/CORS/WebSocket
  origin policy, no full input/rate limits. These are local-harness acceptable
  but need human/deployment decisions.
- G1 signature verification UNVERIFIED (no public key); hashes/metadata verified.
  Residual provenance risk; retrieve key/record accepted risk.
- No Java/native/plugin/runtime in first slice; reduces supply-chain/native risk
  but defers audio/voice security review.

## F. Verdict

`APPROVED WITH CHANGES` for Phase A foundation and the first read-only slice.

Required changes before/with implementation:

1. Implement only captured read-only cases; return explicit 501/deferred for
   valid decode/valid route planner address.
2. Test statuses/messages/headers, not volatile bodies; include auth 401/403,
   HEAD, 404/405/Allow, empty stubs, metrics 404.
3. Document evidence reconciliation: two matrices, W08/W09 not resume, stale
   PIDs, 54 not superset, CODEC-05 blocked.
4. Keep 23334 untouched; default 23335; no evidence modification.
5. Label all deferred/gap behavior; no complete-compatibility claim.
6. Add security controls/decisions for non-loopback/TLS/rate limiting/constant-
   time auth before any public deployment.

Next proposed slice: sessions/players in-memory with explicit media-connection
side-effect decision, then WebSocket lifecycle, then a safe codec corpus process.

## G. First-slice implementation review (post-implementation, 2026-12-15)

Evidence reviewed after implementation: `cargo build`, `cargo fmt --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
(10 `api_parity` + 18 `rest_compat` = 28 passed/0 failed), and a live
differential replay of 22 captured 23334 read-only cases on 23335 (22/22
passed, volatile fields excluded). The 23334 oracle was untouched; the 23335
test server was stopped afterward.

Findings:

1. `/v4/info` is now state-driven for filters, while version/build/git/JVM/
   Lavaplayer/sourceManagers/plugins remain captured profile constants. The
   default filter order still matches R04. The `rest_compat` fixture now uses
   the default filters instead of an empty vec; all 18 of its assertions were
   retained. This is a fixture/API adaptation, not a behavior change.
2. `/version` content type is `text/plain;charset=ISO-8859-1`, matching R03;
   missing auth 401 empty and wrong/empty/`Bearer` 403 empty match R01/R02/R28/
   R29. The API version header is present on 401/403 as well.
3. `/v4/decodetracks` accepts both `[]` and `{"tracks":[]}`, returns 400
   `No tracks to decode provided`, and returns 400 `Bad Request` for malformed
   JSON, no body and wrong types (R09/R10/R11/R27). Valid non-empty input is
   501 deferred, not a codec claim.
4. `/v4/decodetrack` missing parameter returns 400 `No track to decode
   provided`; the captured invalid base64 returns 500 with the exact Java
   message (R08/R26). Other invalid base64 strings are not asserted.
5. Route planner: status 204 empty, `free/all` 500 exact disabled-planner
   message, malformed address 400 `Bad Request` (R17–R19). Valid address input
   is deferred 500 and is not asserted as proven.
6. `HEAD /v4/info` is 200 empty with `content-type: application/json` (R30).
   Axum/hyper adds `content-length: 0` where the Undertow capture showed a
   chunked/no-content-length response; body/header semantics match. This
   non-blocking header difference is recorded, not silently claimed identical.
7. `/v4/stats` emits camelCase `systemLoad`/`lavalinkLoad`, `frameStats:null`,
   zero players, and sysinfo memory/CPU shape. Volatile values are not asserted;
   the test initially failed on snake_case keys and the DTO was corrected to
   camelCase, then all 28 tests passed.
8. `/metrics` 404, unknown route 404, wrong method 405 with `Allow: GET`, and
   `/` + `/v3/websocket` 200 empty match R20–R24/R30.
9. Security: only synthetic credentials were used; no oracle/real secret was
   read into logs or tests; 23334 untouched; 23335 stopped. Remaining residual
   risks are the already-documented non-constant-time compare, no rate limiting,
   no TLS/CORS/WebSocket origin policy, and no full input limits. These are
   deployment decisions, not first-slice blockers.
10. Remaining gaps are unchanged: valid encoded-track decode/parity BLOCKED,
    valid route planner address UNRESOLVED, sessions/players/WebSocket
    DEFERRED, P04 media side effect UNRESOLVED, W04 101/1011 not implemented,
    CODEC-05 BLOCKED. No complete-compatibility claim is made.

Verdict for the first slice: **APPROVED WITH THE APPLIED FIXES**. The slice is
build-clean, format-clean, clippy-clean under `-D warnings`, has 28 passing
integration tests, and passes 22/22 live captured cases. It is not approved as
a complete Lavalink 4.3.0 implementation.

Next proposed slice: session/player REST contract with an explicit
media-connection side-effect decision, then WebSocket lifecycle, then a safe
codec corpus process.

## Slice 3 architecture review (Phase 4) — status: NOT COMPLETED (blocked)

Date: 2026-12-15, retried 2026-12-16

The Slice 3 authorization requires an independent Hermes review of the
proposed WebSocket architecture before human approval. The review was not
obtained in this preparation session:

- The `hermes -z ... --in F:\Lavalink-Rust` launch was attempted three times
  (PowerShell twice, Bash once) with a read-only prompt.
- The harness auto-mode safety classifier was unavailable
  ("claude-sonnet-5[1m] is temporarily unavailable (timed out)"), and the Bash
  attempt was denied with "Stage 2 classifier error". No Hermes process
  started; no partial output file was produced.
- Consequently **no findings exist and none are recorded here**. This section
  is not an approval, not a stand-in review, and must not be cited as Hermes
  agreement with `WEBSOCKET_CONTRACT.md` or `WEBSOCKET_STATE_MACHINE.md`.

Required before implementation: run the one-shot review covering handshake
auth (401 vs 403, non-numeric `User-Id` 1011), the resume state machine and
connection ownership, serialized writes, the enumerated races, cleanup and
shutdown, security/malformed input, and test-plan gaps. Record its verdict and
each AGREE/DISAGREE finding here, and resolve disagreements explicitly before
writing code.

### Retry log 2026-12-16

- Hermes CLI present (`E:\C_Drive_Migrated\hermes\bin\hermes`, v0.23.3). Two
  one-shot launches of the read-only review prompt were made.
- Default provider (`custom:opencode-console`, `deepseek-v4.1-flash-free`)
  returned, after three retries: `HTTP 429: Free usage limit reached ... Limit
  resets at 19:32 (in 1h 08m)`; a later attempt reported
  `Limit resets at 20:03 (in 1h 10m)`. The explicit `--provider nous` override
  returned the same 429 text.
- NVIDIA NIM (`--provider nvidia`) is authenticated; the first model ID tested
  was end-of-life (`HTTP 410 ... model 'meta/llama-3.3-70b-instruct' has
  reached its end of life on 2026-08-26`). The full review launch on a current
  NVIDIA model (`moonshotai/kimi-k3.1-pro`) was denied twice by the Claude Code
  auto-mode safety classifier: `Stage 2 classifier error - blocking based on
  stage 1 assessment (usually transient — retrying often succeeds)`. No Hermes
  process started for that launch and no partial output exists.
- No findings exist. Nothing here is a review, an approval, or Hermes
  agreement with any Slice 3 document. `docs/reviews/` remains empty.
