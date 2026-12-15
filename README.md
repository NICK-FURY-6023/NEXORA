# Lavalink Rust Compatibility Project

Independent Rust implementation of the externally observable behavior of
Lavalink 4.3.0 at commit `cb2b3b4ad3a302f2c0f511d5ec04788657e2d133`.

This repository is not a Kotlin-to-Rust translation. It is a fresh implementation
with crate boundaries, explicit compatibility classifications, and differential
tests based on captured Lavalink 4.3.0 evidence.

## Current status

Phase A foundation and the first read-only REST slice are implemented. Session
management, player state, WebSocket lifecycle, audio codecs, voice, UDP, Opus,
DSP, DAVE and source integrations are intentionally out of scope for the first
slice. See `docs/PROGRESS.md` and `docs/IMPLEMENTATION_PLAN.md`.

## Quick start

```powershell
cd F:\Lavalink-Rust
cargo test --workspace
```

The server reads `LAVALINK_BIND` (default `127.0.0.1:23335`) and
`LAVALINK_PASSWORD` (required). Use a synthetic local password for local tests.
Do not use real Discord credentials or production secrets.

```powershell
$env:LAVALINK_BIND = "127.0.0.1:23335"
$env:LAVALINK_PASSWORD = "local-test-only"
cargo run -p lavalink-server
```

The default port is deliberately different from the 23334 oracle. This project
does not stop, restart or reconfigure any running oracle.

## Documents

- `docs/ARCHITECTURE.md` — crate map, module boundaries, ownership and concurrency.
- `docs/IMPLEMENTATION_PLAN.md` — phases, slices, acceptance criteria and workflow.
- `docs/PROTOCOL_COMPATIBILITY.md` — endpoints, status codes, headers and JSON shapes.
- `docs/COMPATIBILITY_EXCEPTIONS.md` — observed quirks, classifications and implementation decisions.
- `docs/SECURITY_REVIEW.md` — secret handling, trust boundaries and residual risks.
- `docs/CODEC_SPECIFICATION.md` — codec interface and the explicit no-fabrication rule.
- `docs/DECISION_LOG.md` — decisions and rationale.
- `docs/PROGRESS.md` — current phase, completed work and next slice.
- `docs/CRATE_MAP.md` and `docs/DEPENDENCY_GRAPH.md` — structural map.
- `docs/EVIDENCE_RECONCILIATION.md` — G1 report/manifest provenance and coverage reconciliation.
- `docs/TEST_MATRIX.md` — endpoint/event-to-evidence mapping and test results.
- `docs/HERMES_REVIEW.md` — independent architecture/security review findings.

## Non-negotiable repository rules

- `F:\Lavalink` remains the untouched Kotlin reference.
- G1 evidence under `F:\Lavalink-Oracle-4.3.0` is never modified.
- The oracle on `127.0.0.1:23334` is not stopped, restarted or reconfigured.
- No real Discord credentials, production secrets, real user/guild IDs or real audio fixtures.
- No fabricated codec vectors or runtime results.
