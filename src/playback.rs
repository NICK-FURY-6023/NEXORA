//! End-to-end track playback orchestration.
//!
//! Playback resolves an encoded track through its source manager, runs the
//! decode/resample/filter/encode pipeline, and paces encoded Opus packets to
//! the Discord voice transport.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use dashmap::DashMap;
use tokio::{
    sync::oneshot,
    task::JoinHandle,
    time::{interval, MissedTickBehavior},
};

use crate::{
    audio::pipeline::AudioPipeline,
    config::Config,
    manager::{metrics::Metrics, stats::NodeStats},
    session::{
        event::{EventDispatcher, EventPayload, TrackEndReason},
        filters::Filters,
        manager::SessionManager,
        track::Track,
    },
    source::manager::SourceManager,
    util::LavalinkException,
};

/// Duration represented by one Opus packet in milliseconds.
const PACKET_DURATION_MS: u64 = 20;

/// A voice transport capable of accepting encoded Opus packets.
#[async_trait]
pub trait VoiceTransport: Send + Sync {
    /// Queue one Opus packet for a guild.
    async fn queue_packet(&self, guild_id: u64, packet: Vec<u8>) -> bool;
}

struct ActivePlayback {
    generation: u64,
    handle: JoinHandle<()>,
}

/// Playback configuration derived from the node configuration.
#[derive(Debug, Clone)]
struct PlaybackOptions {
    interpolation: String,
    quality: u8,
    bitrate_kbps: u16,
    frame_buffer_duration_ms: u64,
    max_source_bytes: usize,
}

/// Owns active playback tasks and coordinates source, session, and voice state.
pub struct PlaybackManager {
    tasks: DashMap<u64, ActivePlayback>,
    sources: Arc<SourceManager>,
    sessions: Arc<SessionManager>,
    events: EventDispatcher,
    voice: Arc<dyn VoiceTransport>,
    stats: Arc<NodeStats>,
    metrics: Arc<Metrics>,
    options: PlaybackOptions,
}

impl PlaybackManager {
    /// Create a playback manager.
    #[must_use]
    pub fn new(
        config: &Config,
        sources: Arc<SourceManager>,
        sessions: Arc<SessionManager>,
        events: EventDispatcher,
        voice: Arc<dyn VoiceTransport>,
        stats: Arc<NodeStats>,
        metrics: Arc<Metrics>,
    ) -> Arc<Self> {
        let max_source_bytes = config
            .audio
            .decode
            .max_file_size_mib
            .saturating_mul(1024 * 1024)
            .try_into()
            .unwrap_or(usize::MAX);
        Arc::new(Self {
            tasks: DashMap::new(),
            sources,
            sessions,
            events,
            voice,
            stats,
            metrics,
            options: PlaybackOptions {
                interpolation: config.audio.resampling.interpolation.clone(),
                quality: config.audio.resampling.quality,
                bitrate_kbps: config.lavalink.server.opus_bitrate,
                frame_buffer_duration_ms: config.lavalink.server.frame_buffer_duration_ms,
                max_source_bytes,
            },
        })
    }

    /// Start playback for a track, replacing any current task for the guild.
    pub fn start(self: &Arc<Self>, session_id: &str, guild_id: u64, track: Track, position: u64) {
        self.cancel(guild_id);
        self.launch(session_id, guild_id, track, position);
    }

    /// Start the current player track when a voice connection is available.
    pub fn start_current(self: &Arc<Self>, session_id: &str, guild_id: u64) {
        let Some(player) = self.sessions.get_player(session_id, guild_id) else {
            return;
        };
        let player = player.lock();
        if !player.connected {
            return;
        }
        let Some(track) = player.track.clone() else {
            return;
        };
        let position = player.position;
        drop(player);
        self.start(session_id, guild_id, track, position);
    }

    /// Cancel playback for one guild.
    pub fn cancel(&self, guild_id: u64) {
        if let Some((_, active)) = self.tasks.remove(&guild_id) {
            active.handle.abort();
        }
    }

