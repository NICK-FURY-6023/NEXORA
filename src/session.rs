// Session lifecycle + player control. A session owns per-guild players, a play
// queue (native only; `/v4` clients advance their own queue via TrackEnd reasons),
// and broadcasts `WsFrame` events/audio to connected WebSocket clients.

use crate::audio::DecodedAudio;
use crate::protocol::NexoraEventType;
use crate::sources::Source;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use tokio::sync::broadcast;

/// One frame pushed over a WebSocket client: a JSON event or a binary audio packet.
#[derive(Debug, Clone)]
pub enum WsFrame {
    Event(Value),
    Audio(Vec<u8>),
}

/// Resolves a track id through a `Source`, decoding it to interleaved f32 PCM.
fn resolve_and_decode(
    track_id: &str,
    source: &dyn Source,
) -> Result<(Vec<f32>, u16, u32), Box<dyn std::error::Error + Send + Sync>> {
    let resolved = source.resolve(track_id)?;
    let pcm = crate::audio::decode_and_probe(&resolved.path)?.pcm;
    let probe = crate::audio::probe_media(&resolved.path)?;
    Ok((pcm, probe.channels, probe.sample_rate))
}

/// Per-guild playback state.
#[derive(Clone)]
pub struct Player {
    pub guild_id: String,
    pub channel_id: Option<String>,
    pub self_deaf: bool,
    pub self_mute: bool,
    pub track: Option<DecodedAudio>,
    pub queue: VecDeque<DecodedAudio>,
    pub time: u64,
    pub paused: bool,
    pub volume: f32,
    pub filters: Vec<String>,
    pub position_ms: u64,
    pub connected: bool,
}

/// NEXORA session (Lavalink-compatible surface + native `/api/v1`).
pub struct Session {
    pub session_id: String,
    pub players: HashMap<String, Player>,
    pub paused: bool,
    pub volume: f32,
    pub resume_timeout: u64,
    /// Broadcaster for client-facing frames (events + audio).
    pub ws_tx: broadcast::Sender<WsFrame>,
}

impl Session {
    pub fn new(session_id: &str) -> Self {
        let (ws_tx, _) = broadcast::channel(128);
        Session { session_id: session_id.to_string(), players: HashMap::new(), paused: false, volume: 1.0, resume_timeout: 60, ws_tx }
    }

    pub fn get_player(&self, guild_id: &str) -> Option<&Player> {
        self.players.get(guild_id)
    }

    pub fn create_player(&mut self, guild_id: &str) {
        self.players.entry(guild_id.to_string()).or_insert_with(|| Player {
            guild_id: guild_id.to_string(),
            channel_id: None,
            self_deaf: false,
            self_mute: false,
            track: None,
            queue: VecDeque::new(),
            time: 0,
            paused: false,
            volume: 1.0,
            filters: Vec::new(),
            position_ms: 0,
            connected: false,
        });
    }

    pub fn set_voice(
        &mut self,
        guild_id: &str,
        channel_id: Option<String>,
        self_deaf: bool,
        self_mute: bool,
    ) {
        if let Some(p) = self.players.get_mut(guild_id) {
            p.channel_id = channel_id;
            p.self_deaf = self_deaf;
            p.self_mute = self_mute;
        }
    }

    pub fn play(
        &mut self,
        guild_id: &str,
        track_id: &str,
        position_ms: u64,
        volume: Option<f32>,
        source: &dyn Source,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.create_player(guild_id);
        let p = self.players.get_mut(guild_id).unwrap();
        if let Some(v) = volume {
            p.volume = v.clamp(0.0, 1.0);
        }
        let (pcm, ch, rate) = resolve_and_decode(track_id, source)?;
        let track = DecodedAudio { pcm, sample_rate: rate, channels: ch, codec: "local".to_string() };
        p.track = Some(track);
        p.position_ms = position_ms;
        p.paused = false;
        p.time = 0;
        p.queue.clear();
        let payload = serde_json::json!({
            "guildId": p.guild_id,
            "track": p.track.as_ref().map(|t| serde_json::json!({ "identifier": t.codec })),
            "time": p.time,
            "paused": p.paused,
            "volume": p.volume
        });
        self.push_event(payload, NexoraEventType::PlayerUpdateEvent, "playerUpdate", None);
        Ok(())
    }

    pub fn queue_push(
        &mut self,
        guild_id: &str,
        track_id: &str,
        source: &dyn Source,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if let Some(p) = self.players.get_mut(guild_id) {
            let (pcm, ch, rate) = resolve_and_decode(track_id, source)?;
            p.queue.push_back(DecodedAudio { pcm, sample_rate: rate, channels: ch, codec: "local".to_string() });
            Ok(())
        } else {
            Err("no such player".into())
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_player_volume(&mut self, guild_id: &str, volume: f32) {
        if let Some(p) = self.players.get_mut(guild_id) {
            p.volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn seek(&mut self, guild_id: &str, position_ms: u64) {
        if let Some(p) = self.players.get_mut(guild_id) {
            p.position_ms = position_ms;
        }
    }

    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn stop(&mut self, guild_id: &str) {
        if let Some(p) = self.players.get_mut(guild_id) {
            let track_info = p.track.as_ref().map(|t| serde_json::json!({ "identifier": t.codec }));
            let payload = serde_json::json!({
                "guildId": p.guild_id,
                "track": track_info,
                "time": p.time,
                "paused": p.paused,
                "volume": p.volume
            });
            p.track = None;
            p.paused = false;
            p.time = 0;
            p.position_ms = 0;
            self.push_event(payload, NexoraEventType::TrackEndEvent, "trackEnd", Some("stopped"));
        }
    }

    pub fn destroy_player(&mut self, guild_id: &str) {
        self.players.remove(guild_id);
    }

    pub fn subscribe_ws(&self) -> broadcast::Receiver<WsFrame> {
        self.ws_tx.subscribe()
    }

    fn push_event(
        &self,
        payload: Value,
        event_type: NexoraEventType,
        op: &str,
        guild_id: Option<&str>,
    ) {
        let mut m = serde_json::Map::new();
        m.insert("op".into(), Value::String(op.to_string()));
        m.insert("type".into(), Value::String(event_type.to_string()));
        if let Some(g) = guild_id {
            m.insert("guildId".into(), Value::String(g.into()));
        }
        m.insert("d".into(), payload);
        let _ = self.ws_tx.send(WsFrame::Event(Value::Object(m)));
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }
}