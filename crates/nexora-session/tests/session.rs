use std::error::Error;

use nexora_audio_types::{AudioCodec, AudioFormat};
use nexora_protocol::{PlayRequest, SessionEventType};
use nexora_session::{PlaybackSignal, QueueFull, SessionManager};
use tokio::sync::{broadcast, watch};

#[tokio::test]
async fn session_lifecycle_emits_events() {
    let manager = SessionManager::new();
    let mut events = manager.subscribe();
    let output = AudioFormat::new(48_000, 2, AudioCodec::Opus);
    let created = manager.create(output).await.unwrap();
    assert_eq!(created.status, "created");

    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();
    manager
        .play(
            &session_id,
            PlayRequest {
                track_id: nexora_common::TrackId::new("track_1").unwrap(),
                start_position_ms: 0,
            },
        )
        .await
        .unwrap();
    manager.pause(&session_id).await.unwrap();
    manager.resume(&session_id).await.unwrap();
    manager.set_volume(&session_id, 75).await.unwrap();

    let state = manager.get(&session_id).await.unwrap();
    assert_eq!(state.status, "playing");
    assert_eq!(state.volume, 75);

    let mut seen = Vec::new();
    for _ in 0..5 {
        seen.push(events.recv().await.unwrap().event_type);
    }
    assert!(seen.contains(&SessionEventType::SessionCreated));
    assert!(seen.contains(&SessionEventType::TrackStarted));
    assert!(seen.contains(&SessionEventType::PlaybackPaused));
    assert!(seen.contains(&SessionEventType::PlaybackResumed));
}

#[tokio::test]
async fn unknown_session_returns_error() {
    let manager = SessionManager::new();
    let id = nexora_common::SessionId::new("missing").unwrap();
    assert!(manager.get(&id).await.is_err());
}

#[tokio::test]
async fn attached_playback_receives_control_signals() {
    let manager = SessionManager::new();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();
    let (sender, mut receiver) = watch::channel(PlaybackSignal::Resume);
    let (audio_out, _audio_receiver) = broadcast::channel(128);
    manager
        .attach_playback(&session_id, sender, audio_out)
        .await
        .unwrap();

    manager.pause(&session_id).await.unwrap();
    assert!(receiver.has_changed().unwrap());
    assert_eq!(*receiver.borrow_and_update(), PlaybackSignal::Pause);

    manager.resume(&session_id).await.unwrap();
    assert!(receiver.has_changed().unwrap());
    assert_eq!(*receiver.borrow_and_update(), PlaybackSignal::Resume);

    manager.seek(&session_id, 2_000).await.unwrap();
    assert!(receiver.has_changed().unwrap());
    assert_eq!(*receiver.borrow_and_update(), PlaybackSignal::Seek(2_000));

    manager.set_volume(&session_id, 40).await.unwrap();
    assert!(receiver.has_changed().unwrap());
    assert_eq!(*receiver.borrow_and_update(), PlaybackSignal::SetVolume(40));

    manager.stop(&session_id).await.unwrap();
    assert!(receiver.has_changed().unwrap());
    assert_eq!(*receiver.borrow_and_update(), PlaybackSignal::Stop);
}

#[tokio::test]
async fn finishing_a_track_emits_track_ended() {
    let manager = SessionManager::new();
    let mut events = manager.subscribe();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();
    manager.finish(&session_id).await.unwrap();

    let mut saw_end = false;
    for _ in 0..2 {
        let event = events.recv().await.unwrap();
        if event.session_id == session_id && event.event_type == SessionEventType::TrackEnded {
            saw_end = true;
            assert_eq!(event.payload["reason"], "finished");
        }
    }
    assert!(saw_end);
}

#[tokio::test]
async fn track_failed_emits_error() {
    let manager = SessionManager::new();
    let mut events = manager.subscribe();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();
    manager
        .fail(&session_id, "source decode failed")
        .await
        .unwrap();

    let mut saw_fail = false;
    for _ in 0..2 {
        let event = events.recv().await.unwrap();
        if event.session_id == session_id && event.event_type == SessionEventType::TrackFailed {
            saw_fail = true;
            assert_eq!(event.payload["reason"], "source decode failed");
        }
    }
    assert!(saw_fail);
    let state = manager.get(&session_id).await.unwrap();
    assert_eq!(state.status, "stopped");
}

