use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{HeaderMap, Request, StatusCode},
};
use http_body_util::BodyExt;
use lavalink_config::{Config, WsConfig, DEFAULT_FILTERS};
use lavalink_server::{app, session_store::SessionState, state::AppState};
use serde_json::Value;
use tower::ServiceExt;

const PASSWORD: &str = "test-password-123";

type Reply = (StatusCode, HeaderMap, Value);

#[derive(Clone)]
struct TestCtx {
    state: Arc<AppState>,
}

impl TestCtx {
    fn new() -> Self {
        Self::with_filters(
            DEFAULT_FILTERS
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
        )
    }

    fn with_filters(filters: Vec<String>) -> Self {
        let config = Config {
            bind_addr: "127.0.0.1:0".parse().expect("loopback address"),
            password: PASSWORD.to_owned(),
            all_sources_disabled: true,
            player_update_interval_secs: 5,
            connect_timeout_ms: 3000,
            filters,
            ws: WsConfig::default(),
        };
        Self {
            state: Arc::new(AppState::new(config)),
        }
    }

    fn create(&self, id: &str, resumable: bool, timeout: u64) -> String {
        assert!(self.state.sessions.create_with_id(
            id,
            1,
            Some("test".to_owned()),
            resumable,
            timeout
        ));
        id.to_owned()
    }

    async fn request(&self, method: &str, uri: &str, body: &str) -> Reply {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("Authorization", PASSWORD)
            .header("content-type", "application/json")
            .body(Body::from(body.to_owned()))
            .expect("request");
        send(&self.state, request).await
    }

    async fn patch_session(&self, id: &str, body: &str) -> Reply {
        self.request("PATCH", &format!("/v4/sessions/{id}"), body)
            .await
    }

    async fn patch_player(
        &self,
        session: &str,
        guild: &str,
        body: &str,
        no_replace: Option<&str>,
    ) -> Reply {
        let uri = match no_replace {
            Some(value) => format!("/v4/sessions/{session}/players/{guild}?noReplace={value}"),
            None => format!("/v4/sessions/{session}/players/{guild}"),
        };
        self.request("PATCH", &uri, body).await
    }

    async fn get_player(&self, session: &str, guild: &str) -> Reply {
        self.request(
            "GET",
            &format!("/v4/sessions/{session}/players/{guild}"),
            "",
        )
        .await
    }

    async fn get_players(&self, session: &str) -> Reply {
        self.request("GET", &format!("/v4/sessions/{session}/players"), "")
            .await
    }

    async fn delete_player(&self, session: &str, guild: &str) -> Reply {
        self.request(
            "DELETE",
            &format!("/v4/sessions/{session}/players/{guild}"),
            "",
        )
        .await
    }
}

async fn send(state: &Arc<AppState>, request: Request<Body>) -> Reply {
    let response = app(state.clone())
        .oneshot(request)
        .await
        .expect("router response");
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("response body")
        .to_bytes();
    let json = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).unwrap_or(Value::Null)
    };
    (status, headers, json)
}

fn assert_error(reply: &Reply, status: u16, message: &str) {
    assert_eq!(reply.0.as_u16(), status, "unexpected body: {}", reply.2);
    assert_eq!(reply.2["status"], status);
    assert!(
        reply.2["message"]
            .as_str()
            .is_some_and(|value| value.contains(message)),
        "message did not contain {message:?}: {}",
        reply.2
    );
}

