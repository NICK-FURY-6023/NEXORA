# Test matrix — read-only slice + Slice 2 sessions/players

Scope: the Rust read-only slice and the Slice 2 in-memory sessions/players
REST slice in `F:\Lavalink-Rust`.
Evidence: 23334 normalized captures `20261215T073027Z` unless noted;
23334 `20261215T073017Z` P01–P15 + P17–P20 (P16 is 23333-only/provisional), `20261215T073412Z` resume flow;
23333 `run-8` for CODEC/error-path context.
Statuses: `PASS` = implemented and verified by a Rust test and/or live
differential; `DEFERRED` = not implemented; `UNRESOLVED` = insufficient
evidence or valid-input not captured; `BLOCKED` = requires a safe corpus/
approval. `INFERRED` = implementation choice from source/dependency behavior,
not oracle-observed.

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

## Sessions/players (23334 P01–P15 + P17–P20; 23333 REST-09..18; REST-16 provisional)

| ID | Endpoint/event | Reference observation | Rust test / live differential | Status |
|---|---|---|---|---|
| P01 | `GET /v4/sessions/{id}/players` empty | 200 `[]` | `player_create_get_delete_and_list` (empty list after delete) | PASS |
| P02 | `GET` unknown player | 404 `Player not found` | `player_unknown_session_and_guild`; `player_destroy_unknown_guild_keeps_existing` | PASS |
| P03 | `PATCH` create volume 50 | 200 player, volume 50, defaults | `player_create_get_delete_and_list` | PASS |
| P04 | `GET` stable media side effect | 200 stable body; placeholder created | `media_connection_side_effect_on_patch_and_get` (internal placeholder count 1) | PASS (placeholder model; external voice UNRESOLVED) |
| P05/P06 | volume/pause/filters PATCH | 200 with new state | `player_update_pause_position_and_filters`; `player_disabled_filter_returns_400` | PASS |
| P07 | unknown JSON fields ignored | 200, state preserved | `player_malformed_json_and_unknown_fields` (unknown field ignored; malformed 400) | PASS |
| P08 | malformed JSON | 400 `Bad Request` | `player_malformed_json_and_unknown_fields` | PASS |
| P09 | `endTime` 0 | 400 `End time must be greater than 0` | `player_track_block_and_validation` | PASS |
| P10 | valid voice object, no voice server | 500 `Failed to connect to voice server` | `media_connection_side_effect_on_patch_and_get` | PASS (VoiceNotImplemented abstraction; real voice UNRESOLVED) |
| P11 | GET after failed voice PATCH | 200 empty voice, prior volume/filters; placeholder restored | `media_connection_side_effect_on_patch_and_get` | PASS (placeholder model; external voice UNRESOLVED) |
| P12 | session PATCH `{"timeout":60}` | 200 `{"resuming":false,"timeout":60}` | `session_patch_omissible_and_errors` | PASS |
| P13 | stats with one player | 200, players 1, playingPlayers 0 | `stats_counts_players_and_playing` | PASS |
| P14 | `DELETE` player | 204 empty | `player_create_get_delete_and_list` | PASS |
| P15 | `GET` unknown player in existing session | 404 `Player not found` | `player_unknown_session_and_guild` | PASS |
| REST-16 (23333, provisional) | noTrack noReplace with no track | 23333 REST-16 artifact; no clean 23334 P16 capture | `player_track_block_and_no_replace_without_track` | PASS provisional/source-derived; noTrack negative control, full-track noReplace BLOCKED |
| P17 | session PATCH invalid timeout 0 | 400 `Timeout must be greater than 0` | `session_patch_omissible_and_errors` | PASS |
| P18 | concurrent player updates | last successful write wins; values in range | `concurrent_player_updates` | PASS |
| P19 | shutdown clears players | 0 players after shutdown | `session_shutdown_clears_players` | PASS |
| P20 | session expiry destroys players | 404 after expiry; stats 0 | `session_expiry_after_resumable_pause` | PASS |
| REST-09..18 | 23333 player/session routes | overlapping R12–R16/P01–P15 + P17–P20; REST-16 provisional | Covered by the same integration tests | PASS/PARTIAL — see contract for exact route coverage; some 23333 cases are not separately captured. |

