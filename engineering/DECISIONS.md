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
- Team decision: DEF-07 dependency and session-ID change remain blocked until
  explicit human approval; no Cargo file changes.
- Team decision: no push to origin without explicit approval under the current
  mission; commits remain local on `feature/lavalink-rust-migration`.
- Team decision: do not start Slice 4; no voice/UDP/Opus/DSP/DAVE, real Discord
  Gateway, source-manager network integration, or Java plugin compatibility.
- Team decision: DEF-06F and DEF-04C remain open findings; idle timeout and
  replay queue remain configured-but-inactive per earlier approved decision.
