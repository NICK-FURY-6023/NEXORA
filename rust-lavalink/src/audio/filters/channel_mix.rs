//! Channel mix filter - mono, stereo, karaoke.

use crate::error::Result;

/// Channel mix settings.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChannelMix {
    pub left_to_left: f32,
    pub left_to_right: f32,
    pub right_to_left: f32,
    pub right_to_right: f32,
}

/// Channel mix filter.
#[derive(Debug, Clone)]
pub struct ChannelMixFilter {
    pub left_to_left: f32,
    pub left_to_right: f32,
    pub right_to_left: f32,
    pub right_to_right: f32,
}

impl ChannelMixFilter {
    pub fn new(
        left_to_left: f32,
        left_to_right: f32,
        right_to_left: f32,
        right_to_right: f32,
    ) -> Self {
        Self {
            left_to_left,
            left_to_right,
            right_to_left,
            right_to_right,
        }
    }

    /// Apply channel mixing to PCM samples (stereo).
    pub fn apply(&self, samples: &mut [f32], _channels: u16) {
        let mut i = 0;
        while i + 1 < samples.len() {
            let left = samples[i];
            let right = samples[i + 1];

            samples[i] = left * self.left_to_left + right * self.right_to_left;
            samples[i + 1] = left * self.left_to_right + right * self.right_to_right;

            i += 2;
        }
    }

    /// Create a mono mix (both channels get average).
    pub fn mono() -> Self {
        Self {
            left_to_left: 0.5,
            left_to_right: 0.5,
            right_to_left: 0.5,
            right_to_right: 0.5,
        }
    }

    /// Create a karaoke mix (remove center vocals).
    pub fn karaoke() -> Self {
        Self {
            left_to_left: 1.0,
            left_to_right: -1.0,
            right_to_left: -1.0,
            right_to_right: 1.0,
        }
    }
}

impl Default for ChannelMixFilter {
    fn default() -> Self {
        Self {
            left_to_left: 1.0,
            left_to_right: 0.0,
            right_to_left: 0.0,
            right_to_right: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_channel_mix_create() {
        let mix = ChannelMixFilter::new(1.0, 0.0, 0.0, 1.0);
        assert_eq!(mix.left_to_left, 1.0);
        assert_eq!(mix.right_to_right, 1.0);
    }

    #[test]
    fn test_channel_mix_apply() {
        let mix = ChannelMixFilter::new(0.5, 0.5, 0.5, 0.5);
        let mut samples = vec![1.0, 0.0, 0.0, 1.0];
        mix.apply(&mut samples, 2);
        // Both channels should get the average: 0.5
        assert!((samples[0] - 0.5).abs() < 0.001);
        assert!((samples[1] - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_channel_mix_karaoke() {
        let mix = ChannelMixFilter::karaoke();
        let mut samples = vec![1.0, 1.0]; // Center vocal
        mix.apply(&mut samples, 2);
        // Karaoke should cancel center: 1.0 - 1.0 = 0
        assert!((samples[0]).abs() < 0.001);
        assert!((samples[1]).abs() < 0.001);
    }
}