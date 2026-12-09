//! Lavalink v4 filter models and DSP controls.
//!
//! The wire shapes mirror the upstream `dev.arbjerg.lavalink.protocol.v4`
//! filter set exactly. `highPass` and `compressor` are extensions beyond the
//! upstream core filters: they are only emitted when a client sets them, so
//! default responses stay byte-compatible with Lavalink v4.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Centre frequency in hertz for each of the fifteen equalizer bands.
pub const EQUALIZER_FREQUENCIES: [f32; 15] = [
    25.0, 40.0, 63.0, 100.0, 160.0, 250.0, 400.0, 630.0, 1_000.0, 1_600.0, 2_500.0, 4_000.0,
    6_300.0, 10_000.0, 16_000.0,
];

const fn one_f32() -> f32 {
    1.0
}

const fn one_f64() -> f64 {
    1.0
}

const fn zero_f32() -> f32 {
    0.0
}

const fn zero_f64() -> f64 {
    0.0
}

const fn two_f32() -> f32 {
    2.0
}

const fn half_f32() -> f32 {
    0.5
}

const fn default_filter_band() -> f32 {
    220.0
}

const fn default_filter_width() -> f32 {
    100.0
}

const fn default_smoothing() -> f32 {
    20.0
}

/// One equalizer band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqualizerBand {
    /// Band index, 0 through 14.
    pub band: u8,
    /// Band gain.
    #[serde(default = "one_f32")]
    pub gain: f32,
}

/// Karaoke configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Karaoke {
    /// Vocal-removal level.
    #[serde(default = "one_f32")]
    pub level: f32,
    /// Mono level.
    #[serde(rename = "monoLevel", default = "one_f32")]
    pub mono_level: f32,
    /// Centre frequency of the band to suppress.
    #[serde(rename = "filterBand", default = "default_filter_band")]
    pub filter_band: f32,
    /// Width of the suppressed band.
    #[serde(rename = "filterWidth", default = "default_filter_width")]
    pub filter_width: f32,
}

impl Default for Karaoke {
    fn default() -> Self {
        Self {
            level: 1.0,
            mono_level: 1.0,
            filter_band: default_filter_band(),
            filter_width: default_filter_width(),
        }
    }
}

/// Timescale configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timescale {
    /// Playback speed multiplier.
    #[serde(default = "one_f64")]
    pub speed: f64,
    /// Pitch multiplier.
    #[serde(default = "one_f64")]
    pub pitch: f64,
    /// Time-stretch rate multiplier.
    #[serde(default = "one_f64")]
    pub rate: f64,
}

impl Default for Timescale {
    fn default() -> Self {
        Self {
            speed: 1.0,
            pitch: 1.0,
            rate: 1.0,
        }
    }
}

/// Tremolo configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tremolo {
    /// Tremolo frequency in hertz.
    #[serde(default = "two_f32")]
    pub frequency: f32,
    /// Tremolo depth, 0 to 1.
    #[serde(default = "half_f32")]
    pub depth: f32,
}

impl Default for Tremolo {
    fn default() -> Self {
        Self {
            frequency: 2.0,
            depth: 0.5,
        }
    }
}

/// Vibrato configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vibrato {
    /// Vibrato frequency in hertz.
    #[serde(default = "two_f32")]
    pub frequency: f32,
    /// Vibrato depth, 0 to 1.
    #[serde(default = "half_f32")]
    pub depth: f32,
}

impl Default for Vibrato {
    fn default() -> Self {
        Self {
            frequency: 2.0,
            depth: 0.5,
        }
    }
}

/// Distortion configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Distortion {
    /// Sine offset.
    #[serde(rename = "sinOffset", default = "zero_f32")]
    pub sin_offset: f32,
    /// Sine scale.
    #[serde(rename = "sinScale", default = "one_f32")]
    pub sin_scale: f32,
    /// Cosine offset.
    #[serde(rename = "cosOffset", default = "zero_f32")]
    pub cos_offset: f32,
    /// Cosine scale.
    #[serde(rename = "cosScale", default = "one_f32")]
    pub cos_scale: f32,
    /// Tangent offset.
    #[serde(rename = "tanOffset", default = "zero_f32")]
    pub tan_offset: f32,
    /// Tangent scale.
    #[serde(rename = "tanScale", default = "one_f32")]
    pub tan_scale: f32,
    /// Output offset.
    #[serde(default = "zero_f32")]
    pub offset: f32,
    /// Output scale.
    #[serde(default = "one_f32")]
    pub scale: f32,
}

impl Default for Distortion {
    fn default() -> Self {
        Self {
            sin_offset: 0.0,
            sin_scale: 1.0,
            cos_offset: 0.0,
            cos_scale: 1.0,
            tan_offset: 0.0,
            tan_scale: 1.0,
            offset: 0.0,
            scale: 1.0,
        }
    }
}

/// Rotation (8D) configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rotation {
    /// Rotation frequency in hertz.
    #[serde(rename = "rotationHz", default = "zero_f64")]
    pub rotation_hz: f64,
}

impl Default for Rotation {
    fn default() -> Self {
        Self { rotation_hz: 0.0 }
    }
}

/// Channel mixer configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelMix {
    /// Left to left gain.
    #[serde(rename = "leftToLeft", default = "one_f32")]
    pub left_to_left: f32,
    /// Left to right gain.
    #[serde(rename = "leftToRight", default = "zero_f32")]
    pub left_to_right: f32,
    /// Right to left gain.
    #[serde(rename = "rightToLeft", default = "zero_f32")]
    pub right_to_left: f32,
    /// Right to right gain.
    #[serde(rename = "rightToRight", default = "one_f32")]
    pub right_to_right: f32,
}

