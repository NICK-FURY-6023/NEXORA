//! Lavalink v4 filter models and DSP controls.

use serde::{Deserialize, Serialize};

/// One equalizer band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqualizerBand {
    /// Band index.
    pub band: u8,
    /// Gain in dB.
    pub gain: f32,
}

/// Equalizer configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Equalizer {
    /// Bands. Lavalink supports 2, 5, or 15 bands.
    pub bands: Vec<EqualizerBand>,
}

/// Timescale configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timescale {
    /// Playback speed multiplier.
    pub speed: f32,
    /// Pitch multiplier.
    pub pitch: f32,
    /// Duration multiplier.
    pub duration: f32,
}

impl Default for Timescale {
    fn default() -> Self {
        Self {
            speed: 1.0,
            pitch: 1.0,
            duration: 1.0,
        }
    }
}

/// Tremolo configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tremolo {
    /// Tremolo frequency in Hz.
    pub frequency: f32,
    /// Tremolo depth, 0-1.
    pub depth: f32,
}

/// Vibrato configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vibrato {
    /// Vibrato frequency in Hz.
    pub frequency: f32,
    /// Vibrato depth, 0-1.
    pub depth: f32,
}

/// Rotation/8D configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rotation {
    /// Rotation speed.
    pub rotation: f32,
}

/// Distortion configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Distortion {
    /// Distortion amount, 0-1.
    pub intensity: f32,
    /// Offset.
    pub offset: f32,
    /// Scale factor.
    pub scale: f32,
}

/// Channel mixer configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelMix {
    /// Left-channel gain.
    pub left: Option<f32>,
    /// Right-channel gain.
    pub right: Option<f32>,
    /// Mono output gain.
    pub mono: Option<f32>,
    /// Karaoke left-channel gain.
    pub karaoke_left: Option<f32>,
    /// Karaoke right-channel gain.
    pub karaoke_right: Option<f32>,
}

/// Low-pass configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LowPass {
    /// Cutoff frequency in Hz.
    pub cutoff: f32,
}

/// High-pass configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HighPass {
    /// Cutoff frequency in Hz.
    pub cutoff: f32,
}

/// Compressor configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compressor {
    /// Threshold in dB.
    pub threshold: f32,
    /// Ratio.
    pub ratio: f32,
    /// Attack in milliseconds.
    pub attack: f32,
    /// Release in milliseconds.
    pub release: f32,
    /// makeup gain in dB.
    pub makeup: Option<f32>,
}

/// Karaoke configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Karaoke {
    /// Left-channel level.
    pub level: f32,
    /// Mono level.
    pub mono_level: f32,
    /// Filter band.
    pub filter_band: f32,
    /// Filter width.
    pub filter_width: f32,
}

/// Complete filter chain.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Filters {
    /// Volume multiplier, 0-10.
    pub volume: Option<f32>,
    /// Equalizer.
    pub equalizer: Option<Equalizer>,
    /// Karaoke.
    pub karaoke: Option<Karaoke>,
    /// Timescale.
    pub timescale: Option<Timescale>,
    /// Tremolo.
    pub tremolo: Option<Tremolo>,
    /// Vibrato.
    pub vibrato: Option<Vibrato>,
    /// Distortion.
    pub distortion: Option<Distortion>,
    /// Rotation.
    pub rotation: Option<Rotation>,
    /// Channel mixer.
    #[serde(rename = "channelMix")]
    pub channel_mix: Option<ChannelMix>,
    /// Low-pass filter.
    #[serde(rename = "lowPass")]
    pub low_pass: Option<LowPass>,
    /// High-pass filter.
    #[serde(rename = "highPass")]
    pub high_pass: Option<HighPass>,
    /// Compressor.
    pub compressor: Option<Compressor>,
}

