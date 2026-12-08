//! Lavalink volume multiplier.

/// Apply a Lavalink volume multiplier, clamped to the supported 0–1000% range.
pub fn apply_volume(sample: f32, volume: f32) -> f32 {
    sample * volume.clamp(0.0, 10.0)
}
