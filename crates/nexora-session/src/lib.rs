use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use nexora_audio_pipeline::OpusFrame;
use nexora_audio_types::AudioFormat;
use nexora_common::{ApiVersion, SessionId, TimestampMs, TrackId};
use nexora_error::{NexoraError, NexoraResult};
use nexora_protocol::{
    CreateSessionRequest, CreateSessionResponse, EventEnvelope, PlayRequest, SessionEventType,
    SessionState,
};
use serde_json::{Value, json};
use tokio::sync::{RwLock, broadcast, watch};
use tokio::task::JoinHandle;

pub mod durable;
pub mod events;
pub mod limits;
pub mod nexora;

pub use events::{EVENT_SEQUENCE_KEY, EventGap, EventRead, EventSubscriber, event_sequence};
pub use limits::{DecoderLimit, DecoderReservation, LimitExceeded, LimitKind, ResourceLimits};
pub use nexora::{
    NexoraPlayerRecord, NexoraSessionContext, NexoraSessionManager, PLAYER_UPDATE_INTERVAL_SECONDS,
};

/// Default per-session queue bound used by [`SessionManager::new`].
pub const DEFAULT_QUEUE_CAPACITY: usize = 1_024;

/// Signals sent from session state to the single active playback task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackSignal {
    Pause,
    Resume,
    Stop,
    Seek(u64),
    SetVolume(u8),
}

/// Per-session broadcast channel for Opus frames produced by the pacing task.
#[derive(Debug, Default)]
pub struct PlaybackRegistry {
    sessions: RwLock<HashMap<SessionId, broadcast::Sender<OpusFrame>>>,
}

impl PlaybackRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a broadcast sender for a session. Returns `true` when this is
    /// the first sender registered (the pacing task should start producing).
    pub async fn register(
        &self,
        session_id: &SessionId,
        sender: broadcast::Sender<OpusFrame>,
    ) -> bool {
        let mut sessions = self.sessions.write().await;
        sessions.insert(session_id.clone(), sender).is_none()
    }

    /// Remove the broadcast sender for a session (playback ended or session
    /// stopped).
    pub async fn deregister(&self, session_id: &SessionId) {
        let mut sessions = self.sessions.write().await;
        sessions.remove(session_id);
    }

    /// Send one Opus frame to all subscribers of a session's audio channel.
    pub async fn send_frame(&self, session_id: &SessionId, frame: OpusFrame) -> bool {
        let sessions = self.sessions.read().await;
        match sessions.get(session_id) {
            Some(sender) => sender.send(frame).is_ok(),
            None => false,
        }
    }

    /// Returns `true` when a session currently has an audio channel registered.
    pub async fn has_channel(&self, session_id: &SessionId) -> bool {
        let sessions = self.sessions.read().await;
        sessions.contains_key(session_id)
    }

    /// Subscribe to Opus frames for a session. Returns `None` when no audio
    /// channel is registered for the session.
    pub async fn subscribe(
        &self,
        session_id: &SessionId,
    ) -> Option<broadcast::Receiver<OpusFrame>> {
        let sessions = self.sessions.read().await;
        sessions.get(session_id).map(|sender| sender.subscribe())
    }
}

/// A bounded queue rejected one more track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueFull {
    pub capacity: usize,
}

impl fmt::Display for QueueFull {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "queue is full at capacity {}", self.capacity)
    }
}

impl std::error::Error for QueueFull {}

#[derive(Debug, Clone)]
struct SessionRecord {
    status: String,
    current_track: Option<TrackId>,
    position_ms: u64,
    volume: u8,
    queue: VecDeque<TrackId>,
    output: AudioFormat,
    playback: Option<watch::Sender<PlaybackSignal>>,
    audio_out: Option<broadcast::Sender<OpusFrame>>,
    /// Handle to the active playback task, so a replacement task can abort it.
    playback_task: Option<Arc<JoinHandle<()>>>,
    /// When the session was last changed, in milliseconds since the epoch.
    updated_at_ms: u64,
    /// The length of the current track, when the source knows it.
    track_length_ms: Option<u64>,
}

impl SessionRecord {
    /// Records that the session changed just now.
    fn touch(&mut self) {
        self.updated_at_ms = TimestampMs::now().as_millis();
    }
}

/// The number of tracks a session queue holds when no other limit is set.
pub const DEFAULT_MAX_QUEUE_LENGTH: usize = 1_000;

/// The number of sessions the manager holds when no other limit is set.
pub const DEFAULT_MAX_SESSIONS: usize = 100;

