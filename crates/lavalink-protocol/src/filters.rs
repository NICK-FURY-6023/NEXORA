//! Filter DTOs for player PATCH and player serialization.
//!
//! Missing fields are `Omissible::Omitted` and are skipped on output, matching
//! the Kotlin `Omissible`/default serialization behavior. A present empty array
//! remains present and serializes as `[]`. Explicit JSON null on the
//! non-nullable `volume`/`equalizer` fields is a deserialization error (400);
//! nullable nested filters distinguish omitted from explicit null (clear).

use crate::omissible::Omissible;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Filters {
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub volume: Omissible<f32>,
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub equalizer: Omissible<Vec<Band>>,
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub karaoke: Omissible<Option<Karaoke>>,
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub timescale: Omissible<Option<Timescale>>,
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub tremolo: Omissible<Option<Tremolo>>,
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub vibrato: Omissible<Option<Vibrato>>,
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub distortion: Omissible<Option<Distortion>>,
    #[serde(default, skip_serializing_if = "Omissible::is_absent")]
    pub rotation: Omissible<Option<Rotation>>,
    #[serde(
        rename = "channelMix",
        default,
        skip_serializing_if = "Omissible::is_absent"
    )]
    pub channel_mix: Omissible<Option<ChannelMix>>,
    #[serde(
        rename = "lowPass",
        default,
        skip_serializing_if = "Omissible::is_absent"
    )]
    pub low_pass: Omissible<Option<LowPass>>,
    #[serde(
        rename = "pluginFilters",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub plugin_filters: Option<BTreeMap<String, Value>>,
}

impl Filters {
    /// Kotlin rebuilds a cleared nested filter as `Omitted` (FilterChain.toFilters),
    /// so an explicit `null` that clears a filter must never reach the wire as null.
    pub fn compact(mut self) -> Self {
        fn omit_if_null<T>(field: &mut Omissible<Option<T>>) {
            if matches!(field, Omissible::Present(None)) {
                *field = Omissible::Omitted;
            }
        }
        omit_if_null(&mut self.karaoke);
        omit_if_null(&mut self.timescale);
        omit_if_null(&mut self.tremolo);
        omit_if_null(&mut self.vibrato);
        omit_if_null(&mut self.distortion);
        omit_if_null(&mut self.rotation);
        omit_if_null(&mut self.channel_mix);
        omit_if_null(&mut self.low_pass);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Band {
    pub band: i32,
    #[serde(default = "default_band_gain")]
    pub gain: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Karaoke {
    #[serde(default = "default_karaoke_level")]
    pub level: f32,
    #[serde(default = "default_karaoke_mono_level")]
    pub mono_level: f32,
    #[serde(default = "default_karaoke_filter_band")]
    pub filter_band: f32,
    #[serde(default = "default_karaoke_filter_width")]
    pub filter_width: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timescale {
    #[serde(default = "default_timescale_speed")]
    pub speed: f64,
    #[serde(default = "default_timescale_pitch")]
    pub pitch: f64,
    #[serde(default = "default_timescale_rate")]
    pub rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tremolo {
    #[serde(default = "default_tremolo_frequency")]
    pub frequency: f32,
    #[serde(default = "default_tremolo_depth")]
    pub depth: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vibrato {
    #[serde(default = "default_vibrato_frequency")]
    pub frequency: f32,
    #[serde(default = "default_vibrato_depth")]
    pub depth: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rotation {
    #[serde(default = "default_rotation_hz")]
    pub rotation_hz: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Distortion {
    #[serde(default = "default_distortion_sin_offset")]
    pub sin_offset: f32,
    #[serde(default = "default_distortion_sin_scale")]
    pub sin_scale: f32,
    #[serde(default = "default_distortion_cos_offset")]
    pub cos_offset: f32,
    #[serde(default = "default_distortion_cos_scale")]
    pub cos_scale: f32,
    #[serde(default = "default_distortion_tan_offset")]
    pub tan_offset: f32,
    #[serde(default = "default_distortion_tan_scale")]
    pub tan_scale: f32,
    #[serde(default = "default_distortion_offset")]
    pub offset: f32,
    #[serde(default = "default_distortion_scale")]
    pub scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelMix {
    #[serde(default = "default_channel_mix_left_to_left")]
    pub left_to_left: f32,
    #[serde(default = "default_channel_mix_left_to_right")]
    pub left_to_right: f32,
    #[serde(default = "default_channel_mix_right_to_left")]
    pub right_to_left: f32,
    #[serde(default = "default_channel_mix_right_to_right")]
    pub right_to_right: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LowPass {
    #[serde(default = "default_low_pass_smoothing")]
    pub smoothing: f32,
}

fn default_band_gain() -> f32 {
    1.0
}

fn default_karaoke_level() -> f32 {
    1.0
}

fn default_karaoke_mono_level() -> f32 {
    1.0
}

fn default_karaoke_filter_band() -> f32 {
    220.0
}

fn default_karaoke_filter_width() -> f32 {
    100.0
}

fn default_timescale_speed() -> f64 {
    1.0
}

fn default_timescale_pitch() -> f64 {
    1.0
}

fn default_timescale_rate() -> f64 {
    1.0
}

fn default_tremolo_frequency() -> f32 {
    2.0
}

fn default_tremolo_depth() -> f32 {
    0.5
}

fn default_vibrato_frequency() -> f32 {
    2.0
}

fn default_vibrato_depth() -> f32 {
    0.5
}

fn default_rotation_hz() -> f64 {
    0.0
}

fn default_distortion_sin_offset() -> f32 {
    0.0
}

fn default_distortion_sin_scale() -> f32 {
    1.0
}

fn default_distortion_cos_offset() -> f32 {
    0.0
}

fn default_distortion_cos_scale() -> f32 {
    1.0
}

fn default_distortion_tan_offset() -> f32 {
    0.0
}

fn default_distortion_tan_scale() -> f32 {
    1.0
}

fn default_distortion_offset() -> f32 {
    0.0
}

fn default_distortion_scale() -> f32 {
    1.0
}

fn default_channel_mix_left_to_left() -> f32 {
    1.0
}

fn default_channel_mix_left_to_right() -> f32 {
    0.0
}

fn default_channel_mix_right_to_left() -> f32 {
    0.0
}

fn default_channel_mix_right_to_right() -> f32 {
    1.0
}

fn default_low_pass_smoothing() -> f32 {
    20.0
}

impl<T: Serialize> Serialize for Omissible<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Omissible::Omitted => serializer.serialize_unit(),
            Omissible::Present(value) => value.serialize(serializer),
        }
    }
}
