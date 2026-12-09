//! Vibrato effect - pitch modulation.

use crate::error::Result;

/// Vibrato settings.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Vibrato {
    pub frequency: f32,
    pub depth: f32,
}

/// Vibrato filter using delay line modulation.
#[derive(Debug, Clone)]
pub struct VibratoFilter {
    pub frequency: f32,
    pub depth: f32,
    phase: f32,
    buffer: Vec<f32>,
    write_pos: usize,
}

impl VibratoFilter {
    pub fn new(frequency: f32, depth: f32) -> Self {
        Self {
            frequency,
            depth,
            phase: 0.0,
            buffer: vec![0.0f32; 1024],
            write_pos: 0,
        }
    }

    /// Apply vibrato effect to PCM samples.
    pub fn apply(&mut self, samples: &mut [f32], sample_rate: u32) {
        let omega = 2.0 * std::f32::consts::PI * self.frequency / sample_rate as f32;
        let buf_len = self.buffer.len();

        for sample in samples.iter_mut() {
            self.phase += omega;
            if self.phase >= 2.0 * std::f32::consts::PI {
                self.phase -= 2.0 * std::f32::consts::PI;
            }

            // Modulated delay
            let modulation = self.depth * (self.phase.sin() + 1.0) / 2.0;
            let delay = (modulation * 100.0) as usize; // 0-100 samples delay
            let read_pos = (self.write_pos + buf_len - delay) % buf_len;

            self.buffer[self.write_pos] = *sample;
            *sample = self.buffer[read_pos];

            self.write_pos = (self.write_pos + 1) % buf_len;
        }
    }
}

impl Default for VibratoFilter {
    fn default() -> Self {
        Self::new(5.0, 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vibrato_create() {
        let vibrato = VibratoFilter::new(5.0, 0.5);
        assert_eq!(vibrato.frequency, 5.0);
        assert_eq!(vibrato.depth, 0.5);
    }

    #[test]
    fn test_vibrato_apply() {
        let mut vibrato = VibratoFilter::new(5.0, 0.5);
        let mut samples = vec![1.0, 1.0, 1.0, 1.0];
        vibrato.apply(&mut samples, 48000);
        // Samples should be modified by delay
        assert!(samples.iter().any(|s| *s != 1.0));
    }
}