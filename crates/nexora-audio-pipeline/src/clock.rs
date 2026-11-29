use std::time::{Duration, Instant};

use nexora_error::{NexoraError, NexoraResult};

/// The result of advancing an audio clock by one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockTick {
    /// The playback position derived from frames actually sent.
    pub position_ms: u64,
    /// Deadlines that elapsed before the clock was serviced.
    pub missed_deadlines: u64,
}

/// A deadline-based clock for fixed-size audio frames.
///
/// The clock advances only when a frame is delivered. Pausing shifts the next
/// deadline by the paused duration, so resuming cannot release a burst of
/// overdue frames.
#[derive(Debug)]
pub struct AudioClock {
    period: Duration,
    next_deadline: Instant,
    frames_sent: u64,
    missed_deadlines: u64,
    last_missed: u64,
    paused: bool,
    paused_at: Option<Instant>,
}

impl AudioClock {
    /// Creates a clock whose first deadline is one period from now.
    pub fn new(period: Duration) -> NexoraResult<Self> {
        Self::with_start(period, Instant::now())
    }

    /// Creates a clock with an explicit first deadline anchor.
    pub fn with_start(period: Duration, start: Instant) -> NexoraResult<Self> {
        if period.is_zero() {
            return Err(NexoraError::config(
                "audio frame duration must be greater than zero",
            ));
        }
        Ok(Self {
            period,
            next_deadline: start,
            frames_sent: 0,
            missed_deadlines: 0,
            last_missed: 0,
            paused: false,
            paused_at: None,
        })
    }

    /// Creates a clock for the standard 20 ms Opus frame.
    pub fn opus_20ms() -> NexoraResult<Self> {
        Self::new(Duration::from_millis(20))
    }

    /// The duration represented by one frame.
    pub fn period(&self) -> Duration {
        self.period
    }

    /// Advances the clock to `now` and returns the deadlines missed by this tick.
    pub fn tick_at(&mut self, now: Instant) -> u64 {
        if self.paused {
            self.last_missed = 0;
            return 0;
        }

        self.last_missed = if now > self.next_deadline {
            let overdue = now.duration_since(self.next_deadline).as_nanos();
            let period = self.period.as_nanos();
            let missed = overdue.saturating_add(period.saturating_sub(1)) / period;
            self.missed_deadlines = self.missed_deadlines.saturating_add(missed as u64);
            missed as u64
        } else {
            0
        };
        self.next_deadline = now + self.period;
        self.frames_sent = self.frames_sent.saturating_add(1);
        self.last_missed
    }

    /// Waits for the next deadline and advances the sent-frame count.
    pub async fn tick(&mut self) -> NexoraResult<ClockTick> {
        if self.paused {
            return Err(NexoraError::service("the audio clock is paused"));
        }
        let now = Instant::now();
        if self.next_deadline > now {
            tokio::time::sleep(self.next_deadline.duration_since(now)).await;
        }
        self.tick_at(Instant::now());
        Ok(ClockTick {
            position_ms: self.position_ms(),
            missed_deadlines: self.missed_deadlines,
        })
    }

    /// Pauses the clock at `now`.
    pub fn pause_at(&mut self, now: Instant) {
        self.paused = true;
        self.paused_at = Some(now);
        self.last_missed = 0;
    }

    /// Pauses the clock now.
    pub fn pause(&mut self) {
        self.pause_at(Instant::now());
    }

    /// Resumes the clock at `now`, shifting its deadline by the paused duration.
    pub fn resume_at(&mut self, now: Instant) {
        if let Some(paused_at) = self.paused_at.take() {
            self.next_deadline += now.saturating_duration_since(paused_at);
        } else {
            self.next_deadline = now + self.period;
        }
        self.paused = false;
        self.last_missed = 0;
    }

    /// Resumes the clock now.
    pub fn resume(&mut self) {
        self.resume_at(Instant::now());
    }

    /// The current position based on frames actually sent.
    pub fn position_ms(&self) -> u64 {
        self.frames_sent
            .saturating_mul(self.period.as_millis() as u64)
    }

    /// The total number of missed deadlines.
    pub fn missed_deadlines(&self) -> u64 {
        self.missed_deadlines
    }

    /// The number missed by the most recent tick.
    pub fn last_missed(&self) -> u64 {
        self.last_missed
    }

    /// The number of frames actually sent.
    pub fn sequence(&self) -> u64 {
        self.frames_sent
    }

    /// Whether the clock is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }
}
