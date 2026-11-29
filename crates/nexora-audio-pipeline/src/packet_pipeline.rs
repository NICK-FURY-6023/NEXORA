use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use nexora_error::{NexoraError, NexoraResult};
use tokio::sync::{mpsc, watch};

use crate::OpusFrame;

/// A bounded packet queue with explicit cancellation.
///
/// The channel has a fixed capacity, so producers are never allowed to grow an
/// unbounded packet buffer. Cancellation wakes a waiting sender; packets that
/// were already accepted remain readable before the queue reports that it is
/// closed.
#[derive(Debug, Clone)]
pub struct BoundedPacketPipeline {
    sender: mpsc::Sender<OpusFrame>,
    receiver: Arc<tokio::sync::Mutex<mpsc::Receiver<OpusFrame>>>,
    len: Arc<AtomicUsize>,
    capacity: usize,
    cancelled: Arc<AtomicBool>,
    cancel_tx: watch::Sender<bool>,
    cancel_rx: watch::Receiver<bool>,
}

impl BoundedPacketPipeline {
    /// Creates a pipeline that holds at most `capacity` packets.
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        let (sender, receiver) = mpsc::channel(capacity);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        Self {
            sender,
            receiver: Arc::new(tokio::sync::Mutex::new(receiver)),
            len: Arc::new(AtomicUsize::new(0)),
            capacity,
            cancelled: Arc::new(AtomicBool::new(false)),
            cancel_tx,
            cancel_rx,
        }
    }

    /// The configured packet capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// The number of buffered packets.
    pub fn len(&self) -> usize {
        self.len.load(Ordering::Acquire)
    }

    /// Whether the queue currently holds its maximum number of packets.
    pub fn is_full(&self) -> bool {
        self.len() >= self.capacity
    }

    /// Whether the queue contains no packets.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Sends a packet without waiting when the bounded queue is full.
    pub fn try_push(&self, packet: OpusFrame) -> NexoraResult<()> {
        if self.is_cancelled() {
            return Err(NexoraError::service("the packet pipeline is cancelled"));
        }
        let permit = self.sender.try_reserve().map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => NexoraError::audio("the packet pipeline is full"),
            mpsc::error::TrySendError::Closed(_) => {
                NexoraError::service("the packet pipeline is closed")
            }
        })?;
        self.len.fetch_add(1, Ordering::AcqRel);
        permit.send(packet);
        Ok(())
    }

    /// Sends a packet, waiting for capacity until cancellation.
    pub async fn push(&self, packet: OpusFrame) -> NexoraResult<()> {
        let mut cancellation = self.cancel_rx.clone();
        if *cancellation.borrow() {
            return Err(NexoraError::service("the packet pipeline is cancelled"));
        }

        let permit = tokio::select! {
            biased;
            changed = cancellation.changed() => {
                if changed.is_err() || *cancellation.borrow() {
                    return Err(NexoraError::service("the packet pipeline is cancelled"));
                }
                return Err(NexoraError::service("the packet pipeline is closed"));
            },
            permit = self.sender.reserve() => {
                permit.map_err(|_| NexoraError::service("the packet pipeline is closed"))?
            },
        };

        if self.is_cancelled() {
            drop(permit);
            return Err(NexoraError::service("the packet pipeline is cancelled"));
        }
        self.len.fetch_add(1, Ordering::AcqRel);
        permit.send(packet);
        Ok(())
    }

    /// Receives the next buffered packet.
    pub async fn pop(&self) -> Option<OpusFrame> {
        if self.is_cancelled() && self.is_empty() {
            return None;
        }
        let mut receiver = self.receiver.lock().await;
        let packet = receiver.recv().await?;
        self.len.fetch_sub(1, Ordering::AcqRel);
        Some(packet)
    }

    /// Cancels the pipeline and wakes a waiting sender.
    pub fn cancel(&self) {
        if !self.cancelled.swap(true, Ordering::AcqRel) {
            let _ = self.cancel_tx.send(true);
        }
    }

    /// Whether the pipeline has been cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}
