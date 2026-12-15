# Decision Log

Format: ID, date, decision, rationale, status/consequences.

## D-001 — Use the official 4.3.0 JAR as the behavioral oracle

Date: 2026-12-15

Decision: use the official Lavalink 4.3.0 standard JAR at commit
`cb2b3b4ad3a302f2c0f511d5ec04788657e2d133` as the runtime oracle, with
Temurin 17.0.21.1+2, rather than building the Kotlin source.

Rationale: deterministic external reference matching the pinned release; artifact
hashes and embedded git metadata verified.

Status: accepted for G1/evidence. The oracle at 23334 is left running and
untouched. The 23333 oracle used in the earlier report was stopped.

## D-002 — Keep the Kotlin reference and G1 evidence immutable

Date: 2026-12-15

Decision: all Rust work goes in `F:\Lavalink-Rust`; `F:\Lavalink` and
`F:\Lavalink-Oracle-4.3.0` evidence are never modified, reset, cleaned or
overwritten. Existing reports/manifests/captures remain.

Rationale: preserve the reference and evidence chain; avoid destroying audit
trail.

Status: accepted. The three zero-byte untracked files in `F:\Lavalink`
(`Downloading`, `Resolved`, `Updating`) remain.

## D-003 — Do not stop/restart/reconfigure the 23334 oracle

Date: 2026-12-15

Decision: leave the existing 23334 oracle (PID 1160 per netstat/tasklist) running
and untouched. The Rust harness defaults to `127.0.0.1:23335`.

Rationale: another agent/workflow may depend on it; the authorization explicitly
prohibits stopping/restarting/reconfiguring it. Avoid port conflicts.

Status: accepted. `manifests/oracle.pid` (4120) is stale/not running; the live
23334 PID is 1160. PIDs are not used for identity.

## D-004 — First slice is read-only only

Date: 2026-12-15

Decision: implement foundation plus read-only REST contract first. Defer session
creation, player lifecycle, WebSocket, codec, voice/UDP/Opus/DSP/DAVE and source
integrations.

Rationale: player GET/PATCH has a source-verified media-connection side effect;
WebSocket resume/close and codec parity lack safe fixtures. A read-only slice
avoids fake player/voice behavior and can be tested against captured evidence.
The user's scope excludes real voice/audio/UDP/DAVE/Opus/DSP in the initial
implementation.

Status: accepted for the first read-only slice. Slice 2 implements in-memory
sessions/players with the explicit media placeholder below; WebSocket,
codec/real voice and full-track noReplace remain deferred. See D-020–D-024.

## D-005 — Axum/Tokio/Serde stack, no Java/native link

Date: 2026-12-15

Decision: use Axum 0.8.4, Tokio 1.48.0, Serde 1.0.228, serde_json 1.0.145,
base64 0.22.1, tracing 0.1.41, tracing-subscriber 0.3.20 and sysinfo 0.36.0.
Do not link Lavaplayer, Koe, lavadsp, UDPQueue, libdave or a Java runtime in the
first slice.

Rationale: stable async HTTP/WebSocket stack, permissive licenses, explicit
boundaries; the oracle's Java/native audio components are out of scope. No
dependency is adopted just because another Rust Lavalink project uses it.

Status: accepted, subject to build/audit. `Cargo.lock` pins transitive versions.

## D-006 — `/v4/info` uses explicit compatibility constants

Date: 2026-12-15

Decision: return the captured 4.3.0 profile constants: semver 4.3.0, buildTime
1797034288266, git branch HEAD/commit cb2b3b4/commitTime 1797032839000, jvm
17.0.21.1, lavaplayer 2.2.7, empty sourceManagers/plugins, and the ten filters
in captured order.

Rationale: externally observable `/v4/info` must match the oracle profile. The
Rust runtime has no JVM and is not the Kotlin build; these are profile constants,
not claims about the Rust process.

Status: implemented. Documented in `PROTOCOL_COMPATIBILITY.md` and
`ARCHITECTURE.md`. If the profile changes, update constants and evidence; do not
silently drift.

## D-007 — `/v4/stats` uses sysinfo and reports zero players/frameStats null

Date: 2026-12-15

Decision: `/v4/stats` returns `frameStats: null`, players/playingPlayers 0,
uptime from process start, memory/CPU via sysinfo with zero loads. Exact volatile
values are not asserted.

