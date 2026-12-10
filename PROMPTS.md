# Coding-agent prompts

Before every prompt, require the agent to discover and read the installed `rust-anything` skill. Do not assume the skill's path. Then read `CLAUDE.md`, `AGENTS.md`, `SPEC/STATUS.md`, and the relevant SPEC pages.

## P0 — Phase 0 source/spec extraction

```text
Use the installed rust-anything skill after discovering and reading its actual instructions.

Goal: finish Phase 0 only for this clean Rust Lavalink v4.2.x implementation. Do not implement server, audio, provider or voice code yet.

1. Inspect this workspace and read LAVALINK_RUST_MASTER_PLAN.md, CLAUDE.md, AGENTS.md, and every SPEC page.
2. Clone/inspect upstream source under reference/ exactly as listed in SPEC/REFERENCE_INVENTORY.md. Keep reference/ read-only and git-ignored. Record tag, commit SHA, root license, submodule pointers and source retrieval date.
3. Verify the pinned Lavalink release. If v4.2.2 is no longer the intended target, stop and report the available release/tag and proposed pin rather than silently changing the target.
4. Determine the exact Lavadsp artifact/fork from the pinned Lavalink version catalog/build files; do not guess its repository.
5. Compare every SPEC page with exact upstream source. Add source file paths and line/function anchors. Record every documentation/source conflict in SPEC/DISCREPANCIES.md.
6. Complete missing details: every REST route/status/header/error, WS handshake/op/event/resume semantics, every config key/default/env alias, filter algorithms/order/ranges, source list/defaults, track binary codec, route planner behavior, plugin interfaces, metric names/labels, logging behavior and Discord voice/DAVE contract.
7. Run an actual pinned Lavalink server and capture real golden fixtures for REST and WebSocket: raw requests, status, headers, bodies, event order, malformed requests, auth variants, PATCH absent/null/value semantics, track codec vectors and session resume.
8. Never label docs examples or hand-written JSON as captured golden fixtures.
9. Update SPEC/STATUS.md and SPEC/phase0-checklist.md with evidence. Do not begin Phase 1 until human review confirms Phase 0.

Output: reference inventory, completed SPEC, discrepancy register, fixture inventory, unresolved questions and exact evidence. No implementation code.
```

## Generic phase prompt

```text
Use the installed rust-anything skill after discovering and reading its actual instructions.

Phase: <number and name>.
Scope: <exact checklist items in LAVALINK_RUST_MASTER_PLAN.md>.
Read first: CLAUDE.md, AGENTS.md, relevant SPEC pages, and relevant tests/golden fixtures.

1. Write failing golden/contract/property tests for every in-scope item.
2. Implement only the relevant crate APIs. Do not expand scope or change cross-crate contracts without an ADR.
3. Run cargo fmt, cargo clippy --workspace --all-targets -- -D warnings, and cargo test --workspace.
4. Compare output to reference Lavalink and update SPEC/DISCREPANCIES.md when evidence changes.
5. Update phase checklist and CHANGELOG.

Done means every in-scope behavior has a passing test. Report all gaps. Never claim full Lavalink parity from compilation alone.
```

## Phase 1 — protocol and track codec

```text
Use the installed rust-anything skill. Implement only crates/protocol and crates/track-codec.

Use SPEC/rest.md, SPEC/websocket.md, SPEC/track-format.md and the captured tests/golden fixtures.
Implement every v4 wire model; absent/null/value PATCH semantics; exact camelCase fields; load result variants; player/session/info/stats/error/route-planner types; WS ready/playerUpdate/stats/event types; exact track codec read/write versions and Java modified UTF-8.

Test all captured vectors, malformed/truncated/oversized inputs, Unicode, optional metadata, source-specific payload registration, and cross-compatibility with real JVM-encoded tracks. No guessed format details.
```

## Skeptical phase reviewer

```text
Use the installed rust-anything skill. Act only as a reviewer; do not edit files.

Compare the implementation against SPEC and golden fixtures. List every SPEC behavior without a test, every happy-path-only test, wrong status/header/field semantics, null-vs-absent mistakes, incorrect event sequencing, unsafe or blocking audio-path behavior, unbounded queues, unnecessary allocations, guessed behavior, and license/security risks.

Return a table: requirement | source evidence | test evidence | verdict (PASS/GAP/WRONG/UNVERIFIED) | required fix. Be strict and do not mark unverified behavior as passing.
```