    /// Cancel playback for one guild and invalidate its player generation.
    pub fn cancel_session(&self, session_id: &str, guild_id: u64) {
        self.cancel(guild_id);
        if let Some(player) = self.sessions.get_player(session_id, guild_id) {
            let player = player.lock();
            player.next_generation();
            player.set_playing(false);
        }
    }

    fn launch(self: &Arc<Self>, session_id: &str, guild_id: u64, track: Track, position: u64) {
        let Some(player) = self.sessions.get_player(session_id, guild_id) else {
            return;
        };
        let (generation, filters, volume, paused) = {
            let mut player = player.lock();
            let generation = player.next_generation();
            let filters = player.filters.clone();
            let volume = player.volume;
            let paused = player.paused;
            player.position = position;
            player.position_updated_at = Instant::now();
            player.set_playing(false);
            (generation, filters, volume, paused)
        };

        self.tasks.remove(&guild_id);
        let (start_tx, start_rx) = oneshot::channel();
        let manager = Arc::clone(self);
        let session_id = session_id.to_owned();
        let handle = tokio::spawn(async move {
            if start_rx.await.is_err() {
                return;
            }
            manager
                .run(
                    &session_id,
                    guild_id,
                    track,
                    position,
                    paused,
                    generation,
                    filters,
                    volume,
                )
                .await;
            manager
                .tasks
                .remove_if(&guild_id, |_, active| active.generation == generation);
        });
        self.tasks
            .insert(guild_id, ActivePlayback { generation, handle });
        let _ = start_tx.send(());
    }

    #[allow(clippy::too_many_arguments)]
    async fn run(
        self: &Arc<Self>,
        session_id: &str,
        guild_id: u64,
        track: Track,
        position: u64,
        paused: bool,
        generation: u64,
        mut filters: Filters,
        volume: u16,
    ) {
        let source_name = if track.plugin_info.source_name.is_empty() {
            track.info.source_name.clone()
        } else {
            track.plugin_info.source_name.clone()
        };
        let identifier = track
            .info
            .uri
            .clone()
            .unwrap_or_else(|| track.info.identifier.clone());
        let resolved = match self
            .sources
            .resolve_with_source(&source_name, &identifier)
            .await
        {
            Ok(resolved) => resolved,
            Err(error) => {
                self.publish_exception(
                    session_id,
                    guild_id,
                    generation,
                    track,
                    LavalinkException::common(format!("failed to resolve track media: {error}")),
                );
                return;
            }
        };
        if !self.is_current(session_id, guild_id, generation) {
            return;
        }

        let player_volume = f32::from(volume.min(1_000)) / 100.0;
        filters.volume = Some(filters.volume.unwrap_or(1.0) * player_volume);
        let mut pipeline = match AudioPipeline::new(
            filters,
            &self.options.interpolation,
            self.options.quality,
            self.options.bitrate_kbps,
            self.options.frame_buffer_duration_ms,
            self.options.max_source_bytes,
        ) {
            Ok(pipeline) => pipeline,
            Err(error) => {
                self.publish_exception(
                    session_id,
                    guild_id,
                    generation,
                    track,
                    LavalinkException::fault(error.to_string()),
                );
                return;
            }
        };
        let output = match pipeline.run(&resolved.source).await {
            Ok(output) => output,
            Err(error) => {
                self.publish_exception(
                    session_id,
                    guild_id,
                    generation,
                    track,
                    LavalinkException::common(error.to_string()),
                );
                return;
            }
        };
        if !self.is_current(session_id, guild_id, generation) {
            return;
        }
        if output.packets.is_empty() {
            self.publish_exception(
                session_id,
                guild_id,
                generation,
                track,
                LavalinkException::common("decoded media contained no audio"),
            );
            return;
        }
        if let Some(player) = self.sessions.get_player(session_id, guild_id) {
            let mut player = player.lock();
            if player.generation.load(std::sync::atomic::Ordering::Acquire) != generation {
                return;
            }
            player.position = position;
            player.position_updated_at = Instant::now();
            player.set_playing(!paused);
        }

        if let Err(error) = self
            .send_packets(session_id, guild_id, &track, &output.packets, generation)
            .await
        {
            self.publish_exception(
                session_id,
                guild_id,
                generation,
                track,
                LavalinkException::common(error),
            );
            return;
        }
        self.complete(session_id, guild_id, generation);
    }

