//! Vibrato delay-modulation approximation.

use std::f32::consts::TAU;

use crate::session::filters::Vibrato;

/// Stateful vibrato modulation effect.
#[derive(Debug)]
pub struct VibratoState {
    phase: f32,
    frequency: f32,
    depth: f32,
}

impl VibratoState {
    /// Create a vibrato effect from the Lavalink filter configuration.
    pub fn new(config: &Vibrato) -> Self {
        Self {
            phase: 0.0,
            frequency: config.frequency.max(0.0),
            depth: config.depth.clamp(0.0, 1.0),
        }
    }

    /// Process one mono sample and advance the modulation phase.
    pub fn process(&mut self, sample: f32, sample_rate: u32) -> f32 {
        let modulation = 1.0 + self.depth * 0.05 * (self.phase * TAU).sin();
        self.phase = (self.phase + self.frequency / sample_rate as f32).fract();
        sample * modulation
    }
}
