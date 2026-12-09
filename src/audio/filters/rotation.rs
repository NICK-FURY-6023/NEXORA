//! Rotational/8D speaker effect approximation.

use std::f32::consts::TAU;

use crate::session::filters::Rotation;

/// Stateful rotational/8D panning effect.
#[derive(Debug)]
pub struct RotationState {
    phase: f32,
    speed: f32,
}

impl RotationState {
    /// Create a rotation effect from the Lavalink filter configuration.
    pub fn new(config: &Rotation) -> Self {
        Self {
            phase: 0.0,
            speed: config.rotation_hz as f32,
        }
    }

    /// Apply rotation to an interleaved PCM buffer.
    pub fn apply(&mut self, samples: &mut [f32], channels: usize, sample_rate: u32) {
        if channels < 2 || samples.is_empty() {
            return;
        }
        let frames = samples.len() / channels;
        for frame in 0..frames {
            let lfo = (self.phase * TAU).sin();
            let left = samples[frame * channels];
            let right = samples[frame * channels + 1];
            samples[frame * channels] = left * (0.5 + 0.5 * lfo) + right * (0.5 - 0.5 * lfo);
            samples[frame * channels + 1] = right * (0.5 + 0.5 * lfo) + left * (0.5 - 0.5 * lfo);
        }
        self.phase = (self.phase + self.speed / sample_rate as f32).fract();
    }
}
