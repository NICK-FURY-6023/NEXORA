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
        let new_left = left * config.left_to_left + right * config.left_to_right;
        let new_right = right * config.right_to_right + left * config.right_to_left;
        frame[0] = new_left;
        if channels > 1 {
            frame[1] = new_right;
        }
    }
}
