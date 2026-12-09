//! Tremolo effect - amplitude modulation.

use crate::error::Result;

/// Tremolo settings.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Tremolo {
    pub frequency: f32,
    pub depth: f32,
}

/// Tremolo filter.
#[derive(Debug, Clone)]
pub struct TremoloFilter {
    pub frequency: f32,
    pub depth: f32,
    phase: f32,
}

impl TremoloFilter {
    pub fn new(frequency: f32, depth: f32) -> Self {
        Self {
            frequency,
            depth,
            phase: 0.0,
        }
    }

    /// Apply tremolo effect to PCM samples.
    pub fn apply(&mut self, samples: &mut [f32], sample_rate: u32) {
        let omega = 2.0 * std::f32::consts::PI * self.frequency / sample_rate as f32;

        for sample in samples.iter_mut() {
            self.phase += omega;
            if self.phase >= 2.0 * std::f32::consts::PI {
                self.phase -= 2.0 * std::f32::consts::PI;
            }
            let modulation = 1.0 - self.depth + self.depth * self.phase.sin();
            *sample *= modulation;
        }
    }
}

impl Default for TremoloFilter {
    fn default() -> Self {
        Self::new(5.0, 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tremolo_create() {
        let tremolo = TremoloFilter::new(5.0, 0.5);
        assert_eq!(tremolo.frequency, 5.0);
        assert_eq!(tremolo.depth, 0.5);
    }

    #[test]
    fn test_tremolo_apply() {
        let mut tremolo = TremoloFilter::new(5.0, 0.5);
        let mut samples = vec![1.0, 1.0, 1.0, 1.0];
        tremolo.apply(&mut samples, 48000);
        // All samples should be modified (modulated)
        assert!(samples.iter().any(|s| *s != 1.0));
    }

    #[test]
    fn test_tremolo_zero_depth() {
        let mut tremolo = TremoloFilter::new(5.0, 0.0);
        let mut samples = vec![1.0, -1.0, 0.5];
        tremolo.apply(&mut samples, 48000);
        assert_eq!(samples, vec![1.0, -1.0, 0.5]);
    }
}