    async fn send_packets(
        &self,
        session_id: &str,
        guild_id: u64,
        track: &Track,
        packets: &[Vec<u8>],
        generation: u64,
    ) -> Result<(), String> {
        let mut ticker = interval(Duration::from_millis(PACKET_DURATION_MS));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        ticker.tick().await;
        loop {
            if !self.is_current(session_id, guild_id, generation) {
                return Ok(());
            }
            let (paused, position) = {
                let Some(player) = self.sessions.get_player(session_id, guild_id) else {
                    return Ok(());
                };
                let mut player = player.lock();
                player.refresh_position();
                (player.paused, player.position)
            };
            if paused {
                tokio::time::sleep(Duration::from_millis(5)).await;
                continue;
            }
            let packet_index = usize::try_from(position / PACKET_DURATION_MS).unwrap_or(usize::MAX);
            if packet_index >= packets.len() {
                return Ok(());
            }
            if !self
                .voice
                .queue_packet(guild_id, packets[packet_index].clone())
                .await
            {
                return Err("Discord voice connection is not available".to_owned());
            }
            if let Some(player) = self.sessions.get_player(session_id, guild_id) {
                let mut player = player.lock();
                if player.generation.load(std::sync::atomic::Ordering::Acquire) != generation {
                    return Ok(());
                }
                let next_position = (packet_index as u64 + 1).saturating_mul(PACKET_DURATION_MS);
                player.position = if track.info.length > 0 {
                    next_position.min(track.info.length)
                } else {
                    next_position
                };
                player.position_updated_at = Instant::now();
                player.set_playing(!player.paused);
            }
            self.stats.frame_sent();
            let snapshot = self.stats.snapshot(0, 0);
            self.metrics
                .set_frames(snapshot.frames_sent as i64, snapshot.frames_deferred as i64);
            ticker.tick().await;
        }
    }

    fn complete(self: &Arc<Self>, session_id: &str, guild_id: u64, generation: u64) {
        if !self.is_current(session_id, guild_id, generation) {
            return;
        }
        let (ended, next) = {
            let Some(player) = self.sessions.get_player(session_id, guild_id) else {
                return;
            };
            let mut player = player.lock();
            if player.generation.load(std::sync::atomic::Ordering::Acquire) != generation {
                return;
            }
            player.refresh_position();
            let ended = player.track.clone();
            let next = player.queue.pop_front();
            if next.is_some() {
                player.track = next.clone();
                player.position = 0;
                player.position_updated_at = Instant::now();
                player.paused = false;
                player.set_playing(false);
            } else {
                player.track = None;
                player.position = 0;
                player.set_playing(false);
            }
            (ended, next)
        };
        if let Some(ended) = ended {
            self.events.publish_for(
                session_id,
                EventPayload::TrackEndEvent {
                    guild_id,
                    track: Box::new(ended),
                    reason: TrackEndReason::Finished,
                },
            );
        }
        if let Some(next) = next {
            self.launch(session_id, guild_id, next, 0);
        }
    }

    fn publish_exception(
        &self,
        session_id: &str,
        guild_id: u64,
        generation: u64,
        track: Track,
        exception: LavalinkException,
    ) {
        if let Some(player) = self.sessions.get_player(session_id, guild_id) {
            let mut player = player.lock();
            if player.generation.load(std::sync::atomic::Ordering::Acquire) == generation {
                player.next_generation();
                player.track = None;
                player.position = 0;
                player.paused = false;
                player.set_playing(false);
            }
        }
        self.stats.error();
        self.metrics.record_error("playback");
        self.events.publish_for(
            session_id,
            EventPayload::TrackExceptionEvent {
                guild_id,
                track: Box::new(track),
                exception: Box::new(exception),
            },
        );
    }

    fn is_current(&self, session_id: &str, guild_id: u64, generation: u64) -> bool {
        self.sessions
            .get_player(session_id, guild_id)
            .is_some_and(|player| {
                player
                    .lock()
                    .generation
                    .load(std::sync::atomic::Ordering::Acquire)
                    == generation
            })
    }
}
