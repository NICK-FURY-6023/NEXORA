//! Volume control (0-1000%).

use crate::error::{LavalinkError, Result};

/// Volume control with support for 0-1000% range.
#[derive(Debug, Clone)]
pub struct VolumeControl {
    /// Current volume percentage (0-1000)
    volume: f32,
}

impl VolumeControl {
    /// Create a new volume control at 100%.
    pub fn new() -> Self {
        Self { volume: 100.0 }
    }

    /// Set volume percentage (0-1000).
    pub fn set_volume(&mut self, volume: f32) -> Result<()> {
        if volume < 0.0 || volume > 1000.0 {
            return Err(LavalinkError::InvalidInput(format!(
                "Volume must be between 0 and 1000, got {}",
                volume
            )));
        }
        self.volume = volume;
        Ok(())
    }

    /// Get current volume percentage.
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Get volume as a linear gain multiplier (0.0 - 10.0).
    pub fn gain(&self) -> f32 {
        self.volume / 100.0
    }

    /// Apply volume to PCM samples in-place.
    pub fn apply(&self, samples: &mut [f32]) {
        let gain = self.gain();
        for sample in samples.iter_mut() {
            *sample *= gain;
            // Soft clipping prevention
            if *sample > 1.0 {
                *sample = 1.0;
            } else if *sample < -1.0 {
                *sample = -1.0;
            }
        }
    }

    /// Apply volume to PCM samples, returning new vector.
    pub fn apply_to_vec(&self, samples: &[f32]) -> Vec<f32> {
        let mut result = samples.to_vec();
        self.apply(&mut result);
        result
    }
}

impl Default for VolumeControl {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_volume_default() {
        let vol = VolumeControl::new();
        assert_eq!(vol.volume(), 100.0);
        assert_eq!(vol.gain(), 1.0);
    }

    #[test]
    fn test_volume_set() {
        let mut vol = VolumeControl::new();
        vol.set_volume(200.0).unwrap();
        assert_eq!(vol.volume(), 200.0);
        assert_eq!(vol.gain(), 2.0);
    }

    #[test]
    fn test_volume_bounds() {
        let mut vol = VolumeControl::new();
        assert!(vol.set_volume(-1.0).is_err());
        assert!(vol.set_volume(1001.0).is_err());
        assert!(vol.set_volume(0.0).is_ok());
        assert!(vol.set_volume(1000.0).is_ok());
    }

    #[test]
    fn test_volume_apply() {
        let mut vol = VolumeControl::new();
        vol.set_volume(50.0).unwrap(); // 50% = 0.5 gain

        let mut samples = vec![1.0, -1.0, 0.5, -0.5];
        vol.apply(&mut samples);
        assert_eq!(samples, vec![0.5, -0.5, 0.25, -0.25]);
    }

    #[test]
    fn test_volume_clipping() {
        let mut vol = VolumeControl::new();
        vol.set_volume(200.0).unwrap(); // 200% = 2.0 gain

        let mut samples = vec![1.0, -1.0];
        vol.apply(&mut samples);
        assert_eq!(samples, vec![1.0, -1.0]); // Clipped at ±1.0
    }
}