#[derive(Debug)]
pub struct SessionManager {
    sessions: RwLock<HashMap<SessionId, SessionRecord>>,
    audio: PlaybackRegistry,
    events: broadcast::Sender<EventEnvelope>,
    counter: AtomicU64,
    event_sequence: AtomicU64,
    queue_capacity: usize,
    limits: std::sync::RwLock<ResourceLimits>,
    decoders: DecoderLimit,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    pub fn new() -> Self {
        Self::with_queue_capacity(DEFAULT_QUEUE_CAPACITY)
    }

    /// Builds a manager whose per-session queue holds at most `capacity`
    /// tracks. A zero capacity is clamped to one so a session can still make
    /// progress; the queue is never unbounded.
    pub fn with_queue_capacity(capacity: usize) -> Self {
        let limits = ResourceLimits {
            max_queue_depth: capacity.max(1),
            ..ResourceLimits::default()
        };
        Self::with_resource_limits(limits)
    }

    /// Builds a manager whose session queues hold at most `max_queue_length`
    /// tracks. A capacity of zero is refused.
    pub fn with_max_queue_length(max_queue_length: usize) -> NexoraResult<Self> {
        Self::with_limits(max_queue_length, DEFAULT_MAX_SESSIONS)
    }

    /// Builds a manager with queue-depth and session-count bounds.
    pub fn with_limits(max_queue_length: usize, max_sessions: usize) -> NexoraResult<Self> {
        if max_queue_length == 0 {
            return Err(NexoraError::config(
                "the queue capacity must be at least one track",
            ));
        }
        if max_sessions == 0 {
            return Err(NexoraError::config(
                "the session limit must be at least one session",
            ));
        }
        let limits = ResourceLimits {
            max_sessions,
            max_queue_depth: max_queue_length,
            ..ResourceLimits::default()
        };
        Ok(Self::with_resource_limits(limits))
    }

    fn with_resource_limits(limits: ResourceLimits) -> Self {
        let (events, _receiver) = broadcast::channel(256);
        let queue_capacity = limits.max_queue_depth;
        Self {
            sessions: RwLock::new(HashMap::new()),
            audio: PlaybackRegistry::new(),
            events,
            counter: AtomicU64::new(0),
            event_sequence: AtomicU64::new(0),
            queue_capacity,
            limits: std::sync::RwLock::new(limits),
            decoders: DecoderLimit::new(limits.max_decoder_instances),
        }
    }

    /// The largest number of tracks one session queue may hold.
    pub fn max_queue_length(&self) -> usize {
        self.queue_capacity
    }

    /// The largest number of sessions the manager holds.
    pub fn max_sessions(&self) -> usize {
        self.resource_limits().max_sessions
    }

    /// The number of events emitted so far; the next event uses this + 1.
    pub fn event_sequence(&self) -> u64 {
        self.event_sequence.load(Ordering::SeqCst)
    }

    /// The configured per-session queue bound.
    pub fn queue_capacity(&self) -> usize {
        self.queue_capacity
    }

    /// Replaces the resource bounds. Decoder reservations already handed out
    /// remain valid; new reservations use the new bound.
    pub fn set_resource_limits(&self, limits: ResourceLimits) {
        self.decoders.set_max(limits.max_decoder_instances);
        let mut current = self
            .limits
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *current = limits;
    }