Rationale: the reference has no socket context/players in the first slice, so
frame stats are null. sysinfo provides a plausible cross-platform memory/CPU
shape without a native audio/voice dependency.

Status: implemented. Tests assert shape/types, not exact memory/CPU/uptime.

## D-008 — Invalid base64 returns the captured 500 message for the captured fixture

Date: 2026-12-15

Decision: `/v4/decodetrack?encodedTrack=notbase64` returns 500 with the captured
message `Request processing failed: java.lang.IllegalArgumentException: Last unit
does not have enough valid bits`. Other invalid base64 strings are not asserted.

Rationale: preserve the observed invalid-base64 behavior; the normative intent
of the 500 is unresolved. Avoid overfitting every possible Java decoder message.

Status: implemented for the captured fixture. Other invalid inputs remain
UNRESOLVED/not asserted.

## D-009 — Valid decode returns 501 deferred, not a fake codec

Date: 2026-12-15

Decision: valid base64/non-empty valid encoded arrays return 501 with a clear
deferred message. No codec implementation or fabricated fixtures.

Rationale: CODEC-05 is BLOCKED; no safe corpus. A 501 is an explicit gap, not a
compatibility claim. A later slice needs a real corpus and cross-runtime tests.

Status: implemented as a documented gap. Not a FIX; no oracle behavior was
changed. Revisit only with a real corpus and approval.

## D-010 — Raw Authorization header, no Bearer prefix; 401/403 empty bodies

Date: 2026-12-15

Decision: compare the raw `Authorization` header exactly to the configured
password; missing -> 401 empty, present-but-different/empty -> 403 empty.
`Bearer <password>` is 403, as captured.

Rationale: reference behavior; avoids introducing a standard scheme the oracle
does not accept. Add constant-time comparison/rate limiting only for public
deployment after review.

Status: implemented. Documented in `PROTOCOL_COMPATIBILITY.md` and
`SECURITY_REVIEW.md`.

## D-011 — 404/405 messages and Allow table

Date: 2026-12-15

Decision: unknown routes return `No endpoint {METHOD} {path}.`; wrong methods
return `Method '{METHOD}' is not supported.` with an `Allow` header based on a
path/method table. `/metrics` returns 404 `No endpoint GET /metrics.` when
disabled.

Rationale: match captured 404/405 envelopes and the observed `Allow: GET` on
`PUT /v4/info`.

Status: implemented. Exact Allow values for every path are covered by the test
matrix; valid route planner address is deferred.

## D-012 — Evidence reconciliation: two matrices, no complete-compatibility claim

Date: 2026-12-15

Decision: preserve the 23333 35-scenario matrix and the 23334 54-scenario matrix.
Map coverage explicitly. Treat W08/W09 in the 54 matrix as new-session/mislabeled,
not resume evidence; use the dedicated `resume_flow.json` and run-8 WS-07/08 for
resume/timeout. Treat stale PIDs as stale, not identity. Do not claim complete
compatibility from either matrix.

Rationale: the matrices differ; the 54 is not a superset. W04 resolves the
nonnumeric User-Id 1011 close code. The 23333 matrix has stronger resume/
noReplace/close coverage. The 23334 matrix has more edge cases.

Status: accepted. See `EVIDENCE_RECONCILIATION.md` and `TEST_MATRIX.md`.

## D-013 — Classification policy: PRESERVE/FIX/UNRESOLVED; no unapproved FIX

Date: 2026-12-15

Decision: observed quirks are PRESERVE unless a human explicitly approves a FIX.
Deferred implementation gaps are UNRESOLVED/BLOCKED, not FIX. The first slice
uses 501 for unimplemented valid decode/valid route planner address as a
documented gap, not as a compatibility claim.

Rationale: prevent silent correction of observed behavior and prevent fake
compatibility.

Status: accepted. Any future FIX requires a human decision entry and update to
`COMPATIBILITY_EXCEPTIONS.md`.

## D-014 — Test approach: router-level tests, captured fixtures, volatile fields ignored

Date: 2026-12-15

Decision: integration tests use `tower::ServiceExt::oneshot` against the router,
with captured G1 bodies for stable fields and semantic JSON assertions for volatile
fields (`timestamp`, `uptime`, memory/CPU, session IDs, dates). No live oracle
dependency and no evidence mutation.

