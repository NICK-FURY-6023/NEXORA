# Security Review

## Scope and threat model

This review covers the first read-only Rust slice and the G1 evidence handling.
The deployment model is a local, loopback compatibility server using a synthetic
password. The oracle at `127.0.0.1:23334` is another process; this project does
not touch it. Real Discord credentials, production secrets, real user/guild IDs
and real audio fixtures are out of scope and prohibited.

Trust boundaries:

- Untrusted HTTP clients on the loopback/accessible network.
- Environment variables and process environment.
- Rust crates and build inputs.
- G1 evidence files (read-only; never modified by this project).
- Future voice/source/plugin inputs (not implemented; separate review).

## Secret handling

- The bearer password is read from `LAVALINK_PASSWORD` (or an equivalent explicit
  environment variable) and is required. There is no default password and no
  compiled-in secret.
- The password is never logged, included in error messages, returned in `/v4/info`
  or written to test fixtures. Tests use an obvious synthetic value
  (`local-test-only`), not a real credential.
- The G1 plaintext password exists only in the oracle config files under
  `F:\Lavalink-Oracle-4.3.0`; it is not copied into `F:\Lavalink-Rust`, captures
  or reports. The Rust project does not read those config files.
- Configuration files, if added later, must be gitignored or use environment
  injection. Do not commit `.env`, keystores or tokens.
- Future production deployment should use a secret manager, short-lived rotated
  credentials where possible, and explicit secret-scanning in CI. The current
  project is a local compatibility harness, not a production secret-management
  solution.

## Authentication and authorization

- The reference compares the raw `Authorization` header for exact equality with
  the configured password. There is no `Bearer ` prefix. A `Bearer` value is
  rejected with 403, as observed.
- Missing header -> 401 empty body; present but different/empty -> 403 empty body.
- The implementation preserves those statuses and empty bodies.
- The comparison is not claimed to be constant-time. For a local synthetic
  harness this is acceptable; for a public deployment, use a constant-time
  comparison, rate limiting, TLS and a real identity/auth strategy. This is a
  human decision for deployment.
- `/error` is exempt in the reference auth interceptor; the first slice has no
  `/error` route and does not expose it. Metrics are disabled, so `/metrics` is
  not exempt and returns 404 when reached with auth.
- There is no session/authorization model for REST resources in the first slice.
  Future session/player operations must decide whether any user/guild ownership
  checks are required; the reference API is token-scoped, not per-user authorized.

## Transport and exposure

- Default bind is `127.0.0.1:23335`; the oracle is `23334` and is not touched.
- HTTP is plain text. Do not expose this slice without TLS, a reverse proxy and
  a firewall. The reference itself can be configured with TLS; this project's
  first slice does not implement TLS.
- No CORS policy is implemented. Browser clients that need cross-origin access
  require an explicit, reviewed policy; do not add wildcard CORS by default.
- WebSocket origin validation is not implemented because WebSocket is deferred.
  When added, validate origins and the handshake/auth/User-Id rules from the
  reference.
- Rate limiting, request size limits and slow-client protection are not fully
  implemented. Axum's JSON extractor has a default body limit; this should be
  documented and tuned for deployment. The first slice is a local harness.

## Input validation and abuse surfaces

- Query parameters and JSON bodies are parsed by typed extractors; malformed
  input maps to the captured 400 envelopes where observed.
- Base64 is decoded only to validate/parse the opaque encoded track. The first
  slice does not decode audio or execute source payloads.
- `/v4/loadtracks` is disabled-source-only in the first slice; no URL fetch, SSRF
  or source-manager access occurs. When sources are enabled, SSRF, DNS rebinding,
  file-path and size limits must be reviewed.
- Decode/load inputs must have maximum sizes and content limits before public
  exposure. Encoded tracks can be large; unbounded body/base64 input is a risk.
- No arbitrary code execution, plugin loading or WebAssembly runtime is present.
  Future plugin interfaces need a separate security and sandboxing review.

## Logging and redaction

- Structured logging uses `tracing`; logs include lifecycle/events, not request
  headers or bodies by default.
- The password is never logged. Authorization headers must not be added to log
  records. If request logging is added later, redact `Authorization`, cookies
  and any token fields.
- G1 captures/report evidence is redacted for the password; this project does
  not create new evidence containing secrets.
- Panic/unwind messages should not include environment values. Avoid printing
  config dumps.

## Artifact and dependency provenance

- The Kotlin reference and G1 artifacts were acquired with recorded SHA-256
  manifests; this project does not modify them.
- Rust dependencies are pinned with exact versions and a `Cargo.lock`. The
  project should run `cargo audit`/`cargo deny`/license checks before releases.
- Prefer permissive, maintained crates. Do not adopt a dependency solely because
  another Rust Lavalink project uses it. Each dependency needs a maintenance,
  license and attack-surface note.
- No Java runtime, Lavaplayer, Koe, lavadsp, UDPQueue, libdave or native library
  is linked in the first slice. This reduces native/Java supply-chain risk but
  also means audio/voice behavior is deferred.
- G1 cryptographic commit signature verification was UNVERIFIED (no public key
  available). Artifact hashes and release metadata were used; the signature
  question remains a residual risk for provenance. A human/CI process should
  verify signatures when keys are available.

## Residual risks and required controls

| Risk | Current state | Required control |
|---|---|---|
| Plain HTTP on loopback | Default loopback only | Keep loopback; TLS/proxy before non-loopback exposure |
| Non-constant-time password compare | Implemented as simple equality | Constant-time compare + rate limit for public deployment |
| No rate limiting/size tuning | Local harness | Add limits, timeouts and body limits before exposure |
| No CORS/WebSocket origin policy | Not implemented | Explicit policy when browser/WebSocket features arrive |
| Deferred voice/source/plugin inputs | Not implemented | Separate threat models and sandboxing reviews |
| Stale PID/provenance in G1 evidence | Documented; PIDs not used for identity | Use hash/port/profile/manifest provenance; avoid PID-based claims |
| G1 commit signature UNVERIFIED | Hash/metadata verified; signature not | Retrieve/verify public key or record accepted risk |
| Dependency drift | Exact versions + lockfile | `cargo update` review, audit/deny, lockfile in CI |
| Secrets in evidence | Redacted in captures/report/config outside two oracle files | Continue redaction; secret-scan CI; never copy oracle plaintext into Rust artifacts |

## Security tests for the first slice

- Missing `Authorization` -> 401 empty.
- Wrong, empty and `Bearer` values -> 403 empty.
- Valid synthetic password -> expected 200/204/400/404/405/500 per route.
- `Lavalink-Api-Version: 4` on success and error responses.
- No response body contains the test password.
- Unknown route/wrong method do not leak stack traces or config.
- Valid base64 returns the documented deferred 501, not a decoded track or panic.
- Malformed JSON/base64 returns the captured 400/500 envelope, not a 500 HTML page.

## Human decisions required

- Whether this harness ever binds non-loopback or needs TLS/rate limiting.
- Whether to adopt constant-time comparison and a real secret manager.
- Whether deferred voice/source/plugin risks are acceptable for the current phase.
- Whether to accept the G1 signature-unverified provenance risk or obtain the
  public key/re-verify.
