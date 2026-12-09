//! Equalizer filter - multi-band parametric EQ.

use crate::error::Result;

/// Equalizer band configuration.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EqualizerBand {
    pub band: u32,
    pub gain: f32,
}

/// 5-band parametric equalizer (Lavalink compatible).
#[derive(Debug, Clone)]
pub struct Equalizer {
    bands: Vec<EqualizerBand>,
    sample_rate: u32,
}

impl Equalizer {
    /// Create a new equalizer with the given bands.
    pub fn new(bands: Vec<EqualizerBand>, sample_rate: u32) -> Self {
        Self { bands, sample_rate }
    }

    /// Create from band configurations.
    pub fn from_bands(bands: &[crate::session::EqualizerBand]) -> Self {
        let eq_bands: Vec<EqualizerBand> = bands
            .iter()
            .map(|b| EqualizerBand {
                band: b.band,
                gain: b.gain,
            })
            .collect();
        Self {
            bands: eq_bands,
            sample_rate: 48000,
        }
    }

    /// Apply the equalizer to PCM samples.
    pub fn apply(&self, samples: &mut [f32], _sample_rate: u32, _channels: u16) {
        // Simple biquad-based equalizer implementation
        // For each band, apply a peaking filter
        for band in &self.bands {
            let gain = band.gain;
            let freq = (band.band as f32 + 1.0) * 1000.0; // Approximate frequency per band
            self.apply_peaking_filter(samples, freq, gain);
        }
    }

    fn apply_peaking_filter(&self, samples: &mut [f32], center_freq: f32, gain_db: f32) {
        // Simplified peaking filter using first-order approximation
        let a = (gain_db / 40.0).exp(); // Convert dB to linear gain approximately
        let q = 1.0;
        let w0 = 2.0 * std::f32::consts::PI * center_freq / self.sample_rate as f32;
        let alpha = w0.sin() / (2.0 * q);

        let cos_w0 = w0.cos();
        let a_plus_1 = a + 1.0;
        let a_minus_1 = a - 1.0;

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        // Direct form II transposed
        let mut x1 = 0.0f32;
        let mut x2 = 0.0f32;
        let mut y1 = 0.0f32;
        let mut y2 = 0.0f32;

        let channels = 2;
        let frames = samples.len() / channels;

        for ch in 0..channels {
            x1 = 0.0;
            x2 = 0.0;
            y1 = 0.0;
            y2 = 0.0;
            for i in 0..frames {
                let x0 = samples[i * channels + ch];
                let y0 = (b0 / a0) * x0 + (b1 / a0) * x1 + (b2 / a0) * x2
                    - (a1 / a0) * y1 - (a2 / a0) * y2;
                samples[i * channels + ch] = y0;
                x2 = x1;
                x1 = x0;
                y2 = y1;
                y1 = y0;
            }
        }
    }
}

impl Default for Equalizer {
    fn default() -> Self {
        Self {
            bands: vec![],
            sample_rate: 48000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_equalizer_create() {
        let bands = vec![EqualizerBand { band: 0, gain: 0.25 }];
        let eq = Equalizer::new(bands, 48000);
        assert_eq!(eq.bands.len(), 1);
    }

    #[test]
    fn test_equalizer_apply() {
        let bands = vec![EqualizerBand { band: 0, gain: 0.0 }];
        let eq = Equalizer::new(bands, 48000);
        let mut samples = vec![0.1, -0.1, 0.5, -0.5];
        eq.apply(&mut samples, 48000, 2);
        // With gain 0, samples should be unchanged (approximately)
        assert!((samples[0] - 0.1).abs() < 0.01);
    }

    #[test]
    fn test_from_bands() {
        let bands = vec![
            crate::session::player::EqualizerBand { band: 0, gain: 0.25 },
            crate::session::player::EqualizerBand { band: 1, gain: -0.1 },
        ];
        let eq = Equalizer::from_bands(&bands);
        assert_eq!(eq.bands.len(), 2);
        assert_eq!(eq.bands[0].gain, 0.25);
        assert_eq!(eq.bands[1].gain, -0.1);
    }
}