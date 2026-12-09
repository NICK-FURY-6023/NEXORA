//! Speed and pitch approximation.

use crate::{audio::AudioError, session::filters::Timescale};

/// Apply speed and pitch scaling to an interleaved PCM buffer.
pub fn apply_timescale(
    samples: &[f32],
    channels: u16,
    timescale: Timescale,
) -> Result<Vec<f32>, AudioError> {
    let channels = usize::from(channels);
    if channels == 0 || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    if !timescale.speed.is_finite()
        || !timescale.pitch.is_finite()
        || !timescale.rate.is_finite()
        || timescale.speed <= 0.0
        || timescale.pitch <= 0.0
        || timescale.rate <= 0.0
    {
        return Err(AudioError::Configuration(
            "timescale multipliers must be positive finite numbers".to_owned(),
        ));
    }
    let stretch = if timescale.rate != 1.0 {
        timescale.rate as f32
    } else {
        timescale.speed as f32
    };
    let pitch_factor = timescale.pitch as f32;
    let source_frames = samples.len() / channels;
    let speed_frames = ((source_frames as f32) / stretch).round() as usize;
    let mut output = Vec::with_capacity(speed_frames * channels);
    for frame in 0..speed_frames {
        let speed_position = frame as f32 * stretch;
        let pitch_position = speed_position * pitch_factor;
        for channel in 0..channels {
            let sample = if pitch_factor == 1.0 {
                linear_sample(samples, channels, speed_position, channel)
            } else {
                linear_sample(samples, channels, pitch_position, channel)
            };
            output.push(sample);
        }
    }
    Ok(output)
}

fn linear_sample(samples: &[f32], channels: usize, position: f32, channel: usize) -> f32 {
    let source_frames = samples.len() / channels;
    if source_frames == 0 {
        return 0.0;
    }
    let index = position.floor() as usize;
    let next = (index + 1).min(source_frames.saturating_sub(1));
    let fraction = position - position.floor();
    let current = samples[index * channels + channel];
    let following = samples[next * channels + channel];
    current + (following - current) * fraction
}
