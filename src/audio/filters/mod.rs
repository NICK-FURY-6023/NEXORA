//! Stateful Lavalink-compatible DSP filters.

pub mod channel_mix;
pub mod compression;
pub mod distortion;
pub mod equalizer;
pub mod low_pass;
pub mod rotation;
pub mod timescale;
pub mod tremolo;
pub mod vibrato;
pub mod volume;

use std::f32::consts::TAU;

use crate::{
    audio::{AudioError, AudioFrame},
    session::filters::Filters,
};

use self::{
    channel_mix::apply_channel_mix,
    compression::Compressor,
    distortion::apply_distortion,
    equalizer::Biquad,
    low_pass::{high_pass_coefficients, low_pass_coefficients},
    rotation::RotationState,
    timescale::apply_timescale,
    tremolo::TremoloState,
    vibrato::VibratoState,
    volume::apply_volume,
};

/// Stateful filter chain.
#[derive(Debug)]
pub struct FilterChain {
    filters: Filters,
    sample_rate: u32,
    equalizers: Vec<Biquad>,
    low_pass: Option<Biquad>,
    high_pass: Option<Biquad>,
    tremolo: Option<TremoloState>,
    vibrato: Option<VibratoState>,
    rotation: Option<RotationState>,
    compressor: Option<Compressor>,
}

impl FilterChain {
    /// Create a filter chain for a sample rate.
    #[must_use]
    pub fn new(filters: Filters, sample_rate: u32) -> Self {
        let equalizers = filters
            .equalizer
            .as_ref()
            .map(|equalizer| {
                equalizer
                    .bands
                    .iter()
                    .filter_map(|band| {
                        let frequency = equalizer_frequency(band.band, equalizer.bands.len());
                        Biquad::peaking(frequency, band.gain, sample_rate)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let low_pass = filters.low_pass.as_ref().and_then(|filter| {
            Biquad::from_coefficients(low_pass_coefficients(filter.cutoff, sample_rate))
        });
        let high_pass = filters.high_pass.as_ref().and_then(|filter| {
            Biquad::from_coefficients(high_pass_coefficients(filter.cutoff, sample_rate))
        });
        Self {
            tremolo: filters.tremolo.as_ref().map(TremoloState::new),
            vibrato: filters.vibrato.as_ref().map(VibratoState::new),
            rotation: filters.rotation.as_ref().map(RotationState::new),
            compressor: filters.compressor.as_ref().map(Compressor::new),
            filters,
            sample_rate,
            equalizers,
            low_pass,
            high_pass,
        }
    }

    /// Apply all enabled filters to one PCM frame.
    ///
    /// # Errors
    ///
    /// Returns an error when the timescale configuration is invalid.
    pub fn process(&mut self, frame: &AudioFrame) -> Result<AudioFrame, AudioError> {
        let mut samples = if let Some(timescale) = self.filters.timescale.clone() {
            apply_timescale(&frame.samples, frame.channels, timescale)?
        } else {
            frame.samples.clone()
        };
        let channels = usize::from(frame.channels);
        if channels == 0 {
            return Ok(frame.clone());
        }
        let frames = samples.len() / channels;
        for index in 0..frames {
            for channel in 0..channels {
                let sample_index = index * channels + channel;
                let mut sample = samples[sample_index];
                if let Some(volume) = self.filters.volume {
                    sample = apply_volume(sample, volume);
                }
                for equalizer in &mut self.equalizers {
                    sample = equalizer.process(sample);
                }
                if let Some(low_pass) = &mut self.low_pass {
                    sample = low_pass.process(sample);
                }
                if let Some(high_pass) = &mut self.high_pass {
                    sample = high_pass.process(sample);
                }
                if let Some(tremolo) = &mut self.tremolo {
                    sample = tremolo.process(sample, self.sample_rate);
                }
                if let Some(vibrato) = &mut self.vibrato {
                    sample = vibrato.process(sample, self.sample_rate);
                }
                if let Some(distortion) = self.filters.distortion.clone() {
                    sample = apply_distortion(
                        sample,
                        distortion.intensity,
                        distortion.offset,
                        distortion.scale,
                    );
                }
                if let Some(compressor) = &mut self.compressor {
                    sample = compressor.process(sample);
                }
                samples[sample_index] = sample.clamp(-1.0, 1.0);
            }
        }
        if let Some(mix) = self.filters.channel_mix.clone() {
            apply_channel_mix(&mut samples, channels, mix);
        }
        if let Some(karaoke) = self.filters.karaoke.clone() {
            apply_karaoke(&mut samples, channels, karaoke.level, karaoke.mono_level);
        }
        if let Some(rotation) = &mut self.rotation {
            rotation.apply(&mut samples, channels, self.sample_rate);
        }
        Ok(AudioFrame::new(samples, frame.sample_rate, frame.channels))
    }
}

fn equalizer_frequency(band: u8, band_count: usize) -> f32 {
    if band_count <= 5 {
        const FIVE_BAND: [f32; 5] = [60.0, 230.0, 910.0, 3_600.0, 14_000.0];
        return FIVE_BAND
            .get(usize::from(band).min(4))
            .copied()
            .unwrap_or(1_000.0);
    }
    20.0 * 1.25_f32.powi(i32::from(band))
}

fn apply_karaoke(samples: &mut [f32], channels: usize, level: f32, mono_level: f32) {
    if channels < 2 {
        return;
    }
    for frame in samples.chunks_exact_mut(channels) {
        let side = (frame[0] - frame[1]) * 0.5 * level;
        let center = (frame[0] + frame[1]) * 0.5 * mono_level;
        frame[0] = center + side;
        frame[1] = center - side;
    }
}

#[allow(dead_code)]
fn sine(phase: f32) -> f32 {
    (phase * TAU).sin()
}
