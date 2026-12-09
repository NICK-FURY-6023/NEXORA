#[path = "../src/api/mod.rs"]
mod api;

#[path = "../src/audio/mod.rs"]
mod audio;

#[path = "../src/config/mod.rs"]
mod config;

#[path = "../src/events/mod.rs"]
mod events;

#[path = "../src/manager/mod.rs"]
mod manager;

#[path = "../src/metrics/mod.rs"]
mod metrics;

#[path = "../src/plugin/mod.rs"]
mod plugin;

#[path = "../src/session/mod.rs"]
mod session;

#[path = "../src/source/mod.rs"]
mod source;

#[path = "../src/util/mod.rs"]
mod util;

#[path = "../src/voice/mod.rs"]
mod voice;

#[cfg(test)]
mod integration {
    use super::*;

    #[tokio::test]
    async fn test_full_integration() {
        // Test that all modules compile and basic functionality works
        let config = crate::config::Config::default();
        assert!(config.validate().is_ok());

        // Test session creation
        let session_manager = crate::session::manager::SessionManager::new(&crate::config::session::SessionConfig::default()).await.unwrap();
        let player = session_manager.get_or_create_player("main", "guild1").await.unwrap();
        assert_eq!(player.read().await.guild_id, "guild1");

        // Test source resolution
        let source_config = crate::config::lavalink::SourceConfig::default();
        let source_manager = crate::source::manager::SourceManager::new(&source_config).await.unwrap();
        let info = source_manager.resolve("https://youtube.com/watch?v=abc").await.unwrap();
        assert_eq!(info.source_type, crate::source::SourceType::YouTube);

        // Test audio pipeline
        let pipeline = crate::audio::AudioPipeline::new(crate::audio::PipelineConfig::default()).unwrap();
        assert!(!pipeline.has_buffered_audio());

        // Test voice encryption
        let key_bytes = [0u8; 32];
        let dave = crate::voice::encryption::DaveEncryption::new(&key_bytes).unwrap();
        let encrypted = dave.encrypt(b"test");
        let decrypted = dave.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, b"test");

        // Test metrics
        let metrics_config = crate::config::metrics::MetricsConfig::default();
        let metrics = crate::metrics::PrometheusMetrics::new(&metrics_config).await.unwrap();
        metrics.set_active_players(1);
        let output = metrics.gather();
        assert!(output.contains("lavalink_active_players"));

        // Test event dispatcher
        let dispatcher = crate::events::dispatcher::EventDispatcher::new();
        let _rx = dispatcher.subscribe("guild1");
        dispatcher.dispatch_track_start("guild1", serde_json::json!({})).unwrap();
    }
}