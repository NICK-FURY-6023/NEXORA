//! Lavalink encoded-track wire-format integration tests.

mod common;

use lavalink_rs::{session::track::Track, util::json::base64_decode};

#[test]
fn encoded_track_contains_lavalink_v3_payload() {
    let track = common::test_track();
    let decoded = Track::decode(&track.encoded).expect("track should decode");
    assert_eq!(decoded, track);

    let bytes = base64_decode(&track.encoded).expect("base64 should decode");
    let payload: serde_json::Value =
        serde_json::from_slice(&bytes).expect("payload should be JSON");
    assert_eq!(payload["version"], 3);
    assert_eq!(payload["source"], "test");
    assert_eq!(payload["identifier"], "test-track");
    assert_eq!(payload["info"]["title"], "Integration Test Track");
}