#[tokio::test]
async fn finish_is_terminal_and_queue_pop_is_fifo() {
    let manager = SessionManager::new();
    let mut events = manager.subscribe();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();

    let track_a = nexora_common::TrackId::new("track_a").unwrap();
    let track_b = nexora_common::TrackId::new("track_b").unwrap();
    manager.enqueue(&session_id, track_a.clone()).await.unwrap();
    manager.enqueue(&session_id, track_b.clone()).await.unwrap();

    manager
        .play(
            &session_id,
            PlayRequest {
                track_id: track_a.clone(),
                start_position_ms: 0,
            },
        )
        .await
        .unwrap();
    manager.finish(&session_id).await.unwrap();

    // create + 2 queue updates + initial start + end. No auto-advance event.
    let mut starts = 0;
    let mut saw_end = false;
    for _ in 0..5 {
        let event = events.recv().await.unwrap();
        if event.session_id == session_id {
            match event.event_type {
                SessionEventType::TrackStarted => starts += 1,
                SessionEventType::TrackEnded => saw_end = true,
                _ => {}
            }
        }
    }
    assert!(saw_end);
    assert_eq!(starts, 1);
    let state = manager.get(&session_id).await.unwrap();
    assert_eq!(state.status, "stopped");

    assert_eq!(
        manager.pop_next_queued(&session_id).await.unwrap(),
        Some(track_a)
    );
    assert_eq!(
        manager.pop_next_queued(&session_id).await.unwrap(),
        Some(track_b)
    );
    assert_eq!(manager.pop_next_queued(&session_id).await.unwrap(), None);
}

#[tokio::test]
async fn queue_does_not_auto_advance_when_empty() {
    let manager = SessionManager::new();
    let mut events = manager.subscribe();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();

    manager.finish(&session_id).await.unwrap();

    let mut saw_end = false;
    let mut saw_start = false;
    for _ in 0..2 {
        let event = events.recv().await.unwrap();
        if event.session_id == session_id {
            match event.event_type {
                SessionEventType::TrackEnded => saw_end = true,
                SessionEventType::TrackStarted => saw_start = true,
                _ => {}
            }
        }
    }
    assert!(saw_end);
    assert!(!saw_start);
    let state = manager.get(&session_id).await.unwrap();
    assert_eq!(state.status, "stopped");
}

