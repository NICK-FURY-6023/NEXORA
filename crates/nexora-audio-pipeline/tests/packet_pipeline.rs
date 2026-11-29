use std::time::Duration;

use nexora_audio_pipeline::{OpusFrame, packet_pipeline::BoundedPacketPipeline};
use nexora_error::ErrorCode;

fn packet(sequence: u64) -> OpusFrame {
    OpusFrame::packet(sequence, vec![sequence as u8; 8])
}

#[tokio::test]
async fn a_full_packet_pipeline_applies_backpressure() {
    let pipeline = BoundedPacketPipeline::new(2);
    assert_eq!(pipeline.capacity(), 2);

    pipeline.try_push(packet(1)).unwrap();
    pipeline.try_push(packet(2)).unwrap();
    assert!(pipeline.is_full());

    let error = pipeline.try_push(packet(3)).unwrap_err();
    assert_eq!(error.code(), ErrorCode::Audio);
    assert_eq!(pipeline.len(), 2);

    // An async send waits for capacity rather than growing the buffer.
    let waiting = pipeline.clone();
    let pending = tokio::spawn(async move { waiting.push(packet(3)).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        !pending.is_finished(),
        "send must block while the pipeline is full"
    );

    let first = pipeline.pop().await.unwrap();
    assert_eq!(first.sequence, 1);

    // Packet 2 is still buffered; the pending send completes once a slot frees.
    let second = tokio::time::timeout(Duration::from_millis(500), pipeline.pop())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(second.sequence, 2);
    tokio::time::timeout(Duration::from_millis(500), pending)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let third = tokio::time::timeout(Duration::from_millis(500), pipeline.pop())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(third.sequence, 3);
    assert!(pipeline.is_empty());
}

#[tokio::test]
async fn cancellation_unblocks_a_waiting_sender_and_drains_buffered_packets() {
    let pipeline = BoundedPacketPipeline::new(1);
    pipeline.try_push(packet(1)).unwrap();

    let waiting = pipeline.clone();
    let sender = tokio::spawn(async move { waiting.push(packet(2)).await });

    tokio::task::yield_now().await;
    pipeline.cancel();

    let result = tokio::time::timeout(Duration::from_millis(500), sender)
        .await
        .unwrap()
        .unwrap();
    assert!(result.is_err(), "a waiting send must fail on cancellation");
    assert!(pipeline.is_cancelled());

    // Buffered packets remain readable; once drained the pipeline is closed.
    assert_eq!(pipeline.pop().await.unwrap().sequence, 1);
    assert!(pipeline.pop().await.is_none());
    assert!(pipeline.try_push(packet(4)).is_err());
}

#[tokio::test]
async fn a_zero_capacity_pipeline_is_still_bounded() {
    let pipeline = BoundedPacketPipeline::new(0);
    assert_eq!(pipeline.capacity(), 1);
    pipeline.try_push(packet(1)).unwrap();
    assert!(pipeline.try_push(packet(2)).is_err());
}
