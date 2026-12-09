//! Inbound WebSocket operation parsing.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::session::filters::Filters;

/// A client operation sent over the Lavalink WebSocket.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum InboundMessage {
    /// Identify or resume a session.
    Identify {
        /// Client-provided server identifier.
        #[serde(rename = "serverId")]
        server_id: String,
        /// Session identifier.
        #[serde(rename = "sessionId")]
        session_id: String,
        /// Resume timeout in milliseconds.
        #[serde(default = "default_timeout")]
        timeout: u64,
        /// Whether this is a resume attempt.
        #[serde(default)]
        resumed: bool,
    },
    /// Resume an existing session.
    Resume {
        /// Session identifier.
        #[serde(rename = "sessionId")]
        session_id: String,
        /// Resume token.
        #[serde(rename = "resumeKey", default)]
        resume_key: String,
    },
    /// Start a track.
    Play {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
        /// Encoded track.
        #[serde(rename = "track", alias = "encodedTrack")]
        track: String,
        /// Initial volume.
        #[serde(default)]
        volume: Option<u16>,
        /// Initial paused state.
        #[serde(default)]
        paused: Option<bool>,
        /// Initial position in milliseconds.
        #[serde(default)]
        position: Option<u64>,
        /// Optional end position in milliseconds.
        #[serde(rename = "endTime", default)]
        end_time: Option<u64>,
        /// Optional user data.
        #[serde(rename = "userData", default)]
        user_data: Option<Value>,
    },
    /// Stop playback.
    Stop {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
    },
    /// Pause or resume playback.
    Pause {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
        /// Whether playback should be paused.
        #[serde(default = "default_true")]
        paused: bool,
    },
    /// Update player volume.
    Volume {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
        /// New volume.
        volume: u16,
    },
    /// Seek to a new position.
    Seek {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
        /// Position in milliseconds.
        position: u64,
    },
    /// Replace the filter chain.
    Filters {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
        /// New filters.
        filters: Filters,
    },
    /// Update Discord voice state.
    Voice {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
        /// Discord voice channel identifier.
        #[serde(rename = "channelId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        channel_id: u64,
        /// Discord voice session identifier.
        #[serde(rename = "sessionId")]
        session_id: String,
        /// Discord voice token.
        token: String,
        /// Optional Discord voice endpoint.
        endpoint: Option<String>,
        /// Discord user identifier used by the voice gateway.
        #[serde(rename = "userId", default)]
        user_id: Option<String>,
    },
    /// Update only the local mute/deaf state.
    #[serde(rename = "voiceStateUpdate")]
    VoiceStateUpdate {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
        /// Voice channel identifier.
        #[serde(rename = "channelId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        channel_id: u64,
        /// Whether the bot is muted.
        #[serde(rename = "selfMute", default)]
        self_mute: bool,
        /// Whether the bot is deafened.
        #[serde(rename = "selfDeaf", default)]
        self_deaf: bool,
    },
    /// Destroy a player.
    DestroyPlayer {
        /// Guild identifier.
        #[serde(rename = "guildId")]
        #[serde(deserialize_with = "deserialize_snowflake")]
        guild_id: u64,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SnowflakeValue {
    String(String),
    Number(u64),
}

fn deserialize_snowflake<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    match SnowflakeValue::deserialize(deserializer)? {
        SnowflakeValue::Number(value) => Ok(value),
        SnowflakeValue::String(value) => value.parse().map_err(serde::de::Error::custom),
    }
}

const fn default_timeout() -> u64 {
    60_000
}

const fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_play_operation() {
        let message: InboundMessage =
            serde_json::from_str(r#"{"op":"play","guildId":"123","track":"encoded","volume":80}"#)
                .expect("message should parse");
        assert!(matches!(
            message,
            InboundMessage::Play { guild_id: 123, .. }
        ));
    }

    #[test]
    fn accepts_numeric_snowflakes_for_compatibility() {
        let message: InboundMessage =
            serde_json::from_str(r#"{"op":"stop","guildId":123}"#).expect("message should parse");
        assert!(matches!(message, InboundMessage::Stop { guild_id: 123 }));
    }
}