## WebSocket (23334 W01–W09; 23333 WS-01..12; resume_flow)

Slice 3 preparation (revised 2026-12-16 after
`docs/reviews/slice3-hermes-independent-review.md`): evidence classified in
`WEBSOCKET_CONTRACT.md`; planned tests WT-01..WT-28 in
`WEBSOCKET_TEST_PLAN.md`. Implementation is DEFERRED until human approval; no
Rust WS code or dependency exists.

| ID | Event/handshake | Reference observation (evidence) | Rust status |
|---|---|---|---|
| W01 / WS-01 | wrong password | 401 empty, `lavalink-api-version: 4`, no `session-resumed` (RUNTIME) | DEFERRED (WT-01/WT-02) |
| W02 | missing/empty User-Id | 400 empty (RUNTIME) | DEFERRED (WT-03) |
| W03 | User-Id `0` | 400 empty (RUNTIME) | DEFERRED (WT-04) |
| W04 / WS-03 | non-numeric User-Id | 101, then close 1011, no ready (RUNTIME W04; reason text UNRESOLVED) | DEFERRED (WT-05) |
| W05 / WS-12 / WS-04 | new session | 101, `session-resumed: false`, `ready{resumed:false}`, immediate `stats{frameStats:null}` (RUNTIME); ready-first enforced by design, stress-tested | DEFERRED (WT-06) |
| W06 / WS-10 | invalid/inbound text | text ignored, no close, no reply besides stats (RUNTIME) | DEFERRED (WT-13 revised: seeded-track playerUpdate liveness; binary/oversized remain UNRESOLVED) |
| W07 / WS-06 | reconnect without resume | new session id (RUNTIME) | DEFERRED (WT-07) |
| W08 | Session-Id without resuming enabled | 101, `session-resumed:false`, new id (RUNTIME; not resume evidence) | DEFERRED (WT-08) |
| W09 | unknown Session-Id | 101, `session-resumed:false`, new session (RUNTIME; not resume evidence) | DEFERRED (WT-09) |
| WS-07 / resume_flow | resume success | PATCH `resuming:true` -> close -> reconnect with `Session-Id` -> 101 `session-resumed:true`, `ready{resumed:true,same id}` (RUNTIME) | DEFERRED (WT-10/11); header decided by atomic pre-upgrade reservation (D-030); reference simultaneous-race header NEEDS EVIDENCE |
| WS-08 | resume timeout | `timeout:1` -> reconnect after expiry -> 101, new id, `resumed:false` (RUNTIME) | DEFERRED (WT-12) |
| WS-05 / WS-11 | client close 1000/1001 | client-initiated close accepted (RUNTIME; not server close) | DEFERRED |
| WS-09 | event ordering | `ready, playerUpdate, stats` in one run (RUNTIME; ordering nondeterministic) | DEFERRED (WT-19 presence + pause suppression) |
| shutdown | server close 1001 on shutdown | SOURCE only (`ShutdownHandler`); no runtime capture | DEFERRED (WT-20 revised: seeded player + cleanup; RUNTIME VERIFICATION REQUIRED) |

Planned store/WS lifecycle tests (all DEFERRED until approval; details in
`WEBSOCKET_TEST_PLAN.md`):

