//! In-memory session/player store for the REST compatibility slice.
//!
//! Sessions are normally created by the WebSocket handshake. That transport is
//! out of scope for Slice 2, so this store also exposes internal create helpers
//! used by integration tests and reserved for the future WebSocket handler.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use lavalink_config::DEFAULT_FILTERS;
use lavalink_error::ApiError;
use lavalink_protocol::{
    omissible::Omissible,
    player::{Player, PlayerUpdate, Track, VoiceState},
    session::Session,
    Filters,
};
use Omissible::{Omitted, Present};

const DEFAULT_SESSION_TIMEOUT_SECS: u64 = 60;
const DEFAULT_VOLUME: i32 = 100;
const BASE62: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Open,
    Resumable,
}

#[derive(Debug, Clone)]
pub struct PlayerData {
    pub guild_id: u64,
    pub volume: i32,
    pub paused: bool,
    pub track: Option<Track>,
    pub filters: Filters,
    pub voice: VoiceState,
}

impl Default for PlayerData {
    fn default() -> Self {
        Self {
            guild_id: 0,
            volume: DEFAULT_VOLUME,
            paused: false,
            track: None,
            filters: Filters::default(),
            voice: empty_voice(),
        }
    }
}

impl PlayerData {
    fn to_player(&self) -> Player {
        let position = self
            .track
            .as_ref()
            .map(|track| track.info.position)
            .unwrap_or(0);
        Player {
            guild_id: self.guild_id.to_string(),
            track: self.track.clone(),
            volume: self.volume,
            paused: self.paused,
            state: lavalink_protocol::player::PlayerState {
                time: now_millis(),
                position,
                connected: false,
                ping: -1,
            },
            voice: self.voice.clone(),
            filters: self.filters.clone(),
        }
    }
}

