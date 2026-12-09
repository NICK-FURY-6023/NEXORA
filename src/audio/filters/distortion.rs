//! Soft-clip distortion.

use crate::session::filters::Distortion;

/// Apply a soft-clip distortion curve to one sample.
pub fn apply_distortion(sample: f32, distortion: &Distortion) -> f32 {
    let sine = (sample * distortion.sin_scale + distortion.sin_offset).sin();
    let cosine = (sample * distortion.cos_scale + distortion.cos_offset).cos();
    let tangent = (sample * distortion.tan_scale + distortion.tan_offset).tanh();
    let mixed = (sine + cosine + tangent) / 3.0;
    (distortion.offset + distortion.scale * mixed).clamp(-1.0, 1.0)
}
