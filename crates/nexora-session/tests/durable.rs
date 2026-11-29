use nexora_audio_types::{AudioCodec, AudioFormat};
use nexora_common::{SessionId, TrackId};
use nexora_protocol::PlayRequest;
use nexora_session::SessionManager;
use nexora_session::durable::{restore_snapshot, snapshot};

fn output() -> AudioFormat {
    AudioFormat::new(48_000, 2, AudioCodec::Opus)
}

#[tokio::test]
async fn a_stopped_session_is_not_restored() {
    let manager = SessionManager::new();
    let id = SessionId::new("durable-stopped").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();
    manager.stop(&id).await.unwrap();

    let restored = restore_snapshot(snapshot(&manager).await).unwrap();
    assert!(
        restored.get(&id).await.is_err(),
        "a stopped session must not come back after restart"
    );
}

#[tokio::test]
async fn a_restored_session_keeps_volume_and_queue_without_resuming_playback() {
    let manager = SessionManager::new();
    let id = SessionId::new("durable-live").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();
    manager.set_volume(&id, 80).await.unwrap();
    manager
        .enqueue(&id, TrackId::new("track-a").unwrap())
        .await
        .unwrap();

    let restored = restore_snapshot(snapshot(&manager).await).unwrap();
    let state = restored.get(&id).await.unwrap();
    assert_eq!(state.volume, 80);
    assert_eq!(restored.queue(&id).await.unwrap().len(), 1);
    assert_ne!(state.status, "playing");
}

#[tokio::test]
async fn a_playing_session_is_restored_paused_without_a_playback_task() {
    let manager = SessionManager::new();
    let id = SessionId::new("durable-playing").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();
    manager
        .play(
            &id,
            PlayRequest {
                track_id: TrackId::new("track-playing").unwrap(),
                start_position_ms: 250,
            },
        )
        .await
        .unwrap();

    let restored = restore_snapshot(snapshot(&manager).await).unwrap();
    let state = restored.get(&id).await.unwrap();
    assert_eq!(state.status, "paused");
    assert_eq!(state.position_ms, 250);
    assert_eq!(
        restored.current_track(&id).await.unwrap().unwrap().as_str(),
        "track-playing"
    );
}

#[tokio::test]
async fn a_snapshot_file_is_versioned_and_survives_a_corrupted_write() {
    use nexora_session::durable::{load_from_file, save_to_file};

    static NEXT_DIR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let unique = NEXT_DIR.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("nexora-snapshot-{}-{unique}", std::process::id()));
    tokio::fs::create_dir_all(&dir).await.unwrap();
    let path = dir.join("sessions.json");

    let manager = SessionManager::new();
    let id_a = SessionId::new("durable-atomic-a").unwrap();
    let id_b = SessionId::new("durable-atomic-b").unwrap();
    manager
        .create_with_id(id_a.clone(), output())
        .await
        .unwrap();
    save_to_file(&manager, &path).await.unwrap();
    manager
        .create_with_id(id_b.clone(), output())
        .await
        .unwrap();
    save_to_file(&manager, &path).await.unwrap();

    let raw: serde_json::Value =
        serde_json::from_slice(&tokio::fs::read(&path).await.unwrap()).unwrap();
    assert!(
        raw.get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .is_some_and(|version| version >= 1),
        "a snapshot file records its schema version"
    );

    // Simulate a crash that left the main file half-written. The previous
    // valid generation must still load.
    tokio::fs::write(&path, b"{ not json").await.unwrap();
    let restored = load_from_file(&path)
        .await
        .expect("a corrupt main file falls back to the previous valid snapshot");
    assert!(restored.get(&id_a).await.is_ok());
    assert!(restored.get(&id_b).await.is_err());

    let _ = tokio::fs::remove_dir_all(&dir).await;
}
