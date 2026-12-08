//! Mono, stereo, and karaoke-style channel mixing.

use crate::session::filters::ChannelMix;

/// Apply a Lavalink channel-mix configuration to interleaved PCM samples.
pub fn apply_channel_mix(samples: &mut [f32], channels: usize, config: ChannelMix) {
    if channels == 0 {
        return;
    }
    for frame in samples.chunks_exact_mut(channels) {
        let left = frame[0];
        let right = if channels > 1 { frame[1] } else { frame[0] };
        let mono = (left + right) * 0.5;
        let new_left = left * config.left.unwrap_or(1.0)
            + right * config.karaoke_left.unwrap_or(0.0)
            + mono * config.mono.unwrap_or(0.0);
        let new_right = right * config.right.unwrap_or(1.0)
            + left * config.karaoke_right.unwrap_or(0.0)
            + mono * config.mono.unwrap_or(0.0);
        frame[0] = new_left;
        if channels > 1 {
            frame[1] = new_right;
        }
    }
}
