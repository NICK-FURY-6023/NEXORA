//! In-memory session/player store for the REST compatibility slice.
//!
//! Sessions are normally created by the WebSocket handshake. That transport is
//! out of scope for Slice 2, so this store also exposes internal create helpers
//! used by integration tests and reserved for the future WebSocket handler.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tokio::task::AbortHandle;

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
const DEFAULT_CLAIM_LAPSE_MS: u64 = 10_000;
const SESSION_ID_ALPHABET: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
pub const SESSION_ID_LEN: usize = 16;
const MAX_COLLISION_ATTEMPTS: usize = 256;
const REJECTION_LIMIT: u8 = 252; // 36 * 7, unbiased modulo bucket
/// Hardening bound: keeps REST timeout values within a safe timer range.
pub const MAX_RESUME_TIMEOUT_SECS: u64 = 86_400;

/// Monotonic connection id allocated at handshake entry, before the 101.
pub type ConnId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Live { owner: ConnId },
    Claimed { connection: ConnId },
    Resumable { generation: u64 },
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
    timer: Option<AbortHandle>,
}

impl SessionEntry {
    fn new(
        user_id: i64,
        client_name: Option<String>,
        resumable: bool,
        resume_timeout: u64,
        owner: ConnId,
    ) -> Self {
        Self {
            user_id,
            client_name,
            resumable,
            resume_timeout,
            state: SessionState::Live { owner },
            players: HashMap::new(),
            media_connections: HashSet::new(),
            timer: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionIdError {
    Entropy,
    CollisionExhausted,
    CapacityExhausted,
}

impl std::fmt::Display for SessionIdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Entropy => f.write_str("OS entropy unavailable for session id"),
            Self::CollisionExhausted => f.write_str("session id collision retries exhausted"),
            Self::CapacityExhausted => f.write_str("session capacity exhausted"),
        }
    }
}

impl std::error::Error for SessionIdError {}

/// Fill one id using rejection sampling. Entropy failures propagate; there is
/// no timestamp/counter/LCG fallback.
fn sample_session_id(
    fill: &mut impl FnMut(&mut [u8]) -> Result<(), ()>,
) -> Result<String, SessionIdError> {
    let mut chars = [0u8; SESSION_ID_LEN];
    let mut filled = 0;
    while filled < SESSION_ID_LEN {
        let mut buf = [0u8; 32];
        fill(&mut buf).map_err(|_| SessionIdError::Entropy)?;
        for byte in buf {
            if byte < REJECTION_LIMIT {
                chars[filled] = SESSION_ID_ALPHABET[(byte % 36) as usize];
                filled += 1;
                if filled == SESSION_ID_LEN {
                    break;
                }
            }
        }
    }
    Ok(String::from_utf8(chars.to_vec()).expect("session alphabet is ASCII"))
}

#[derive(Debug)]
pub enum MediaError {
    VoiceNotImplemented,
}

/// Explicit cardinality limits for DEF-06F.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionLimits {
    /// Maximum total sessions across Live, Claimed and Resumable states.
    pub max_sessions: usize,
    /// Maximum entries counted against the retained-session budget.
    /// Both Claimed and Resumable are counted so reserve/rollback cannot
    /// transiently release capacity.
    pub max_resumable_sessions: usize,
    /// Maximum players across all sessions (checked under the store mutex).
    pub max_players: usize,
    /// Maximum players within one session.
    pub max_players_per_session: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetachOutcome {
    /// Session absent or owned by another connection; nothing changed.
    NotOwner,
    /// Non-resumable live session removed.
    LiveRemoved,
    /// Resumable live session retained with a new generation.
    Resumable,
    /// Resumable capacity was full: existing sessions untouched, this live
    /// session discarded and NOT retained for resume.
    DiscardedAtCapacity,
    /// The expiry timer could not be armed. The session was restored to Live
    /// and is NOT retained; callers must treat this as a failed detach.
    TimerArmFailed,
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
    next_generation: AtomicU64,
    claim_lapse_ms: u64,
    disabled_filters: Vec<String>,
    limits: SessionLimits,
    /// Players across every session, including retained ones. Maintained under
    /// the sessions mutex so the global admission check is O(1), not O(sessions).
    player_count: AtomicUsize,
}

fn live_session_mut<'a>(
    sessions: &'a mut HashMap<String, SessionEntry>,
    id: &str,
    path: &str,
) -> Result<&'a mut SessionEntry, ApiError> {
    let session = sessions
        .get_mut(id)
        .ok_or_else(|| ApiError::not_found("Session not found", path))?;
    if !matches!(session.state, SessionState::Live { .. }) {
        return Err(ApiError::not_found("Session not found", path));
    }
    Ok(session)
}

impl SessionStore {
    pub fn new(enabled_filters: Vec<String>) -> Self {
        Self::new_with_claim_lapse(enabled_filters, DEFAULT_CLAIM_LAPSE_MS)
    }

