//! Low pass filter.

use crate::error::Result;

/// Low pass filter settings.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LowPass {
    pub smoothing: f32,
}

/// Low pass filter using simple one-pole IIR.
#[derive(Debug, Clone)]
pub struct LowPassFilter {
    pub smoothing: f32,
    prev_left: f32,
    prev_right: f32,
}

impl LowPassFilter {
    pub fn new(smoothing: f32) -> Self {
        Self {
            smoothing,
            prev_left: 0.0,
            prev_right: 0.0,
        }
    }

    /// Apply low pass filter to PCM samples (stereo).
    pub fn apply(&mut self, samples: &mut [f32], sample_rate: u32) {
        let mut i = 0;
        while i + 1 < samples.len() {
            self.prev_left =
                self.smoothing * self.prev_left + (1.0 - self.smoothing) * samples[i];
            self.prev_right =
                self.smoothing * self.prev_right + (1.0 - self.smoothing) * samples[i + 1];

            samples[i] = self.prev_left;
            samples[i + 1] = self.prev_right;

            i += 2;
        }
    }
}

impl Default for LowPassFilter {
    fn default() -> Self {
        Self::new(0.9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_low_pass_create() {
        let lp = LowPassFilter::new(0.9);
        assert_eq!(lp.smoothing, 0.9);
    }

    #[test]
    fn test_low_pass_apply() {
        let mut lp = LowPassFilter::new(0.5);
        let mut samples = vec![1.0, 1.0, 1.0, 1.0];
        lp.apply(&mut samples, 48000);
        // First sample should be 0.5 (1.0 * 0.5 + 0 * 0.5)
        assert!((samples[0] - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_low_pass_smoothing() {
        // Higher smoothing = more filtering = less change
        let mut lp1 = LowPassFilter::new(0.99);
        let mut lp2 = LowPassFilter::new(0.01);
        let mut samples1 = vec![1.0, 1.0];
        let mut samples2 = vec![1.0, 1.0];
        lp1.apply(&mut samples1, 48000);
        lp2.apply(&mut samples2, 48000);
        // lp2 should change more (less smoothing)
        assert!((samples2[0] - 1.0).abs() > (samples1[0] - 1.0).abs());
    }
}