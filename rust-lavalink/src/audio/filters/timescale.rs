//! Timescale filter - speed/pitch/tempo without changing pitch.

use crate::error::Result;

/// Timescale settings (speed, pitch, rate).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Timescale {
    pub speed: f32,
    pub pitch: f32,
    pub rate: f32,
}

/// Timescale filter using WSOLA-like algorithm.
#[derive(Debug, Clone)]
pub struct TimescaleFilter {
    pub speed: f32,
    pub pitch: f32,
    pub rate: f32,
}

impl TimescaleFilter {
    pub fn new(speed: f32, pitch: f32, rate: f32) -> Self {
        Self { speed, pitch, rate }
    }

    /// Apply timescale effect. This is a simplified implementation.
    /// For production, a proper WSOLA or phase vocoder should be used.
    pub fn apply(&self, samples: &mut [f32]) {
        if self.speed == 1.0 && self.pitch == 1.0 && self.rate == 1.0 {
            return;
        }

        // Simple speed change by resampling
        // This is a placeholder - real timescale needs WSOLA
        let effective_rate = self.speed * self.rate;
        if effective_rate != 1.0 {
            self.resample(samples, effective_rate);
        }
    }

    fn resample(&self, samples: &mut [f32], rate: f32) {
        if rate == 1.0 {
            return;
        }

        let original_len = samples.len();
        let new_len = (original_len as f32 / rate) as usize;
        let mut resampled = vec![0.0f32; new_len];

        for i in 0..new_len {
            let src_pos = i as f32 * rate;
            let src_idx = src_pos as usize;
            if src_idx + 1 < original_len {
                let frac = src_pos - src_idx as f32;
                resampled[i] = samples[src_idx] * (1.0 - frac) + samples[src_idx + 1] * frac;
            } else if src_idx < original_len {
                resampled[i] = samples[src_idx];
            }
        }

        samples.copy_from_slice(&resampled[..samples.len().min(new_len)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timescale_create() {
        let ts = TimescaleFilter::new(1.5, 1.0, 1.0);
        assert_eq!(ts.speed, 1.5);
        assert_eq!(ts.pitch, 1.0);
        assert_eq!(ts.rate, 1.0);
    }

    #[test]
    fn test_timescale_no_op() {
        let ts = TimescaleFilter::new(1.0, 1.0, 1.0);
        let mut samples = vec![0.1, -0.1, 0.5, -0.5];
        ts.apply(&mut samples);
        assert_eq!(samples, vec![0.1, -0.1, 0.5, -0.5]);
    }

    #[test]
    fn test_timescale_speed_up() {
        let ts = TimescaleFilter::new(2.0, 1.0, 1.0);
        let mut samples = vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6];
        ts.apply(&mut samples);
        // Speed 2x should halve the length
        assert!(samples.len() <= 3);
    }
}