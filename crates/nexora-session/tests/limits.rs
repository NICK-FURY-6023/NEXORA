use std::error::Error;

use nexora_audio_types::{AudioCodec, AudioFormat};
use nexora_common::{SessionId, TrackId};
use nexora_error::NexoraError;
use nexora_session::{LimitExceeded, LimitKind, ResourceLimits, SessionManager};

fn output() -> AudioFormat {
    AudioFormat::new(48_000, 2, AudioCodec::Opus)
}

fn limit_error(error: &NexoraError) -> &LimitExceeded {
    error
        .source()
        .and_then(|source| source.downcast_ref::<LimitExceeded>())
        .expect("the typed limit error is preserved as the source")
}

#[tokio::test]
async fn resource_limits_bound_sessions_queues_and_decoder_instances() {
    let manager = SessionManager::with_queue_capacity(4);
    let limits = ResourceLimits {
        max_sessions: 1,
        max_queue_depth: 2,
        max_decoder_instances: 1,
    };
    manager.set_resource_limits(limits);
    assert_eq!(manager.resource_limits(), limits);

    let id = SessionId::new("limit-session").unwrap();
    manager.create_with_id(id.clone(), output()).await.unwrap();

    let error = manager.check_session_limit().await.unwrap_err();
    let exceeded = limit_error(&error);
    assert_eq!(exceeded.kind, LimitKind::MaxSessions);
    assert!(
        manager
            .create_with_id(SessionId::new("limit-session-2").unwrap(), output())
            .await
            .is_err()
    );

    manager
        .enqueue(&id, TrackId::new("limit-track-1").unwrap())
        .await
        .unwrap();
    manager
        .enqueue(&id, TrackId::new("limit-track-2").unwrap())
        .await
        .unwrap();
    let error = manager.check_queue_depth(&id).await.unwrap_err();
    let exceeded = limit_error(&error);
    assert_eq!(exceeded.kind, LimitKind::QueueDepth);
    assert!(
        manager
            .enqueue(&id, TrackId::new("limit-track-3").unwrap())
            .await
            .is_err()
    );

    let reservation = manager.try_reserve_decoder().unwrap();
    assert_eq!(manager.decoder_reservation_count(), 1);
    assert_eq!(reservation.count(), 1);
    let error = manager.try_reserve_decoder().unwrap_err();
    let exceeded = limit_error(&error);
    assert_eq!(exceeded.kind, LimitKind::DecoderInstances);
    drop(reservation);
    assert_eq!(manager.decoder_reservation_count(), 0);
    assert!(manager.try_reserve_decoder().is_ok());
}
