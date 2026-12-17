# WebSocket State Machine (proposed, Slice 3)

Status: **proposal / architecture review** — not implemented. Revised
**2026-12-16** after `docs/reviews/slice3-hermes-independent-review.md`
(F-03/F-04/F-06/F-10). See `WEBSOCKET_CONTRACT.md` for evidence classes and
wire shapes.

## Data model (replaces the Slice 2 single-state entry — F-01/F-02/F-03)

`SessionStore` keeps one map, one mutex, and an explicit state enum. Every
lifecycle change is one atomic transition under that mutex.

```rust
enum SessionState {
    Live { owner: ConnId },                      // connection owns the socket
    Claimed { connection: ConnId },              // pre-upgrade reservation
    Resumable { generation: u64 },               // socket closed, timer armed
}

struct SessionEntry {
    user_id: i64,
    client_name: Option<String>,
    resumable: bool,          // metadata only, set by REST PATCH
    resume_timeout: u64,      // metadata only
    state: SessionState,
    players: HashMap<u64, PlayerData>,
    media_connections: HashSet<u64>,
}

type ConnId = u64; // monotonic, allocated at handshake entry (before 101)
```

- `Live` sessions are the **only** sessions counted by REST `/v4/stats` and the
  WS `stats` frame (F-02). `Claimed` and `Resumable` are excluded.
- `ready` is emitted only after a session is `Live`; a non-numeric `User-Id`
  connection never becomes `Live` and closes 1011 without `ready` (F-05).
- `generation` guards expiry timers; it is bumped on every transition out of
  `Resumable` and when a timer is (re)armed.

## Store API (replaces `patch_session`/`pause`/`resume`)

| Operation | Semantics |
|---|---|
| `create(user_id, client_name, conn)` | insert `Live { owner: conn }` with a fresh 16-char `[a-z0-9]` id |
| `patch_session_metadata(id, resuming, timeout)` | resolve in **any** state; assign `resumable`/`resume_timeout` only. Never changes state, owner, generation, or timers. Source field order: `resuming` before `timeout` validation (combined invalid body -> 400 after `resuming` was assigned). |
| `detach(id, conn)` | `Live{owner == conn}`: `resumable` true -> `Resumable { generation + 1 }` + arm timer `resume_timeout`; else remove the session. Any other state or a different owner: **no-op** (stale/duplicate close — F-03). Returns the outcome so the caller stops that connection's tasks. |
| `reserve_resume(id, conn) -> bool` | `Resumable` -> `Claimed { connection: conn }`, generation + 1 (invalidates the armed expiry timer), spawn claim-lapse guard. Anything else: `false`. This boolean is the `session-resumed` header. |
| `commit_resume(id, conn)` | `Claimed{connection == conn}` -> `Live { owner: conn }`; returns the players snapshot for the post-`ready` updates. No-op on any other state. |
| `rollback_resume(id, conn)` | `Claimed{connection == conn}` -> `Resumable`, generation + 1, **re-arm** `resume_timeout` from now. Used when the upgrade fails after the claim. |
| `lapse_claim(id, conn, generation)` | `Claimed{connection == conn}` older than the claim-lapse window -> `Resumable` + re-arm timer. Bounds the reservation if the upgrade never commits (proposed 10 s; hardening, requires approval). |
| `expire(id, generation)` | `Resumable` with matching generation -> remove. |
| `stats_live() -> (players, playingPlayers)` | iterate `Live` only. |
| `seed_player_track(..)` (doc-hidden test seam, like `create_with_id`, D-023) | inserts a synthetic track for WT-13/15/19/27; never exposed on a route |

There is no `pause`/`resume` pair and no `patch_session` state mutation; the
Slice 2 versions re-arm Resumable timers and resurrect sessions and must not be
reused (F-01).

## Handshake reservation (F-04) — how `Session-Resumed` stays truthful

The header is written into the HTTP 101 response, so it cannot be changed
afterwards. The sequence inside the upgrade handler:

```
1. conn = next_conn_id()                       // monotonic; before any I/O
2. Authorization != password          -> 401 (no session-resumed)
3. User-Id missing/empty/parse==0     -> 400 (no session-resumed)
4. Session-Id present:
       claimed = reserve_resume(id, conn)      // atomic, under store mutex
   header session-resumed = claimed            // decided BEFORE the 101
5. return 101 response + upgrade callback
6. in on_upgrade task:
       commit_resume(id, conn)  -> Some(players)?  -> ready{resumed:true} + replay
                                    None           -> created new session -> ready{resumed:false}
       enqueue ready (FIFO writer), then immediate stats
       start stats ticker / player-update ticker (after ready enqueue — F-06)
7. any failure before step 6 commits:
       rollback_resume(id, conn) or claim-lapse timer restores Resumable
```

The reference instead probes `canResume` in the interceptor and claims later
in `afterConnectionEstablished`; two simultaneous probes can both answer
`true`. The reference's header value in that race is **NEEDS EVIDENCE**; the
Rust reservation is a deliberate deviation that makes the contract
(`true` iff resumed) hold. Recorded in `COMPATIBILITY_EXCEPTIONS.md` §23.

Trade-offs:

- A client that aborts after the 101 claim but before the upgrade task runs
  takes the session out of `Resumable` for up to the claim-lapse window
  (proposed 10 s), then it becomes resumable again with a fresh timer. The
  reference has no such window but has no atomic claim either.
- `rollback_resume` re-arms the full `resume_timeout` rather than the original
  remaining time (the reference cancels the timer at probe time and never
  re-arms). Documented deviation; a lost upgrade effectively restarts the
  resume window.
- A duplicate/pipelined handshake with the same `Session-Id` gets `false` and a
  new session while another claim is pending; the pending claim wins.

## Connection states

```
HTTP request ──► conn id ──► auth/User-Id pre-check ──► 401/400 (done)
                                    │ pass
                                    ▼
                    101 upgrade (+ session-resumed from reserve)
                                    │ commit/create
                                    ▼
                      writer task + reader task
                      ├─ ready (before tickers start)
                      ├─ immediate stats, then every 60 s
                      └─ playerUpdate every 5 s (track-bearing players)
                                    │
          client close ────────────┤
          stale/duplicate close ───┤  detach(id, conn): owner mismatch -> no-op
          shutdown ────────────────┘  owner match: resumable -> Resumable+timer; else remove
```

Tasks per connection:

1. **Reader** — text frames: log warning, ignore (source parity). Binary and
   oversized frames: reference behavior UNRESOLVED; Rust transport policy is a
   proposed hardening decision (F-07), not a parity claim. Exits on transport
   close/error.
2. **Writer** — sole socket owner; drains a **bounded** FIFO `mpsc`
   (F-10); overflow or a blocked send closes the connection and stops the
   tasks.
3. **Stats ticker** — immediate `stats` (enqueued after `ready`), then every
   60 s; stops when the writer stops.
4. **Player-update ticker** — only for sessions with a track-bearing player;
   every `player_update_interval_secs`; skipped while the session is not
   `Live`.

No task locks the socket; all outbound frames go through the writer channel.

## Transition table

| From | Event | Guard | Action | Evidence |
|---|---|---|---|---|
| none | upgrade + no `Session-Id` | auth/User-Id ok | `create` (new id, Live{conn}), `ready(false)`, `stats` | RUNTIME (W05) |
| none | upgrade + `Session-Id` | `reserve_resume` true | 101 header `true`; commit -> Live{conn}; `ready(true)`; replay flush; player updates | SOURCE (`SocketContext.resume`) + RUNTIME (WS-07, resume_flow); atomic claim is Rust hardening |
| none | upgrade + `Session-Id` | reserve false (unknown / live / claimed / expired) | 101 header `false`; create new session; `ready(false)` | RUNTIME (W08, W09) |
| Live{A} | A closes | `resumable == false` | remove session (players gone) | SOURCE; RUNTIME (WS-06) |
| Live{A} | A closes | `resumable == true` | `detach`: Resumable, generation+1, arm expiry | SOURCE; RUNTIME (WS-07 setup) |
| Live{A} | close from conn != A | owner mismatch | no-op | **NEEDS EVIDENCE** in reference (no owner guard, `SocketServer.kt:147-169`); contract rule + Rust guard |
| Resumable | expiry fires | generation unchanged | remove session | SOURCE; RUNTIME (WS-08) |
| Resumable | `reserve_resume` | any conn | Claimed{conn}, generation+1, claim-lapse guard | Rust design (F-04) |
| Claimed | `commit_resume` | same conn | Live{conn} | Rust design |
| Claimed | rollback / lapse | same conn / window elapsed | Resumable, re-arm timer | Rust design (hardening) |
| any | REST PATCH | — | `resumable`/`resume_timeout` metadata only; no state/timer/owner change | SOURCE (`SessionRestHandler.kt:23-34`); WT-23/WT-24 |
| any | `expire` | generation mismatch or not Resumable | no-op | SOURCE + Slice 2 generation check |
| any | shutdown | — | close each live socket with 1001, stop tasks, clear store | SOURCE (`ShutdownHandler`); RUNTIME VERIFICATION REQUIRED (WT-20) |

