//! HTTP and WebSocket API.

pub mod rest;
pub mod server;
pub mod ws;

use std::{sync::Arc, time::Duration};

use anyhow::Context;

use crate::{
    config::Config,
    events::{EventDispatcher, PluginEventHandler},
    manager::{metrics::Metrics, node::NodeManager, player::PlayerManager, stats::NodeStats},
    playback::PlaybackManager,
    plugin::{api::PluginManager, builtin::BuiltinSourcesPlugin, PluginLoader},
    session::manager::SessionManager,
    source::{
        http::HttpSource, local::LocalSource, manager::SourceManager, soundcloud::SoundcloudSource,
        twitch::TwitchSource, twitch_live::TwitchLiveSource, twitch_vod::TwitchVodSource,
        youtube::YoutubeSource,
    },
    util::ratelimit::RateLimiter,
    voice::VoiceManager,
};

/// Shared application state.
pub struct AppState {
    /// Immutable node configuration.
    pub config: Arc<Config>,
    /// Session and player registry.
    pub sessions: Arc<SessionManager>,
    /// Source manager registry.
    pub sources: Arc<SourceManager>,
    /// Loaded plugins.
    pub plugins: Arc<PluginManager>,
    /// Event broadcaster.
    pub events: EventDispatcher,
    /// Node statistics.
    pub stats: Arc<NodeStats>,
    /// Cluster node interface.
    pub nodes: Arc<NodeManager>,
    /// Global player ownership registry.
    pub player_manager: Arc<PlayerManager>,
    /// Prometheus metrics.
    pub metrics: Arc<Metrics>,
    /// Per-IP request limiter.
    pub rate_limiter: Arc<RateLimiter>,
    /// Discord voice connections.
    pub voice: Arc<VoiceManager>,
    /// Active source-to-voice playback tasks.
    pub playback: Arc<PlaybackManager>,
}

impl AppState {
    /// Build application state from configuration.
    ///
    /// # Errors
    ///
    /// Returns an error when source clients or metrics cannot be created.
    pub async fn new(config: Config) -> anyhow::Result<Arc<Self>> {
        // Must happen before any HTTP client is built: reqwest is built without
        // a bundled rustls provider.
        crate::util::crypto::install_tls_provider();
        let timeout = Duration::from_millis(config.lavalink.server.player_timeout_ms);
        let sessions = Arc::new(SessionManager::new(
            timeout,
            config.lavalink.server.default_volume,
        ));
        let sources = Arc::new(SourceManager::new());
        if config.lavalink.server.sources.http {
            sources.register(Arc::new(HttpSource::new().context("HTTP source")?));
        }
        if config.lavalink.server.sources.local {
            let roots = config
                .lavalink
                .server
                .sources
                .local_directories
                .iter()
                .map(std::path::PathBuf::from)
                .collect();
            sources.register(Arc::new(LocalSource::new(roots)));
        }
        if config.lavalink.server.sources.youtube {
            let youtube = YoutubeSource::new(config.plugins.youtube.oauth.clone())
                .context("YouTube source")?;
            sources.register(youtube);
        }
        if config.lavalink.server.sources.soundcloud {
            sources.register(Arc::new(
                SoundcloudSource::new().context("SoundCloud source")?,
            ));
        }
        if config.lavalink.server.sources.twitch {
            let twitch = Arc::new(TwitchSource::new().context("Twitch source")?);
            let twitch_source = Arc::clone(&twitch) as Arc<dyn crate::source::AudioSource>;
            sources.register(twitch_source);
            sources.register(Arc::new(TwitchLiveSource::new(twitch)));
            sources.register(Arc::new(
                TwitchVodSource::new().context("Twitch VOD source")?,
            ));
        }
        let plugins = Arc::new(PluginManager::new());
        plugins
            .register(Arc::new(BuiltinSourcesPlugin::new(Arc::clone(&sources))))
            .await?;
        let plugin_loader = PluginLoader::new(config.plugin_directory());
        for plugin in plugin_loader
            .load_all()
            .context("failed to load native plugins")?
        {
            plugins.register(Arc::new(plugin)).await?;
        }
        let stats = NodeStats::new();
        let node_id = if config.cluster.node_id.is_empty() {
            "local".to_owned()
        } else {
            config.cluster.node_id.clone()
        };
        let nodes = Arc::new(NodeManager::new(node_id, Arc::clone(&stats)));
        let player_manager = Arc::new(PlayerManager::default());
        let metrics = Arc::new(Metrics::new().context("metrics")?);
        let rate_limiter = RateLimiter::new(
            config.server.rate_limit.requests_per_minute,
            config.server.rate_limit.burst,
        );
        let events = EventDispatcher::new();
        events.register_handler(Arc::new(PluginEventHandler::new(Arc::clone(&plugins))));
        let voice = VoiceManager::new();
        let playback = PlaybackManager::new(
            &config,
            Arc::clone(&sources),
            Arc::clone(&sessions),
            events.clone(),
            Arc::clone(&voice) as Arc<dyn crate::playback::VoiceTransport>,
            Arc::clone(&stats),
            Arc::clone(&metrics),
        );
        Ok(Arc::new(Self {
            config: Arc::new(config),
            sessions,
            sources,
            plugins,
            events,
            stats,
            nodes,
            player_manager,
            metrics,
            rate_limiter,
            voice,
            playback,
        }))
    }

    /// Update gauges after a state mutation.
    pub fn refresh_metrics(&self) {
        self.metrics
            .set_active_players(self.sessions.player_count() as i64);
        self.metrics.set_active_sessions(self.sessions.len() as i64);
        let snapshot = self
            .stats
            .snapshot(self.sessions.player_count(), self.sessions.player_count());
        self.metrics
            .set_frames(snapshot.frames_sent as i64, snapshot.frames_deferred as i64);
    }
}