#[tokio::test]
async fn a_third_enqueue_fails_when_queue_capacity_is_two() {
    let manager = SessionManager::with_queue_capacity(2);
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();

    assert_eq!(
        manager
            .enqueue(&session_id, nexora_common::TrackId::new("track_0").unwrap())
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        manager
            .enqueue(&session_id, nexora_common::TrackId::new("track_1").unwrap())
            .await
            .unwrap(),
        2
    );

    let third = nexora_common::TrackId::new("track_2").unwrap();
    let error = manager
        .try_enqueue(&session_id, third.clone())
        .await
        .unwrap_err();
    let full = error
        .source()
        .and_then(|source| source.downcast_ref::<QueueFull>())
        .expect("try_enqueue preserves the typed QueueFull");
    assert_eq!(full.capacity, 2);

    let error = manager.enqueue(&session_id, third).await.unwrap_err();
    assert!(
        error
            .source()
            .and_then(|source| source.downcast_ref::<QueueFull>())
            .is_some(),
        "enqueue preserves the typed QueueFull as its source"
    );

    // The bounded queue is still FIFO, and popping frees a slot.
    assert_eq!(
        manager
            .pop_next_queued(&session_id)
            .await
            .unwrap()
            .unwrap()
            .as_str(),
        "track_0"
    );
    assert_eq!(
        manager
            .pop_next_queued(&session_id)
            .await
            .unwrap()
            .unwrap()
            .as_str(),
        "track_1"
    );
    assert_eq!(
        manager
            .enqueue(&session_id, nexora_common::TrackId::new("track_3").unwrap())
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn events_have_monotonic_sequences_and_a_lagged_subscriber_sees_a_gap() {
    use nexora_session::{EventRead, EventSubscriber};

    let manager = SessionManager::new();
    let mut events = EventSubscriber::new(manager.subscribe());
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();

    for position in 0..3 {
        manager.seek(&session_id, position).await.unwrap();
    }
    let mut sequences = Vec::new();
    for _ in 0..4 {
        match events.recv().await.unwrap() {
            EventRead::Event(event) => {
                sequences.push(event.payload["sequence"].as_u64().unwrap());
            }
            EventRead::Gap(gap) => panic!("unexpected gap in a caught-up stream: {gap:?}"),
        }
    }
    assert!(
        sequences.windows(2).all(|pair| pair[1] > pair[0]),
        "event sequences increase monotonically: {sequences:?}"
    );
    assert_eq!(sequences.last().copied(), Some(manager.event_sequence()));

    // Outpace the subscriber so the broadcast receiver falls behind.
    for position in 0..300 {
        manager.seek(&session_id, position).await.unwrap();
    }
    match events.recv().await.unwrap() {
        EventRead::Gap(gap) => assert!(gap.missed > 0, "the lag is reported"),
        EventRead::Event(event) => {
            panic!(
                "a lagged subscriber must see a gap, got {:?}",
                event.event_type
            )
        }
    }

    let mut after = Vec::new();
    for _ in 0..3 {
        if let EventRead::Event(event) = events.recv().await.unwrap() {
            after.push(event.payload["sequence"].as_u64().unwrap());
        }
    }
    assert!(
        after.windows(2).all(|pair| pair[1] > pair[0]),
        "sequences resume monotonically after a gap: {after:?}"
    );
}

#[tokio::test]
async fn a_zero_queue_capacity_is_refused() {
    assert!(SessionManager::with_max_queue_length(0).is_err());
}

#[tokio::test]
async fn a_long_queue_stays_in_arrival_order() {
    let manager = SessionManager::with_max_queue_length(512).expect("a usable capacity");
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();

    for index in 0..500 {
        let track_id = nexora_common::TrackId::new(format!("track_{index}")).unwrap();
        manager.enqueue(&session_id, track_id).await.unwrap();
    }

    for index in 0..500 {
        let popped = manager
            .pop_next_queued(&session_id)
            .await
            .unwrap()
            .expect("a queued track");
        assert_eq!(popped.as_str(), format!("track_{index}"));
    }
    assert_eq!(manager.pop_next_queued(&session_id).await.unwrap(), None);
}

#[tokio::test]
async fn a_seek_past_the_end_of_the_track_is_refused() {
    let manager = SessionManager::new();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();
    manager
        .set_track_length(&session_id, Some(10_000))
        .await
        .unwrap();

    let error = manager
        .seek(&session_id, 10_001)
        .await
        .expect_err("a seek past the end is refused");
    assert!(
        matches!(error, nexora_error::NexoraError::InvalidInput { .. }),
        "a seek past the end is an input error, got {error:?}"
    );
    assert_eq!(manager.get(&session_id).await.unwrap().position_ms, 0);

    manager.seek(&session_id, 10_000).await.unwrap();
    assert_eq!(manager.get(&session_id).await.unwrap().position_ms, 10_000);
}

#[tokio::test]
async fn a_seek_is_accepted_when_the_track_length_is_unknown() {
    let manager = SessionManager::new();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();

    manager.seek(&session_id, 3_600_000).await.unwrap();
    assert_eq!(
        manager.get(&session_id).await.unwrap().position_ms,
        3_600_000
    );
}

#[tokio::test]
async fn a_start_position_past_the_end_of_the_track_is_refused() {
    let manager = SessionManager::new();
    let created = manager
        .create(AudioFormat::new(48_000, 2, AudioCodec::Opus))
        .await
        .unwrap();
    let session_id = nexora_common::SessionId::new(created.session_id.as_str()).unwrap();
    manager
        .set_track_length(&session_id, Some(5_000))
        .await
        .unwrap();

    let error = manager
        .play(
            &session_id,
            PlayRequest {
                track_id: nexora_common::TrackId::new("track_1").unwrap(),
                start_position_ms: 5_001,
            },
        )
        .await
        .expect_err("a start position past the end is refused");
    assert!(
        matches!(error, nexora_error::NexoraError::InvalidInput { .. }),
        "a start position past the end is an input error, got {error:?}"
    );
    assert_eq!(manager.get(&session_id).await.unwrap().status, "created");
}
