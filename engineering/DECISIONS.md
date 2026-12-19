# Engineering Decisions (Coordination Index)

Project decision history remains in `docs/DECISION_LOG.md`; this file records
team-level coordination decisions for the three-agent mission.

- D-031 (project log): REST resume timeout capped at 86400 s; expiry and
  claim-lapse timer tasks are cancellable via abort handles. Deliberate Rust
  hardening, not 4.3.0 parity.
- Team decision: no simultaneous source editing. Claude alone edits
  `F:\Lavalink-Rust`; Codex and Hermes are read-only reviewers.
- Team decision: Codex/Hermes are not invocable in this harness. Their tasks
  are assigned in `WORK_PLAN.md`; no review is marked passed without an actual
  report.
- D-032: human approved `getrandom = "=0.3.4"`; session IDs are OS-CSPRNG, 16 chars `[a-z0-9]`, rejection sampled, 256 bounded collision retries, fail-closed. DEF-04C resolved by the bound.
  explicit human approval; no Cargo file changes.
- Team decision: no push to origin without explicit approval under the current
  mission; commits remain local on `feature/lavalink-rust-migration`.
- Team decision: do not start Slice 4; no voice/UDP/Opus/DSP/DAVE, real Discord
  Gateway, source-manager network integration, or Java plugin compatibility.
- D-033: DEF-06F Codex capacity artifact integrated after review (contract in
  `engineering/DEF-06F_CONTRACT.md`); public test seams reverted to private.
- Team decision: open human decisions — pre-upgrade HTTP 503 vs post-upgrade
  close 1008, and dropping the disconnecting live session when retained
  capacity is full. Idle timeout/replay queue remain configured-but-inactive.
  DEF-06F is INTEGRATED pending independent review of the final SHA.
- D-034 (2026-12-19): DEF-06F detach policy explicit — `DetachOutcome` enum,
  discard-at-capacity logged with `tracing::warn`, existing sessions never
  evicted; WS close 1008 tested. QA-3 atomic failure: unsupported track
  replacement rejected before any mutation (documented deviation; no runtime
  evidence for partial mutation).

