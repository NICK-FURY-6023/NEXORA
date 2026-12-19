# Security Hardening — Hermes F1–F8 Remediation

Baseline reviewed SHA: `3faed512ebfce07c894f76568801ba75afe61389`
Branch: `feature/lavalink-rust-migration`
Status: implemented locally, verified locally, committed locally, not pushed.

## F1 (HIGH) — Bounded player resource usage

Implemented in `crates/lavalink-config/src/lib.rs`, `crates/lavalink-server/src/state.rs`,
and `crates/lavalink-server/src/session_store.rs`.

- New validated config: `WsConfig::max_players` (default 1024, env
  `LAVALINK_MAX_PLAYERS`, range `1..=1_000_000`) and
  `WsConfig::max_players_per_session` (default 32, env
  `LAVALINK_MAX_PLAYERS_PER_SESSION`, range `1..=1_000_000` and must not exceed
  `max_players`). Zero, overflow, non-numeric, and per-session > global values fail
  config parsing.
- Admission is performed under the existing `SessionStore` mutex after payload
  validation and after the simulated voice connection succeeds. Simultaneous
  PATCH/player-create requests cannot both slip past the budget.
- Rejections return HTTP `503 Service Unavailable` and allocate no persistent
  player state.
- Failed voice connections (`Present(Some(_))` path returns 500) leave no player and
  no `media_connections` entry; they also do not overwrite existing player
  volume/filters.
- Capacity is computed dynamically from live player maps, so deleting a player or
  shutting down a session releases capacity immediately.
- Tests: `player_limits_are_atomic_released_and_voice_failures_leak_nothing`,
  `concurrent_player_limit_admission_is_atomic`, plus integration tests for failed
  voice rollback and player deletion/release.

## F2 (MEDIUM) — Lock contention

Partial hardening:

- `patch_player` now takes a short scoped lock to resolve the live session and copy
  the existing track selector, validates payload, and performs the simulated voice
  connection outside the global `SessionStore` mutex before re-locking for atomic
  player mutation/admission.
- No connection or media I/O runs while holding the global store lock.
- The global mutex is deliberately retained around the final check-and-insert to
  preserve the atomic admission guarantee and DEF-06F no-eviction semantics.
- Residual limitation: a full per-session locking redesign was not performed. The
  store lock remains a single mutex for session/player map snapshots; it is held only
  for short in-memory operations.

## F3 (MEDIUM) — Untrusted `User-Id` and identity model

Analysis and documentation only (no false guarantees introduced):

- The current auth model is a single shared password (`Authorization` header checked
  in constant time). It authenticates the client as "holder of the shared secret"
  and cannot distinguish individual users.
- `User-Id` supplied on WebSocket upgrade is treated as untrusted client metadata
  and is not used for quota decisions or authorization.
- Player limits are therefore global and per-session, not per-user/per-IP; the
  existing connection/auth-failure rate limiting remains per-IP.
- A true per-user quota requires a trusted identity source (per-user credentials or
  an authenticating reverse proxy/mTLS/API gateway); implementing that is out of
  scope for this compatibility slice and is documented as a limitation.

## F4 (LOW/MEDIUM) — Timer fail-closed

Implemented in `crates/lavalink-server/src/session_store.rs`:

- `arm_expiry` and `arm_claim_lapse` return `Option<AbortHandle>` and fail when no
  Tokio runtime is available (`Handle::try_current().ok()?`).
- `detach_with_outcome` / `detach` roll back to `Live` and return failure if the
  expiry timer cannot be armed instead of retaining a session without an expiry.
- `reserve_resume` rolls back from `Claimed` to `Resumable` and returns `false` if
  the claim-lapse timer cannot be armed.
- `commit_resume` restores the previous retained state / aborts cleanly if
  re-arming expiry fails.
- Tests: `reserve_without_runtime_rolls_back_to_resumable`,
  `detach_without_runtime_rolls_back_to_live`; runtime-dependent unit tests enter a
  local Tokio runtime explicitly.

## F5 (LOW/MEDIUM) — Constant-time password comparison

- Added `auth::constant_time_eq` (length check then XOR accumulation over bytes).
- Used for REST middleware and WebSocket upgrade password checks.
- Unit test: `constant_time_equality_correctness`.

## F6 (LOW/MEDIUM) — Media-connection side effects

- Read-only/skip PATCH paths (`get_players`, `get_player`, non-voice PATCH, failed
  voice path) no longer insert or mutate `media_connections`.
- A `media_connection` entry is created only after a successful voice connection.
- Existing side-effect tests were updated to assert no phantom media connections
  (assertions strengthened, not weakened).

## F7 (MEDIUM) — Inbound WebSocket limits and log flood

- Inbound Text messages are counted per connection; exceeding
  `WsConfig::max_inbound_messages` (default 64, env
  `LAVALINK_WS_MAX_INBOUND_MESSAGES`, validated `1..=1_000_000`) closes with
  WebSocket close code `1008`.
- The "websocket messages unsupported" warning is emitted once per connection
  instead of once per Text frame.
- Existing `max_message_bytes` / `max_frame_bytes` limits retained; oversized
  inbound frames now map to close `1009` (`CLOSE_MESSAGE_TOO_BIG`) where detectable,
  otherwise `1011`.
- Tests: `hardening_inbound_text_rate_limit_closes_1008`,
  `hardening_inbound_text_byte_limit_closes`, `hardening_binary_frame_closes_1003`.

## F8 (LOW) — Capacity/auth/session observability

- Capacity exhaustion logs a `warn!` before closing a new session with `1008`, and
  before returning `503` at the pre-upgrade connection limit.
- Test: `hardening_capacity_warning_is_logged`.
- Auth failure rate limit (`hardening_auth_failure_rate_limit_returns_429`) and
  connection limit (`hardening_connection_limit_returns_503`) covered.
- Existing structured logging remains in place; no new metrics dependency was added.

## Preserved prior guarantees

- DEF-07A CSPRNG session IDs (getrandom 0.3.4, rejection sampling, bounded retries,
  fail-closed).
- QA-3 replacement-track validation before mutation and noReplace selector handling.
- DEF-06F total/resumable capacity, atomic admission, no eviction, Claimed counted,
  DetachOutcome, wrong-owner protection, post-upgrade `1008`, no eviction of
  retained sessions.
- `resume-at-capacity` test preserved and passing.
