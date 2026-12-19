# Work Plan

Baseline: `d823be3a78b06b5316a34be84b85a4416658b951`
Functional HEAD: `1584653585a348fe4e5b4c916f31525f222f438e`

## Completed

| Task | Owner | Deliverable | Status |
|---|---|---|---|
| WP-01 | Claude | DEF-01 live-only REST resolver + tests | DONE (f9aade1) |
| WP-02 | Claude | DEF-02 REST event dispatch + tests | DONE (f9aade1) |
| WP-03 | Claude | DEF-03 new/resume frame ordering + tests | DONE (f9aade1) |
| WP-04 | Claude | DEF-05A claim guard/101 consistency + tests | DONE (f9aade1) |
| WP-05 | Claude | DEF-06A/B/C auth map, config bounds, writer accounting | DONE (f9aade1) |
| WP-06 | Claude | DEF-04A/B timeout bound + cancellable timers (WT-37) | DONE (1584653) |
| WP-07 | Claude | Control plane docs | DONE (this commit) |

## Pending

| Task | Owner | Dependency / acceptance | Status |
|---|---|---|---|
| WP-08 | Claude | DEF-07A: `getrandom` 0.3.4, rejection-sampled IDs, bounded retries, fail-closed, tests/docs | DONE (pending independent review) |
| WP-09 | Codex (external) | Read-only independent QA review of `ff7328e..1584653` | WAITING â€” agent unavailable in harness |
| WP-10 | Hermes (external) | Read-only security review of `1584653` and CSPRNG proposal | WAITING â€” agent unavailable in harness |
| WP-11 | Codex (artifact) / Claude (integration) | DEF-06F total/resumable limits | INTEGRATED (pending independent review) |
| WP-12 | Claude | DEF-04C: bounded create-collision retry | OPEN (low) |
| WP-13 | Claude | DEF-06G decision: keep inactive or implement idle timeout | DEFERRED |
| WP-15 | Codex + Hermes | Independent review of DEF-06F final SHA | WAITING — not invocable in harness |
| WP-14 | Claude | Push approved commits to `feature/lavalink-rust-migration` | BLOCKED ON PUSH APPROVAL |
| WP-15 | Claude | Fresh oracle differential if requested | NOT RUN |

## File ownership

- Claude: all source, tests, docs, and commits; only writer of `F:\Lavalink-Rust`.
- Codex: read-only review; no source edits without an explicit non-overlapping handoff.
- Hermes: read-only security/QA review.
- Protected: `F:\Lavalink` read-only; `F:\Lavalink-Oracle-4.3.0` never mutated; oracle processes untouched.

- WP-14 (Claude): QA-3 noReplace nested-track position event fix + WT-30b — DONE (pending independent review).
- WP-09/WP-10 remain WAITING: Codex/Hermes not invocable in this harness; independent review of the DEF-07A/QA-3 commit is required before claiming completion.
