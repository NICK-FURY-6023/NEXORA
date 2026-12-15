# Architecture

## Purpose

Build an independent Rust server that reproduces the externally observable
behavior of Lavalink 4.3.0 (`cb2b3b4ad3a302f2c0f511d5ec04788657e2d133`) without
embedding the Java reference implementation or claiming source-level parity.

The first slice is deliberately read-only: authentication, version/info,
stats, route planner, disabled-source loadtrack behavior, decode validation,
and the 404/405/401/403 contract. Sessions, players, WebSocket lifecycle,
codecs, voice, UDP, Opus, DSP and DAVE are deferred behind explicit slices and
compatibility exceptions.

## Reference rules

- `F:\Lavalink` is the untouched Kotlin reference. This project does not modify,
  reset, clean, reinitialize or commit it.
- G1 evidence under `F:\Lavalink-Oracle-4.3.0` is read-only. Reports, manifests,
  captures and hashes are never overwritten.
- The oracle on `127.0.0.1:23334` is not stopped, restarted or reconfigured.
- The compatibility classification is one of:
  - `PRESERVE`: observed behavior the Rust implementation must reproduce.
  - `FIX`: intentionally changed only after explicit human approval.
  - `UNRESOLVED`: insufficient evidence for a compatibility claim.
- Observed quirks are not silently corrected. They are recorded with evidence
  and an implementation decision.

## Crate responsibilities

### `lavalink-protocol`

Wire DTOs and serialization only. It owns:

- `/v4/info` shapes (`Version`, `Git`, `Info`).
- `/v4/stats` shapes (`Stats`, `Memory`, `Cpu`, `FrameStats`).
- Load results (`LoadResult`, `EncodedTracks`).
- The error envelope (`ErrorResponse`).

It has no HTTP, WebSocket, audio, config or logging dependencies. It must not
contain compatibility constants that belong to the server profile; the server
supplies the profile when constructing `/v4/info`.

### `lavalink-config`

Environment-driven configuration with explicit defaults and fail-fast validation.
It owns the bind address, required bearer password, filter/source profile,
player update interval, connect timeout, route planner state and metrics state.

It never prints the password. It does not read the Kotlin `application.yml` and
does not import Spring configuration semantics.

### `lavalink-error`

The API error model: status code, canonical error name, human message and path.
It has no axum dependency. The server maps `ApiError` to the captured JSON
envelope with a fresh Unix-millisecond timestamp.

Authentication failures are intentionally not envelope errors: the oracle returns
401/403 with an empty body. That behavior lives in the server auth middleware.

### `lavalink-server`

Axum/Tokio HTTP transport and the first-slice contract. It owns:

- Router assembly and method-not-allowed/404 behavior.
- Bearer authentication middleware.
- `Lavalink-Api-Version: 4` response middleware.
- Handlers for the read-only endpoints.
- In-memory app state (`Config`, start time). Future slices add session/player
  state behind explicit ownership rules.

It contains no codec implementation, no source manager, no Discord/Koe voice
connection and no WebSocket protocol handler in this slice.

## Runtime and build

- Rust 1.100.0, edition 2021, workspace resolver 2.
- Axum 0.8.4, Tokio 1.48.0, Serde 1.0.228, serde_json 1.0.145,
  base64 0.22.1, tracing 0.1.41, tracing-subscriber 0.3.20, sysinfo 0.36.0.
- `Cargo.lock` is the transitive version pin. Direct dependencies use exact
  versions to prevent accidental minor drift.
- The server binds `127.0.0.1:23335` by default, a different port from the
  23334 oracle. `LAVALINK_BIND` can override it for local tests.
- Tests use `tower::ServiceExt::oneshot` against the router. They do not require
  a live oracle and do not mutate evidence.

## Ownership and concurrency rules

- `AppState` is immutable after construction and shared by `Arc`.
- The first slice has no mutable request state. `/v4/stats` reports zero players.
- Future session/player state must be owned by an explicit store with a documented
  lock strategy. Per-connection WebSocket writes must be serialized by the connection
  owner; no concurrent writes to one WebSocket from unrelated tasks.
- `Config` is immutable and shared by reference. Password material is not cloned
  into logs or error messages.
- Codec code must be isolated behind a trait and must not be reachable from REST
  error paths before its contract is defined.

## Error and response model

- Success responses use JSON with the captured field names.
- `/version` is plain text, not JSON.
- 204 responses have an empty body.
- Authentication failures are 401 (missing header) or 403 (present but not equal
  to the configured password), with empty bodies.
- Envelope errors contain `timestamp`, `status`, `error`, `message` and `path`.
  The timestamp is generated per request and is not part of semantic assertions.
- Unknown routes return `No endpoint {METHOD} {path}.`; wrong methods return
  `Method '{METHOD}' is not supported.` plus the captured `Allow` header where
  observed.
- `Lavalink-Api-Version: 4` is added on every response, including auth failures
  and 404/405 responses, matching the filter behavior observed in G1.

## Deferred boundaries

The following are explicitly outside the first slice and must not be implicitly
implemented:

- Session creation/resumption and WebSocket handshake/close behavior.
- Player creation, PATCH/DELETE, voice state handling and the media-connection
  side effect observed on GET/PATCH.
- Encoded-track encode/decode, codec fixtures and cross-runtime parity.
- Discord/Koe voice transport, UDP, Opus, DSP, DAVE and source integrations.
- Plugins, audio filter extensions and source-manager metadata.
- Prometheus metrics, rate limiting, TLS and multi-node routing.

These are recorded in `COMPATIBILITY_EXCEPTIONS.md` with their current status.

## Dependency and licensing risks

Axum, Tokio, Serde, base64, tracing, tracing-subscriber and sysinfo are
permissive-license Rust crates. The project does not adopt Lavaplayer, Koe,
lavadsp, UDPQueue or libdave in the Rust slice; those are Java/native components
of the oracle and are not linked. Any future audio codec or voice dependency must
be licensed, maintained and pinned separately, with a written compatibility and
security review. No arbitrary Java plugin compatibility is claimed. A future
WebAssembly plugin interface is a separate architectural decision.
