# Protocol Compatibility

## Scope

This document covers the externally observable contract established by the
G1 captures and the pinned 4.3.0 source. The first Rust slice implements the
read-only subset: authentication, `/version`, `/v4/info`, `/v4/stats`,
route planner, disabled-source `/v4/loadtracks`, decode validation, stub
routes, 404/405 behavior and headers.

Sessions, players, WebSocket lifecycle, encoded-track decoding, voice and source
loading are deferred. Their observed behavior is recorded here and in
`COMPATIBILITY_EXCEPTIONS.md` so the next slices do not silently invent it.

## Transport and authentication

- HTTP is the REST transport; WebSocket is `/v4/websocket` (deferred).
- The server binds loopback by default. The oracle is `127.0.0.1:23334`; this
  project defaults to `127.0.0.1:23335` to avoid touching it.
- Authentication is the raw `Authorization` header compared for exact equality
  with the configured password. There is no `Bearer ` prefix. A `Bearer` value,
  an empty value, a wrong value or a missing value is not accepted.
- Missing header: `401 Unauthorized`, empty body.
- Present but different/empty/Bearer: `403 Forbidden`, empty body.
- `/error` is exempt from the REST authorization interceptor in the reference.
  The first slice has no `/error` route; this is recorded for completeness.
- Every response, including 401/403/404/405, carries `Lavalink-Api-Version: 4`.
  HTTP header names are case-insensitive; tests use case-insensitive lookup.

## Endpoint matrix

| Method | Path | Auth | Observed/reference behavior | First slice |
|---|---|---|---|---|
| GET | `/version` | required | `200`, plain text `4.3.0` | Implemented |
| GET | `/v4/info` | required | `200` JSON compatibility profile (see below) | Implemented |
| GET | `/v4/stats` | required | `200` JSON; `frameStats: null`; players/playing counts; uptime; memory/cpu | Implemented with zero players |
| GET | `/v4/routeplanner/status` | required | `204 No Content`, empty body when no route planner | Implemented |
| POST | `/v4/routeplanner/free/all` | required | `500` envelope `Can't access disabled route planner` when planner disabled | Implemented |
| POST | `/v4/routeplanner/free/address` | required | Malformed JSON -> `400 Bad Request`; valid address deferred | Malformed implemented; valid deferred |
| GET | `/v4/loadtracks` | required | Missing `identifier` -> `400 Required parameter 'identifier' is not present.`; with all sources disabled -> `200 {"loadType":"empty","data":null}` | Implemented for disabled sources |
| GET | `/v4/decodetrack` | required | Missing both params -> `400 No track to decode provided`; invalid base64 -> `500` with captured Java IllegalArgumentException message; valid base64 deferred | Error paths implemented; valid deferred (501) |
| POST | `/v4/decodetracks` | required | Malformed/no body/wrong types -> `400 Bad Request`; empty array -> `400 No tracks to decode provided`; valid non-empty deferred | Error paths implemented; valid deferred (501) |
| GET | `/` | required | `200`, empty body, old websocket stub warning logged server-side | Implemented |
| GET | `/v3/websocket` | required | `200`, empty body, old websocket stub warning logged server-side | Implemented |
| GET | `/metrics` | required | `404 No endpoint GET /metrics.` when metrics disabled | Implemented |
| any | unknown path | required | `404 No endpoint {METHOD} {path}.` | Implemented |
| wrong | known path | required | `405 Method '{METHOD}' is not supported.` with `Allow` where observed | Implemented |

Route planner `/free/address` with valid JSON is not captured. The reference
source delegates to the route planner; with no planner it would be a disabled-planner
500. The first slice returns 500 for any syntactically valid JSON, but this valid-input
case is recorded as deferred/UNRESOLVED, not a proven compatibility claim.

## `/version`

Plain text, not JSON:

```text
4.3.0
```

The reference returns the application version string from `AppInfo`. The Rust
slice uses the same compatibility constant.

## `/v4/info`

The captured 4.3.0 body (R04) is:

```json
{"version":{"semver":"4.3.0","major":4,"minor":3,"patch":0,"preRelease":""},"buildTime":1797034288266,"git":{"branch":"HEAD","commit":"cb2b3b4","commitTime":1797032839000},"jvm":"17.0.21.1","lavaplayer":"2.2.7","sourceManagers":[],"filters":["volume","equalizer","karaoke","timescale","tremolo","vibrato","distortion","rotation","channelMix","lowPass"],"plugins":[]}
```

