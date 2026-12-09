//! Rotation filter - rotational speaker effect.

use crate::error::Result;

/// Rotation settings.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Rotation {
    pub frequency_hz: f32,
}

/// Rotation filter - simulates a rotating speaker by panning between channels.
#[derive(Debug, Clone)]
pub struct RotationFilter {
    pub frequency_hz: f32,
    phase: f32,
}

impl RotationFilter {
    pub fn new(frequency_hz: f32) -> Self {
        Self {
            frequency_hz,
            phase: 0.0,
        }
    }

    /// Apply rotation effect to PCM samples (stereo).
    pub fn apply(&mut self, samples: &mut [f32], sample_rate: u32) {
        let omega = 2.0 * std::f32::consts::PI * self.frequency_hz / sample_rate as f32;

        let mut i = 0;
        while i + 1 < samples.len() {
            self.phase += omega;
            if self.phase >= 2.0 * std::f32::consts::PI {
                self.phase -= 2.0 * std::f32::consts::PI;
            }

            let left_gain = self.phase.sin().abs();
            let right_gain = self.phase.cos().abs();

            samples[i] *= left_gain;
            samples[i + 1] *= right_gain;

            i += 2;
        }
    }
}

impl Default for RotationFilter {
    fn default() -> Self {
        Self::new(5.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rotation_create() {
        let rotation = RotationFilter::new(5.0);
        assert_eq!(rotation.frequency_hz, 5.0);
    }

    #[test]
    fn test_rotation_apply() {
        let mut rotation = RotationFilter::new(5.0);
        let mut samples = vec![1.0, 1.0, 1.0, 1.0];
        rotation.apply(&mut samples, 48000);
        // Left and right channels should be modified differently
        assert!(samples[0] != samples[1] || samples[0] != 1.0);
    }
}