//! Shared helpers for integration tests.

use lavalink_rs::{
    config::Config,
    session::track::{Track, TrackInfo},
};

/// Build an isolated configuration without network-backed source managers.
#[allow(dead_code)]
pub fn test_config(password: Option<&str>) -> Config {
    let mut config = Config::default();
    config.server.password = password.map(ToOwned::to_owned);
    config.server.whitelist.clear();
    config.lavalink.server.sources.youtube = false;
    config.lavalink.server.sources.http = false;
    config.lavalink.server.sources.twitch = false;
    config.lavalink.server.sources.soundcloud = false;
    config.lavalink.server.sources.local = false;
    config
}

/// Build a deterministic encoded track for protocol tests.
pub fn test_track() -> Track {
    Track::new(
        TrackInfo {
            identifier: "test-track".to_owned(),
            is_stream: false,
            title: "Integration Test Track".to_owned(),
            author: "lavalink-rs".to_owned(),
            length: 1_000,
            is_seekable: true,
            uri: Some("https://example.com/test-track".to_owned()),
            artwork_url: None,
            source_name: "test".to_owned(),
            position: 0,
            isrc: None,
        },
        "test",
    )
}
