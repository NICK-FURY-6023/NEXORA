# Hermes Remediation Map

Reviewed SHA: `3faed512ebfce07c894f76568801ba75afe61389`
Branch: `feature/lavalink-rust-migration`
Remote branch SHA: `ff7328ef8d0fe951cdae372ed7ff161b44d92167` (6 local commits ahead of base)
Push state: LOCAL ONLY — no push performed; authorization pending.

| Finding | Severity | Status | Implementation / tests |
|---|---|---|---|
| F1 bounded player resource usage | HIGH | FIXED locally | `WsConfig::max_players` / `max_players_per_session` validated bounds; atomic admission under store mutex; 503 rejection allocates no player; failed voice leaks no player/media state; dynamic release on delete/shutdown; unit concurrency test `concurrent_player_limit_admission_is_atomic` and `player_limits_are_atomic_released_and_voice_failures_leak_nothing`. |
| F2 lock contention | MEDIUM | PARTIAL | Voice connection and payload validation moved outside the global `SessionStore` mutex; scoped snapshot lock; atomic check-and-insert retained under a short lock. Full per-session locking redesign not performed. No I/O under global lock. |
| F3 untrusted `User-Id` | MEDIUM | DOCUMENTED LIMITATION | Shared-password auth cannot identify users; `User-Id` is untrusted metadata and is not used for quotas. Player limits are global/per-session; per-IP limits exist for connections/auth failures. Per-user quota deferred to a trusted identity source. |
| F4 timer fail-open | LOW/MEDIUM | FIXED locally | Timer arming returns `Option`; detach/reserve/commit roll back on arm failure. Tests: `reserve_without_runtime_rolls_back_to_resumable`, `detach_without_runtime_rolls_back_to_live`. |
| F5 constant-time password | LOW/MEDIUM | FIXED locally | `auth::constant_time_eq` used in REST auth and WS upgrade; unit test `constant_time_equality_correctness`. |
| F6 media-connection side effects | LOW/MEDIUM | FIXED locally | `get_players`/`get_player`/non-voice PATCH/failed voice no longer mutate `media_connections`; side-effect tests updated to assert count stays 0. |
| F7 inbound WS rate/byte/log flood | MEDIUM | FIXED locally | Per-connection text counter closes `1008` over `max_inbound_messages`; warn-once; existing byte caps; oversized frames close `1009`/`1011`. Tests `hardening_inbound_text_rate_limit_closes_1008`, `hardening_inbound_text_byte_limit_closes`. |
| F8 capacity/auth observability | LOW | FIXED locally | Capacity warn logs for WS `1008` and connection-limit `503`; log-capture test `hardening_capacity_warning_is_logged`; auth rate-limit `429` and connection limit `503` tests present. |

## Preserved prior defenses

- DEF-07A CSPRNG session IDs, fail-closed.
- QA-3 replacement validation before mutation and `noReplace` nested selector behavior.
- DEF-06F capacity limits, atomic admission, no eviction, Claimed counted,
  DetachOutcome, wrong-owner protection, post-upgrade `1008`, resume-at-capacity.

## Verification summary

- `cargo fmt --all -- --check`: exit 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo build --workspace`: exit 0
- `cargo test --workspace --all-targets`: exit 0, 127 tests passed
  (config 2, server unit 22, `api_parity` 10, `rest_compat` 18, `session_player` 29,
  `websocket_slice3` 35, `websocket_store` 11)
- Oracle-dependent/manual differential tests: not run (oracle untouched/read-only).

## Open items

- Independent Hermes re-review of the new local commit is required; this document
  is not an approval.
- F2 full per-session locking redesign remains a residual performance/contention
  limitation.
- F3 per-user quotas require a trusted identity mechanism.
- Push not authorized; remote branch does not contain these fixes yet.
