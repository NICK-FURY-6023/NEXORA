# Implementation Dependency Graph

## Internal workspace graph

```text
lavalink-server
        ├── lavalink-protocol
        ├── lavalink-config
        └── lavalink-error

lavalink-protocol
        ├── serde (derive)
        └── serde_json

lavalink-config
        └── std only

lavalink-error
        └── std only
```

There are no cycles. `lavalink-protocol` does not depend on the server or axum.
`lavalink-error` does not depend on axum or the protocol crate; the server maps
errors to the captured JSON envelope. `lavalink-config` has no internal deps.

## External runtime dependencies

```text
lavalink-server
        ├── axum 0.8.4          HTTP/WS transport, extractors, middleware
        ├── tokio 1.48.0        async runtime, TCP, signals, time
        ├── serde 1.0.228       DTO derivation
        ├── serde_json 1.0.145  JSON bodies/values
        ├── base64 0.22.1       decodetrack validation (opaque payload)
        ├── tracing 0.1.41      structured logging
        ├── tracing-subscriber 0.3.20  env-filtered subscriber
        └── sysinfo 0.36.0      memory/CPU shape for /v4/stats
```

Development-only:

```text
lavalink-server (dev)
        ├── tower 0.5.2 (util)  ServiceExt::oneshot for router tests
        └── http-body-util 0.1.3  collecting response bodies
```

## Deliberate non-dependencies

The first slice does not link or vendor:

- Lavaplayer 2.2.7 or any Java runtime.
- Koe, lavadsp, UDPQueue, libdave or native voice libraries.
- A Discord gateway/voice client.
- Any plugin loader or WebAssembly plugin runtime.
- Spring Boot, Undertow or the Kotlin source.

These components define parts of the oracle behavior (voice, codec, source
managers) but are out of the first implementation scope. Adding them would turn
the project into a JNI/native bridge, not an independent Rust implementation.

## Build/test graph

```text
cargo test --workspace
        ├── lavalink-protocol unit tests (DTO shape/serialization)
        ├── lavalink-config unit tests (env parsing/fail-fast)
        ├── lavalink-error unit tests (constructors/status/messages)
        └── lavalink-server integration tests (router/oneshot, read-only contract)
```

The integration tests use captured G1 bodies as fixtures for stable fields and
assert semantic JSON for volatile fields (`timestamp`, `uptime`, memory, CPU,
session IDs, dates). They do not start the oracle and do not modify evidence.

## Future graph additions

```text
lavalink-session -> lavalink-protocol, lavalink-config, lavalink-error, lavalink-server
lavalink-audio   -> lavalink-protocol (trait only); concrete codec isolated behind the trait
lavalink-voice   -> lavalink-session, lavalink-audio (only after explicit approval)
lavalink-source -> lavalink-protocol, lavalink-audio (source-specific adapters)
```

No future crate may depend on the Kotlin reference implementation at runtime.
