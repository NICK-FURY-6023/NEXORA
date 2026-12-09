//! Audio filters: equalizer, timescale, tremolo, vibrato, rotation, etc.

pub mod equalizer;
pub mod timescale;
pub mod tremolo;
pub mod vibrato;
pub mod rotation;
pub mod channel_mix;
pub mod low_pass;
pub mod distortion;
pub mod compression;

pub use equalizer::{Equalizer, EqualizerBand};
pub use timescale::TimescaleFilter as Timescale;
pub use tremolo::TremoloFilter as Tremolo;
pub use vibrato::VibratoFilter as Vibrato;
pub use rotation::RotationFilter as Rotation;
pub use channel_mix::ChannelMixFilter as ChannelMix;
pub use low_pass::LowPassFilter as LowPass;
pub use distortion::DistortionFilter as Distortion;
pub use compression::CompressionFilter as Compression;

use crate::session::player::PlayerFilters;
use crate::error::Result;

/// A chain of audio filters applied in sequence.
#[derive(Debug, Clone, Default)]
pub struct FilterChain {
    /// Equalizer filter
    pub equalizer: Option<Equalizer>,
    /// Timescale filter
    pub timescale: Option<Timescale>,
    /// Tremolo filter
    pub tremolo: Option<Tremolo>,
    /// Vibrato filter
    pub vibrato: Option<Vibrato>,
    /// Rotation filter
    pub rotation: Option<Rotation>,
    /// Channel mix filter
    pub channel_mix: Option<ChannelMix>,
    /// Low pass filter
    pub low_pass: Option<LowPass>,
    /// Distortion filter
    pub distortion: Option<Distortion>,
    /// Compression filter
    pub compression: Option<Compression>,
}

impl FilterChain {
    /// Create a new empty filter chain.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply all filters to the PCM samples in-place.
    pub fn apply(&mut self, samples: &mut [f32], sample_rate: u32, channels: u16) {
        if let Some(ref mut eq) = self.equalizer {
            eq.apply(samples, sample_rate, channels);
        }
        if let Some(ref mut ts) = self.timescale {
            ts.apply(samples);
        }
        if let Some(ref mut tr) = self.tremolo {
            tr.apply(samples, sample_rate);
        }
        if let Some(ref mut vb) = self.vibrato {
            vb.apply(samples, sample_rate);
        }
        if let Some(ref mut rot) = self.rotation {
            rot.apply(samples, sample_rate);
        }
        if let Some(ref mut cm) = self.channel_mix {
            cm.apply(samples, channels);
        }
        if let Some(ref mut lp) = self.low_pass {
            lp.apply(samples, sample_rate);
        }
        if let Some(ref mut ds) = self.distortion {
            ds.apply(samples);
        }
        if let Some(ref mut comp) = self.compression {
            comp.apply(samples, sample_rate);
        }
    }

    /// Update filters from player configuration.
    pub fn from_player_filters(filters: &PlayerFilters) -> Self {
        let mut chain = Self::new();

        if !filters.equalizer.is_empty() {
            chain.equalizer = Some(Equalizer::from_bands(&filters.equalizer));
        }

        if let Some(ts) = &filters.timescale {
            chain.timescale = Some(Timescale {
                speed: ts.speed,
                pitch: ts.pitch,
                rate: ts.rate,
            });
        }

        if let Some(tr) = &filters.tremolo {
            chain.tremolo = Some(Tremolo::new(tr.frequency, tr.depth));
        }

        if let Some(vb) = &filters.vibrato {
            chain.vibrato = Some(Vibrato::new(vb.frequency, vb.depth));
        }

        if let Some(rot) = &filters.rotation {
            chain.rotation = Some(Rotation::new(rot.frequency_hz));
        }

        if let Some(cm) = &filters.channel_mix {
            chain.channel_mix = Some(ChannelMix {
                left_to_left: cm.left_to_left,
                left_to_right: cm.left_to_right,
                right_to_left: cm.right_to_left,
                right_to_right: cm.right_to_right,
            });
        }

        if let Some(lp) = &filters.low_pass {
            chain.low_pass = Some(LowPass::new(lp.smoothing));
        }

        if let Some(ds) = &filters.distortion {
            chain.distortion = Some(Distortion {
                distortion: ds.distortion,
                dry_wet: ds.dry_wet,
            });
        }

        if let Some(comp) = &filters.compression {
            chain.compression = Some(Compression::new(
                comp.threshold,
                comp.makeup_gain,
                comp.attack,
                comp.release,
                comp.ratio,
                comp.knee,
            ));
        }

        chain
    }

    /// Check if any filters are active.
    pub fn is_empty(&self) -> bool {
        self.equalizer.is_none()
            && self.timescale.is_none()
            && self.tremolo.is_none()
            && self.vibrato.is_none()
            && self.rotation.is_none()
            && self.channel_mix.is_none()
            && self.low_pass.is_none()
            && self.distortion.is_none()
            && self.compression.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_chain_empty() {
        let mut chain = FilterChain::new();
        assert!(chain.is_empty());
    }

    #[test]
    fn test_filter_chain_apply_empty() {
        let mut chain = FilterChain::new();
        let mut samples = vec![0.1, -0.1, 0.5, -0.5];
        chain.apply(&mut samples, 48000, 2);
        assert_eq!(samples, vec![0.1, -0.1, 0.5, -0.5]);
    }

    #[test]
    fn test_from_player_filters_empty() {
        let filters = crate::session::player::PlayerFilters::default();
        let chain = FilterChain::from_player_filters(&filters);
        assert!(chain.is_empty());
    }
}