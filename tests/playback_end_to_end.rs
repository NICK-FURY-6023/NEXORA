//! End-to-end playback integration coverage.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use lavalink_rs::{
    config::Config,
    manager::{metrics::Metrics, stats::NodeStats},
    playback::{PlaybackManager, VoiceTransport},
    session::{
        event::{EventDispatcher, EventPayload, TrackEndReason},
        manager::SessionManager,
        track::{Track, TrackInfo, TrackSource},
    },
    source::{manager::SourceManager, AudioSource, ResolvedTrack, SourceError},
};

const GUILD_ID: u64 = 42;
const SESSION_ID: &str = "playback-test";

struct FixtureSource {
    path: PathBuf,
}

#[async_trait]
impl AudioSource for FixtureSource {
    fn name(&self) -> &str {
        "fixture"
    }

    async fn search(&self, _query: &str) -> Result<Vec<Track>, SourceError> {
        Ok(Vec::new())
    }

    async fn resolve(&self, _identifier: &str) -> Result<ResolvedTrack, SourceError> {
        let track = Track::new(
            TrackInfo {
                identifier: self.path.to_string_lossy().into_owned(),
                is_stream: false,
                title: "Playback fixture".to_owned(),
                author: "lavalink-rs".to_owned(),
                length: 100,
                is_seekable: true,
                uri: Some(self.path.to_string_lossy().into_owned()),
                artwork_url: None,
                source_name: "fixture".to_owned(),
                position: 0,
                isrc: None,
            },
            "fixture",
        );
        Ok(ResolvedTrack {
            track,
            source: TrackSource::Local(self.path.clone()),
        })
    }
}

#[derive(Default)]
struct FixtureTransport {
    packets: Mutex<Vec<Vec<u8>>>,
}

#[async_trait]
impl VoiceTransport for FixtureTransport {
    async fn queue_packet(&self, _guild_id: u64, packet: Vec<u8>) -> bool {
        self.packets.lock().expect("packet lock").push(packet);
        true
    }
}

#[tokio::test]
async fn plays_wav_and_publishes_finished_event() {
    let directory = tempfile::tempdir().expect("temporary directory should be created");
    let wav_path = directory.path().join("fixture.wav");
    std::fs::write(&wav_path, wav_fixture(48_000, 1, 4_800))
        .expect("WAV fixture should be written");

    let sources = Arc::new(SourceManager::new());
    sources.register(Arc::new(FixtureSource {
        path: wav_path.clone(),
    }));
    let sessions = Arc::new(SessionManager::new(Duration::from_secs(30), 100));
    let events = EventDispatcher::new();
    let mut event_receiver = events.subscribe();
    let transport = Arc::new(FixtureTransport::default());
    let stats = NodeStats::new();
    let metrics = Arc::new(Metrics::new().expect("metrics should initialize"));
    let config = Config::default();
    let playback = PlaybackManager::new(
        &config,
        sources,
        Arc::clone(&sessions),
        events,
        Arc::clone(&transport) as Arc<dyn VoiceTransport>,
        stats,
        metrics,
    );

    let player = sessions.get_or_create_player(SESSION_ID, GUILD_ID);
    let track = Track::new(
        TrackInfo {
            identifier: wav_path.to_string_lossy().into_owned(),
            is_stream: false,
            title: "Playback fixture".to_owned(),
            author: "lavalink-rs".to_owned(),
            length: 100,
            is_seekable: true,
            uri: Some(wav_path.to_string_lossy().into_owned()),
            artwork_url: None,
            source_name: "fixture".to_owned(),
            position: 0,
            isrc: None,
        },
        "fixture",
    );
    player.lock().track = Some(track.clone());

    playback.start(SESSION_ID, GUILD_ID, track, 0);

    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), event_receiver.recv())
            .await
            .expect("playback event should arrive")
            .expect("event channel should remain open");
        if let EventPayload::TrackEndEvent {
            guild_id, reason, ..
        } = &event.payload
        {
            assert_eq!(*guild_id, GUILD_ID);
            assert_eq!(*reason, TrackEndReason::Finished);
            break;
        }
    }

    let packets = transport.packets.lock().expect("packet lock");
    assert!(!packets.is_empty());
    assert!(packets.iter().all(|packet| !packet.is_empty()));
    drop(packets);

    let player = player.lock();
    assert!(player.track.is_none());
    assert_eq!(player.position, 0);
    assert!(!player.playing.load(std::sync::atomic::Ordering::Acquire));
}

fn wav_fixture(sample_rate: u32, channels: u16, frames: u32) -> Vec<u8> {
    let bytes_per_sample = 2_u16;
    let block_align = channels * bytes_per_sample;
    let data_size = frames * u32::from(block_align);
    let mut wav = Vec::with_capacity(44 + data_size as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&(bytes_per_sample * 8).to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    for index in 0..frames {
        let sample = ((index % 100) as i16 - 50) * 128;
        for _ in 0..channels {
            wav.extend_from_slice(&sample.to_le_bytes());
        }
    }
    wav
}
