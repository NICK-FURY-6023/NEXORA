# Initial Rust Crate Map

## Current crates

| Crate | Responsibility | Key public items | Dependencies | Status |
|---|---|---|---|---|
| `lavalink-protocol` | Wire DTOs and serialization for the first slice | `Version`, `Git`, `Info`, `Plugin`, `Stats`, `Memory`, `Cpu`, `FrameStats`, `LoadResult`, `EncodedTracks`, `ErrorResponse` | `serde`, `serde_json` | Implemented |
| `lavalink-config` | Environment configuration and defaults | `Config` | std only | Implemented |
| `lavalink-error` | API error model and constructors | `ApiError` | std only | Implemented |
| `lavalink-server` | Axum/Tokio HTTP router, auth, headers, read-only handlers, integration tests | `app::router`, `auth`, `headers`, handlers, `AppState` | axum, tokio, serde, serde_json, base64, tracing, tracing-subscriber, sysinfo; dev tower/http-body-util | Implemented slice 1 |

## Planned crates

| Crate | Responsibility | Why it is separate | Status |
|---|---|---|---|
| `lavalink-audio` | Encoded-track codec trait and future implementations | Keeps byte-level codec work isolated from REST/session and prevents accidental codec parity claims | Not created; Phase C |
| `lavalink-session` | Session, WebSocket connection and player lifecycle | Connection state, resume timers and write ordering are distinct from transport/routing | Not created; Phase B later |
| `lavalink-voice` | Koe-equivalent voice/media connection model | Voice/UDP/DAVE/Opus are a separate trust and platform boundary | Not created; explicitly deferred |
| `lavalink-source` | Source manager/load-result adapters | Source integrations are plugin/source-specific and must not leak into core protocol | Not created; deferred |

## Module map inside `lavalink-server`

| Module | Responsibility |
|---|---|
| `main` | Parse config, initialize tracing, bind TCP, serve with graceful shutdown |
| `router` | Route table, method-not-allowed handler, fallback 404, middleware ordering |
| `auth` | Bearer authentication middleware; 401 missing, 403 wrong/empty, empty bodies |
| `headers` | Add `Lavalink-Api-Version: 4` to every response |
| `handlers` | Read-only REST handlers and deferred codec/load-source paths |
| `state` | Shared immutable app state and start time |
| `tests/read_only_contract.rs` | Differential contract tests derived from captured G1 evidence |

## Interface rules

- Crates communicate through public types and traits, not private globals.
- `lavalink-protocol` must remain usable without the server or axum.
- `lavalink-error` must remain usable without axum; the server owns HTTP mapping.
- Handlers must not encode audio or call a source manager. Those paths return an
  explicit deferred/501 response until the codec/source slice is approved.
- The first slice has no session/player store. Any future store must be additive
  and must preserve the observed GET/PATCH media-connection side effect or record
  a documented exception.

## Boundary risks

- Putting codec details in the protocol crate would make REST validation depend
  on audio formats; avoid that.
- Putting auth in every handler would duplicate rules and risk drift; middleware
  is the single policy point.
- Putting `/v4/info` constants in the protocol crate would make the protocol
  library claim a specific server build; keep the profile in the server/config.
- Letting the first slice implement player GET/PATCH without the media-connection
  side effect would silently change observable voice/gateway behavior; defer it.
