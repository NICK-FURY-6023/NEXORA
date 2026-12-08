//! Dynamic-range compression.

use crate::session::filters::Compressor as CompressorConfig;

/// Stateful peak-oriented dynamic-range compressor.
#[derive(Debug)]
pub struct Compressor {
    threshold: f32,
    ratio: f32,
    makeup: f32,
    envelope: f32,
}

impl Compressor {
    /// Create a compressor from the Lavalink filter configuration.
    pub fn new(config: &CompressorConfig) -> Self {
        Self {
            threshold: 10.0_f32.powf(config.threshold / 20.0),
            ratio: config.ratio.max(1.0),
            makeup: 10.0_f32.powf(config.makeup.unwrap_or(0.0) / 20.0),
            envelope: 0.0,
        }
    }

    /// Process one mono sample while updating the envelope.
    pub fn process(&mut self, sample: f32) -> f32 {
        let magnitude = sample.abs();
        self.envelope = self.envelope.max(magnitude);
        let gain = if self.envelope > self.threshold {
            (self.threshold / self.envelope).powf(1.0 - 1.0 / self.ratio)
        } else {
            1.0
        };
        self.envelope *= 0.995;
        sample * gain * self.makeup
    }
}
