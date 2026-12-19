# DEF-06F Session Cardinality — Integration Contract

Status: agreed contract for Codex implementation, integrated on
`feature/lavalink-rust-migration` on top of `f4278e9`. Independent Codex/Hermes
review of the resulting SHA is still required.

## Limits
- `WsConfig.max_sessions` (`LAVALINK_WS_MAX_SESSIONS`, default 10000, range
  1..=1_000_000): maximum entries in the store across Live, Claimed, Resumable.
- `WsConfig.max_resumable_sessions` (`LAVALINK_WS_MAX_RESUMABLE_SESSIONS`,
  default 2000, range 1..=max_sessions): maximum entries in Resumable or
  Claimed state. Claimed counts so reserve/rollback cannot free a slot.

## Semantics
- Admission, capacity check and insertion happen under the single store mutex
  (atomic; concurrent creators cannot overshoot).
- Existing sessions are never evicted to admit a new one;
  `SessionIdError::CapacityExhausted` fails closed.
- New-session WS upgrade over total capacity closes with `1008` (HTTP 101
  already sent; pre-upgrade 503 parity is an open question).
- On a live disconnect that would pause: if retained capacity is full, the
  disconnecting live session is explicitly discarded via
  `DetachOutcome::DiscardedAtCapacity` and a `tracing::warn` diagnostic; it is
  never reported as retained/resumable, and existing Live/Claimed/Resumable
  sessions are never evicted. `detach` remains a bool wrapper (true for any
  owner-matched outcome).
- Capacity releases on removal, expiry, shutdown, and claim lapse/drop paths
  that transition Claimed->Resumable (count unchanged) or remove entries.
- Config validation: both bounded; resumable <= total.

## API surface
- Public: `SessionLimits`, `SessionStore::new_with_claim_lapse_and_limits`,
  `SessionIdError::CapacityExhausted`.
- Private: `sessions()`, `create_with_generator` (test seams only; integration
  tests use public APIs and unit tests live in `session_store`).

## Required evidence
- Unit: total limit rejection/no-eviction, claimed retention, expiry/shutdown
  release, retained-capacity detach preserves live session.
- Integration: concurrent creation boundary; capacity exhaustion without
  eviction; rollback/lapse generation retention.
- Integration: WT-38 now exercises WS close 1008 on total capacity without
  evicting the live session, and deterministic unit tests cover
  `DiscardedAtCapacity` with a wrong-owner no-op check.
