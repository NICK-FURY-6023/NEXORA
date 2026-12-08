//! Bounded PCM frame buffer.

use std::collections::VecDeque;

use crate::audio::AudioFrame;

/// Bounded queue of decoded PCM frames.
#[derive(Debug)]
pub struct FrameBuffer {
    frames: VecDeque<AudioFrame>,
    max_duration_ms: u64,
    duration_ms: u64,
}

impl FrameBuffer {
    /// Create a buffer with a millisecond capacity.
    #[must_use]
    pub fn new(max_duration_ms: u64) -> Self {
        Self {
            frames: VecDeque::new(),
            max_duration_ms,
            duration_ms: 0,
        }
    }

    /// Push a frame, returning `false` when the buffer is full.
    pub fn push(&mut self, frame: AudioFrame) -> bool {
        let duration = frame.duration_ms();
        if self.duration_ms.saturating_add(duration) > self.max_duration_ms {
            return false;
        }
        self.duration_ms = self.duration_ms.saturating_add(duration);
        self.frames.push_back(frame);
        true
    }

    /// Remove the oldest frame.
    pub fn pop(&mut self) -> Option<AudioFrame> {
        let frame = self.frames.pop_front()?;
        self.duration_ms = self.duration_ms.saturating_sub(frame.duration_ms());
        Some(frame)
    }

    /// Current buffered duration.
    #[must_use]
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    /// Whether the buffer reached its configured capacity.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.duration_ms >= self.max_duration_ms
    }

    /// Number of queued frames.
    #[must_use]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// Whether the queue is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_duration_capacity() {
        let mut buffer = FrameBuffer::new(25);
        assert!(buffer.push(AudioFrame::new(vec![0.0; 960], 48_000, 1)));
        assert!(!buffer.push(AudioFrame::new(vec![0.0; 960], 48_000, 1)));
    }
}