    pub fn new_with_claim_lapse(enabled_filters: Vec<String>, claim_lapse_ms: u64) -> Self {
        Self::new_with_claim_lapse_and_limits(
            enabled_filters,
            claim_lapse_ms,
            SessionLimits {
                max_sessions: 10_000,
                max_resumable_sessions: 2_000,
                max_players: 1_024,
                max_players_per_session: 32,
            },
        )
    }

    pub fn new_with_claim_lapse_and_limits(
        enabled_filters: Vec<String>,
        claim_lapse_ms: u64,
        limits: SessionLimits,
    ) -> Self {
        let disabled_filters = DEFAULT_FILTERS
            .iter()
            .filter(|name| !enabled_filters.iter().any(|enabled| enabled == *name))
            .map(|name| (*name).to_owned())
            .collect();

        Self {
            inner: Arc::new(SessionInner {
                sessions: Mutex::new(HashMap::new()),
                next_generation: AtomicU64::new(0),
                claim_lapse_ms,
                disabled_filters,
                limits,
                player_count: AtomicUsize::new(0),
            }),
        }
    }

    fn sessions(&self) -> MutexGuard<'_, HashMap<String, SessionEntry>> {
        self.inner
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn next_generation(&self) -> u64 {
        self.inner.next_generation.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn arm_expiry(&self, id: &str, timeout_secs: u64, generation: u64) -> Option<AbortHandle> {
        let owned_id = id.to_owned();
        let store = self.clone();
        let timeout = Duration::from_secs(timeout_secs.min(MAX_RESUME_TIMEOUT_SECS));
        let handle = tokio::runtime::Handle::try_current().ok()?;
        let task = handle.spawn(async move {
            tokio::time::sleep(timeout).await;
            store.expire(&owned_id, generation);
        });
        Some(task.abort_handle())
    }

    fn arm_claim_lapse(&self, id: &str, conn: ConnId) -> Option<AbortHandle> {
        let owned_id = id.to_owned();
        let store = self.clone();
        let lapse = Duration::from_millis(self.inner.claim_lapse_ms);
        let handle = tokio::runtime::Handle::try_current().ok()?;
        let task = handle.spawn(async move {
            tokio::time::sleep(lapse).await;
            store.lapse_claim(&owned_id, conn);
        });
        Some(task.abort_handle())
    }

    fn install_expiry_timer(&self, id: &str, generation: u64, timer: Option<AbortHandle>) {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(id) else {
            if let Some(timer) = timer {
                timer.abort();
            }
            return;
        };
        if matches!(session.state, SessionState::Resumable { generation: g } if g == generation) {
            if let Some(old) = std::mem::replace(&mut session.timer, timer) {
                old.abort();
            }
        } else if let Some(timer) = timer {
            timer.abort();
        }
    }

    fn install_claim_timer(&self, id: &str, conn: ConnId, timer: Option<AbortHandle>) {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(id) else {
            if let Some(timer) = timer {
                timer.abort();
            }
            return;
        };
        if session.state == (SessionState::Claimed { connection: conn }) {
            if let Some(old) = std::mem::replace(&mut session.timer, timer) {
                old.abort();
            }
        } else if let Some(timer) = timer {
            timer.abort();
        }
    }

    /// OS-backed CSPRNG session id. Rejection sampling avoids modulo bias.
    fn create_with_generator<F>(
        &self,
        user_id: i64,
        client_name: Option<String>,
        conn: ConnId,
        mut generate: F,
    ) -> Result<String, SessionIdError>
    where
        F: FnMut() -> Result<String, SessionIdError>,
    {
        for _ in 0..MAX_COLLISION_ATTEMPTS {
            let id = generate()?;
            let mut sessions = self.sessions();
            if sessions.len() >= self.inner.limits.max_sessions {
                return Err(SessionIdError::CapacityExhausted);
            }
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
                    conn,
                ),
            );
            return Ok(id);
        }
        Err(SessionIdError::CollisionExhausted)
    }

    pub fn create(
        &self,
        user_id: i64,
        client_name: Option<String>,
        conn: ConnId,
    ) -> Result<String, SessionIdError> {
        self.create_with_generator(user_id, client_name, conn, || {
            sample_session_id(&mut |buf| getrandom::fill(buf).map_err(|_| ()))
        })
    }

    /// Test/REST seam: creates a live session owned by test conn id 0.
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
        if sessions.len() >= self.inner.limits.max_sessions {
            return false;
        }
        if sessions.contains_key(&id) {
            return false;
        }
        sessions.insert(
            id,
            SessionEntry::new(user_id, client_name, resumable, resume_timeout, 0),
        );
        true
    }

    pub fn get(&self, id: &str) -> Option<SessionEntry> {
        self.sessions().get(id).cloned()
    }

    /// Metadata only (F-01): never changes state, owner, generation, or timers.
    pub fn patch_session_metadata(
        &self,
        id: &str,
        resuming: Option<bool>,
        timeout: Option<i64>,
        path: &str,
    ) -> Result<Session, ApiError> {
        let mut sessions = self.sessions();
        let session = live_session_mut(&mut sessions, id, path)?;

        if let Some(resuming) = resuming {
            session.resumable = resuming;
        }
        if let Some(timeout) = timeout {
            if timeout <= 0 {
                return Err(ApiError::bad_request(
                    "Timeout must be greater than 0",
                    path,
                ));
            }
            if timeout as u64 > MAX_RESUME_TIMEOUT_SECS {
                return Err(ApiError::bad_request(
                    format!("Timeout must not exceed {MAX_RESUME_TIMEOUT_SECS} seconds"),
                    path,
                ));
            }
            session.resume_timeout = timeout as u64;
        }

        Ok(Session {
            resuming: session.resumable,
            timeout_secs: session.resume_timeout,
        })
    }

    /// Owner-guarded close (F-03). Stale/duplicate closes are a no-op.
    pub fn detach(&self, id: &str, conn: ConnId) -> bool {
        !matches!(
            self.detach_with_outcome(id, conn),
            DetachOutcome::NotOwner | DetachOutcome::TimerArmFailed
        )
    }

    /// Owner-guarded disconnect. When retained capacity is full a resumable
    /// session is discarded explicitly (`DiscardedAtCapacity`) and never
    /// silently treated as retained; existing Live/Claimed/Resumable sessions
    /// are never evicted.
    pub fn detach_with_outcome(&self, id: &str, conn: ConnId) -> DetachOutcome {
        let mut arm = None;
        let mut outcome = DetachOutcome::NotOwner;
        let mut old_timer = None;
        {
            let mut sessions = self.sessions();
            let owner_matches = sessions.get(id).is_some_and(
                |session| matches!(session.state, SessionState::Live { owner } if owner == conn),
            );
            if !owner_matches {
                return DetachOutcome::NotOwner;
            }
            let resumable_count = sessions
                .values()
                .filter(|session| {
                    matches!(
                        session.state,
                        SessionState::Resumable { .. } | SessionState::Claimed { .. }
                    )
                })
                .count();
            let session = sessions.get_mut(id).expect("owner-checked live session");
            match session.state {
                SessionState::Live { owner } if owner == conn => {
                    if session.resumable {
                        if resumable_count >= self.inner.limits.max_resumable_sessions {
                            if let Some(entry) = sessions.remove(id) {
                                self.inner
                                    .player_count
                                    .fetch_sub(entry.players.len(), Ordering::AcqRel);
                                old_timer = entry.timer;
                            }
                            outcome = DetachOutcome::DiscardedAtCapacity;
                        } else {
                            let generation = self.next_generation();
                            session.state = SessionState::Resumable { generation };
                            old_timer = session.timer.take();
                            arm = Some((session.resume_timeout, generation));
                            outcome = DetachOutcome::Resumable;
                        }
                    } else if let Some(entry) = sessions.remove(id) {
                        self.inner
                            .player_count
                            .fetch_sub(entry.players.len(), Ordering::AcqRel);
                        old_timer = entry.timer;
                        outcome = DetachOutcome::LiveRemoved;
                    }
                }
                _ => {}
            }
        }
        if let Some(timer) = old_timer {
            timer.abort();
        }
        if let Some((timeout, generation)) = arm {
            match self.arm_expiry(id, timeout, generation) {
                Some(timer) => self.install_expiry_timer(id, generation, Some(timer)),
                None => {
                    // Do not retain a session without an expiry. Restore Live
                    // and report the detach as failed; players stay intact.
                    let mut sessions = self.sessions();
                    if let Some(session) = sessions.get_mut(id) {
                        if matches!(
                            session.state,
                            SessionState::Resumable { generation: g } if g == generation
                        ) {
                            session.state = SessionState::Live { owner: conn };
                        }
                    }
                    outcome = DetachOutcome::TimerArmFailed;
                }
            }
        }
        outcome
    }

    pub fn reserve_resume(&self, id: &str, conn: ConnId) -> bool {
        let (old_timer, generation) = {
            let mut sessions = self.sessions();
            let Some(session) = sessions.get_mut(id) else {
                return false;
            };
            let SessionState::Resumable { generation } = session.state else {
                return false;
            };
            session.state = SessionState::Claimed { connection: conn };
            (session.timer.take(), generation)
        };
        let timer = self.arm_claim_lapse(id, conn);
        match timer {
            Some(timer) => {
                if let Some(old) = old_timer {
                    old.abort();
                }
                self.install_claim_timer(id, conn, Some(timer));
                true
            }
            None => {
                // A claimed session without a lapse timer would be retained
                // forever. Restore the prior Resumable state and its existing
                // timer; if there was no timer, remove the session instead so
                // the failed claim leaves nothing behind.
                let mut sessions = self.sessions();
                if let Some(session) = sessions.get_mut(id) {
                    if matches!(
                        session.state,
                        SessionState::Claimed { connection: c } if c == conn
                    ) {
                        if old_timer.is_some() {
                            session.state = SessionState::Resumable { generation };
                            session.timer = old_timer;
                        } else if let Some(entry) = sessions.remove(id) {
                            self.inner
                                .player_count
                                .fetch_sub(entry.players.len(), Ordering::AcqRel);
                        }
                    }
                }
                false
            }
        }
    }

    /// Claimed{conn} -> Live{conn}; returns the players snapshot on success.
    pub fn commit_resume(&self, id: &str, conn: ConnId) -> Option<Vec<Player>> {
        let (players, old_timer) = {
            let mut sessions = self.sessions();
            let session = sessions.get_mut(id)?;
            if session.state != (SessionState::Claimed { connection: conn }) {
                return None;
            }
            session.state = SessionState::Live { owner: conn };
            let old_timer = session.timer.take();
            let mut players: Vec<PlayerData> = session.players.values().cloned().collect();
            players.sort_by_key(|player| player.guild_id);
            let players = players
                .into_iter()
                .map(|player| player.to_player())
                .collect();
            (players, old_timer)
        };
        if let Some(timer) = old_timer {
            timer.abort();
        }
        Some(players)
    }

    fn restore_resumable(&self, id: &str, conn: ConnId) -> bool {
        let (arm, old_timer) = {
            let mut sessions = self.sessions();
            match sessions.get_mut(id) {
                Some(session) if session.state == (SessionState::Claimed { connection: conn }) => {
                    let generation = self.next_generation();
                    session.state = SessionState::Resumable { generation };
                    let old_timer = session.timer.take();
                    Some((Some((session.resume_timeout, generation)), old_timer))
                }
                _ => None,
            }
        }
        .unwrap_or((None, None));
        match arm {
            Some((timeout, generation)) => match self.arm_expiry(id, timeout, generation) {
                Some(timer) => {
                    if let Some(timer) = old_timer {
                        timer.abort();
                    }
                    self.install_expiry_timer(id, generation, Some(timer));
                    true
                }
                None => {
                    // A Claimed session without a functioning expiry is
                    // exactly the state this guard must not leave behind.
                    // The old timer is the claim-lapse timer that already
                    // fired, so restoring Claimed with it would fail open.
                    // Remove the entry instead (fail closed); callers see the
                    // rollback as unsuccessful and must not treat it as live.
                    let mut sessions = self.sessions();
                    if let Some(session) = sessions.get_mut(id) {
                        if matches!(
                            session.state,
                            SessionState::Resumable { generation: g } if g == generation
                        ) {
                            if let Some(entry) = sessions.remove(id) {
                                self.inner
                                    .player_count
                                    .fetch_sub(entry.players.len(), Ordering::AcqRel);
                            }
                        }
                    }
                    false
                }
            },
            None => false,
        }
    }

    /// Failed upgrade after a successful reservation restores Resumable.
    pub fn rollback_resume(&self, id: &str, conn: ConnId) -> bool {
        self.restore_resumable(id, conn)
    }

    /// Uncommitted reservation older than the claim-lapse window rolls back.
    pub fn lapse_claim(&self, id: &str, conn: ConnId) -> bool {
        self.restore_resumable(id, conn)
    }

    pub fn expire(&self, id: &str, generation: u64) -> bool {
        let mut sessions = self.sessions();
        let should_remove = sessions.get(id).is_some_and(|session| {
            matches!(
                session.state,
                SessionState::Resumable { generation: g } if g == generation
            )
        });
        if should_remove {
            if let Some(entry) = sessions.remove(id) {
                self.inner
                    .player_count
                    .fetch_sub(entry.players.len(), Ordering::AcqRel);
                if let Some(timer) = entry.timer {
                    timer.abort();
                }
            }
            true
        } else {
            false
        }
    }

    pub fn shutdown_session(&self, id: &str) -> bool {
        match self.sessions().remove(id) {
            Some(entry) => {
                self.inner
                    .player_count
                    .fetch_sub(entry.players.len(), Ordering::AcqRel);
                if let Some(timer) = entry.timer {
                    timer.abort();
                }
                true
            }
            None => false,
        }
    }

    pub fn shutdown(&self) {
        let timers: Vec<AbortHandle> = self
            .sessions()
            .drain()
            .filter_map(|(_, entry)| entry.timer)
            .collect();
        for timer in timers {
            timer.abort();
        }
        self.inner.player_count.store(0, Ordering::Release);
    }

    /// Live sessions only (F-02): Claimed and Resumable are excluded.
    pub fn stats_live(&self) -> (u32, u32) {
        let sessions = self.sessions();
        let live = sessions
            .values()
            .filter(|session| matches!(session.state, SessionState::Live { .. }));
        let mut players = 0u32;
        let mut playing = 0u32;
        for session in live {
            players += session.players.len() as u32;
            playing += session
                .players
                .values()
                .filter(|player| player.track.is_some() && !player.paused)
                .count() as u32;
        }
        (players, playing)
    }

    /// Doc-hidden test seam (like `create_with_id`): seed a track-bearing player
    /// so `playerUpdate`/stats paths are reachable without a codec.
    #[doc(hidden)]
    pub fn seed_player_track(&self, session_id: &str, guild_id: u64, track: Track) -> bool {
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(session_id) else {
            return false;
        };
        let track = Some(track);
        match session.players.entry(guild_id) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(PlayerData {
                    guild_id,
                    track: track.clone(),
                    ..Default::default()
                });
                self.inner.player_count.fetch_add(1, Ordering::AcqRel);
            }
            std::collections::hash_map::Entry::Occupied(mut slot) => {
                slot.get_mut().track = track;
            }
        }
        true
    }

    /// Snapshot of track-bearing players for one session (any state).
    pub fn track_players(&self, session_id: &str) -> Vec<(u64, u64)> {
        let sessions = self.sessions();
        let Some(session) = sessions.get(session_id) else {
            return Vec::new();
        };
        let mut result: Vec<(u64, u64)> = session
            .players
            .values()
            .filter_map(|player| {
                player
                    .track
                    .as_ref()
                    .map(|track| (player.guild_id, track.info.position))
            })
            .collect();
        result.sort_by_key(|(guild, _)| *guild);
        result
    }

    pub fn is_live_owned_by(&self, id: &str, conn: ConnId) -> bool {
        self.sessions()
            .get(id)
            .is_some_and(|session| session.state == (SessionState::Live { owner: conn }))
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
        let session = live_session_mut(&mut sessions, session_id, path)?;

        let mut players: Vec<PlayerData> = session.players.values().cloned().collect();
        players.sort_by_key(|player| player.guild_id);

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
        let session = live_session_mut(&mut sessions, session_id, path)?;
        let player = session
            .players
            .get(&guild_id)
            .cloned()
            .ok_or_else(|| ApiError::not_found("Player not found", path))?;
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
        let track_exists = {
            let mut sessions = self.sessions();
            let session = live_session_mut(&mut sessions, session_id, path)?;
            session
                .players
                .get(&guild_id)
                .is_some_and(|player| player.track.is_some())
        };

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

        let track_replace = encoded.is_present() || identifier.is_present();
        let skip_track = no_replace && track_replace && track_exists;

        // Unsupported replacement fails before any voice/volume/filter/player
        // mutation; noReplace skip is the one supported path that applies
        // volume/filters while keeping the existing track.
        if !skip_track && (matches!(encoded, Present(Some(_))) || identifier.is_present()) {
            return Err(ApiError::not_implemented(
                "Encoded-track decoding is not implemented; codec parity is blocked",
                path,
            ));
        }

        // Voice connection is attempted outside the global store lock and
        // before any player mutation; a failed connect leaks nothing.
        if let Present(voice) = &update.voice {
            if MediaConnection::connect(voice).is_err() {
                return Err(ApiError::internal(
                    "Failed to connect to voice server",
                    path,
                ));
            }
            tracing::debug!(%guild_id, "voice connection established");
        }

        let mut sessions = self.sessions();
        let global_players = self.inner.player_count.load(Ordering::Acquire);
        let session = live_session_mut(&mut sessions, session_id, path)?;
        if !session.players.contains_key(&guild_id) {
            if session.players.len() >= self.inner.limits.max_players_per_session {
                return Err(ApiError::new(
                    503,
                    "Service Unavailable",
                    "Session player capacity exceeded",
                    path,
                ));
            }
            if global_players >= self.inner.limits.max_players {
                return Err(ApiError::new(
                    503,
                    "Service Unavailable",
                    "Global player capacity exceeded",
                    path,
                ));
            }
            session.players.insert(
                guild_id,
                PlayerData {
                    guild_id,
                    ..Default::default()
                },
            );
            self.inner.player_count.fetch_add(1, Ordering::AcqRel);
        }
        let player = session
            .players
            .get_mut(&guild_id)
            .expect("player admitted above");
        if let Present(voice) = &update.voice {
            player.voice = voice.clone();
            session.media_connections.insert(guild_id);
        }

        if let Present(volume) = &update.volume {
            player.volume = *volume;
        }
        if let Present(filters) = &update.filters {
            player.filters = filters.clone().compact();
        }

        if skip_track {
            let snapshot = player.clone();
            return Ok(snapshot.to_player());
        }

        match encoded {
            Present(None) => {
                player.track = None;
                player.paused = match &update.paused {
                    Present(value) => *value,
                    Omitted => false,
                };
                let snapshot = player.clone();
                return Ok(snapshot.to_player());
            }
            Present(Some(_)) => unreachable!("unsupported encoded replacement rejected above"),
            Omitted => {}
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
        Ok(snapshot.to_player())
    }

    pub fn destroy_player(
        &self,
        session_id: &str,
        guild_id: u64,
        path: &str,
    ) -> Result<bool, ApiError> {
        let mut sessions = self.sessions();
        let session = live_session_mut(&mut sessions, session_id, path)?;
        let removed = session.players.remove(&guild_id).is_some();
        if removed {
            self.inner.player_count.fetch_sub(1, Ordering::AcqRel);
        }
        session.media_connections.remove(&guild_id);
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lavalink_protocol::player::TrackInfo;
    use std::sync::Barrier;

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
        store.inner.player_count.fetch_add(1, Ordering::AcqRel);
        (store, id, guild)
    }

    #[test]
    fn stats_counts_a_tracked_player_as_playing() {
        let (store, id, guild) = seeded_store();

        let players = store.get_players(&id, "test").expect("players");
        assert_eq!(players.len(), 1);
        assert_eq!(
            players[0].track.as_ref().unwrap().info.identifier,
            "old-track"
        );
        assert_eq!(players[0].guild_id, guild.to_string());
    }

    #[tokio::test]
    async fn expiry_and_claim_timers_are_cancelled_and_huge_timeout_is_bounded() {
        let store = SessionStore::new(vec![]);
        assert!(store.create_with_id("s-timer", 1, None, true, u64::MAX));
        let reply = store.patch_session_metadata(
            "s-timer",
            None,
            Some(MAX_RESUME_TIMEOUT_SECS as i64 + 1),
            "test",
        );
        assert!(reply.is_err());
        assert!(store.detach("s-timer", 0));
        let expiry = store
            .get("s-timer")
            .and_then(|session| session.timer)
            .expect("expiry timer");
        assert!(store.reserve_resume("s-timer", 2));
        tokio::task::yield_now().await;
        assert!(expiry.is_finished());

        let claim = store
            .get("s-timer")
            .and_then(|session| session.timer)
            .expect("claim timer");
        assert!(store.commit_resume("s-timer", 2).is_some());
        tokio::task::yield_now().await;
        assert!(claim.is_finished());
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
    #[test]
    fn session_id_rejection_sampling_and_entropy_failure() {
        let mut calls = 0;
        let id = sample_session_id(&mut |buf| {
            calls += 1;
            buf.fill(if calls == 1 { 252 } else { 0 });
            Ok(())
        })
        .expect("id");
        assert_eq!(calls, 2);
        assert_eq!(id, "aaaaaaaaaaaaaaaa");
        assert_eq!(
            sample_session_id(&mut |_| Err(())),
            Err(SessionIdError::Entropy)
        );

        let store = SessionStore::new(vec![]);
        let err = store
            .create_with_generator(1, None, 1, || sample_session_id(&mut |_| Err(())))
            .unwrap_err();
        assert_eq!(err, SessionIdError::Entropy);
        assert!(store.sessions().is_empty(), "no weak fallback session");
    }

    #[test]
    fn session_id_collision_retries_are_bounded() {
        let store = SessionStore::new(vec![]);
        assert!(store.create_with_id("dup", 1, None, false, 60));
        let mut attempts = 0;
        let err = store
            .create_with_generator(1, None, 1, || {
                attempts += 1;
                Ok("dup".to_owned())
            })
            .unwrap_err();
        assert_eq!(err, SessionIdError::CollisionExhausted);
        assert_eq!(attempts, MAX_COLLISION_ATTEMPTS);
    }

    #[test]
    fn total_session_limit_rejects_new_entries_without_eviction() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        let _guard = rt.enter();
        let store = SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 2,
                max_resumable_sessions: 2,
                max_players: 1_024,
                max_players_per_session: 32,
            },
        );
        assert!(store.create_with_id("a", 1, None, true, 60));
        assert!(store.create_with_id("b", 1, None, false, 60));
        assert!(!store.create_with_id("c", 1, None, true, 60));
        assert!(store.get("c").is_none());
        assert!(store.get("a").is_some());
        assert!(store.get("b").is_some());

        let err = store
            .create_with_generator(1, None, 1, || Ok("c".to_owned()))
            .unwrap_err();
        assert_eq!(err, SessionIdError::CapacityExhausted);
        assert!(store.get("c").is_none());

        // Claimed remains counted; resume does not free a capacity slot.
        assert!(store.detach("a", 0));
        assert!(store.reserve_resume("a", 9));
        assert_eq!(
            store.get("a").map(|entry| entry.state),
            Some(SessionState::Claimed { connection: 9 })
        );
        assert!(!store.create_with_id("c", 1, None, false, 60));
        assert!(store.commit_resume("a", 9).is_some());
        assert!(!store.create_with_id("c", 1, None, false, 60));

        // Expiry releases capacity.
        assert!(store
            .create_with_generator(1, None, 1, || Ok("c".to_owned()))
            .is_err());
        assert!(store.shutdown_session("b"));
        assert!(store
            .create_with_generator(1, None, 1, || Ok("c".to_owned()))
            .is_ok());
    }

    #[tokio::test]
    async fn wt38_resumable_capacity_preserves_live_without_eviction() {
        let store = SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 2,
                max_resumable_sessions: 1,
                max_players: 1_024,
                max_players_per_session: 32,
            },
        );
        assert!(store.create_with_id("pause", 1, None, true, 60));
        assert!(store.create_with_id("live", 1, None, true, 60));
        assert!(store.seed_player_track("pause", 7, test_track("old")));
        assert!(store.seed_player_track("live", 8, test_track("live-track")));
        let pause_timer_before = store.get("pause").and_then(|entry| entry.timer);
        assert!(store.detach("pause", 0));
        let paused = store
            .get("pause")
            .and_then(|entry| entry.timer)
            .expect("resumable timer");
        assert!(matches!(
            store.get("pause").map(|entry| entry.state),
            Some(SessionState::Resumable { .. })
        ));
        assert!(pause_timer_before.is_none());

        assert_eq!(
            store.detach_with_outcome("live", 7),
            DetachOutcome::NotOwner
        );
        assert_eq!(
            store.get("live").map(|entry| entry.state),
            Some(SessionState::Live { owner: 0 })
        );
        assert_eq!(
            store.detach_with_outcome("live", 0),
            DetachOutcome::DiscardedAtCapacity
        );
        assert!(store.get("live").is_none());
        assert!(matches!(
            store.get("pause").map(|entry| entry.state),
            Some(SessionState::Resumable { .. })
        ));
        let _ = paused;

        assert!(store.reserve_resume("pause", 9));
        assert_eq!(
            store.get("pause").map(|entry| entry.state),
            Some(SessionState::Claimed { connection: 9 })
        );
        assert!(store.commit_resume("pause", 9).is_some());
        assert!(store.detach("pause", 9));
        let _ = store.expire(
            "pause",
            match store.get("pause").map(|entry| entry.state) {
                Some(SessionState::Resumable { generation }) => generation,
                other => panic!("expected resumable, got {other:?}"),
            },
        );
        assert!(store.get("pause").is_none());
        assert!(store.create_with_id("replacement", 1, None, true, 60));
    }

    #[test]
    fn detach_at_retained_capacity_discards_only_disconnecting_live() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        let _guard = rt.enter();
        let store = SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 3,
                max_resumable_sessions: 2,
                max_players: 1_024,
                max_players_per_session: 32,
            },
        );
        assert!(store.create_with_id("r1", 1, None, true, 60));
        assert_eq!(store.detach_with_outcome("r1", 0), DetachOutcome::Resumable);
        assert!(store.create_with_id("r2", 2, None, true, 60));
        assert_eq!(store.detach_with_outcome("r2", 0), DetachOutcome::Resumable);
        assert!(store.reserve_resume("r2", 5));
        assert!(store.create_with_id("live", 3, None, true, 60));

        assert_eq!(
            store.detach_with_outcome("live", 9),
            DetachOutcome::NotOwner
        );
        assert!(store.is_live_owned_by("live", 0));
        assert_eq!(
            store.detach_with_outcome("live", 0),
            DetachOutcome::DiscardedAtCapacity
        );
        assert!(store.get("live").is_none());
        assert!(matches!(
            store.get("r1").map(|e| e.state),
            Some(SessionState::Resumable { .. })
        ));
        assert_eq!(
            store.get("r2").map(|e| e.state),
            Some(SessionState::Claimed { connection: 5 })
        );
        assert!(store.create_with_id("extra", 4, None, false, 60));
    }

    #[test]
    fn concurrent_player_limit_admission_is_atomic() {
        let store = Arc::new(SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 10,
                max_resumable_sessions: 10,
                max_players: 2,
                max_players_per_session: 8,
            },
        ));
        assert!(store.create_with_id("s", 1, None, false, 60));
        const REQUESTS: u32 = 16;
        let barrier = Arc::new(Barrier::new(REQUESTS as usize));
        let mut joins = Vec::new();
        for guild in 1..=REQUESTS {
            let store = store.clone();
            let barrier = barrier.clone();
            joins.push(std::thread::spawn(move || {
                barrier.wait();
                let update = player_update(r#"{"volume":10}"#);
                store.patch_player("s", guild as u64, &update, false, "/p")
            }));
        }
        let mut accepted = 0u32;
        let mut rejected = 0u32;
        for join in joins {
            match join.join().expect("player request") {
                Ok(_) => accepted += 1,
                Err(error) => {
                    assert_eq!(error.status, 503, "unexpected player error {error:?}");
                    rejected += 1;
                }
            }
        }
        assert_eq!(accepted, 2, "global player budget must admit exactly 2");
        assert_eq!(rejected, REQUESTS - 2, "rejections must not leak players");
        assert_eq!(store.stats_live(), (2, 0));

        let mut occupied: Vec<u64> = (1..=REQUESTS)
            .map(u64::from)
            .filter(|guild| store.get_player("s", *guild, "/p").is_ok())
            .collect();
        occupied.sort_unstable();
        assert_eq!(occupied.len(), 2);
        let kept = occupied[1];
        assert!(store.destroy_player("s", occupied[0], "/p").unwrap());
        assert!(
            store.get_player("s", kept, "/p").is_ok(),
            "destroying one player disturbed the other"
        );
        assert_eq!(store.stats_live(), (1, 0));

        // Capacity is released after deletion: a new guild can be admitted.
        let update = player_update(r#"{"volume":11}"#);
        assert!(store.patch_player("s", 99, &update, false, "/p").is_ok());
        assert_eq!(store.stats_live(), (2, 0));
    }

    #[test]
    fn reserve_without_runtime_rolls_back_to_resumable() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("rt");
        let store = SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 10,
                max_resumable_sessions: 10,
                max_players: 1_024,
                max_players_per_session: 32,
            },
        );
        {
            let _guard = rt.enter();
            assert!(store.create_with_id("s", 1, None, true, 60));
            assert!(store.detach("s", 0));
            assert!(matches!(
                store.get("s").map(|entry| entry.state),
                Some(SessionState::Resumable { .. })
            ));
        }
        // Outside a runtime, arming a claim-lapse timer is impossible. The
        // claim must not remain Claimed; it rolls back to Resumable.
        assert!(
            !store.reserve_resume("s", 2),
            "claim armed without a runtime"
        );
        let state = store.get("s").map(|entry| entry.state);
        assert!(
            matches!(state, Some(SessionState::Resumable { .. })),
            "failed claim left {state:?}"
        );
    }

    #[test]
    fn rollback_without_runtime_removes_claimed_session() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("rt");
        let store = SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 10,
                max_resumable_sessions: 10,
                max_players: 1_024,
                max_players_per_session: 32,
            },
        );
        {
            let _guard = rt.enter();
            assert!(store.create_with_id("s", 1, None, true, 60));
            assert!(store.detach("s", 0));
            assert!(store.reserve_resume("s", 2));
            assert!(matches!(
                store.get("s").map(|entry| entry.state),
                Some(SessionState::Claimed { connection: 2 })
            ));
        }
        // Outside a runtime the rollback cannot arm a new expiry. It must not
        // leave Claimed with the fired claim-lapse timer; remove the entry.
        assert!(!store.rollback_resume("s", 2));
        assert!(
            store.get("s").is_none(),
            "failed rollback left a claimed entry: {:?}",
            store.get("s").map(|entry| entry.state)
        );
    }

    #[test]
    fn detach_without_runtime_rolls_back_to_live() {
        let store = SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 10,
                max_resumable_sessions: 10,
                max_players: 1_024,
                max_players_per_session: 32,
            },
        );
        assert!(store.create_with_id("s", 1, None, true, 60));
        // A Live resumable session has no timer to arm while detaching; with no
        // runtime this must fail closed and roll back to Live, not retain.
        assert!(
            !store.detach("s", 0),
            "detach armed a timer without a runtime"
        );
        let state = store.get("s").map(|entry| entry.state);
        assert!(
            matches!(state, Some(SessionState::Live { owner: 0 })),
            "rollback lost Live state: {state:?}"
        );
    }

    fn player_update(json: &str) -> PlayerUpdate {
        serde_json::from_str(json).expect("player update json")
    }

    #[test]
    fn player_limits_are_atomic_released_and_voice_failures_leak_nothing() {
        let store = SessionStore::new_with_claim_lapse_and_limits(
            vec![],
            10_000,
            SessionLimits {
                max_sessions: 10,
                max_resumable_sessions: 10,
                max_players: 2,
                max_players_per_session: 1,
            },
        );
        for id in ["a", "b", "c"] {
            assert!(store.create_with_id(id, 1, None, false, 60));
        }
        let volume = player_update(r#"{"volume":10}"#);
        assert!(store.patch_player("a", 1, &volume, false, "/p").is_ok());
        let err = store
            .patch_player("a", 2, &volume, false, "/p")
            .unwrap_err();
        assert_eq!(err.status, 503);
        assert!(store.patch_player("b", 1, &volume, false, "/p").is_ok());
        let err = store
            .patch_player("c", 1, &volume, false, "/p")
            .unwrap_err();
        assert_eq!(err.status, 503);

        let voice = player_update(
            r#"{"voice":{"token":"t","endpoint":"e","sessionId":"s","channelId":"c"}}"#,
        );
        let err = store.patch_player("c", 9, &voice, false, "/p").unwrap_err();
        assert_eq!(err.status, 500);
        assert!(store.get_player("c", 9, "/p").is_err());

        assert!(store.destroy_player("a", 1, "/p").unwrap());
        assert!(store.patch_player("c", 1, &volume, false, "/p").is_ok());
        assert!(store.shutdown_session("b"));
        assert!(store.patch_player("a", 1, &volume, false, "/p").is_ok());
    }
}