impl Default for ChannelMix {
    fn default() -> Self {
        Self {
            left_to_left: 1.0,
            left_to_right: 0.0,
            right_to_left: 0.0,
            right_to_right: 1.0,
        }
    }
}

/// Low-pass configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LowPass {
    /// Smoothing factor; values at or below 1.0 disable the filter.
    #[serde(default = "default_smoothing")]
    pub smoothing: f32,
}

impl Default for LowPass {
    fn default() -> Self {
        Self {
            smoothing: default_smoothing(),
        }
    }
}

/// High-pass configuration. Extension beyond the upstream core filter set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HighPass {
    /// Cutoff frequency in hertz.
    #[serde(default = "default_cutoff")]
    pub cutoff: f32,
}

impl Default for HighPass {
    fn default() -> Self {
        Self {
            cutoff: default_cutoff(),
        }
    }
}

const fn default_cutoff() -> f32 {
    3_000.0
}

/// Compressor configuration. Extension beyond the upstream core filter set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compressor {
    /// Threshold in dB.
    #[serde(default = "default_threshold")]
    pub threshold: f32,
    /// Ratio.
    #[serde(default = "default_ratio")]
    pub ratio: f32,
    /// Attack in milliseconds.
    #[serde(default = "default_attack")]
    pub attack: f32,
    /// Release in milliseconds.
    #[serde(default = "default_release")]
    pub release: f32,
    /// Makeup gain in dB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub makeup: Option<f32>,
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            threshold: default_threshold(),
            ratio: default_ratio(),
            attack: default_attack(),
            release: default_release(),
            makeup: None,
        }
    }
}

const fn default_threshold() -> f32 {
    -24.0
}

const fn default_ratio() -> f32 {
    12.0
}

const fn default_attack() -> f32 {
    5.0
}

const fn default_release() -> f32 {
    120.0
}

/// Complete filter chain.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Filters {
    /// Volume multiplier, 0 to 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f32>,
    /// Equalizer bands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equalizer: Option<Vec<EqualizerBand>>,
    /// Karaoke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub karaoke: Option<Karaoke>,
    /// Timescale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timescale: Option<Timescale>,
    /// Tremolo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tremolo: Option<Tremolo>,
    /// Vibrato.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vibrato: Option<Vibrato>,
    /// Distortion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distortion: Option<Distortion>,
    /// Rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Rotation>,
    /// Channel mixer.
    #[serde(
        rename = "channelMix",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub channel_mix: Option<ChannelMix>,
    /// Low-pass filter.
    #[serde(rename = "lowPass", default, skip_serializing_if = "Option::is_none")]
    pub low_pass: Option<LowPass>,
    /// Plugin-provided filter configuration.
    #[serde(
        rename = "pluginFilters",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub plugin_filters: BTreeMap<String, Value>,
    /// High-pass filter. Extension beyond the upstream core filter set.
    #[serde(rename = "highPass", default, skip_serializing_if = "Option::is_none")]
    pub high_pass: Option<HighPass>,
    /// Compressor. Extension beyond the upstream core filter set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compressor: Option<Compressor>,
}

/// Names of the filters this node reports through `/v4/info`.
pub const ENABLED_FILTERS: [&str; 10] = [
    "volume",
    "equalizer",
    "karaoke",
    "timescale",
    "tremolo",
    "vibrato",
    "distortion",
    "rotation",
    "channelMix",
    "lowPass",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_round_trip_through_the_v4_wire_shape() {
        let filters: Filters = serde_json::from_str(
            r#"{
                "volume": 0.5,
                "equalizer": [{"band": 0, "gain": 0.25}, {"band": 14, "gain": -0.25}],
                "karaoke": {"level": 1.0, "monoLevel": 0.5, "filterBand": 220.0, "filterWidth": 100.0},
                "timescale": {"speed": 1.25, "pitch": 1.1, "rate": 0.9},
                "tremolo": {"frequency": 2.0, "depth": 0.5},
                "vibrato": {"frequency": 2.0, "depth": 0.5},
                "distortion": {"sinOffset": 0.0, "sinScale": 1.0, "cosOffset": 0.0, "cosScale": 1.0,
                                "tanOffset": 0.0, "tanScale": 1.0, "offset": 0.0, "scale": 1.0},
                "rotation": {"rotationHz": 0.2},
                "channelMix": {"leftToLeft": 1.0, "leftToRight": 0.0, "rightToLeft": 0.0, "rightToRight": 1.0},
                "lowPass": {"smoothing": 20.0}
            }"#,
        )
        .expect("filters should parse");

        assert_eq!(filters.equalizer.as_ref().map(Vec::len), Some(2));
        assert_eq!(filters.timescale.as_ref().map(|t| t.rate), Some(0.9));
        assert_eq!(filters.rotation.as_ref().map(|r| r.rotation_hz), Some(0.2));
        assert_eq!(filters.low_pass.as_ref().map(|l| l.smoothing), Some(20.0));

        let encoded = serde_json::to_value(&filters).expect("filters should serialize");
        assert!(encoded.get("highPass").is_none());
        assert!(encoded.get("compressor").is_none());
        assert_eq!(encoded["channelMix"]["leftToLeft"], 1.0);
        assert_eq!(encoded["rotation"]["rotationHz"], 0.2);
    }

    #[test]
    fn empty_filters_serialize_to_an_empty_object() {
        let encoded = serde_json::to_value(Filters::default()).expect("filters should serialize");
        assert_eq!(encoded, serde_json::json!({}));
    }
}