    pub fn resource_limits(&self) -> ResourceLimits {
        *self
            .limits
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Advisory check for the session-count bound. Creation itself also
    /// enforces the bound while holding the state lock.
    pub async fn check_session_limit(&self) -> NexoraResult<()> {
        let limits = self.resource_limits();
        let current = self.sessions.read().await.len();
        if current >= limits.max_sessions {
            return Err(NexoraError::service_with_source(
                "session limit reached",
                LimitExceeded {
                    kind: LimitKind::MaxSessions,
                    limit: limits.max_sessions,
                    requested: current + 1,
                },
            ));
        }
        Ok(())
    }

    /// Advisory check for a session's queue depth. A missing session has a
    /// depth of zero and therefore passes the bound.
    pub async fn check_queue_depth(&self, session_id: &SessionId) -> NexoraResult<()> {
        let limits = self.resource_limits();
        let current = self
            .sessions
            .read()
            .await
            .get(session_id)
            .map_or(0, |record| record.queue.len());
        if current >= limits.max_queue_depth {
            return Err(NexoraError::service_with_source(
                "queue depth limit reached",
                LimitExceeded {
                    kind: LimitKind::QueueDepth,
                    limit: limits.max_queue_depth,
                    requested: current + 1,
                },
            ));
        }
        Ok(())
    }

    /// Reserves one bounded decoder-instance slot.
    pub fn try_reserve_decoder(&self) -> NexoraResult<DecoderReservation> {
        self.decoders.try_reserve()
    }

    pub fn decoder_reservation_count(&self) -> usize {
        self.decoders.in_use()
    }

    /// Subscribes to sequence-aware event delivery.
    pub fn event_subscriber(&self) -> EventSubscriber {
        EventSubscriber::new(self.subscribe())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<EventEnvelope> {
        self.events.subscribe()
    }

    /// Returns the per-session Opus frame broadcast registry.
    pub fn audio_registry(&self) -> &PlaybackRegistry {
        &self.audio
    }

    /// Attach the one playback task allowed to own this session.
    pub async fn attach_playback(
        &self,
        session_id: &SessionId,
        sender: watch::Sender<PlaybackSignal>,
        audio_out: broadcast::Sender<OpusFrame>,
    ) -> NexoraResult<()> {
        let mut sessions = self.sessions.write().await;
        let record = sessions
            .get_mut(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        record.playback = Some(sender);
        record.audio_out = Some(audio_out);
        Ok(())
    }

    /// Remove a playback task that has ended or been replaced.
    pub async fn detach_playback(&self, session_id: &SessionId) {
        let mut sessions = self.sessions.write().await;
        if let Some(record) = sessions.get_mut(session_id) {
            record.playback = None;
            record.audio_out = None;
            if let Some(handle) = record.playback_task.take() {
                handle.abort();
            }
        }
    }

    /// Abort the active playback task without touching session state.
    ///
    /// Called by `start_playback` before spawning a replacement task for the
    // same session, so a replaced track never runs two playback tasks at once.
    pub async fn abort_playback_task(&self, session_id: &SessionId) {
        let mut sessions = self.sessions.write().await;
        let abort = sessions
            .get_mut(session_id)
            .and_then(|record| record.playback_task.take());
        if let Some(handle) = abort {
            handle.abort();
        }
    }

    /// Store the playback task handle so a replacement task can abort it.
    pub async fn store_playback_task(&self, session_id: &SessionId, handle: Arc<JoinHandle<()>>) {
        let mut sessions = self.sessions.write().await;
        if let Some(record) = sessions.get_mut(session_id) {
            record.playback_task = Some(handle);
        }
    }

    fn signal_playback(&self, session_id: &SessionId, signal: PlaybackSignal) {
        let sessions = self.sessions.try_read();
        if let Ok(sessions) = sessions
            && let Some(record) = sessions.get(session_id)
            && let Some(sender) = &record.playback
            && let Err(error) = sender.send(signal)
        {
            tracing::debug!(%session_id, %error, "the playback task took no signal");
        }
    }

    /// Advance the authoritative position from the playback task.
    pub async fn update_position(
        &self,
        session_id: &SessionId,
        position_ms: u64,
    ) -> NexoraResult<()> {
        let mut sessions = self.sessions.write().await;
        let record = sessions
            .get_mut(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        record.position_ms = position_ms;
        record.touch();
        Ok(())
    }

    /// Mark the current track as finished and clear it from the session.
    /// Queue auto-advance belongs to the playback task, not session state.
    pub async fn finish(&self, session_id: &SessionId) -> NexoraResult<()> {
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            record.status = "stopped".to_string();
            record.current_track = None;
            record.position_ms = 0;
            record.playback = None;
            record.touch();
        }
        self.emit(
            session_id,
            SessionEventType::TrackEnded,
            json!({ "reason": "finished" }),
        );
        Ok(())
    }

    /// Mark the current track as ended while the playback task keeps running.
    ///
    /// The playback task owns queue advancement: it clears the finished track
    /// here and then starts the next queued one.
    pub async fn end_track(&self, session_id: &SessionId) -> NexoraResult<()> {
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            record.current_track = None;
            record.position_ms = 0;
            record.touch();
        }
        self.emit(
            session_id,
            SessionEventType::TrackEnded,
            json!({ "reason": "finished" }),
        );
        Ok(())
    }

    /// Mark the current track as failed and clear it from the session.
    pub async fn fail(&self, session_id: &SessionId, reason: &str) -> NexoraResult<()> {
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            record.status = "stopped".to_string();
            record.current_track = None;
            record.position_ms = 0;
            record.playback = None;
            record.touch();
        }
        self.emit(
            session_id,
            SessionEventType::TrackFailed,
            json!({ "reason": reason }),
        );
        Ok(())
    }

    pub async fn create(&self, output: AudioFormat) -> NexoraResult<CreateSessionResponse> {
        let sequence = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        let session_id = SessionId::new(format!("nx_session_{sequence}"))?;
        self.create_with_id(session_id, output).await
    }

    /// Creates a session under a caller-chosen id.
    ///
    /// The Nexora nexora surface hands out its own sixteen-character session
    /// ids, and those ids must address the same session on every route.
    pub async fn create_with_id(
        &self,
        session_id: SessionId,
        output: AudioFormat,
    ) -> NexoraResult<CreateSessionResponse> {
        let mut sessions = self.sessions.write().await;
        let max_sessions = self.resource_limits().max_sessions;
        if sessions.len() >= max_sessions {
            return Err(NexoraError::service_with_source(
                "session limit reached",
                LimitExceeded {
                    kind: LimitKind::MaxSessions,
                    limit: max_sessions,
                    requested: sessions.len() + 1,
                },
            ));
        }
        let record = SessionRecord {
            status: "created".to_string(),
            current_track: None,
            position_ms: 0,
            volume: 100,
            queue: VecDeque::new(),
            output,
            playback: None,
            audio_out: None,
            playback_task: None,
            updated_at_ms: TimestampMs::now().as_millis(),
            track_length_ms: None,
        };
        sessions.insert(session_id.clone(), record);
        drop(sessions);
        self.emit(&session_id, SessionEventType::SessionCreated, json!({}));
        Ok(CreateSessionResponse {
            session_id,
            status: "created".to_string(),
            engine: "nexora".to_string(),
            api_version: ApiVersion::V1,
        })
    }

    pub async fn create_from_request(
        &self,
        request: CreateSessionRequest,
    ) -> NexoraResult<CreateSessionResponse> {
        self.create(request.output).await
    }

    pub async fn get(&self, session_id: &SessionId) -> NexoraResult<SessionState> {
        let sessions = self.sessions.read().await;
        let record = sessions
            .get(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        Ok(SessionState {
            session_id: session_id.clone(),
            status: record.status.clone(),
            position_ms: record.position_ms,
            volume: record.volume,
        })
    }

    pub async fn play(&self, session_id: &SessionId, request: PlayRequest) -> NexoraResult<()> {
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            if let Some(length) = record.track_length_ms
                && request.start_position_ms > length
            {
                return Err(NexoraError::invalid_input(
                    "the start position is past the end of the track",
                ));
            }
            record.current_track = Some(request.track_id.clone());
            record.position_ms = request.start_position_ms;
            record.status = "playing".to_string();
            record.touch();
        }
        self.emit(
            session_id,
            SessionEventType::TrackStarted,
            json!({ "track_id": request.track_id.as_str() }),
        );
        Ok(())
    }

    pub async fn pause(&self, session_id: &SessionId) -> NexoraResult<()> {
        self.set_status(session_id, "paused", SessionEventType::PlaybackPaused)
            .await?;
        self.signal_playback(session_id, PlaybackSignal::Pause);
        Ok(())
    }

    pub async fn resume(&self, session_id: &SessionId) -> NexoraResult<()> {
        self.set_status(session_id, "playing", SessionEventType::PlaybackResumed)
            .await?;
        self.signal_playback(session_id, PlaybackSignal::Resume);
        Ok(())
    }

    async fn set_status(
        &self,
        session_id: &SessionId,
        status: &str,
        event: SessionEventType,
    ) -> NexoraResult<()> {
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            record.status = status.to_string();
            record.touch();
        }
        self.emit(session_id, event, json!({}));
        Ok(())
    }