Field notes:

- `version.preRelease` is an empty string, not omitted.
- `git.commit` is the abbreviated commit `cb2b3b4`; `git.commitTime` is
  `1797032839000` (milliseconds).
- `buildTime` is `1797034288266` (milliseconds).
- `jvm` is `17.0.21.1` and `lavaplayer` is `2.2.7` in the oracle profile. The
  Rust runtime has no JVM; these are compatibility profile constants, not claims
  about the Rust process.
- `sourceManagers` and `plugins` are empty in the captured profile. With plugins
  or source managers enabled, the arrays would contain their manifests; that is
  deferred.
- Filter order is significant to the captured profile and is preserved as listed.

The Rust server builds this object from a compatibility profile. The constants
are documented in `DECISION_LOG.md` and are not presented as dynamic Rust runtime
facts.

## `/v4/stats`

Captured shape (R05/P13), with volatile values replaced by `<...>`:

```json
{"frameStats":null,"players":0,"playingPlayers":0,"uptime":2643243,"memory":{"free":28355744,"used":52384608,"allocated":80740352,"reservable":2086666240},"cpu":{"cores":4,"systemLoad":0.0,"lavalinkLoad":0.0}}
```

- `frameStats` is explicitly `null` for the REST endpoint because no socket
  context is supplied. The source only computes frame stats when a `SocketContext`
  with usable player counters is present.
- `players` and `playingPlayers` are counts across socket contexts. The first
  slice has no sessions/players, so both are `0`.
- `uptime` is milliseconds since process start.
- `memory` has `free`, `used`, `allocated`, `reservable` in bytes.
- `cpu` has `cores`, `systemLoad`, `lavalinkLoad` as fractions.
- Exact memory/CPU values are volatile and must not be asserted as fixed. The
  test asserts presence, types and non-negative values, plus `frameStats: null`.

## Route planner

- `/v4/routeplanner/status` returns `204` with an empty body when no route
  planner is configured. It is not a JSON object.
- `/v4/routeplanner/free/all` with no planner returns `500` with the envelope
  message `Can't access disabled route planner`.
- `/v4/routeplanner/free/address` with malformed JSON returns `400 Bad Request`
  before route planner logic. Valid input is deferred; the disabled-planner path
  is expected to be 500 but is not a captured valid-input case.

## `/v4/loadtracks`

With all source managers disabled, the reference returns:

```json
{"loadType":"empty","data":null}
```

for identifiers such as `ytsearch:test` and an HTTP URL. This is observed in
R06/R07 and CODEC-04. It is not a successful track result.

Missing `identifier` returns `400` with message
`Required parameter 'identifier' is not present.`.

When source managers are enabled, the first slice does not implement source
loading. It returns an explicit deferred/501 response; that path is
UNRESOLVED/BLOCKED for compatibility until real source fixtures exist.

## `/v4/decodetrack` and `/v4/decodetracks`

The encoded track payload is opaque base64 in the protocol. This project does
not assert or invent its byte layout.

- `/v4/decodetrack` with neither `encodedTrack` nor `track` returns `400` with
  `No track to decode provided`.
- `/v4/decodetrack?encodedTrack=notbase64` returns `500` with the captured
  envelope message:
  `Request processing failed: java.lang.IllegalArgumentException: Last unit does not have enough valid bits`.
  This is the captured invalid-base64 fixture. Other invalid base64 strings are
  not asserted.
- `/v4/decodetracks` with malformed JSON, no body or wrong element types returns
  `400 Bad Request`.
- `/v4/decodetracks` with an empty array returns `400 No tracks to decode provided`.
- Valid non-empty encoded arrays are deferred. The first slice returns `501 Not
  Implemented` with a clear deferred message; this is a known gap, not a
  compatibility claim.

The Java reference decodes using Lavaplayer 2.2.7. Exact encoding/decoding,
cross-runtime fixtures and codec parity remain BLOCKED/UNRESOLVED.

## Errors

Envelope errors have this shape:

```json
{"timestamp":1797319711254,"status":500,"error":"Internal Server Error","message":"Request processing failed: java.lang.IllegalArgumentException: Last unit does not have enough valid bits","path":"/v4/decodetrack"}
```

Fields:

