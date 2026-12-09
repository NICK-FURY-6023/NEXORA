//! WebSocket upgrade and event loop.

use std::{sync::Arc, time::Duration};

use axum::{
    extract::{
        ws::{Message, WebSocket},
        State,
    },
    response::Response,
};
use tokio::sync::broadcast::error::RecvError;

use crate::{
    api::{
        ws::{
            inbound::InboundMessage,
            outbound::{ready, serialize_event, stats},
        },
        AppState,
    },
    session::{event::EventPayload, track::Track},
    util::error::ApiError,
};

/// Upgrade an HTTP request to the Lavalink WebSocket protocol.
pub async fn websocket_handler(
    ws: axum::extract::ws::WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>) {
    let mut events = state.events.subscribe();
    let mut session_id = None;
    let mut interval = tokio::time::interval(Duration::from_secs(5));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    interval.tick().await;

    loop {
        tokio::select! {
            incoming = socket.recv() => {
                let Some(Ok(message)) = incoming else {
                    break;
                };
                match message {
                    Message::Text(text) => {
                        let Ok(inbound) = serde_json::from_str::<InboundMessage>(&text) else {
                            let error = serde_json::json!({
                                "op": "event",
                                "type": "TrackExceptionEvent",
                                "exception": {
                                    "severity": "suspicious",
                                    "message": "invalid WebSocket operation"
                                }
                            });
                            if socket.send(Message::Text(error.to_string().into())).await.is_err() {
                                break;
                            }
                            continue;
                        };
                        match inbound {
                            InboundMessage::Identify {
                                session_id: requested,
                                timeout,
                                resumed,
                                ..
                            } => {
                                let existing = state.sessions.get(&requested);
                                let resumed = resumed && existing.is_some();
                                let session = state.sessions.get_or_create(&requested);
                                session.set_resuming(true);
                                session.set_timeout(Duration::from_millis(timeout.max(1)));
                                session.websocket_connections.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
                                session.touch();
                                session_id = Some(session.id.clone());
                                let frame = serde_json::to_string(&ready(session.id.clone(), resumed))
                                    .expect("ready frame serializes");
                                if socket.send(Message::Text(frame.into())).await.is_err() {
                                    break;
                                }
                            }
                            InboundMessage::Resume { session_id: requested, .. } => {
                                let Some(session) = state.sessions.get(&requested) else {
                                    let error = serde_json::json!({
                                        "op": "event",
                                        "type": "WebSocketClosedEvent",
                                        "code": 4009,
                                        "reason": "session not found",
                                        "byRemote": false
                                    });
                                    if socket.send(Message::Text(error.to_string().into())).await.is_err() {
                                        break;
                                    }
                                    break;
                                };
                                session.websocket_connections.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
                                session.touch();
                                session_id = Some(session.id.clone());
                                let frame = serde_json::to_string(&ready(session.id.clone(), true))
                                    .expect("ready frame serializes");
                                if socket.send(Message::Text(frame.into())).await.is_err() {
                                    break;
                                }
                            }
                            operation => {
                                if session_id.is_none() {
                                    let error = serde_json::json!({
                                        "op": "event",
                                        "type": "WebSocketClosedEvent",
                                        "code": 4001,
                                        "reason": "client must identify first",
                                        "byRemote": false
                                    });
                                    if socket.send(Message::Text(error.to_string().into())).await.is_err() {
                                        break;
                                    }
                                    break;
                                }
                                let active_session_id = session_id.as_deref().unwrap_or("main");
                                if let Err(error) =
                                    apply_operation(&state, active_session_id, operation).await
                                {
                                    let frame = serde_json::json!({
                                        "op": "event",
                                        "type": "TrackExceptionEvent",
                                        "exception": error.exception()
                                    });
                                    if socket.send(Message::Text(frame.to_string().into())).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Message::Close(_) => break,
                    Message::Ping(payload) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Message::Binary(_) | Message::Pong(_) => {}
                }
            }
            event = events.recv() => {
                let event = match event {
                    Ok(event) => event,
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                };
                let Some(active_session_id) = session_id.as_deref() else {
                    continue;
                };
                if event
                    .session_id
                    .as_deref()
                    .is_some_and(|event_session_id| event_session_id != active_session_id)
                {
                    continue;
                }
                if let Ok(frame) = serialize_event(&event) {
                    if socket.send(Message::Text(frame.into())).await.is_err() {
                        break;
                    }
                }
            }
            _ = interval.tick() => {
                let snapshot = state.stats.snapshot(
                    state.sessions.player_count(),
                    state.sessions.player_count(),
                );
                if let Ok(frame) = serde_json::to_string(&stats(snapshot)) {
                    if socket.send(Message::Text(frame.into())).await.is_err() {
                        break;
                    }
                }
            }
        }
    }

    if let Some(session_id) = session_id {
        if let Some(session) = state.sessions.get(&session_id) {
            session
                .websocket_connections
                .fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
            session.touch();
        }
    }
}

async fn apply_operation(
    state: &Arc<AppState>,
    session_id: &str,
    operation: InboundMessage,
) -> Result<(), ApiError> {
    match operation {
        InboundMessage::Identify { .. } | InboundMessage::Resume { .. } => {}
        InboundMessage::Play {
            guild_id,
            track,
            volume,
            paused,
            position,
            user_data,
            ..
        } => {
            let mut track = Track::decode(&track)?;
            if let Some(user_data) = user_data {
                track.user_data = user_data;
            }
            let player = state.sessions.get_or_create_player(session_id, guild_id);
            let mut player = player.lock();
            player.refresh_position();
            if let Some(volume) = volume {
                if volume > 1_000 {
                    return Err(ApiError::BadRequest(
                        "volume must be between 0 and 1000".to_owned(),
                    ));
                }
                player.volume = volume;
            }
            player.track = Some(track.clone());
            player.position = position.unwrap_or(0);
            player.position_updated_at = std::time::Instant::now();
            player.set_paused(paused.unwrap_or(false));
            let connected = player.connected;
            let state_snapshot = player.state();
            drop(player);
            if connected {
                state
                    .playback
                    .start(session_id, guild_id, track.clone(), position.unwrap_or(0));
            }
            state.events.publish_for(
                session_id,
                EventPayload::TrackStartEvent {
                    guild_id,
                    track: Box::new(track),
                },
            );
            state.events.publish_for(
                session_id,
                EventPayload::PlayerUpdate {
                    guild_id,
                    state: Box::new(state_snapshot),
                },
            );
        }
        InboundMessage::Stop { guild_id } => {
            let Some(player) = state.sessions.get_player(session_id, guild_id) else {
                return Ok(());
            };
            let mut player = player.lock();
            player.refresh_position();
            let track = player.track.clone();
            player.track = None;
            player.set_playing(false);
            player.position = 0;
            drop(player);
            state.playback.cancel_session(session_id, guild_id);
            if let Some(track) = track {
                state.events.publish_for(
                    session_id,
                    EventPayload::TrackEndEvent {
                        guild_id,
                        track: Box::new(track),
                        reason: crate::session::event::TrackEndReason::Stopped,
                    },
                );
            }
        }
        InboundMessage::Pause { guild_id, paused } => {
            let player = state.sessions.get_or_create_player(session_id, guild_id);
            let mut player = player.lock();
            player.set_paused(paused);
            let state_snapshot = player.state();
            drop(player);
            state.events.publish_for(
                session_id,
                EventPayload::PlayerUpdate {
                    guild_id,
                    state: Box::new(state_snapshot),
                },
            );
        }
        InboundMessage::Volume { guild_id, volume } => {
            if volume > 1_000 {
                return Err(ApiError::BadRequest(
                    "volume must be between 0 and 1000".to_owned(),
                ));
            }
            let player = state.sessions.get_or_create_player(session_id, guild_id);
            let mut player = player.lock();
            player.volume = volume;
            let state_snapshot = player.state();
            drop(player);
            state.events.publish_for(
                session_id,
                EventPayload::PlayerUpdate {
                    guild_id,
                    state: Box::new(state_snapshot),
                },
            );
        }
        InboundMessage::Seek { guild_id, position } => {
            let player = state.sessions.get_or_create_player(session_id, guild_id);
            let mut player = player.lock();
            player.seek(position);
            let state_snapshot = player.state();
            drop(player);
            state.events.publish_for(
                session_id,
                EventPayload::PlayerUpdate {
                    guild_id,
                    state: Box::new(state_snapshot),
                },
            );
        }
        InboundMessage::Filters { guild_id, filters } => {
                            eprintln!("FILTERS OP {guild_id} {:?}", filters);
            let player = state.sessions.get_or_create_player(session_id, guild_id);
            let mut player = player.lock();
            player.filters = filters;
            let state_snapshot = player.state();
            drop(player);
            state.events.publish_for(
                session_id,
                EventPayload::PlayerUpdate {
                    guild_id,
                    state: Box::new(state_snapshot),
                },
            );
        }
        InboundMessage::Voice {
            guild_id,
            channel_id,
            session_id: discord_session_id,
            token,
            endpoint,
            user_id,
        } => {
            let player = state.sessions.get_or_create_player(session_id, guild_id);
            let (state_snapshot, voice) = {
                let mut player = player.lock();
                let voice = crate::session::player::VoiceState {
                    channel_id,
                    session_id: discord_session_id,
                    token,
                    endpoint: endpoint.unwrap_or_default(),
                    user_id,
                    self_mute: false,
                    self_deaf: false,
                };
                player.voice = Some(voice.clone());
                player.connected = true;
                (player.state(), voice)
            };
            if let Err(error) = state.voice.connect(guild_id, &voice) {
                tracing::warn!(%guild_id, %error, "failed to establish Discord voice connection");
            }
            state.playback.start_current(session_id, guild_id);
            state.events.publish_for(
                session_id,
                EventPayload::PlayerUpdate {
                    guild_id,
                    state: Box::new(state_snapshot),
                },
            );
        }
        InboundMessage::VoiceStateUpdate {
            guild_id,
            channel_id,
            self_mute,
            self_deaf,
        } => {
            let player = state.sessions.get_or_create_player(session_id, guild_id);
            let mut player = player.lock();
            player.connected = true;
            if let Some(voice) = &mut player.voice {
                voice.channel_id = channel_id;
                voice.self_mute = self_mute;
                voice.self_deaf = self_deaf;
            }
            let state_snapshot = player.state();
            drop(player);
            state.events.publish_for(
                session_id,
                EventPayload::PlayerUpdate {
                    guild_id,
                    state: Box::new(state_snapshot),
                },
            );
        }
        InboundMessage::DestroyPlayer { guild_id } => {
            state.playback.cancel(guild_id);
            state.sessions.remove_player(session_id, guild_id);
            state.voice.disconnect(guild_id);
            state
                .events
                .publish_for(session_id, EventPayload::PlayerKillEvent { guild_id });
        }
    }
    state.refresh_metrics();
    Ok(())
}
