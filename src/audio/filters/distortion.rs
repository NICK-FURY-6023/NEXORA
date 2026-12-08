//! Soft-clip distortion.

/// Apply a soft-clip distortion curve to one sample.
pub fn apply_distortion(sample: f32, intensity: f32, offset: f32, scale: f32) -> f32 {
    let intensity = intensity.clamp(0.0, 1.0);
    let scale = if scale == 0.0 { 1.0 } else { scale };
    ((sample + offset) * scale).tanh() * intensity + sample * (1.0 - intensity)
}
