//! Distortion filter.

use crate::error::Result;

/// Distortion settings.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Distortion {
    pub distortion: f32,
    pub dry_wet: f32,
}

/// Distortion filter using soft clipping.
#[derive(Debug, Clone)]
pub struct DistortionFilter {
    pub distortion: f32,
    pub dry_wet: f32,
}

impl DistortionFilter {
    pub fn new(distortion: f32, dry_wet: f32) -> Self {
        Self { distortion, dry_wet }
    }

    /// Apply distortion to PCM samples.
    pub fn apply(&self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            let distorted = self.distort(*sample);
            *sample = *sample * (1.0 - self.dry_wet) + distorted * self.dry_wet;
        }
    }

    fn distort(&self, sample: f32) -> f32 {
        let drive = 1.0 + self.distortion * 10.0;
        let x = sample * drive;
        // Soft clipping using tanh
        x.tanh()
    }
}

impl Default for DistortionFilter {
    fn default() -> Self {
        Self::new(0.5, 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distortion_create() {
        let dist = DistortionFilter::new(0.5, 0.5);
        assert_eq!(dist.distortion, 0.5);
        assert_eq!(dist.dry_wet, 0.5);
    }

    #[test]
    fn test_distortion_apply() {
        let dist = DistortionFilter::new(0.5, 1.0); // 100% wet
        let mut samples = vec![1.0, -1.0, 0.5];
        dist.apply(&mut samples);
        // All samples should be within [-1, 1] after tanh
        for s in &samples {
            assert!(*s >= -1.0 && *s <= 1.0);
        }
    }

    #[test]
    fn test_distortion_dry_wet_zero() {
        let dist = DistortionFilter::new(0.5, 0.0); // 100% dry
        let mut samples = vec![1.0, -1.0, 0.5];
        dist.apply(&mut samples);
        assert_eq!(samples, vec![1.0, -1.0, 0.5]);
    }
}