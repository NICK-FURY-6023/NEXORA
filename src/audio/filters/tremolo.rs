//! Tremolo amplitude modulation.

use std::f32::consts::TAU;

use crate::session::filters::Tremolo;

/// Stateful tremolo amplitude modulator.
#[derive(Debug)]
pub struct TremoloState {
    phase: f32,
    frequency: f32,
    depth: f32,
}

impl TremoloState {
    /// Create a tremolo effect from the Lavalink filter configuration.
    pub fn new(config: &Tremolo) -> Self {
        Self {
            phase: 0.0,
            frequency: config.frequency.max(0.0),
            depth: config.depth.clamp(0.0, 1.0),
        }
    }

    /// Process one mono sample and advance the modulation phase.
    pub fn process(&mut self, sample: f32, sample_rate: u32) -> f32 {
        let modulation = 1.0 - self.depth + self.depth * (self.phase * TAU).sin();
        self.phase = (self.phase + self.frequency / sample_rate as f32).fract();
        sample * modulation
    }
}
