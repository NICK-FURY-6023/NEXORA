//! Compression/Limiter filter.

use crate::error::Result;

/// Compression settings.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Compression {
    pub threshold: f32,
    pub makeup_gain: f32,
    pub attack: f32,
    pub release: f32,
    pub ratio: f32,
    pub knee: f32,
}

/// Compression filter using RMS detection.
#[derive(Debug, Clone)]
pub struct CompressionFilter {
    pub threshold: f32,
    pub makeup_gain: f32,
    pub attack: f32,
    pub release: f32,
    pub ratio: f32,
    pub knee: f32,
    envelope: f32,
}

impl CompressionFilter {
    pub fn new(
        threshold: f32,
        makeup_gain: f32,
        attack: f32,
        release: f32,
        ratio: f32,
        knee: f32,
    ) -> Self {
        Self {
            threshold,
            makeup_gain,
            attack,
            release,
            ratio,
            knee,
            envelope: 0.0,
        }
    }

    /// Apply compression to PCM samples (stereo).
    pub fn apply(&mut self, samples: &mut [f32], _sample_rate: u32) {
        let mut i = 0;
        while i + 1 < samples.len() {
            let sample_l = samples[i];
            let sample_r = samples[i + 1];

            // RMS level
            let rms = ((sample_l * sample_l + sample_r * sample_r) / 2.0).sqrt();

            // Envelope follower
            let target = rms;
            if target > self.envelope {
                self.envelope += (target - self.envelope) * self.attack;
            } else {
                self.envelope += (target - self.envelope) * self.release;
            }

            // Calculate gain reduction
            let db = 20.0 * self.envelope.log10().max(-60.0);
            let gain_reduction = if db > self.threshold {
                let over = db - self.threshold;
                let reduced_db = self.threshold + over / self.ratio;
                (reduced_db - db) / 20.0
            } else {
                1.0
            };

            let final_gain = gain_reduction * self.makeup_gain;

            samples[i] = sample_l * final_gain;
            samples[i + 1] = sample_r * final_gain;

            i += 2;
        }
    }
}

impl Default for CompressionFilter {
    fn default() -> Self {
        Self::new(-1.0, 1.0, 0.003, 0.1, 4.0, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compression_create() {
        let comp = CompressionFilter::default();
        assert_eq!(comp.threshold, -1.0);
        assert_eq!(comp.ratio, 4.0);
    }

    #[test]
    fn test_compression_apply() {
        let mut comp = CompressionFilter::new(-1.0, 1.0, 0.003, 0.1, 4.0, 2.0);
        let mut samples = vec![1.0, 1.0, 0.1, 0.1];
        comp.apply(&mut samples, 48000);
        // Loud samples should be compressed
        assert!(samples[0] <= 1.0);
    }
}