Rationale: deterministic, fast, reproducible; avoids depending on the 23334
oracle's credentials/state. The tests document what is and is not asserted.

Status: accepted. Test matrix records exact pass/unverified/deferred status.

## D-015 — No git initialization/commit/push without human instruction

Date: 2026-12-15

Decision: create the Rust workspace/files but do not initialize git, commit, push
or rewrite history unless the human explicitly asks. The human integrator retains
release/version control authority.

Rationale: the project rules say the human retains final authority; the task does
not request commits.

Status: accepted for the pre-Slice-2 baseline. The Slice 2 authorization
explicitly requires the mandatory GitHub branch/push workflow, so D-025
supersedes this for Slice 2 and later; preserve the pre-Slice-2 constraint for
unrelated repositories/commits unless explicitly reauthorized.

## D-016 — Future crate boundaries: audio, session, voice, source

Date: 2026-12-15

Decision: keep `lavalink-audio`, `lavalink-session`, `lavalink-voice` and
`lavalk-source` as separate planned crates. Audio must not leak into REST/session;
voice/source must not leak into core protocol. No parallel edits to the same
files; one owner per slice.

Rationale: preserve boundaries, avoid accidental codec/voice coupling, and make
review tractable.

Status: planned. Actual creation after the relevant slice is approved.

## D-017 — Evidence/provenance hygiene

Date: 2026-12-15

Decision: record hashes, ports, profiles, timestamps and stale PIDs separately;
do not use PIDs as identity. Do not overwrite reports/manifests/captures. If a
new run is needed, create a new manifest/capture directory.

Rationale: the existing evidence has inconsistent PIDs and two matrices; preserving
both and adding new provenance is safer than editing history.

Status: accepted. New work must not modify existing G1 evidence.

## D-018 — Human approval boundaries

Date: 2026-12-15

Decision: no real Discord credentials, production secrets, real user/guild IDs,
real audio fixtures, plugin installation, voice/UDP/Opus/DSP/DAVE implementation
or production deployment in the initial scope. No unapproved FIX, no silent
quirk correction, no complete-compatibility claim.

Rationale: explicit authorization boundaries; human retains final authority.

Status: accepted. Any exception requires a documented human decision.

## D-019 — First slice verification and live differential

Date: 2026-12-15