## Races and resolutions

1. **Stale/duplicate close after a newer owner resumed (F-03).**
   `detach(id, conn)` only acts when the recorded owner equals the closing
   connection. A superseded connection's late close is a no-op: no pause, no
   timer, no player loss. The reference has no such guard; the exact
   stale-callback reachability is NEEDS EVIDENCE. Tested deterministically at
   store level (WT-25) — not via an unreachable "second close over the wire".
2. **Close-vs-resume publication (F-03).** With one mutex and one atomic
   transition there is no "removed from live, not yet published to resumable"
   window; a concurrent resume either sees `Resumable` and claims, or sees a
   live/claimed session and creates a new one. Enumerated serial orders and a
   barrier stress (WT-26) assert exactly one outcome.
3. **Two simultaneous resume claims (F-04).** `reserve_resume` is one mutex
   operation; exactly one caller flips `Resumable -> Claimed` and gets the
   `true` header; the other gets `false` and a new session. Never split the
   claim into `get` + `resume`. Tested in WT-17 (WS level) and WT-26 (store
   level).
4. **Expiry timer vs resume.** The timer carries the generation captured when
   armed; reserve changes the state and bumps the generation, so a stale timer
   is a no-op.
5. **PATCH vs lifecycle.** PATCH never touches state/owner/timers, so it
   cannot orphan, resurrect, or re-arm anything; ordering against close only
   changes the metadata values (reference has the same ordering dependence,
   `COMPATIBILITY_EXCEPTIONS` #23).
6. **Stats ticker vs close.** Enqueue after the writer has stopped is dropped
   (channel closed). No frame after close; same observable result as the
   reference's `!session.isOpen` check.
7. **Shutdown vs active connections.** Live sockets get a 1001 close; writers
   drain and exit; then the store is cleared. In-flight REST may still read the
   store during shutdown (process is exiting; reference destroys the same way).
   Queued-frame-vs-close ordering is source-inference only — do not assert.

## Invariants

- `ready` is the first frame on every connection and is never sent twice;
  `stats` is enqueued immediately after `ready`, before any ticker starts.
- At most one live connection owns a session id; ownership only changes via
  `create`, `commit_resume`, and `detach` under the store mutex.
- `session-resumed` and `ready.resumed` both equal the `reserve_resume`/
  `commit_resume` outcome for that connection.
- REST stats and WS stats count `Live` sessions only.
- PATCH never changes lifecycle state, ownership, generation, or timers.
- A session id is 16 chars from `[a-z0-9]` (fix the Slice 2 mixed-case
  generator — F-11).
- Resumable and claimed sessions keep players and media placeholders; removed
  sessions drop them.
- A connection never writes to the socket outside its writer task; the writer
  channel is bounded.
- No production path uses `unwrap`/`expect`/panic on request-derived data
  (workspace rule); poisoning is handled with `into_inner` as in Slice 2.

## Open questions (must stay unresolved until evidence exists / human decision)

- Exact close reason text for the non-numeric-`User-Id` 1011.
- Reference behavior for binary/fragmented/oversized inbound frames and
  reference transport limits (**NEEDS EVIDENCE**). Rust transport policy is a
  proposed hardening decision requiring human approval (F-07/F-10).
- Whether a client close during the resume replay window re-pauses the session
  (source suggests yes; not captured).
- Server shutdown close ordering against queued frames (source-only; WT-20).
- Reference header value in a simultaneous-resume race (F-04, NEEDS EVIDENCE).
