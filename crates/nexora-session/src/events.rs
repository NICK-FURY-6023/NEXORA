//! Sequence-aware event delivery.
//!
//! `EventEnvelope` is a shared protocol type, so the sequence number travels
//! in the envelope payload under the `sequence` key. A subscriber wraps the
//! raw broadcast receiver and turns both kinds of loss (a lagged broadcast
//! receiver and a jump in sequence numbers) into an explicit [`EventGap`]
//! instead of dropping events silently.

use nexora_error::{NexoraError, NexoraResult};
use nexora_protocol::EventEnvelope;
use serde_json::Value;
use tokio::sync::broadcast;

/// The payload key carrying an event's monotonic sequence number.
pub const EVENT_SEQUENCE_KEY: &str = "sequence";

/// Reports events that were missed between two observed events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventGap {
    pub missed: u64,
    pub last_sequence: Option<u64>,
    pub next_sequence: Option<u64>,
}

/// The next thing a sequence-aware subscriber observed.
#[derive(Debug, Clone, PartialEq)]
pub enum EventRead {
    Event(EventEnvelope),
    Gap(EventGap),
}

/// A broadcast receiver that never hides a lost event.
#[derive(Debug)]
pub struct EventSubscriber {
    inner: broadcast::Receiver<EventEnvelope>,
    next_sequence: Option<u64>,
    gap_in_flight: bool,
    pending: Option<EventEnvelope>,
}

impl EventSubscriber {
    pub fn new(inner: broadcast::Receiver<EventEnvelope>) -> Self {
        Self {
            inner,
            next_sequence: None,
            gap_in_flight: false,
            pending: None,
        }
    }

    /// Reads the next event, or a gap describing what was lost.
    pub async fn recv(&mut self) -> NexoraResult<EventRead> {
        if let Some(envelope) = self.pending.take() {
            return Ok(EventRead::Event(envelope));
        }
        match self.inner.recv().await {
            Ok(envelope) => {
                let sequence = event_sequence(&envelope);
                if self.gap_in_flight {
                    // A Lagged error was already reported; the oldest
                    // retained event is the new baseline.
                    self.gap_in_flight = false;
                    self.next_sequence = sequence.map(|value| value + 1);
                    return Ok(EventRead::Event(envelope));
                }
                if let (Some(expected), Some(actual)) = (self.next_sequence, sequence)
                    && actual > expected
                {
                    let gap = EventGap {
                        missed: actual - expected,
                        last_sequence: expected.checked_sub(1),
                        next_sequence: Some(actual),
                    };
                    self.next_sequence = Some(actual + 1);
                    // Deliver the signal first; the bridging event is
                    // returned by the next call so it is not lost.
                    self.pending = Some(envelope);
                    return Ok(EventRead::Gap(gap));
                }
                if let Some(value) = sequence
                    && self.next_sequence.is_none_or(|expected| value >= expected)
                {
                    self.next_sequence = Some(value + 1);
                }
                Ok(EventRead::Event(envelope))
            }
            Err(broadcast::error::RecvError::Lagged(missed)) => {
                self.gap_in_flight = true;
                Ok(EventRead::Gap(EventGap {
                    missed,
                    last_sequence: self.next_sequence.and_then(|value| value.checked_sub(1)),
                    next_sequence: None,
                }))
            }
            Err(broadcast::error::RecvError::Closed) => {
                Err(NexoraError::service("event stream is closed"))
            }
        }
    }
}

/// Reads the sequence number from an emitted envelope, if present.
pub fn event_sequence(envelope: &EventEnvelope) -> Option<u64> {
    match &envelope.payload {
        Value::Object(map) => map.get(EVENT_SEQUENCE_KEY).and_then(Value::as_u64),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(sequence: u64) -> EventEnvelope {
        EventEnvelope {
            event_id: format!("evt_{sequence}"),
            version: nexora_common::ApiVersion::V1,
            timestamp: nexora_common::TimestampMs(1),
            session_id: nexora_common::SessionId::new("sequence-session").unwrap(),
            event_type: nexora_protocol::SessionEventType::TrackPosition,
            payload: serde_json::json!({ EVENT_SEQUENCE_KEY: sequence }),
            correlation_id: "tests".to_owned(),
        }
    }

    #[tokio::test]
    async fn a_sequence_jump_reports_a_gap_before_the_bridging_event() {
        let (sender, receiver) = broadcast::channel(8);
        let mut subscriber = EventSubscriber::new(receiver);
        sender.send(envelope(1)).unwrap();
        sender.send(envelope(4)).unwrap();
        assert_eq!(
            subscriber.recv().await.unwrap(),
            EventRead::Event(envelope(1))
        );
        assert_eq!(
            subscriber.recv().await.unwrap(),
            EventRead::Gap(EventGap {
                missed: 2,
                last_sequence: Some(1),
                next_sequence: Some(4),
            })
        );
        assert_eq!(
            subscriber.recv().await.unwrap(),
            EventRead::Event(envelope(4))
        );
    }
}
