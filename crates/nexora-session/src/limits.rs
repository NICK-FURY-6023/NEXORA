//! Typed resource-limit hooks.
//!
//! These hooks let a controller bound session creation, queue depth, and
//! decoder instances without teaching the session manager about a particular
//! deployment. Every limit is a plain numeric bound: no unbounded collections
//! and no unsafe code are involved.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use nexora_error::{NexoraError, NexoraResult};

/// Bounds enforced by the session manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceLimits {
    pub max_sessions: usize,
    pub max_queue_depth: usize,
    pub max_decoder_instances: usize,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_sessions: 1_024,
            max_queue_depth: 1_024,
            max_decoder_instances: 64,
        }
    }
}

/// Which bound a [`LimitExceeded`] refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitKind {
    MaxSessions,
    QueueDepth,
    DecoderInstances,
}

impl LimitKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MaxSessions => "max_sessions",
            Self::QueueDepth => "queue_depth",
            Self::DecoderInstances => "decoder_instances",
        }
    }
}

impl fmt::Display for LimitKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A typed rejection from one of the resource-limit hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitExceeded {
    pub kind: LimitKind,
    pub limit: usize,
    pub requested: usize,
}

impl fmt::Display for LimitExceeded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} limit exceeded: requested {}, limit {}",
            self.kind, self.requested, self.limit
        )
    }
}

impl std::error::Error for LimitExceeded {}

/// A slot held in the bounded decoder-instance pool.
///
/// Dropping the guard returns the slot. The guard owns an `Arc`, so a task can
/// move it freely without outliving the pool.
#[derive(Debug)]
pub struct DecoderReservation {
    count: Arc<AtomicUsize>,
}

impl DecoderReservation {
    /// Instances in use at the moment this guard is inspected.
    pub fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }
}

impl Drop for DecoderReservation {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A bounded pool of decoder-instance slots.
#[derive(Debug)]
pub struct DecoderLimit {
    max: AtomicUsize,
    count: Arc<AtomicUsize>,
}

impl Default for DecoderLimit {
    fn default() -> Self {
        Self::new(ResourceLimits::default().max_decoder_instances)
    }
}

impl DecoderLimit {
    pub fn new(max: usize) -> Self {
        Self {
            max: AtomicUsize::new(max),
            count: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn max(&self) -> usize {
        self.max.load(Ordering::SeqCst)
    }

    pub fn set_max(&self, max: usize) {
        self.max.store(max, Ordering::SeqCst);
    }

    pub fn in_use(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    /// Reserves one slot, or returns a typed rejection at the bound.
    pub fn try_reserve(&self) -> NexoraResult<DecoderReservation> {
        let max = self.max();
        let mut current = self.in_use();
        loop {
            let requested = current + 1;
            if current >= max {
                return Err(NexoraError::service_with_source(
                    "decoder instance limit reached",
                    LimitExceeded {
                        kind: LimitKind::DecoderInstances,
                        limit: max,
                        requested,
                    },
                ));
            }
            match self.count.compare_exchange_weak(
                current,
                requested,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => {
                    return Ok(DecoderReservation {
                        count: Arc::clone(&self.count),
                    });
                }
                Err(observed) => current = observed,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_slots_are_bounded_and_returned_on_drop() {
        use std::error::Error;

        let limit = DecoderLimit::new(1);
        let guard = limit.try_reserve().expect("first slot");
        assert_eq!(guard.count(), 1);
        let rejected = limit.try_reserve().unwrap_err();
        let exceeded = rejected
            .source()
            .and_then(|source| source.downcast_ref::<LimitExceeded>())
            .expect("the typed limit error is preserved as the source");
        assert_eq!(exceeded.kind, LimitKind::DecoderInstances);
        assert_eq!(exceeded.limit, 1);
        drop(guard);
        assert_eq!(limit.in_use(), 0);
        assert!(limit.try_reserve().is_ok());
    }

    #[test]
    fn a_zero_decoder_bound_admits_no_reservations() {
        let limit = DecoderLimit::new(0);
        assert!(limit.try_reserve().is_err());
        assert_eq!(limit.in_use(), 0);
    }
}
