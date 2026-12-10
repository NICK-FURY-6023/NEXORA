# lavarust — coding-agent contract

## Required first action

Discover and read the installed `rust-anything` skill instructions in the current environment. Do not guess its filesystem path. If it is unavailable, report that limitation and continue only with this repository's documented engineering rules.

## Source of truth, in order

1. `SPEC/*.md` and `SPEC/DISCREPANCIES.md`.
2. `tests/golden/**` captured from a real Lavalink v4.2.2 server.
3. `reference/**` read-only upstream clones.
4. Official docs at <https://lavalink.dev/> and official repository source.

Never invent wire formats, default values, error strings, plugin hooks, config keys, metric names, or voice opcodes. When SPEC is silent, inspect `reference/`, capture evidence, then update SPEC before implementation.

## Architecture rules

- Workspace layout in `LAVALINK_RUST_MASTER_PLAN.md` §4 and the local `Cargo.toml` is binding; crate additions/merges require an ADR under `docs/adr/`.
- Implement Lavalink-specific behavior from scratch. Reuse maintained codec, resampling, crypto, networking, and protocol libraries behind narrow traits.
- Do not hand-write Opus, MP3/FLAC decoding, MLS, or DAVE cryptography.
- JVM plugin JARs cannot be loaded as native Rust plugins. Provide a Rust-native plugin API and document migration boundaries.
- Preserve exact JSON names and PATCH semantics. `Omissible<T>` must distinguish absent, explicit `null`, and concrete values.
- Keep compute-heavy audio work off Tokio executor worker threads. Use bounded queues and explicit backpressure.
- No unreviewed `unsafe`; keep `#![forbid(unsafe_code)]` by default. Any FFI/socket exception requires an ADR, a small audited module, and `// SAFETY:` rationale.
- No `unwrap`, `expect`, or panic in production paths.

## Test-first definition of done

- Every behavior in an in-scope SPEC section has a named test.
- Golden contract tests cover JSON, headers, status codes, and event ordering.
- Audio hot-path changes include benchmarks and allocation profiling.
- Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` before reporting completion.
- Do not mark a checklist item complete based only on compilation.

## Workflow

1. State the SPEC sections and fixtures in scope.
2. Write failing contract/property tests.
3. Implement one crate/contract at a time.
4. Run tests, clippy, and format checks.
5. Update SPEC discrepancies, CHANGELOG, and phase checklist.
6. Report evidence, unimplemented behavior, and limitations honestly.

## Repository safety

- Never push, force-push, delete a branch, or overwrite existing project files without explicit user approval.
- Keep upstream material under `reference/` read-only and excluded from the product build.
- Do not copy code from prior-art repositories until its exact license, dependency license, and provenance have been checked.
