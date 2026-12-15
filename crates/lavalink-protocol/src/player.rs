//! Player DTOs for the REST contract.
//!
//! `Player` is the serialized representation. `PlayerUpdate` and
//! `PlayerUpdateTrack` are request-only and use [`Omissible`] so missing,
//! explicit null and present values stay distinct.

use crate::filters::Filters;
use crate::omissible::Omissible;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackInfo {
    pub identifier: String,
    pub is_seekable: bool,
    pub author: String,
    pub length: u64,
    pub is_stream: bool,
    pub position: u64,
    pub title: String,
    pub uri: Option<String>,
    pub source_name: String,
    pub artwork_url: Option<String>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub encoded: String,
    pub info: TrackInfo,
    #[serde(default)]
    pub plugin_info: Value,
    #[serde(default)]
    pub user_data: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceState {
    pub token: String,
    pub endpoint: String,
    pub session_id: String,
    pub channel_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub time: u64,
    pub position: u64,
    pub connected: bool,
    pub ping: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub guild_id: String,
    pub track: Option<Track>,
    pub volume: i32,
    pub paused: bool,
    pub state: PlayerState,
    pub voice: VoiceState,
    pub filters: Filters,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerUpdateTrack {
    #[serde(default)]
    pub encoded: Omissible<Option<String>>,
    #[serde(default)]
    pub identifier: Omissible<String>,
    #[serde(default)]
    pub user_data: Omissible<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlayerUpdate {
    #[serde(rename = "encodedTrack", default)]
    pub encoded_track: Omissible<Option<String>>,
    #[serde(default)]
    pub identifier: Omissible<String>,
    #[serde(default)]
    pub track: Omissible<PlayerUpdateTrack>,
    #[serde(default)]
    pub position: Omissible<u64>,
    #[serde(rename = "endTime", default)]
    pub end_time: Omissible<Option<i64>>,
    #[serde(default)]
    pub volume: Omissible<i32>,
    #[serde(default)]
    pub paused: Omissible<bool>,
    #[serde(default)]
    pub filters: Omissible<Filters>,
    #[serde(default)]
    pub voice: Omissible<VoiceState>,
}
