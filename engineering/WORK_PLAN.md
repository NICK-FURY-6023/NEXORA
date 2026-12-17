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
| WP-08 | Claude + human approval | DEF-07: add `getrandom`, rejection-sample IDs, update WT-28/docs, rerun gates | BLOCKED ON APPROVAL |
| WP-09 | Codex (external) | Read-only independent QA review of `ff7328e..1584653` | WAITING — agent unavailable in harness |
| WP-10 | Hermes (external) | Read-only security review of `1584653` and CSPRNG proposal | WAITING — agent unavailable in harness |
| WP-11 | Claude | DEF-06F: total/resumable session limit design and bounded admission | OPEN |
| WP-12 | Claude | DEF-04C: bounded create-collision retry | OPEN (low) |
| WP-13 | Claude | DEF-06G decision: keep inactive or implement idle timeout | DEFERRED |
| WP-14 | Claude | Push approved commits to `feature/lavalink-rust-migration` | BLOCKED ON PUSH APPROVAL |
| WP-15 | Claude | Fresh oracle differential if requested | NOT RUN |

## File ownership

- Claude: all source, tests, docs, and commits; only writer of `F:\Lavalink-Rust`.
- Codex: read-only review; no source edits without an explicit non-overlapping handoff.
- Hermes: read-only security/QA review.
- Protected: `F:\Lavalink` read-only; `F:\Lavalink-Oracle-4.3.0` never mutated; oracle processes untouched.
