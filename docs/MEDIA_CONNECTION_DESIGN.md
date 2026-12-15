# Media-Connection Side-Effect Design — Slice 2

Status: implemented in Slice 2 as an explicit placeholder model. No
voice/UDP/Opus/DSP/DAVE implementation is included.

## 1. Observed/source behavior

Reference source (read-only `F:/Lavalink`):

- `LavalinkServer/src/main/java/lavalink/server/util/util.kt:91-114`
  `LavalinkPlayer.toPlayer` calls `context.getMediaConnection(this)` and reads
  `context.koe.getConnection(guildId)?.voiceServerInfo`.
- `LavalinkServer/src/main/java/lavalink/server/io/SocketContext.kt:118-126`
  `getMediaConnection(player)` gets the Koe connection or calls
  `koe.createConnection(guildId)` and registers a `WsEventHandler`.
- `SocketContext.kt:131-138` `destroyPlayer` removes the player, destroys the
  Koe connection, and destroys the player.
- `SocketContext.kt:196-205` `shutdown` destroys all players and closes Koe.
- `PlayerRestHandler.kt:114-146` voice PATCH obtains/creates the media
  connection, connects with the supplied voice server info, and on failure
  destroys the connection and throws 500 `Failed to connect to voice server`.
- `PlayerRestHandler.kt:233` after a successful track play it calls
  `context.getMediaConnection(player)`.

The REST body does not expose the Koe connection. The side effect is internal:
a GET/PATCH serialization path creates/uses a media-connection object for the
guild even when the voice token/endpoint/session/channel are empty. The G1 P04
probe captured a stable body but not an external voice/gateway transition; the
source is the evidence for the internal side effect. Classification:
PRESERVE for the internal side effect; external voice behavior
UNRESOLVED/BLOCKED without a voice harness.

## 2. Lazy vs eager

- The side effect is eager for each player serialization: `GET` one, `GET`
  all, and `PATCH` (including a PATCH that only changes volume/filters) call
  the store's serialization path, which ensures a media-connection placeholder
  for that player. Merely looking up a session or `PATCH /v4/sessions/{id}`
  (which never touches a player) does not create one.
- `PATCH` that creates a player, a non-track update, a successful noReplace
  skip, and the `encoded:null` stop path all ensure the placeholder before
  returning the player. A voice PATCH that fails removes that guild's
  placeholder before returning 500. A later GET/PATCH re-creates it through the
  same serialization path.
- `DELETE` destroys the player and its media connection.
- Session shutdown/expiry destroys all players and their media connections.
- A failed voice PATCH destroys the media connection for that guild and returns
  500; it does not leave a connected voice state. P11 confirms the body still
  has empty voice and prior volume/filters.
- A successful voice PATCH is not implementable in Slice 2; the abstraction
  returns `VoiceNotImplemented`, so the request is 500 and no voice state is
  stored. This is a deliberate UNRESOLVED boundary, not a fake success.

## 3. Rust abstraction

`lavalink-server` contains `session_store.rs` with:

```text
MediaConnection        // placeholder type; no UDP/Opus/DAVE
MediaError::VoiceNotImplemented
SessionEntry.media_connections: HashSet<guildId>
SessionStore::ensure_media_connection(session, guild) -> bool
SessionStore::destroy_media_connection(session, guild)
SessionStore::patch_player(...)
```

`PlayerData::to_player` is pure and reads `voice`/`filters`/track; callers call
`ensure_media_connection` before serializing so the internal side effect is
modelled. The placeholder is not a voice connection: it has no gateway, no UDP
socket, no Opus encoder and no audio frame provider. `connected` remains false
and `ping` remains -1 in the response.

Voice PATCH flow:

1. Validate token/endpoint/sessionId/channelId are non-blank.
2. Remove any existing placeholder/connection for the guild before attempting
   the connection. In the current Slice 2 placeholder model this is always a
   remove/re-add; the reference reconnects only when the existing connection is
   null/not open/has no voiceServerInfo or the voice info differs. Future real
   transport must implement that conditional reconnect instead of always
   destroying; always-destroy would differ if the same voice info is re-sent.
3. Call `MediaConnection::connect(voice)`.
4. On `VoiceNotImplemented`, return 500 `Failed to connect to voice server`
   without applying paused/volume/position/endTime/filters. The voice attempt
   precedes those fields (source PlayerRestHandler.kt:116-190), so a mixed
   `{"volume":300,"voice":{...}}` leaves the prior volume/filters intact (tested);
   this is not a "fields preceding the failure" order. P10/P11 voice-only
   requests also preserve prior volume/filters; a player created before the
   failed voice PATCH remains with defaults (tested).
5. On success (future slice), store the voice server info and mark the
   connection; this slice never reaches that branch.

## 4. Cleanup and failure behavior

- `DELETE /players/{guild}`: remove player and media placeholder; 204 even if
  the player was absent, as long as the session exists.
- Session expiry: remove session, all players and all media placeholders.
- Shutdown: remove all sessions/players/media placeholders.
- Failed voice PATCH: remove the guild placeholder; return 500.
- A later GET/PATCH serialization re-creates a placeholder (lazy), so the side
  effect is repeatable and not a persistent voice connection.

## 5. Unresolved / explicit exceptions

- Real voice gateway handshake, voice state, UDP relay, Opus encoding, DSP and
  DAVE are out of scope. `connected=true`, real ping values and actual audio are
  UNRESOLVED.
- Full-track noReplace and track replacement require a safe valid encoded track;
  BLOCKED/DEFERRED. No fixture is fabricated.
- P10 (unreachable voice endpoint) is reproduced as 500 through the abstraction;
  a reachable endpoint would also be 500 in this slice, which is an intentional
  compatibility exception recorded in `COMPATIBILITY_EXCEPTIONS.md`.
- The internal placeholder count is not part of the REST body; tests may inspect
  it directly to prove the side effect without exposing a new endpoint.

## 6. Acceptance

- Source call path documented with line references.
- Observable P04/P11 bodies stable and empty-voice; P10 500 message.
- Internal placeholder creation/destruction tested without a public endpoint.
- No claim of real voice/media connectivity.

## 7. Slice 2 implementation evidence

- `SessionEntry.media_connections: HashSet<u64>` is the placeholder registry;
  it is not serialized.
- `SessionStore::ensure_media_connection` is called in `get_player`, `get_players`,
  `patch_player` for create/non-track/noReplace-skip/stop, and after voice
  failure is removed. `destroy_player`, expiry and shutdown remove it.
- `MediaConnection::connect` returns `VoiceNotImplemented`; a valid voice PATCH
  returns 500 and no voice state. Tests assert the P10 message and the P11
  empty-voice/prior-volume recovery shape.
- `tests/session_player.rs::media_connection_side_effect_on_patch_and_get` and
  `tests/session_player.rs::player_create_get_delete_and_list` cover the
  internal count and stable GET body. `voice_failure_preserves_prior_volume_
  and_filters`, `voice_failure_creates_player_before_500`, and
  `player_track_stop_and_501_volume_order` cover the voice ordering and the
  501 volume/filter order, plus player-created-before-500 cases. The public API has no media endpoint.
- Current data model: `SessionEntry.media_connections` is the placeholder set;
  `PlayerData.voice` is the media voice info slot, and serialization creates the
  placeholder. The design does not claim where a future real voice server info
  lives; when implemented, store it with the session/player and conditionally
  reconnect as described above rather than always destroying/recreating.
- The placeholder is internal-only; it is not evidence of a live gateway and is
  not included in any REST response.