    pub async fn stop(&self, session_id: &SessionId) -> NexoraResult<()> {
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            record.status = "stopped".to_string();
            record.current_track = None;
            record.position_ms = 0;
            if let Some(handle) = record.playback_task.take() {
                handle.abort();
            }
            record.touch();
        }
        self.signal_playback(session_id, PlaybackSignal::Stop);
        self.emit(session_id, SessionEventType::PlaybackStopped, json!({}));
        Ok(())
    }

    pub async fn seek(&self, session_id: &SessionId, position_ms: u64) -> NexoraResult<()> {
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            if let Some(length) = record.track_length_ms
                && position_ms > length
            {
                return Err(NexoraError::invalid_input(
                    "the seek position is past the end of the track",
                ));
            }
            record.position_ms = position_ms;
            record.touch();
        }
        self.signal_playback(session_id, PlaybackSignal::Seek(position_ms));
        self.emit(
            session_id,
            SessionEventType::TrackPosition,
            json!({ "position_ms": position_ms }),
        );
        Ok(())
    }

    pub async fn set_volume(&self, session_id: &SessionId, volume: u8) -> NexoraResult<()> {
        if volume > 150 {
            return Err(NexoraError::invalid_input("volume out of range"));
        }
        {
            let mut sessions = self.sessions.write().await;
            let record = sessions
                .get_mut(session_id)
                .ok_or_else(|| NexoraError::service("session not found"))?;
            record.volume = volume;
            record.touch();
        }
        self.signal_playback(session_id, PlaybackSignal::SetVolume(volume));
        self.emit(
            session_id,
            SessionEventType::SessionReady,
            json!({ "volume": volume }),
        );
        Ok(())
    }

    pub async fn enqueue(&self, session_id: &SessionId, track_id: TrackId) -> NexoraResult<usize> {
        let len = self.try_enqueue(session_id, track_id).await?;
        self.emit(
            session_id,
            SessionEventType::QueueUpdated,
            json!({ "queue_length": len }),
        );
        Ok(len)
    }

    /// Enqueues one track with a typed failure for each rejection reason.
    pub async fn try_enqueue(
        &self,
        session_id: &SessionId,
        track_id: TrackId,
    ) -> NexoraResult<usize> {
        let mut sessions = self.sessions.write().await;
        let record = sessions
            .get_mut(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        let max_depth = self.resource_limits().max_queue_depth;
        let capacity = self.queue_capacity.min(max_depth);
        if record.queue.len() >= capacity {
            return Err(if max_depth < self.queue_capacity {
                NexoraError::service_with_source(
                    "queue depth limit reached",
                    LimitExceeded {
                        kind: LimitKind::QueueDepth,
                        limit: max_depth,
                        requested: record.queue.len() + 1,
                    },
                )
            } else {
                NexoraError::service_with_source(
                    "queue is full",
                    QueueFull {
                        capacity: self.queue_capacity,
                    },
                )
            });
        }
        record.queue.push_back(track_id);
        record.touch();
        Ok(record.queue.len())
    }

    pub async fn queue(&self, session_id: &SessionId) -> NexoraResult<Vec<TrackId>> {
        let sessions = self.sessions.read().await;
        let record = sessions
            .get(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        Ok(record.queue.iter().cloned().collect())
    }

    /// Records the length of the track that is playing.
    pub async fn set_track_length(
        &self,
        session_id: &SessionId,
        length_ms: Option<u64>,
    ) -> NexoraResult<()> {
        let mut sessions = self.sessions.write().await;
        let record = sessions
            .get_mut(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        record.track_length_ms = length_ms;
        record.touch();
        Ok(())
    }

    /// The length of the track that is playing, when it is known.
    pub async fn track_length(&self, session_id: &SessionId) -> NexoraResult<Option<u64>> {
        let sessions = self.sessions.read().await;
        let record = sessions
            .get(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        Ok(record.track_length_ms)
    }

    /// Pop the next queued track from the front (FIFO), returning `None` if the
    /// queue is empty. `VecDeque::pop_front` is O(1).
    pub async fn pop_next_queued(&self, session_id: &SessionId) -> NexoraResult<Option<TrackId>> {
        let mut sessions = self.sessions.write().await;
        let record = sessions
            .get_mut(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        Ok(record.queue.pop_front())
    }

    pub async fn current_track(&self, session_id: &SessionId) -> NexoraResult<Option<TrackId>> {
        let sessions = self.sessions.read().await;
        let record = sessions
            .get(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        Ok(record.current_track.clone())
    }

    pub async fn output_format(&self, session_id: &SessionId) -> NexoraResult<AudioFormat> {
        let sessions = self.sessions.read().await;
        let record = sessions
            .get(session_id)
            .ok_or_else(|| NexoraError::service("session not found"))?;
        Ok(record.output.clone())
    }

    fn emit(
        &self,
        session_id: &SessionId,
        event_type: SessionEventType,
        payload: serde_json::Value,
    ) {
        let sequence = self.event_sequence.fetch_add(1, Ordering::SeqCst) + 1;
        let mut payload = payload;
        match &mut payload {
            Value::Object(map) => {
                map.insert(EVENT_SEQUENCE_KEY.to_owned(), json!(sequence));
            }
            _ => {
                payload = json!({ "value": payload, "sequence": sequence });
            }
        }
        let envelope = EventEnvelope {
            event_id: format!("evt_{sequence}"),
            version: ApiVersion::V1,
            timestamp: TimestampMs::now(),
            session_id: session_id.clone(),
            event_type,
            payload,
            correlation_id: "api-v1".to_string(),
        };
        if let Err(error) = self.events.send(envelope) {
            tracing::debug!(%session_id, %error, "the event had no active subscriber");
        }
    }
}