#[tokio::test]
async fn session_patch_omissible_and_errors() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-patch", true, 60);

    let (status, _, json) = ctx.patch_session(&session, r#"{"timeout":90}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["resuming"], true);
    assert_eq!(json["timeout"], 90);

    let (status, _, json) = ctx.patch_session(&session, r#"{"resuming":false}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["resuming"], false);
    assert_eq!(json["timeout"], 90);

    let reply = ctx.patch_session(&session, r#"{"timeout":0}"#).await;
    assert_error(&reply, 400, "Timeout must be greater than 0");

    for body in [r#"{"timeout":86401}"#, r#"{"timeout":9223372036854775807}"#] {
        let reply = ctx.patch_session(&session, body).await;
        assert_error(&reply, 400, "Timeout must not exceed 86400 seconds");
    }
    let (status, _, json) = ctx.patch_session(&session, r#"{"timeout":86400}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["timeout"], 86400);

    let reply = ctx.patch_session("missing", r#"{}"#).await;
    assert_error(&reply, 404, "Session not found");

    let reply = ctx.patch_session(&session, r#"{"timeout":}"#).await;
    assert_error(&reply, 400, "Bad Request");
}

#[tokio::test]
async fn session_patch_combined_body_is_source_partial() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-partial", false, 60);

    let reply = ctx
        .patch_session(&session, r#"{"resuming":true,"timeout":0}"#)
        .await;
    assert_error(&reply, 400, "Timeout must be greater than 0");

    // Paused sessions are not REST-visible; 404 replaces the old metadata path.
    assert!(ctx.state.sessions.detach(&session, 0));
    let reply = ctx
        .patch_session(&session, r#"{"resuming":true,"timeout":0}"#)
        .await;
    assert_error(&reply, 404, "Session not found");
    assert!(matches!(
        ctx.state.sessions.get(&session).map(|e| e.state),
        Some(SessionState::Resumable { .. })
    ));
}

#[tokio::test]
async fn session_resuming_false_while_paused_does_not_cancel_timer() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-no-cancel", true, 1);
    assert!(ctx.state.sessions.detach(&session, 0));

    let (status, _, _) = ctx.patch_session(&session, r#"{"resuming":false}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(matches!(
        ctx.state.sessions.get(&session).map(|e| e.state),
        Some(SessionState::Resumable { .. })
    ));

    // The Resumable state/timer remains, so the session still expires.
    tokio::time::sleep(Duration::from_millis(1300)).await;
    let reply = ctx.patch_session(&session, r#"{}"#).await;
    assert_error(&reply, 404, "Session not found");
}

#[tokio::test]
async fn session_patch_while_resumable_returns_404() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-resume", true, 30);
    assert!(ctx.state.sessions.detach(&session, 0));

    // REST resolves live sessions only (reference socketContext).
    let (status, _, json) = ctx.patch_session(&session, r#"{"resuming":true}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(json["message"]
        .as_str()
        .is_some_and(|m| m.contains("Session not found")));
    let entry = ctx.state.sessions.get(&session).expect("session exists");
    assert!(matches!(entry.state, SessionState::Resumable { .. }));
}

#[tokio::test]
async fn session_expiry_after_resumable_pause() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-expiry", true, 1);
    assert!(ctx.state.sessions.detach(&session, 0));

    tokio::time::sleep(Duration::from_millis(1300)).await;
    let reply = ctx.patch_session(&session, r#"{}"#).await;
    assert_error(&reply, 404, "Session not found");
    let (_, _, json) = ctx.request("GET", "/v4/stats", "").await;
    assert_eq!(json["players"], 0);
    assert_eq!(json["playingPlayers"], 0);
}

#[tokio::test]
async fn session_non_resumable_pause_removes_it() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-no-resume", false, 1);
    assert!(ctx.state.sessions.detach(&session, 0));

    let reply = ctx.patch_session(&session, r#"{}"#).await;
    assert_error(&reply, 404, "Session not found");
}

#[tokio::test]
async fn session_shutdown_clears_players() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-shutdown", true, 60);
    assert_eq!(
        ctx.patch_player(&session, "111", r#"{"volume":40}"#, None)
            .await
            .0,
        StatusCode::OK
    );

    ctx.state.sessions.shutdown();

    let reply = ctx.patch_session(&session, r#"{}"#).await;
    assert_error(&reply, 404, "Session not found");
    let reply = ctx
        .patch_player(&session, "111", r#"{"volume":1}"#, None)
        .await;
    assert_error(&reply, 404, "Session not found");

    let (_, _, json) = ctx.request("GET", "/v4/stats", "").await;
    assert_eq!(json["players"], 0);
    assert_eq!(json["playingPlayers"], 0);
}

#[tokio::test]
async fn player_create_get_delete_and_list() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-player-lifecycle", true, 60);

    let reply = ctx
        .patch_player(&session, "123", r#"{"volume":35}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["guildId"], "123");
    assert_eq!(reply.2["volume"], 35);
    assert_eq!(reply.2["paused"], false);
    assert!(reply.2["track"].is_null());
    assert_eq!(reply.2["state"]["position"], 0);
    assert_eq!(reply.2["state"]["connected"], false);
    assert_eq!(ctx.state.sessions.media_connection_count(&session), 1);

    let reply = ctx.get_player(&session, "123").await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 35);
    assert_eq!(ctx.state.sessions.media_connection_count(&session), 1);

    let reply = ctx.get_players(&session).await;
    assert_eq!(reply.0, StatusCode::OK);
    let players = reply.2.as_array().expect("players array");
    assert_eq!(players.len(), 1);
    assert_eq!(players[0]["guildId"], "123");

    let reply = ctx.delete_player(&session, "123").await;
    assert_eq!(reply.0, StatusCode::NO_CONTENT);
    assert!(reply.2.is_null());
    assert_eq!(ctx.state.sessions.media_connection_count(&session), 0);

    let reply = ctx.get_player(&session, "123").await;
    assert_error(&reply, 404, "Player not found");

    let reply = ctx.get_players(&session).await;
    assert_eq!(reply.0, StatusCode::OK);
    assert!(reply.2.as_array().expect("players array").is_empty());
}

#[tokio::test]
async fn player_unknown_session_and_guild() {
    let ctx = TestCtx::new();

    let reply = ctx.get_players("missing").await;
    assert_error(&reply, 404, "Session not found");

    let reply = ctx.get_player("missing", "1").await;
    assert_error(&reply, 404, "Session not found");

    let reply = ctx
        .patch_player("missing", "1", r#"{"volume":1}"#, None)
        .await;
    assert_error(&reply, 404, "Session not found");
}

#[tokio::test]
async fn player_update_pause_position_and_filters() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-player-update", true, 60);
    ctx.patch_player(&session, "42", r#"{"volume":50,"paused":true}"#, None)
        .await;

    let reply = ctx
        .patch_player(&session, "42", r#"{"position":12345}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 50);
    assert_eq!(reply.2["paused"], true);
    assert_eq!(reply.2["state"]["position"], 0);

    let reply = ctx
        .patch_player(
            &session,
            "42",
            r#"{"filters":{"volume":80,"equalizer":[{"band":0,"gain":5}]}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["filters"]["volume"].as_f64(), Some(80.0));
    assert_eq!(reply.2["filters"]["equalizer"][0]["band"].as_i64(), Some(0));
    assert_eq!(
        reply.2["filters"]["equalizer"][0]["gain"].as_f64(),
        Some(5.0)
    );

    let reply = ctx
        .patch_player(&session, "42", r#"{"paused":false}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["paused"], false);
}

#[tokio::test]
async fn player_disabled_filter_returns_400() {
    let ctx = TestCtx::with_filters(vec!["volume".to_owned()]);
    let session = ctx.create("s-player-disabled-filter", true, 60);

    let reply = ctx
        .patch_player(
            &session,
            "1",
            r#"{"filters":{"equalizer":[{"band":0,"gain":1}]}}"#,
            None,
        )
        .await;
    assert_error(
        &reply,
        400,
        "Following filters are disabled in the config: equalizer",
    );

    let reply = ctx
        .patch_player(&session, "1", r#"{"volume":20}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 20);
}

#[tokio::test]
async fn player_track_block_and_no_replace_without_track() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-player-track", true, 60);

    let reply = ctx
        .patch_player(
            &session,
            "777",
            r#"{"track":{"encoded":"not-base64"}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::NOT_IMPLEMENTED);
    assert!(
        reply.2["message"]
            .as_str()
            .is_some_and(|value| value.contains("Encoded-track decoding is not implemented")),
        "unexpected body: {}",
        reply.2
    );

    let reply = ctx
        .patch_player(&session, "777", r#"{"encodedTrack":"not-base64"}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::NOT_IMPLEMENTED);

    let reply = ctx
        .patch_player(
            &session,
            "777",
            r#"{"encodedTrack":"not-base64","identifier":"x"}"#,
            None,
        )
        .await;
    assert_error(
        &reply,
        400,
        "Cannot specify both encodedTrack and identifier",
    );

    let reply = ctx
        .patch_player(
            &session,
            "777",
            r#"{"track":{"encoded":"not-base64","identifier":"x"}}"#,
            None,
        )
        .await;
    assert_error(
        &reply,
        400,
        "Cannot specify both encodedTrack and identifier",
    );

    let reply = ctx
        .patch_player(&session, "777", r#"{"volume":300}"#, Some("true"))
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 300);
    assert!(reply.2["track"].is_null());

    let reply = ctx
        .patch_player(
            &session,
            "777",
            r#"{"track":{"encoded":"not-base64"},"endTime":0}"#,
            None,
        )
        .await;
    assert_error(&reply, 400, "End time must be greater than 0");
}

#[tokio::test]
async fn player_track_stop_and_501_volume_order() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-player-track-atomic", true, 60);

    let reply = ctx
        .patch_player(&session, "777", r#"{"volume":300}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 300);

    let reply = ctx
        .patch_player(&session, "777", r#"{"track":{"encoded":null}}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert!(reply.2["track"].is_null());

    let reply = ctx
        .patch_player(
            &session,
            "777",
            r#"{"volume":40,"filters":{"volume":0.5},"track":{"encoded":"aGVsbG8="}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::NOT_IMPLEMENTED);

    let reply = ctx.get_player(&session, "777").await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(
        reply.2["volume"], 300,
        "failed track replacement must not partially mutate volume"
    );
    assert_ne!(
        reply.2["filters"]["volume"], 0.5,
        "failed track replacement must not partially mutate filters"
    );
}

#[tokio::test]
async fn player_malformed_json_and_unknown_fields() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-player-malformed", true, 60);

    let reply = ctx
        .patch_player(&session, "1", r#"{"volume":1"#, None)
        .await;
    assert_error(&reply, 400, "Bad Request");
    assert_eq!(reply.2["message"], "Bad Request");
    let path = format!("/v4/sessions/{session}/players/1");
    assert_eq!(reply.2["path"].as_str(), Some(path.as_str()));

    let reply = ctx
        .patch_player(&session, "1", r#"{"volume":33,"unknownField":true}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 33);
}

#[tokio::test]
async fn player_destroy_unknown_guild_keeps_existing() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-player-destroy", true, 60);
    ctx.patch_player(&session, "111", r#"{"volume":10}"#, None)
        .await;

    let reply = ctx.delete_player(&session, "222").await;
    assert_eq!(reply.0, StatusCode::NO_CONTENT);
    assert_eq!(ctx.get_player(&session, "111").await.0, StatusCode::OK);

    let reply = ctx.delete_player(&session, "111").await;
    assert_eq!(reply.0, StatusCode::NO_CONTENT);
    assert_error(
        &ctx.get_player(&session, "111").await,
        404,
        "Player not found",
    );
    let reply = ctx.get_players(&session).await;
    assert!(reply.2.as_array().expect("players array").is_empty());
}

#[tokio::test]
async fn players_are_isolated_per_session() {
    let ctx = TestCtx::new();
    let first = ctx.create("s-isolation-first", true, 60);
    let second = ctx.create("s-isolation-second", true, 60);

    ctx.patch_player(&first, "111", r#"{"volume":10}"#, None)
        .await;

    let reply = ctx.get_players(&second).await;
    assert_eq!(reply.0, StatusCode::OK);
    assert!(reply.2.as_array().expect("players array").is_empty());
    assert_eq!(ctx.get_players(&first).await.2.as_array().unwrap().len(), 1);

    assert_eq!(
        ctx.delete_player(&first, "111").await.0,
        StatusCode::NO_CONTENT
    );
    ctx.patch_player(&second, "222", r#"{"volume":5}"#, None)
        .await;
    assert_eq!(ctx.get_players(&first).await.2.as_array().unwrap().len(), 0);
    assert_eq!(
        ctx.get_players(&second).await.2.as_array().unwrap().len(),
        1
    );
}

#[tokio::test]
async fn media_connection_side_effect_on_patch_and_get() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-media", true, 60);

    let reply = ctx
        .patch_player(&session, "999", r#"{"volume":20}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(ctx.state.sessions.media_connection_count(&session), 1);

    let reply = ctx
        .patch_player(
            &session,
            "999",
            r#"{"voice":{"token":"token","endpoint":"endpoint","sessionId":"voice-session","channelId":"1"}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(ctx.state.sessions.media_connection_count(&session), 0);

    let reply = ctx.get_player(&session, "999").await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 20);
    assert_eq!(reply.2["voice"]["token"], "");
    assert_eq!(ctx.state.sessions.media_connection_count(&session), 1);
}

#[tokio::test]
async fn voice_failure_preserves_prior_volume_and_filters() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-voice-order", true, 60);

    let reply = ctx
        .patch_player(
            &session,
            "999",
            r#"{"volume":40,"filters":{"volume":0.5}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 40);

    let reply = ctx
        .patch_player(
            &session,
            "999",
            r#"{"volume":300,"voice":{"token":"token","endpoint":"endpoint","sessionId":"voice-session","channelId":"1"}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::INTERNAL_SERVER_ERROR);

    let reply = ctx.get_player(&session, "999").await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 40, "volume must survive the 500");
    assert_eq!(reply.2["filters"]["volume"], 0.5);
}

#[tokio::test]
async fn voice_failure_creates_player_before_500() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-voice-create", true, 60);

    let reply = ctx
        .patch_player(
            &session,
            "555",
            r#"{"volume":123,"voice":{"token":"token","endpoint":"endpoint","sessionId":"voice-session","channelId":"1"}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::INTERNAL_SERVER_ERROR);

    // The player is created before the voice attempt; the failed voice applies
    // no fields, so it remains with defaults.
    let reply = ctx.get_player(&session, "555").await;
    assert_eq!(reply.0, StatusCode::OK);
    assert_eq!(reply.2["volume"], 100);
    assert!(reply.2["track"].is_null());
    assert_eq!(ctx.state.sessions.media_connection_count(&session), 1);
}

#[tokio::test]
async fn invalid_guild_ids_return_400() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-invalid-guild", true, 60);

    let reply = ctx
        .request(
            "GET",
            &format!("/v4/sessions/{session}/players/not-a-number"),
            "",
        )
        .await;
    assert_error(&reply, 400, "Invalid guild id: not-a-number");

    let reply = ctx
        .request(
            "PATCH",
            &format!("/v4/sessions/{session}/players/not-a-number"),
            r#"{"volume":1}"#,
        )
        .await;
    assert_error(&reply, 400, "Invalid guild id: not-a-number");
}

#[tokio::test]
async fn stats_counts_players_and_playing() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-stats", true, 60);

    let (_, _, json) = ctx.request("GET", "/v4/stats", "").await;
    assert_eq!(json["players"], 0);
    assert_eq!(json["playingPlayers"], 0);

    ctx.patch_player(&session, "1", r#"{"volume":10}"#, None)
        .await;
    let (_, _, json) = ctx.request("GET", "/v4/stats", "").await;
    assert_eq!(json["players"], 1);
    assert_eq!(json["playingPlayers"], 0);

    ctx.delete_player(&session, "1").await;
    let (_, _, json) = ctx.request("GET", "/v4/stats", "").await;
    assert_eq!(json["players"], 0);
    assert_eq!(json["playingPlayers"], 0);
}

#[tokio::test]
async fn concurrent_session_updates() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-concurrent-sessions", true, 60);
    let mut handles = Vec::new();

    for offset in 0..8 {
        let ctx = ctx.clone();
        let session = session.clone();
        handles.push(tokio::spawn(async move {
            let body = format!(r#"{{"timeout":{}}}"#, 30 + offset);
            let (status, _, json) = ctx.patch_session(&session, &body).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(json["timeout"], 30 + offset);
        }));
    }
    for handle in handles {
        handle.await.expect("session task");
    }

    let (_, _, json) = ctx.patch_session(&session, r#"{}"#).await;
    assert!(json["timeout"].as_u64().expect("timeout") >= 30);
}

#[tokio::test]
async fn concurrent_player_updates() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-concurrent-players", true, 60);
    let mut handles = Vec::new();

    for offset in 0..8u32 {
        let ctx = ctx.clone();
        let session = session.clone();
        handles.push(tokio::spawn(async move {
            let volume = offset * 10;
            let (status, _, _) = ctx
                .patch_player(&session, "1", &format!(r#"{{"volume":{volume}}}"#), None)
                .await;
            assert_eq!(status, StatusCode::OK);
        }));
    }
    for handle in handles {
        handle.await.expect("player task");
    }

    let reply = ctx.get_player(&session, "1").await;
    assert_eq!(reply.0, StatusCode::OK);
    let volume = reply.2["volume"].as_i64().expect("volume");
    assert!((0..=70).contains(&volume), "unexpected volume {volume}");
}

#[tokio::test]
async fn session_patch_timeout_does_not_rearm_expiry() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-session-timeout-restart", true, 30);
    assert!(ctx.state.sessions.detach(&session, 0));

    let (status, _, _) = ctx.patch_session(&session, r#"{"timeout":1}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The original 30 s timer still governs; a re-armed 1 s timer would have expired.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(matches!(
        ctx.state.sessions.get(&session).map(|e| e.state),
        Some(SessionState::Resumable { .. })
    ));
}

#[tokio::test]
async fn filter_partial_nested_defaults_are_applied() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-filter-defaults", true, 60);

    let reply = ctx
        .patch_player(
            &session,
            "1",
            r#"{"filters":{"tremolo":{},"vibrato":{},"channelMix":{},"lowPass":{},"karaoke":{},"timescale":{},"distortion":{},"rotation":{},"equalizer":[{"band":0}]}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::OK);

    let filters = &reply.2["filters"];
    assert_eq!(filters["tremolo"]["frequency"], 2.0);
    assert_eq!(filters["tremolo"]["depth"], 0.5);
    assert_eq!(filters["vibrato"]["frequency"], 2.0);
    assert_eq!(filters["vibrato"]["depth"], 0.5);
    assert_eq!(filters["channelMix"]["leftToLeft"], 1.0);
    assert_eq!(filters["channelMix"]["leftToRight"], 0.0);
    assert_eq!(filters["channelMix"]["rightToLeft"], 0.0);
    assert_eq!(filters["channelMix"]["rightToRight"], 1.0);
    assert_eq!(filters["lowPass"]["smoothing"], 20.0);
    assert_eq!(filters["karaoke"]["level"], 1.0);
    assert_eq!(filters["karaoke"]["monoLevel"], 1.0);
    assert_eq!(filters["karaoke"]["filterBand"], 220.0);
    assert_eq!(filters["karaoke"]["filterWidth"], 100.0);
    assert_eq!(filters["timescale"]["speed"], 1.0);
    assert_eq!(filters["timescale"]["pitch"], 1.0);
    assert_eq!(filters["timescale"]["rate"], 1.0);
    assert_eq!(filters["distortion"]["sinScale"], 1.0);
    assert_eq!(filters["distortion"]["cosScale"], 1.0);
    assert_eq!(filters["distortion"]["tanScale"], 1.0);
    assert_eq!(filters["distortion"]["offset"], 0.0);
    assert_eq!(filters["distortion"]["scale"], 1.0);
    assert_eq!(filters["rotation"]["rotationHz"], 0.0);
    assert_eq!(filters["equalizer"][0]["gain"], 1.0);
}

#[tokio::test]
async fn filter_explicit_null_nonnullable_returns_400() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-filter-null", true, 60);
    ctx.patch_player(&session, "1", r#"{"volume":10}"#, None)
        .await;

    for body in [
        r#"{"filters":{"volume":null}}"#,
        r#"{"filters":{"equalizer":null}}"#,
    ] {
        let reply = ctx.patch_player(&session, "1", body, None).await;
        assert_eq!(reply.0, StatusCode::BAD_REQUEST, "body: {body}");
        assert_eq!(reply.2["status"], 400);
    }

    let (_, _, json) = ctx.get_player(&session, "1").await;
    assert_eq!(
        json["volume"], 10,
        "failed filter validation must not mutate"
    );
}

#[tokio::test]
async fn unknown_session_invalid_body_returns_404() {
    let ctx = TestCtx::new();

    for body in [
        r#"{"endTime":0}"#,
        r#"{"voice":{"token":"","endpoint":"e","sessionId":"s","channelId":"1"}}"#,
    ] {
        let reply = ctx.patch_player("missing-session", "1", body, None).await;
        assert_eq!(reply.0, StatusCode::NOT_FOUND, "body: {body}");
        assert_eq!(reply.2["status"], 404);
    }

    // A parseable but disabled filter is semantic validation after the
    // session lookup, so an unknown session still returns 404.
    let ctx_disabled = TestCtx::with_filters(vec!["equalizer".to_owned()]);
    let reply = ctx_disabled
        .patch_player("missing-session", "1", r#"{"filters":{"volume":10}}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::NOT_FOUND);
    assert_eq!(reply.2["status"], 404);
}

#[tokio::test]
async fn filter_explicit_null_plugin_filters_is_accepted() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-plugin-null", true, 60);

    let reply = ctx
        .patch_player(
            &session,
            "1",
            r#"{"filters":{"volume":0.7,"pluginFilters":null}}"#,
            None,
        )
        .await;
    assert_eq!(reply.0, StatusCode::OK);

    let (_, _, json) = ctx.get_player(&session, "1").await;
    assert_eq!(json["filters"]["volume"], 0.7);
    assert!(
        json["filters"].get("pluginFilters").is_none(),
        "an omitted plugin filter should not be serialized: {}",
        json["filters"]
    );
}

#[tokio::test]
async fn filter_explicit_null_clears_nested_filter() {
    let ctx = TestCtx::new();
    let session = ctx.create("s-filter-null-clear", true, 60);

    ctx.patch_player(
        &session,
        "1",
        r#"{"filters":{"tremolo":{"frequency":3.0}}}"#,
        None,
    )
    .await;
    let reply = ctx
        .patch_player(&session, "1", r#"{"filters":{"tremolo":null}}"#, None)
        .await;
    assert_eq!(reply.0, StatusCode::OK);

    let (_, _, json) = ctx.get_player(&session, "1").await;
    assert!(
        json["filters"].get("tremolo").is_none(),
        "cleared filter must be omitted, not null: {}",
        json["filters"]
    );
}
