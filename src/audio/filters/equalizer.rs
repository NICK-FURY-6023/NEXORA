//! Biquad filter primitives and parametric equalizer.

/// Direct-form-I biquad filter with retained state.
#[derive(Debug, Clone)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    /// Create a peaking EQ filter.
    #[must_use]
    pub fn peaking(frequency: f32, gain_db: f32, sample_rate: u32) -> Option<Self> {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let omega = TAU * frequency / sample_rate as f32;
        let sin_omega = omega.sin();
        let cos_omega = omega.cos();
        let alpha = sin_omega / (2.0 * 10.0_f32.powf(gain_db / 40.0).max(1.000_1));
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_omega;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_omega;
        let a2 = 1.0 - alpha / a;
        Self::from_coefficients([b0, b1, b2, a0, a1, a2])
    }

    /// Create a filter from normalized coefficients.
    #[must_use]
    pub fn from_coefficients(coefficients: [f32; 6]) -> Option<Self> {
        let [b0, b1, b2, a0, a1, a2] = coefficients;
        if !a0.is_finite() || a0 == 0.0 {
            return None;
        }
        Some(Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        })
    }

    /// Process one sample.
    pub fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }
}

use std::f32::consts::TAU;
