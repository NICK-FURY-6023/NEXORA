use nexora_audio_types::{AudioCodec, AudioFormat};
use nexora_common::{SessionId, TrackId};
use nexora_protocol::PlayRequest;
use nexora_session::SessionManager;
use nexora_session::durable::{
    SNAPSHOT_VERSION, load_from_file, restore_snapshot, restore_snapshot_with_ttl, save_to_file,
    snapshot,
};
use std::time::Duration;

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
async fn a_snapshot_file_carries_its_version() {
    let manager = SessionManager::new();
    let id = SessionId::new("durable-version").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.json");
    save_to_file(&manager, &path).await.unwrap();

    let bytes = std::fs::read(&path).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(
        text.contains(&format!("\"version\": {SNAPSHOT_VERSION}")),
        "the snapshot states its format version: {text}"
    );

    let restored = load_from_file(&path).await.unwrap();
    assert!(restored.get(&id).await.is_ok());
}

#[tokio::test]
async fn a_snapshot_without_a_version_is_read_as_the_first_format() {
    let manager = SessionManager::new();
    let id = SessionId::new("durable-legacy").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.json");
    let legacy = serde_json::json!({
        "sessions": [{
            "sessionId": "durable-legacy",
            "status": "created",
            "currentTrack": null,
            "positionMs": 0,
            "volume": 100,
            "queue": [],
            "output": {"sample_rate": 48000, "channels": 2, "codec": "opus"}
        }]
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&legacy).unwrap()).unwrap();

    let restored = load_from_file(&path).await.unwrap();
    assert!(restored.get(&id).await.is_ok());
}

#[tokio::test]
async fn a_snapshot_from_a_newer_version_is_refused() {
    let manager = SessionManager::new();
    let id = SessionId::new("durable-newer").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.json");
    let newer = serde_json::json!({
        "version": SNAPSHOT_VERSION + 1,
        "sessions": []
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&newer).unwrap()).unwrap();

    let error = load_from_file(&path)
        .await
        .expect_err("a newer format is refused");
    assert!(
        matches!(error, nexora_error::NexoraError::InvalidInput { .. }),
        "an unknown format is an input error, got {error:?}"
    );
}

#[tokio::test]
async fn an_old_session_is_not_restored() {
    let manager = SessionManager::new();
    let id = SessionId::new("durable-old").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();

    let captured = snapshot(&manager).await;
    // The session was last touched in the past, so it is past its lifetime.
    let mut aged = captured.clone();
    aged.sessions[0].updated_at_ms = 1;

    let restored = restore_snapshot_with_ttl(aged, Some(Duration::from_secs(60))).unwrap();
    assert!(
        restored.get(&id).await.is_err(),
        "a session past its lifetime must not come back"
    );

    let kept = restore_snapshot_with_ttl(captured, Some(Duration::from_secs(60))).unwrap();
    assert!(kept.get(&id).await.is_ok());
}

#[tokio::test]
async fn a_snapshot_write_leaves_no_temporary_file_behind() {
    let manager = SessionManager::new();
    manager
        .create_with_id(SessionId::new("durable-temp").unwrap(), output())
        .await
        .unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.json");
    save_to_file(&manager, &path).await.unwrap();

    let entries: Vec<_> = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["sessions.json".to_string()]);
}

#[tokio::test]
async fn a_snapshot_write_replaces_the_previous_file() {
    let manager = SessionManager::new();
    manager
        .create_with_id(SessionId::new("durable-replace").unwrap(), output())
        .await
        .unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.json");
    save_to_file(&manager, &path).await.unwrap();
    let first = std::fs::read(&path).unwrap();
    save_to_file(&manager, &path).await.unwrap();
    let second = std::fs::read(&path).unwrap();

    assert!(!first.is_empty());
    assert_eq!(first, second);
}

#[tokio::test]
async fn a_snapshot_file_is_versioned_and_survives_a_corrupted_write() {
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

    tokio::fs::write(&path, b"{ not json").await.unwrap();
    let restored = load_from_file(&path)
        .await
        .expect("a corrupt main file falls back to the previous valid snapshot");
    assert!(restored.get(&id_a).await.is_ok());
    assert!(restored.get(&id_b).await.is_err());

    let _ = tokio::fs::remove_dir_all(&dir).await;
}
