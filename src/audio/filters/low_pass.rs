//! Low-pass and high-pass biquad coefficients.

use std::f32::consts::TAU;

pub fn low_pass_coefficients(cutoff: f32, sample_rate: u32) -> [f32; 6] {
    let cutoff = cutoff.clamp(20.0, sample_rate as f32 * 0.45);
    let omega = TAU * cutoff / sample_rate as f32;
    let alpha = omega.sin() / (2.0 * 1.414_213_5);
    let cos_omega = omega.cos();
    let a0 = 1.0 + alpha;
    [
        (1.0 - cos_omega) * 0.5,
        1.0 - cos_omega,
        (1.0 - cos_omega) * 0.5,
        a0,
        -2.0 * cos_omega,
        1.0 - alpha,
    ]
}

pub fn high_pass_coefficients(cutoff: f32, sample_rate: u32) -> [f32; 6] {
    let cutoff = cutoff.clamp(20.0, sample_rate as f32 * 0.45);
    let omega = TAU * cutoff / sample_rate as f32;
    let alpha = omega.sin() / (2.0 * 1.414_213_5);
    let cos_omega = omega.cos();
    let a0 = 1.0 + alpha;
    [
        (1.0 + cos_omega) * 0.5,
        -(1.0 + cos_omega),
        (1.0 + cos_omega) * 0.5,
        a0,
        -2.0 * cos_omega,
        1.0 - alpha,
    ]
}
