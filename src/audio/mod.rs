//! Audio decoding, DSP, resampling, and Opus encoding.

pub mod decoder;
pub mod encoder;
pub mod filters;
pub mod pipeline;
pub mod resampler;

use thiserror::Error;

/// A block of interleaved floating-point PCM.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioFrame {
    /// Interleaved samples in the range `[-1.0, 1.0]`.
    pub samples: Vec<f32>,
    /// Sample rate in hertz.
    pub sample_rate: u32,
    /// Number of interleaved channels.
    pub channels: u16,
}

impl AudioFrame {
    /// Create a PCM frame.
    #[must_use]
    pub fn new(samples: Vec<f32>, sample_rate: u32, channels: u16) -> Self {
        Self {
            samples,
            sample_rate,
            channels,
        }
    }

    /// Number of sample frames.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / usize::from(self.channels)
        }
    }

    /// Duration in milliseconds.
    #[must_use]
    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            0
        } else {
            (self.frame_count() as u64 * 1_000) / u64::from(self.sample_rate)
        }
    }
}

/// Audio pipeline failure.
#[derive(Debug, Error)]
pub enum AudioError {
    /// The source media could not be decoded.
    #[error("audio decode failed: {0}")]
    Decode(String),
    /// The source media could not be read.
    #[error("audio source failed: {0}")]
    Source(String),
    /// Resampling failed.
    #[error("audio resampling failed: {0}")]
    Resample(String),
    /// A DSP filter failed.
    #[error("audio filtering failed: {0}")]
    Filter(String),
    /// Opus encoding failed.
    #[error("audio encoding failed: {0}")]
    Encode(String),
    /// The requested audio configuration is invalid.
    #[error("invalid audio configuration: {0}")]
    Configuration(String),
}
