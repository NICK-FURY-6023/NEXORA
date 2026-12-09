use rust_lavalink::session::*;
use rust_lavalink::session::track::*;

#[tokio::test]
async fn test_session_manager() {
    let config = SessionConfig::default();
    let manager = SessionManager::new(&config).await.unwrap();

    // Test session creation
    let session = manager.get_or_create("test").await.unwrap();
    assert_eq!(session.read().id, "test");

    // Test player creation
    let player = manager.get_or_create_player("test", "guild1").await.unwrap();
    assert_eq!(player.read().guild_id, "guild1");

    // Test getting same player
    let player2 = manager.get_player("test", "guild1").await.unwrap();
    assert!(std::sync::Arc::ptr_eq(&player, &player2));

    // Test session stats
    let stats = manager.session_stats("test").await.unwrap();
    assert_eq!(stats.player_count, 1);
}

#[tokio::test]
async fn test_player_lifecycle() {
    let player = Player::new("guild1".to_string());
    assert_eq!(player.volume(), 100);
    assert!(!player.is_playing());

    // Test connect/disconnect
    let voice_state = crate::session::player::VoiceState {
        channel_id: Some("channel1".to_string()),
        connected: true,
        ..Default::default()
    };
    player.connect(voice_state).await.unwrap();
    assert!(player.voice_state.read().await.connected);

    player.disconnect().await.unwrap();
    assert!(!player.voice_state.read().await.connected);

    // Test pause/resume
    player.set_track(Some(Track::new(
        "encoded".to_string(),
        "https://example.com".to_string(),
        "Author".to_string(),
        "Title".to_string(),
        300000,
        "test".to_string(),
    ))).await;

    player.position.write().await.start();
    player.pause().await.unwrap();
    assert!(player.is_paused());

    player.resume().await.unwrap();
    assert!(!player.is_paused());

    // Test stop
    player.stop().await.unwrap();
    assert!(!player.is_playing());
    assert!(!player.is_paused());
}

#[test]
fn test_track_serialization() {
    let track = Track::new(
        "encoded".to_string(),
        "https://youtube.com/watch?v=abc".to_string(),
        "Author".to_string(),
        "Title".to_string(),
        300000,
        "youtube".to_string(),
    );
    let json = serde_json::to_string(&track).unwrap();
    let deserialized: Track = serde_json::from_str(&json).unwrap();
    assert_eq!(track.author, deserialized.author);
    assert_eq!(track.title, deserialized.title);
    assert_eq!(track.duration, deserialized.duration);
}

#[test]
fn test_load_result() {
    let result = LoadResult {
        load_type: LoadType::TrackLoaded,
        playlist_info: None,
        tracks: vec![Track::new(
            "encoded".to_string(),
            "id".to_string(),
            "Author".to_string(),
            "Title".to_string(),
            1000,
            "test".to_string(),
        )],
    };
    let json = serde_json::to_string(&result).unwrap();
    assert!(json.contains("TRACK_LOADED"));
}