fn empty_voice() -> VoiceState {
    VoiceState {
        token: String::new(),
        endpoint: String::new(),
        session_id: String::new(),
        channel_id: None,
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct SessionEntry {
    #[allow(dead_code)]
    pub user_id: i64,
    #[allow(dead_code)]
    pub client_name: Option<String>,
    pub resumable: bool,
    pub resume_timeout: u64,
    pub state: SessionState,
    pub players: HashMap<u64, PlayerData>,
    pub media_connections: HashSet<u64>,
    pub generation: u64,
}

impl SessionEntry {
    fn new(
        user_id: i64,
        client_name: Option<String>,
        resumable: bool,
        resume_timeout: u64,
    ) -> Self {
        Self {
            user_id,
            client_name,
            resumable,
            resume_timeout,
            state: SessionState::Open,
            players: HashMap::new(),
            media_connections: HashSet::new(),
            generation: 0,
        }
    }
}

#[derive(Debug)]
pub enum MediaError {
    VoiceNotImplemented,
}

pub struct MediaConnection;

impl MediaConnection {
    /// Slice 2 has no voice/UDP/Opus implementation. Returning an error here is
    /// the explicit boundary; it is not a simulated successful connection.
    pub fn connect(_voice: &VoiceState) -> Result<Self, MediaError> {
        Err(MediaError::VoiceNotImplemented)
    }
}

fn validate_voice(voice: &VoiceState, path: &str) -> Result<(), ApiError> {
    let channel_valid = voice
        .channel_id
        .as_deref()
        .is_some_and(|channel| !channel.trim().is_empty());
    if voice.token.trim().is_empty()
        || voice.endpoint.trim().is_empty()
        || voice.session_id.trim().is_empty()
        || !channel_valid
    {
        return Err(ApiError::bad_request(
            "token, endpoint, sessionId and channelId must be provided in voice state",
            path,
        ));
    }
    Ok(())
}

fn is_disabled(disabled: &[String], name: &str) -> bool {
    disabled.iter().any(|value| value == name)
}

fn validate_filters(filters: &Filters, disabled: &[String], path: &str) -> Result<(), ApiError> {
    let mut invalid: Vec<&str> = Vec::new();

    if filters.volume.is_present() && is_disabled(disabled, "volume") {
        invalid.push("volume");
    }
    if filters.equalizer.is_present() && is_disabled(disabled, "equalizer") {
        invalid.push("equalizer");
    }
    if filters.karaoke.is_present() && is_disabled(disabled, "karaoke") {
        invalid.push("karaoke");
    }
    if filters.timescale.is_present() && is_disabled(disabled, "timescale") {
        invalid.push("timescale");
    }
    if filters.tremolo.is_present() && is_disabled(disabled, "tremolo") {
        invalid.push("tremolo");
    }
    if filters.vibrato.is_present() && is_disabled(disabled, "vibrato") {
        invalid.push("vibrato");
    }
    if filters.distortion.is_present() && is_disabled(disabled, "distortion") {
        invalid.push("distortion");
    }
    if filters.rotation.is_present() && is_disabled(disabled, "rotation") {
        invalid.push("rotation");
    }
    if filters.channel_mix.is_present() && is_disabled(disabled, "channelMix") {
        invalid.push("channelMix");
    }
    if filters.low_pass.is_present() && is_disabled(disabled, "lowPass") {
        invalid.push("lowPass");
    }
    if let Some(plugin_filters) = &filters.plugin_filters {
        for name in plugin_filters.keys() {
            if is_disabled(disabled, name) {
                invalid.push(name.as_str());
            }
        }
    }

    if invalid.is_empty() {
        Ok(())
    } else {
        Err(ApiError::bad_request(
            format!(
                "Following filters are disabled in the config: {}",
                invalid.join(", ")
            ),
            path,
        ))
    }
}

#[derive(Clone)]
pub struct SessionStore {
    inner: Arc<SessionInner>,
}

struct SessionInner {
    sessions: Mutex<HashMap<String, SessionEntry>>,
    next_id: AtomicU64,
    disabled_filters: Vec<String>,
}

impl SessionStore {
    pub fn new(enabled_filters: Vec<String>) -> Self {
        let disabled_filters = DEFAULT_FILTERS
            .iter()
            .filter(|name| !enabled_filters.iter().any(|enabled| enabled == *name))
            .map(|name| (*name).to_owned())
            .collect();

        Self {
            inner: Arc::new(SessionInner {
                sessions: Mutex::new(HashMap::new()),
                next_id: AtomicU64::new(1),
                disabled_filters,
            }),
        }
    }

    fn sessions(&self) -> MutexGuard<'_, HashMap<String, SessionEntry>> {
        self.inner
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn generate_id(&self) -> String {
        let counter = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0);
        let mut value = nanos ^ counter.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut bytes = [0u8; 16];

        for byte in &mut bytes {
            *byte = BASE62[(value as usize) % BASE62.len()];
            value = value
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
        }

        String::from_utf8(bytes.to_vec()).expect("base62 alphabet is ASCII")
    }

    pub fn create(&self, user_id: i64, client_name: Option<String>) -> String {
        loop {
            let id = self.generate_id();
            let mut sessions = self.sessions();
            if sessions.contains_key(&id) {
                continue;
            }
            sessions.insert(
                id.clone(),
                SessionEntry::new(
                    user_id,
                    client_name.clone(),
                    false,
                    DEFAULT_SESSION_TIMEOUT_SECS,
                ),
            );
            return id;
        }
    }

    pub fn create_with_id(
        &self,
        id: impl Into<String>,
        user_id: i64,
        client_name: Option<String>,
        resumable: bool,
        resume_timeout: u64,
    ) -> bool {
        let id = id.into();
        let mut sessions = self.sessions();
        if sessions.contains_key(&id) {
            return false;
        }
        sessions.insert(
            id,
            SessionEntry::new(user_id, client_name, resumable, resume_timeout),
        );
        true
    }

    pub fn get(&self, id: &str) -> Option<SessionEntry> {
        self.sessions().get(id).cloned()
    }

    pub fn patch_session(
        &self,
        id: &str,
        resuming: Option<bool>,
        timeout: Option<i64>,
        path: &str,
    ) -> Result<Session, ApiError> {
        let mut sessions = self.sessions();
        let session = sessions
            .get_mut(id)
            .ok_or_else(|| ApiError::not_found("Session not found", path))?;

        if let Some(resuming) = resuming {
            if resuming && session.state == SessionState::Resumable {
                session.state = SessionState::Open;
                session.generation = session.generation.wrapping_add(1);
            }
            session.resumable = resuming;
        }
        if let Some(timeout) = timeout {
            if timeout <= 0 {
                return Err(ApiError::bad_request(
                    "Timeout must be greater than 0",
                    path,
                ));
            }
            session.resume_timeout = timeout as u64;
            if session.state == SessionState::Resumable {
                session.generation = session.generation.wrapping_add(1);
                let generation = session.generation;
                let owned_id = id.to_owned();
                let store = self.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(timeout as u64)).await;
                    store.expire(&owned_id, generation);
                });
            }
        }

        Ok(Session {
            resuming: session.resumable,
            timeout_secs: session.resume_timeout,
        })
    }

    pub fn pause(&self, id: &str, path: &str) -> Result<(), ApiError> {
        let (timeout, generation) = {
            let mut sessions = self.sessions();
            let session = sessions
                .get_mut(id)
                .ok_or_else(|| ApiError::not_found("Session not found", path))?;

            if !session.resumable {
                sessions.remove(id);
                return Ok(());
            }

            session.state = SessionState::Resumable;
            session.generation = session.generation.wrapping_add(1);
            (session.resume_timeout, session.generation)
        };

        let owned_id = id.to_owned();
        let store = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(timeout)).await;
            store.expire(&owned_id, generation);
        });

        Ok(())
    }

    pub fn resume(&self, id: &str, path: &str) -> Result<bool, ApiError> {
        let mut sessions = self.sessions();
        let session = sessions
            .get_mut(id)
            .ok_or_else(|| ApiError::not_found("Session not found", path))?;

        if session.state == SessionState::Open {
            return Ok(false);
        }

        session.state = SessionState::Open;
        session.generation = session.generation.wrapping_add(1);
        Ok(true)
    }

    pub fn expire(&self, id: &str, generation: u64) -> bool {
        let mut sessions = self.sessions();
        let should_remove = sessions.get(id).is_some_and(|session| {
            session.state == SessionState::Resumable && session.generation == generation
        });
        if should_remove {
            sessions.remove(id);
            true
        } else {
            false
        }
    }

    pub fn shutdown_session(&self, id: &str) -> bool {
        self.sessions().remove(id).is_some()
    }

    pub fn shutdown(&self) {
        self.sessions().clear();
    }

    pub fn stats(&self) -> (u32, u32) {
        let sessions = self.sessions();
        let players = sessions
            .values()
            .map(|session| session.players.len() as u32)
            .sum();
        let playing = sessions
            .values()
            .map(|session| {
                session
                    .players
                    .values()
                    .filter(|player| player.track.is_some() && !player.paused)
                    .count() as u32
            })
            .sum();
        (players, playing)
    }

    pub fn ensure_media_connection(&self, session_id: &str, guild_id: u64) -> bool {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(session_id) else {
            return false;
        };
        session.media_connections.insert(guild_id)
    }

    pub fn destroy_media_connection(&self, session_id: &str, guild_id: u64) -> bool {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(session_id) else {
            return false;
        };
        session.media_connections.remove(&guild_id)
    }

    pub fn media_connection_count(&self, session_id: &str) -> usize {
        self.sessions()
            .get(session_id)
            .map_or(0, |session| session.media_connections.len())
    }

    pub fn get_players(&self, session_id: &str, path: &str) -> Result<Vec<Player>, ApiError> {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(session_id) else {
            return Err(ApiError::not_found("Session not found", path));
        };

        let mut players: Vec<PlayerData> = session.players.values().cloned().collect();
        players.sort_by_key(|player| player.guild_id);
        for player in &players {
            session.media_connections.insert(player.guild_id);
        }

        let players: Vec<Player> = players
            .into_iter()
            .map(|player| player.to_player())
            .collect();
        Ok(players)
    }

    pub fn get_player(
        &self,
        session_id: &str,
        guild_id: u64,
        path: &str,
    ) -> Result<Player, ApiError> {
        let mut sessions = self.sessions();
        let session = sessions
            .get_mut(session_id)
            .ok_or_else(|| ApiError::not_found("Session not found", path))?;
        let player = session
            .players
            .get(&guild_id)
            .cloned()
            .ok_or_else(|| ApiError::not_found("Player not found", path))?;
        session.media_connections.insert(guild_id);
        Ok(player.to_player())
    }

    pub fn patch_player(
        &self,
        session_id: &str,
        guild_id: u64,
        update: &PlayerUpdate,
        no_replace: bool,
        path: &str,
    ) -> Result<Player, ApiError> {
        let track_object = match &update.track {
            Present(track) => Some(track),
            Omitted => None,
        };
        let encoded = track_object
            .map(|track| &track.encoded)
            .unwrap_or(&update.encoded_track);
        let identifier = track_object
            .map(|track| &track.identifier)
            .unwrap_or(&update.identifier);

        // The reference resolves the session before validating the body; an
        // unknown session returns 404 even when the payload is invalid.
        let mut sessions = self.sessions();
        let session = sessions
            .get_mut(session_id)
            .ok_or_else(|| ApiError::not_found("Session not found", path))?;

        if track_object.is_some()
            && (update.encoded_track.is_present() || update.identifier.is_present())
        {
            return Err(ApiError::bad_request(
                "Cannot specify both track and encodedTrack/identifier",
                path,
            ));
        }
        if encoded.is_present() && identifier.is_present() {
            return Err(ApiError::bad_request(
                "Cannot specify both encodedTrack and identifier",
                path,
            ));
        }

        if let Present(filters) = &update.filters {
            validate_filters(filters, &self.inner.disabled_filters, path)?;
        }
        if let Present(voice) = &update.voice {
            validate_voice(voice, path)?;
        }
        if let Present(Some(end_time)) = &update.end_time {
            if *end_time <= 0 {
                return Err(ApiError::bad_request(
                    "End time must be greater than 0",
                    path,
                ));
            }
        }

        let player = session
            .players
            .entry(guild_id)
            .or_insert_with(|| PlayerData {
                guild_id,
                ..Default::default()
            });

        if let Present(voice) = &update.voice {
            session.media_connections.remove(&guild_id);
            if MediaConnection::connect(voice).is_err() {
                return Err(ApiError::internal(
                    "Failed to connect to voice server",
                    path,
                ));
            }
            player.voice = voice.clone();
            session.media_connections.insert(guild_id);
        }

        if let Present(volume) = &update.volume {
            player.volume = *volume;
        }
        if let Present(filters) = &update.filters {
            player.filters = filters.clone().compact();
        }

        let track_replace = encoded.is_present() || identifier.is_present();
        let skip_track = no_replace && track_replace && player.track.is_some();

        if skip_track {
            let snapshot = player.clone();
            session.media_connections.insert(guild_id);
            return Ok(snapshot.to_player());
        }

        match encoded {
            Present(Some(_)) => {
                return Err(ApiError::not_implemented(
                    "Encoded-track decoding is not implemented; codec parity is blocked",
                    path,
                ))
            }
            Present(None) => {
                player.track = None;
                player.paused = match &update.paused {
                    Present(value) => *value,
                    Omitted => false,
                };
                let snapshot = player.clone();
                session.media_connections.insert(guild_id);
                return Ok(snapshot.to_player());
            }
            Omitted => {}
        }

        if let Present(identifier_value) = identifier {
            let _ = identifier_value;
            return Err(ApiError::not_implemented(
                "Encoded-track decoding is not implemented; codec parity is blocked",
                path,
            ));
        }

        if let Present(paused) = &update.paused {
            player.paused = *paused;
        }
        if let Some(user_data) = track_object.and_then(|track| match &track.user_data {
            Present(value) => Some(value.clone()),
            Omitted => None,
        }) {
            if let Some(track) = player.track.as_mut() {
                track.user_data = user_data;
            }
        }
        if let Present(position) = &update.position {
            if let Some(track) = player.track.as_mut() {
                track.info.position = *position;
            }
        }

        let snapshot = player.clone();
        session.media_connections.insert(guild_id);
        Ok(snapshot.to_player())
    }

    pub fn destroy_player(
        &self,
        session_id: &str,
        guild_id: u64,
        path: &str,
    ) -> Result<bool, ApiError> {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(session_id) else {
            return Err(ApiError::not_found("Session not found", path));
        };
        let removed = session.players.remove(&guild_id).is_some();
        session.media_connections.remove(&guild_id);
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lavalink_protocol::player::TrackInfo;

    fn test_track(identifier: &str) -> Track {
        Track {
            encoded: "encoded".to_owned(),
            info: TrackInfo {
                identifier: identifier.to_owned(),
                is_seekable: true,
                author: "author".to_owned(),
                length: 1_000,
                is_stream: false,
                position: 0,
                title: "title".to_owned(),
                uri: None,
                source_name: "source".to_owned(),
                artwork_url: None,
                isrc: None,
            },
            plugin_info: serde_json::Value::Null,
            user_data: serde_json::Value::Null,
        }
    }

    fn seeded_store() -> (SessionStore, String, u64) {
        let store = SessionStore::new(
            DEFAULT_FILTERS
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
        );
        let id = "s-unit-track".to_owned();
        assert!(store.create_with_id(&id, 1, Some("test".to_owned()), true, 60));
        let guild = 42;
        let mut sessions = store.sessions();
        let session = sessions.get_mut(&id).expect("session");
        let player = PlayerData {
            guild_id: guild,
            track: Some(test_track("old-track")),
            ..Default::default()
        };
        session.players.insert(guild, player);
        drop(sessions);
        (store, id, guild)
    }

    #[test]
    fn stats_counts_a_tracked_player_as_playing() {
        let (store, id, guild) = seeded_store();
        assert_eq!(store.stats(), (1, 1));

        let players = store.get_players(&id, "test").expect("players");
        assert_eq!(players.len(), 1);
        assert_eq!(
            players[0].track.as_ref().unwrap().info.identifier,
            "old-track"
        );
        assert_eq!(players[0].guild_id, guild.to_string());
    }

    #[test]
    fn no_replace_track_applies_volume_and_filters_but_keeps_track() {
        let (store, id, guild) = seeded_store();
        let update: PlayerUpdate = serde_json::from_str(
            r#"{"volume":200,"filters":{"volume":0.5},"track":{"encoded":"new-track"}}"#,
        )
        .expect("update");

        let player = store
            .patch_player(&id, guild, &update, true, "test")
            .expect("noReplace should keep the old track");

        assert_eq!(player.volume, 200);
        assert!(player.filters.volume.is_present());
        assert_eq!(player.track.unwrap().info.identifier, "old-track");
    }
}