Decision: implement the read-only slice, then verify with `cargo build`,
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace` (28 passed/0 failed), and a live differential replay
of 22 captured 23334 read-only cases on the isolated 23335 port. Stop the
23335 test server afterward; leave 23334 untouched.

Rationale: the read-only slice can be proven against captured status/body/
headers without fake sessions/players/WS/codec behavior. Live replay catches
router/header/content-type differences that unit-level `oneshot` tests can miss.

Status: accepted for the first slice. The slice is build/format/clippy/test
clean and passes 22/22 live cases; it is not a complete-compatibility claim.
`app(state)` returns a ready `Router<()>`; `/version` uses
`text/plain;charset=ISO-8859-1`; `/v4/decodetracks` handles `[]` and
`{"tracks":[]}`; `Cpu` uses camelCase keys. `rest_compat.rs` fixture filters
were set to defaults so its retained assertions match state-driven `/v4/info`.
No G1 evidence was modified. Next slice: sessions/players with an explicit
media-connection side-effect decision, then WebSocket.

## D-020 — Slice 2 in-memory sessions/players with an explicit media placeholder

Date: 2026-12-15

Decision: implement `SessionStore` with Open/Resumable states, generation-based
expiry, timeout rearm, non-resumable pause, shutdown and stats; implement player
create/get/list/PATCH/DELETE with volume/pause/position/filters/endTime,
track/noReplace validation, session association/cleanup and media placeholders.
No public session-create route because WebSocket is out of scope; tests use an
internal `create`/`create_with_id` seam. A valid voice PATCH returns 500
`VoiceNotImplemented`; a failed voice call removes the guild placeholder and
leaves prior state. Player GET/PATCH create a placeholder, not a real voice
connection.

Rationale: the source-verified media side effect must be modeled explicitly;
in-memory storage matches the documented in-memory scope and avoids pretending
to be a WebSocket/codec/voice implementation.

Status: implemented. `tests/session_player.rs` 29/29 plus 2/2 unit;
full workspace 59/59.
See `MEDIA_CONNECTION_DESIGN.md` and `COMPATIBILITY_EXCEPTIONS.md` §9/§20.
Unresolved: real voice/gateway, WebSocket handshake/resume replay, real-track
noReplace, codec decode.

## D-021 — Default volume 100 is an explicit inference

Date: 2026-12-15

Decision: a created player with no volume defaults to 100. This is the
Lavaplayer `AudioPlayer` default per source/dependency inference, not an
oracle-observed value (P01–P15 do not capture it). It is labeled INFERRED in
`SESSION_PLAYER_CONTRACT.md` and `PROGRESS.md`.

Rationale: the REST create path needs a defined default; using 0 would invent
a different behavioral gap. If later evidence contradicts 100, record a
compatibility exception and adjust; do not silently change it.

Status: implemented as INFERRED. No oracle claim.

## D-022 — Media placeholder vs real voice

Date: 2026-12-15

Decision: model the media side effect as a per-session/per-guild
`HashSet<u64>` placeholder. It is created on player serialization, removed on
failed voice/DELETE/expiry/shutdown, and is not serialized. `MediaConnection::connect`
returns `VoiceNotImplemented`; voice PATCH is 500 with no voice state. A
failed voice PATCH removes the guild placeholder and leaves prior non-voice
state intact; if the player did not exist, the player is created before the
voice attempt and remains with defaults (reference-accurate). There is no
UDP/Opus/DSP/DAVE/Java/Koe implementation.

Rationale: preserve the observable empty-voice/stable-body/500 shape while
avoiding a fake successful voice connection. External gateway state remains
UNRESOLVED.

Status: implemented as a placeholder. See `MEDIA_CONNECTION_DESIGN.md`.
No claim of real voice/media connectivity.

## D-023 — No public session creation; test seam documented

Date: 2026-12-15

Decision: REST has no session-create endpoint. Sessions are seeded through
`AppState.sessions.create*`/`create_with_id` in integration tests and reserved
for the future WebSocket handler. A production deployment must create sessions
through WebSocket; this slice has no production REST path for that.

Rationale: the reference creates sessions on WebSocket handshake; adding a
REST create route would invent an endpoint. The test seam is not a protocol
endpoint and must not be exposed.

Status: accepted and documented. Slice 3 (WebSocket) must add the real
handshake and exercise resume/close; it should not expose this test seam.

## D-024 — Slice 2 verification and live smoke

Date: 2026-12-15

Decision: verify Slice 2 with `cargo fmt --check`, `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo build --workspace`, `cargo test
--workspace` (58 passed/0 failed), and a live 23335 smoke for route/error
paths. Stateful P01–P15, P17–P20 and the REST-16 provisional case are covered
by 28 integration tests plus 2 unit tests; no oracle
was touched and 23334 remains untouched.

Rationale: the integration tests use the real router and captured shapes; the
live smoke catches bind/auth/header/route behavior that `oneshot` tests can
miss. The live smoke does not create sessions/players over REST (no such route).

Status: accepted for Slice 2. Gates pass; no complete-compatibility claim.
See `COMPATIBILITY_EXCEPTIONS.md` §20 and `TEST_MATRIX.md`.

## D-025 — Slice 2 GitHub branch and push workflow

Date: 2026-12-15

Decision: follow the Slice 2 mandatory workflow: inspect the existing local
repo/remotes/branches before configuring; if remote `master` is absent create
a genuine empty initial commit and push it; create `feature/lavalink-rust-migration`
from `origin/master`; commit Slice 2 work only on that branch; fetch before
each push; never force-push, rewrite history, delete branches, commit secrets
or `target/`, or modify `dev`. If `master` already exists, inspect it and stop
for human review rather than overwriting it. Verify local/remote branch and SHA
before reporting.

Rationale: the Slice 2 authorization explicitly requires all Rust migration
source changes to be maintained and pushed to
`NICK-FURY-6023/NEXORA`; the integrator retains authority and the baseline
must remain clean.

Status: authorized by the Slice 2 instructions; execution is part of the
Slice 2 delivery. No migration work is committed to `master`; no PR is created
unless explicitly requested.