| ID | Coverage | Finding |
|---|---|---|
| WT-16 | **retired** — replaced by WT-25/WT-26 | F-08 |
| WT-21 | **retired** — replaced by WT-27 | F-02/F-09 |
| WT-22 | REST PATCH timeout <= 0 — Slice 2 regression, not WS coverage | — |
| WT-23 | REST PATCH while resumable returns 404; original expiry timer not re-armed | DEF-01 |
| WT-24 | REST PATCH while resumable returns 404; session stays resumable; resume retains players | DEF-01 |
| WT-25 | deterministic stale/duplicate close is a no-op for a newer owner | F-03/F-08 |
| WT-26 | close-vs-resume atomicity and concurrent claims (serial-order enumeration + barrier stress) | F-03/F-04 |
| WT-27 | REST and WS stats count live sessions only; pause/resume transitions | F-02 |
| WT-28 | session id `^[a-z0-9]{16}$`, uniqueness, no uppercase, concurrent creation | F-11 |
| WT-38 | DEF-06F session cardinality limits, no eviction, claimed retention, release, concurrent boundary | DEF-06F |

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
- Slice 2 sessions/players: 29 `session_player` integration tests plus 2 `session_store` unit tests (31 total). They cover P01–P15, P17–P20, media placeholders, concurrency, shutdown/expiry, stats, filter defaults/null semantics, unknown-session 404 precedence, and the 501 volume/filter order; REST-16 is a provisional negative control, full-track real-encoded noReplace remains BLOCKED.
- Slice 3 implementation (2026-12-17): WT-01..WT-28 implemented across 23 `websocket_slice3` integration tests, 8 `websocket_store` tests, and 4 `ws` unit tests. WT-16 and WT-21 remain retired. Live differential against an isolated oracle on 23336 matched 27/27 handshake/lifecycle cases. Binary-frame 1003 is a deliberate hardening deviation; slow-client and writer-queue overflow closes have unit-level coverage only; replay queue has no producer in Slice 3.
- Deferred: valid codec, valid route planner address, voice/audio, plugins, concurrency/soak.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace`, `cargo test --workspace` pass (92 tests).
- No test is reported as passing unless it ran; no complete-compatibility claim is made.

- Slice 3 defect-correction milestone (2026-12-17): DEF-01/02/03/06 fixed; WT-29 REST live-only access, WT-30 REST position/filter `playerUpdate` (trackless filters; tracked position only), WT-31 resume frames (ready, retained players incl. trackless, no immediate stats), WT-32 stale sender rejection, WT-33 claim lapse/failed commit, WT-34 config bounds, WT-35 auth map pruning/cardinality, WT-36 concurrent byte-budget; WT-28 format/concurrency unchanged. DEF-07 (CSPRNG) pending dependency approval; no Cargo file changed.


- Slice 3 follow-up (2026-12-17): WT-37 REST timeout bound (0, 86401,
  i64::MAX rejected; 86400 accepted) and expiry/claim timer cancellation
  verified in `session_player::session_patch_omissible_and_errors` and
  `session_store::tests::expiry_and_claim_timers_are_cancelled_and_huge_timeout_is_bounded`.

- DEF-07A/QA-3 (2026-12-18): WT-30b noReplace nested track selector; unit
  tests for session ID shape/rejection sampling/entropy failure/collision
  exhaustion; WT-28 concurrency. Total 109 tests.

- DEF-06F (2026-12-18): configurable total/resumable session cardinality
  (`LAVALINK_WS_MAX_SESSIONS`, `LAVALINK_WS_MAX_RESUMABLE_SESSIONS`);
  atomically enforced in the store; `Claimed` counts against the retained
  budget; no evictions; capacity releases on removal/expiry/shutdown. Store
  and websocket_store coverage added; new sessions over total capacity fail
  closed after the 101 with close `1008`; `create_with_id` rejects capacity;
  CSPRNG collision/entropy seams now externally testable (`wt28_entropy_...`,
  `wt28_bounded_collision_...`). WT-38 coverage is mapped to the DEF-06F
  capacity tests; new-session 503 parity remains a separate integration
  question. Executed WT-38 tests:
  `wt38_capacity_exhaustion_rejects_close_without_eviction`,
  `wt38_concurrent_creation_respects_total_session_boundary`, and
  `wt38_resumable_capacity_preserves_live_without_eviction`.

- DEF-06F integration (2026-12-19): 113 tests pass (config 2, server unit 15,
  api_parity 10, rest_compat 18, session_player 29, websocket_slice3 29,
  websocket_store 10). Codex artifact reviewed; public test seams reverted to
  private; concurrent test uses public APIs. WS close 1008 not driven E2E.

- DEF-06F/QA-3 reconciliation (2026-12-19): WT-30c failed replacements leave
  track/position/volume/filters unchanged and emit no event; WT-30b checks
  filters; WT-38 WS close 1008 without eviction; DetachOutcome policy unit
  test. Total 116 tests, all passing.

