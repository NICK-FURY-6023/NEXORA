# Test matrix — first read-only slice

Scope: the Rust read-only slice in `F:\Lavalink-Rust`.
Evidence: 23334 normalized captures `20261215T073027Z` unless noted; 23333 `run-8` for CODEC/error-path context.
Statuses: `PASS` = implemented and verified by a Rust test and/or live differential; `DEFERRED` = not implemented in this slice; `UNRESOLVED` = insufficient evidence or valid-input not captured; `BLOCKED` = requires a safe corpus/approval.

Volatile fields (`timestamp`, `uptime`, memory, CPU, session IDs, dates) are shape-checked or excluded, never exact-valued.

## HTTP read-only contract (23334 R01–R30)

| ID | Endpoint/event | Observed reference | Rust test / live differential | Status |
|---|---|---|---|---|
| R01 | `GET /version` no auth | 401 empty | `version_requires_exact_bearer`; `missing_auth_is_401_empty`; live R01 | PASS |
| R02 | `GET /version` wrong auth | 403 empty | `wrong_and_bearer_auth_are_403_empty`; live R02 | PASS |
| R03 | `GET /version` exact auth | 200 `4.3.0`, `text/plain;charset=ISO-8859-1` | `version_requires_exact_bearer`; `version_is_plain_text_latin1`; live R03 | PASS |
| R04 | `GET /v4/info` | 200 exact profile/filters | `info_matches_reference_shape`; `info_matches_captured_profile`; live R04 | PASS |
| R05 | `GET /v4/stats` | 200, `frameStats:null`, 0 players | `stats_has_reference_shape`; `stats_has_captured_shape`; live R05 (volatile excluded) | PASS |
| R06 | `GET /v4/loadtracks?identifier=ytsearch:test` with sources off | 200 `{"loadType":"empty","data":null}` | `loadtracks_contract`; `loadtracks_disabled_sources_empty`; live R06 | PASS |
| R07 | `GET /v4/loadtracks` URL with sources off | 200 empty | `loadtracks_contract` URL case; live R07 | PASS |
| R08 | `GET /v4/decodetrack?encodedTrack=notbase64` | 500 exact Java message | `decodetrack_contract`; `decodetrack_invalid_base64_500`; live R08 | PASS |
| R09 | `POST /v4/decodetracks` malformed JSON | 400 `Bad Request` | `decodetracks_contract` malformed; `decodetracks_malformed_400`; live R09 | PASS |
| R10 | `POST /v4/decodetracks` `[]` | 400 `No tracks to decode provided` | `decodetracks_contract`; `decodetracks_empty_array_400`; live R10 | PASS |
| R11 | `POST /v4/decodetracks` wrong types | 400 `Bad Request` | `decodetracks_contract` wrong types; live R11 | PASS |
| R12 | `GET /v4/sessions/{id}/players` | session/player behavior | none | DEFERRED |
| R13 | `PATCH /v4/sessions/{id}` | session update 200 JSON | none | DEFERRED |
| R14 | `GET /v4/sessions/{id}/players/{guild}` | player GET/side effect | none | DEFERRED/UNRESOLVED |
| R15 | `PATCH /v4/sessions/{id}/players/{guild}` | 200 JSON, media side effect | none | DEFERRED/UNRESOLVED |
| R16 | `DELETE /v4/sessions/{id}/players/{guild}` | 204 | none | DEFERRED |
| R17 | `GET /v4/routeplanner/status` | 204 empty | `routeplanner_endpoints_match_reference`; `routeplanner_status_is_204_empty`; live R17 | PASS |
| R18 | `POST /v4/routeplanner/free/all` | 500 disabled planner | same; `routeplanner_free_all_500`; live R18 | PASS |
| R19 | `POST /v4/routeplanner/free/address` malformed | 400 `Bad Request` | `routeplanner_free_address_malformed_is_400`; live R19 | PASS |
| R20 | `GET /` | 200 empty | `root_and_old_websocket_are_200_empty`; live R20 | PASS |
| R21 | `GET /does-not-exist` | 404 `No endpoint GET ...` | `unknown_route_and_method`; `disabled_metrics_and_unknown_route_are_404`; live R21 | PASS |
| R22 | `PUT /v4/info` | 405, `Allow: GET`, message | `unknown_route_and_method`; `wrong_method_is_405_with_allow`; live R22 | PASS |
| R23 | `GET /v3/websocket` | 200 empty | `root_and_old_websocket_are_200_empty`; live R23 | PASS |
| R24 | `GET /metrics` disabled | 404 `No endpoint GET /metrics.` | `disabled_metrics_and_unknown_route_are_404` | PASS |
| R25 | `GET /v4/loadtracks` missing identifier | 400 exact message | `loadtracks_contract`; `loadtracks_missing_identifier_400`; live R25 | PASS |
| R26 | `GET /v4/decodetrack` missing param | 400 `No track to decode provided` | `decodetrack_contract`; `decodetrack_missing_400`; live R26 | PASS |
| R27 | `POST /v4/decodetracks` no body | 400 `Bad Request` | `decodetracks_contract` no body; live R27 | PASS |
| R28 | `GET /version` Bearer auth | 403 empty | `version_requires_exact_bearer`; live R28 | PASS |
| R29 | `GET /version` empty auth | 403 empty | `wrong_and_bearer_auth_are_403_empty`; live R29 | PASS |
| R30 | `HEAD /v4/info` | 200 empty, JSON content type | `head_info_has_empty_body`; `head_info_is_200_empty_json`; live R30 | PASS |