- `timestamp`: Unix milliseconds, generated per request; volatile.
- `status`: HTTP status.
- `error`: canonical reason phrase (`Bad Request`, `Not Found`,
  `Method Not Allowed`, `Internal Server Error`, `Not Implemented`).
- `message`: handler-specific text.
- `path`: request path without query string.

Observed messages:

| Case | Status | Message |
|---|---:|---|
| Unknown route | 404 | `No endpoint GET /does-not-exist.` |
| `/metrics` disabled | 404 | `No endpoint GET /metrics.` |
| Wrong method on `/v4/info` | 405 | `Method 'PUT' is not supported.` |
| Missing loadtracks identifier | 400 | `Required parameter 'identifier' is not present.` |
| Missing decodetrack params | 400 | `No track to decode provided` |
| Empty decodetracks array | 400 | `No tracks to decode provided` |
| Malformed/empty/wrong-type decodetracks body | 400 | `Bad Request` |
| Disabled route planner free/all | 500 | `Can't access disabled route planner` |
| Invalid decodetrack base64 | 500 | captured Java IllegalArgumentException text |
| Valid base64 decode deferred | 501 | deferred message |

401/403 auth failures have empty bodies, not envelopes.

## 405 and Allow

The captured 405 for `PUT /v4/info` includes:

```text
HTTP/1.1 405 Method Not Allowed
Allow: GET
Content-Type: application/json
Lavalink-Api-Version: 4
```

Body:

```json
{"timestamp":1797319712328,"status":405,"error":"Method Not Allowed","message":"Method 'PUT' is not supported.","path":"/v4/info"}
```

The first slice sets `Allow` from a path/method table. HEAD is treated with GET
where the reference does; exact HEAD behavior for every path is covered by the
test matrix.

## WebSocket contract (deferred, recorded for the next slice)

The reference WebSocket behavior is not implemented in the first slice. Source
and G1 evidence establish the following for the next slice:

- Endpoint `GET /v4/websocket`; handshake requires the same raw `Authorization`
  password and a non-missing/non-zero numeric `User-Id`.
- Missing/empty/zero `User-Id` -> HTTP `400` with empty body.
- Non-numeric `User-Id` -> HTTP `101`, then the socket closes with `1011`
  (internal error) because `toLong()` throws after the handshake. W04 captures
  received/sent 1011.
- Successful handshake -> `101` with `Session-Resumed: false/true`,
  `Lavalink-Api-Version: 4`, and a `ready` event (`resumed:false` for a new
  session, `resumed:true` for a resume) followed by periodic `stats`.
- Inbound WebSocket text is ignored with a warning; Lavalink v4 uses REST.
- Resume requires the session to be resumable (PATCH `{"resuming":true}`) and
  the old connection to close; the server stores the context for a default
  60-second timeout. A resumed connection sends `ready` with `resumed:true`,
  replays queued events and sends player updates.
- Close/timeout/shutdown behavior and exact ordering are timing-sensitive; tests
  should assert required events and presence, not a fixed interleaving.

These are recorded as deferred. The first slice has no `/v4/websocket` handler;
requests should be covered by the next slice, not silently treated as compatible.

## Codec contract (deferred)

- Encoded tracks are opaque base64 strings in JSON.
- The Rust implementation must not invent a codec or fixture.
- `/v4/decodetrack` and `/v4/decodetracks` validation/error behavior is testable
  without a codec; valid decode is BLOCKED until a real Lavaplayer 2.2.7 corpus
  and cross-runtime tests exist.
- `CODEC-05` remains BLOCKED. No codec parity claim is made.

## Classification summary

| Area | Classification | Notes |
|---|---|---|
| Auth 401/403, headers, `/version`, `/v4/info`, `/v4/stats` shape | PRESERVE | First slice implemented |
| Route planner 204/500 and malformed address 400 | PRESERVE | First slice implemented |
| Loadtracks disabled-source empty result and missing parameter 400 | PRESERVE | First slice implemented |
| Decode missing/empty/malformed/wrong-type 400s and invalid-base64 500 | PRESERVE (observed; normative intent unresolved for invalid base64) | First slice implements captured cases |
| Valid decode, valid route planner address, sources enabled | UNRESOLVED/BLOCKED | Deferred; 501 documented |
| Sessions/players/WebSocket/resume/voice | UNRESOLVED/deferred | Next slices |
| Real-track noReplace, codec parity | BLOCKED/UNRESOLVED | No safe corpus/fixtures |
