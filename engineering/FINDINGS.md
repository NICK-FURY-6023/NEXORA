# Findings Register

Status is revalidated against the DEF-07A/QA-3 working tree on top of `4a65137284d8586bdad37c22b8ba4f26259cff55`
unless noted. Evidence classes are kept separate: SOURCE, TEST, ORACLE.

| ID | Finding | Status | Evidence |
|---|---|---|---|
| DEF-01 | REST session/player access must be live-only | FIXED (f9aade1) | `session_store.rs` live-only resolver; WT-23/24/29; 404 for Resumable/Claimed |
| DEF-02 | REST position/filter mutations must dispatch `playerUpdate` via single writer | FIXED (f9aade1) | `handlers.rs`, `state.rs` event registry; WT-30/31/32; trackless filters covered |
| DEF-03 | Resume frame ordering and retained players incl. trackless; no immediate stats | FIXED (f9aade1) | `ws.rs` initial frames; WT-27/31; periodic stats preserved |
| DEF-04A | Resume timeout overflow in timer | FIXED (1584653) | 86400 s bound in `patch_session_metadata`, clamped in `arm_expiry`; WT-37 |
| DEF-04B | Timer task accumulation across resume cycles | FIXED (1584653) | `AbortHandle` stored/cancelled on detach, reserve, commit, rollback, expire, shutdown; unit test |
| DEF-04C | Unbounded create-collision retry | FIXED | bounded at 256 attempts (`MAX_COLLISION_ATTEMPTS`); returns `SessionIdError::CollisionExhausted`; unit test |
| DEF-05A | Resume claim / HTTP 101 consistency | FIXED (f9aade1) | atomic pre-upgrade `reserve_resume`; `ClaimGuard` drop rollback; failed commit closes 1011 no ready; WT-33 |
| DEF-05B | Generation semantics on resume/expiry | FIXED (prior reconciliation) | global monotonic generation, state+generation checks in `expire`; source/test verified |
| DEF-06A | Unbounded auth failure map | FIXED (f9aade1) | prune + 1024-IP cap, fail-closed; WT-35 |
| DEF-06B | Config validation for zero/extreme values | FIXED (f9aade1) | `WsConfig::parse` bounds; config unit tests |
| DEF-06C | Writer byte-budget race | FIXED (f9aade1) | CAS loop in `enqueue`; concurrent WT-36 |
| DEF-06F | Total/resumable session limits | OPEN | `max_connections` caps live WS connections, not retained resumable sessions |
| DEF-06G | Idle timeout | CONFIGURED-BUT-INACTIVE (approved) | documented in contract; no active enforcement |
| DEF-06D/E/H/I/J | Remaining hardening items | NEEDS DEFINITION | not specified in current revalidation scope |
| DEF-07A | Predictable LCG session IDs | FIXED (approved) | `getrandom = "=0.3.4"` runtime dep; 16 chars `[a-z0-9]`, rejection sampling (<252), 256 bounded retries, fail-closed `SessionIdError`; WS closes 1011; unit tests |
| QA-3 | noReplace position-update event for nested replacement track | FIXED | `handlers.rs` nested `track` with encoded/identifier counts as selector; WT-30b |
| DEF-08 | Earlier noReplace/ordering defect | FIXED (prior reconciliation) | `patch_player` + tests; real-track noReplace remains blocked (no codec) |

## Notes

- DEF-07A implemented with explicit approval: `getrandom = "=0.3.4"` direct
  runtime dependency; LCG removed; 16-char `[a-z0-9]`, reject bytes >= 252,
  256 collision retries, fail-closed; no weak fallback. Unit tests cover shape,
  rejection sampling, entropy failure, collision exhaustion; WT-28 covers
  uniqueness and create/resume.
- Codex session-capacity work: no patch, branch, worktree or handoff artifact
  exists; nothing to integrate. DEF-06F remains OPEN.
- Independent Codex/Hermes review not invocable in this harness; not claimed.
- Evidence here is source + unit/integration tests; manual runtime/oracle
  evidence was not rerun.