## Sessions/players (23334 P01–P16; 23333 REST-09..18)

| ID | Endpoint/event | Status | Notes |
|---|---|---|---|
| P01–P16 | Player/session GET/PATCH/DELETE, stats with player, voice, side effects | DEFERRED/UNRESOLVED | No session/player store or media-connection model in this slice. P04 GET side effect and P11 voice-failure bodies are not implemented; do not fake them. |
| REST-09..18 | 23333 player/session routes | DEFERRED | Same reason; some overlap with R12–R16 above. |

## WebSocket (23334 W01–W09; 23333 WS-01..12)

| ID | Event/handshake | Status | Notes |
|---|---|---|---|
| W01–W09 | WS auth, missing/zero/nonnumeric User-Id, ready, invalid frame, reconnect/resume | DEFERRED/UNRESOLVED | No WebSocket implementation. W04 (nonnumeric User-Id → 101 then 1011) is a preserved quirk for the WS slice; W08/W09 in the 54 matrix are not valid resume evidence. |
| WS-01..12 (run-8) | WS lifecycle/resume/close/events | DEFERRED | Run-8 WS-07/08/09 PASS for the oracle; Rust not implemented. |

## Codec / loadtracks edge cases (run-8 CODEC-01..05)

| ID | Case | Reference observation | Rust status |
|---|---|---|---|
| CODEC-01 | `/v4/decodetrack` missing | 400 PASS | PASS (R26/decodetrack missing) |
| CODEC-02 | `/v4/decodetrack` invalid base64 | 500 observed, expected null → UNVERIFIED in run-8 | PASS for captured fixture via R08; exact message preserved |
| CODEC-03 | `/v4/decodetracks` empty | 400 PASS | PASS (R10/decodetracks empty) |
| CODEC-04 | `/v4/loadtracks` no sources | 200 observed, expected null → UNVERIFIED in run-8 | PASS for disabled-source behavior via R06/R07 |
| CODEC-05 | Full codec parity | BLOCKED | BLOCKED/UNRESOLVED — no safe corpus; valid decode returns 501 deferred |

## Coverage summary

- Implemented/verified read-only HTTP cases: 22/22 live differential cases, plus 28 Rust integration tests (10 `api_parity`, 18 `rest_compat`).
- Deferred: sessions/players, WebSocket, valid codec, valid route planner address, voice/audio, plugins, concurrency/soak.
- No test is reported as passing unless it ran; no complete-compatibility claim is made.
