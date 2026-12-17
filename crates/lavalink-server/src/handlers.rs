use std::sync::Arc;

use axum::{
    body::Body,
    extract::{rejection::JsonRejection, Path, Query, Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use lavalink_error::ApiError;
use lavalink_protocol::{
    error::ErrorResponse,
    info::{Git, Info, Plugin, Version},
    load::LoadResult,
    omissible::Omissible,
    player::PlayerUpdate,
    session::SessionUpdate,
    stats::{Cpu, Memory, Stats},
};

use crate::state::AppState;

struct ApiErrorResponse(ApiError);

impl IntoResponse for ApiErrorResponse {
    fn into_response(self) -> Response {
        let ApiError {
            status,
            error,
            message,
            path,
            allow,
        } = self.0;
        let body = ErrorResponse {
            timestamp: now_millis(),
            status,
            error,
            message,
            path,
        };
        let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut response = (status, Json(body)).into_response();

        if let Some(allow) = allow {
            response.headers_mut().insert(
                header::ALLOW,
                header::HeaderValue::from_str(&allow).expect("valid allow header"),
            );
        }

        response
    }
}

fn error_response(error: ApiError) -> Response {
    ApiErrorResponse(error).into_response()
}

#[derive(serde::Deserialize)]
pub struct LoadTracksQuery {
    identifier: Option<String>,
}

#[derive(serde::Deserialize)]
pub struct DecodeTrackQuery {
    #[serde(rename = "encodedTrack")]
    pub encoded_track: Option<String>,
    pub track: Option<String>,
}

#[derive(serde::Deserialize)]
pub struct NoReplaceQuery {
    #[serde(rename = "noReplace")]
    pub no_replace: Option<String>,
}

fn parse_guild(raw: &str, path: &str) -> Result<u64, Response> {
    raw.parse::<u64>().map_err(|_| {
        error_response(ApiError::bad_request(
            format!("Invalid guild id: {raw}"),
            path,
        ))
    })
}

fn parse_no_replace(query: &NoReplaceQuery, path: &str) -> Result<bool, Response> {
    match query.no_replace.as_deref() {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(_) => Err(error_response(ApiError::malformed_body(path))),
    }
}

pub async fn version() -> Response {
    axum::http::Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain;charset=ISO-8859-1")
        .body(Body::from("4.3.0"))
        .expect("static response")
}

fn info_payload(filters: &[String]) -> Info {
    Info {
        version: Version {
            semver: "4.3.0".to_owned(),
            major: 4,
            minor: 3,
            patch: 0,
            pre_release: String::new(),
        },
        build_time: 1_797_034_288_266,
        git: Git {
            branch: "HEAD".to_owned(),
            commit: "cb2b3b4".to_owned(),
            commit_time: 1_797_032_839_000,
        },
        jvm: "17.0.21.1".to_owned(),
        lavaplayer: "2.2.7".to_owned(),
        source_managers: Vec::new(),
        filters: filters.to_vec(),
        plugins: Vec::<Plugin>::new(),
    }
}

pub(crate) fn stats_payload(state: &AppState) -> Stats {
    let (players, playing_players) = state.sessions.stats_live();
    let mut system = sysinfo::System::new();
    system.refresh_all();
    let total = system.total_memory();
    let free = system.free_memory();
    let used = total.saturating_sub(free);
    let cores = system.cpus().len().max(1) as u32;

    Stats {
        frame_stats: None,
        players,
        playing_players,
        uptime: state.started_at.elapsed().as_millis() as u64,
        memory: Memory {
            free,
            used,
            allocated: total,
            reservable: total,
        },
        cpu: Cpu {
            cores,
            system_load: 0.0,
            lavalink_load: 0.0,
        },
    }
}

pub async fn get_players(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
) -> Response {
    let path = format!("/v4/sessions/{session_id}/players");
    match state.sessions.get_players(&session_id, &path) {
        Ok(players) => Json(players).into_response(),
        Err(error) => error_response(error),
    }
}

pub async fn get_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, String)>,
) -> Response {
    let path = format!("/v4/sessions/{session_id}/players/{guild_id}");
    let guild_id = match parse_guild(&guild_id, &path) {
        Ok(guild_id) => guild_id,
        Err(response) => return response,
    };
    match state.sessions.get_player(&session_id, guild_id, &path) {
        Ok(player) => Json(player).into_response(),
        Err(error) => error_response(error),
    }
}

pub async fn patch_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, String)>,
    Query(query): Query<NoReplaceQuery>,
    payload: Result<Json<PlayerUpdate>, JsonRejection>,
) -> Response {
    let path = format!("/v4/sessions/{session_id}/players/{guild_id}");
    let guild_id = match parse_guild(&guild_id, &path) {
        Ok(guild_id) => guild_id,
        Err(response) => return response,
    };
    let update = match payload {
        Ok(Json(update)) => update,
        Err(_) => return error_response(ApiError::malformed_body(&path)),
    };
    let no_replace = match parse_no_replace(&query, &path) {
        Ok(no_replace) => no_replace,
        Err(response) => return response,
    };
    match state
        .sessions
        .patch_player(&session_id, guild_id, &update, no_replace, &path)
    {
        Ok(player) => {
            // Reference emits after position (tracked players only) and after
            // filters (trackless included); both go through the bounded live
            // session sender.
            if update.position.is_present()
                && !update.encoded_track.is_present()
                && !update.identifier.is_present()
                && player.track.is_some()
            {
                state.dispatch_player_update(&session_id, guild_id, player.state.position);
            }
            if update.filters.is_present() {
                state.dispatch_player_update(&session_id, guild_id, player.state.position);
            }
            Json(player).into_response()
        }
        Err(error) => error_response(error),
    }
}

pub async fn destroy_player(
    State(state): State<Arc<AppState>>,
    Path((session_id, guild_id)): Path<(String, String)>,
) -> Response {
    let path = format!("/v4/sessions/{session_id}/players/{guild_id}");
    let guild_id = match parse_guild(&guild_id, &path) {
        Ok(guild_id) => guild_id,
        Err(response) => return response,
    };
    match state.sessions.destroy_player(&session_id, guild_id, &path) {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => error_response(error),
    }
}

pub async fn patch_session(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
    payload: Result<Json<SessionUpdate>, JsonRejection>,
) -> Response {
    let path = format!("/v4/sessions/{session_id}");
    let update = match payload {
        Ok(Json(update)) => update,
        Err(_) => return error_response(ApiError::malformed_body(&path)),
    };
    let resuming = match update.resuming {
        Omissible::Present(value) => Some(value),
        Omissible::Omitted => None,
    };
    let timeout = match update.timeout {
        Omissible::Present(value) => Some(value),
        Omissible::Omitted => None,
    };
    match state
        .sessions
        .patch_session_metadata(&session_id, resuming, timeout, &path)
    {
        Ok(session) => Json(session).into_response(),
        Err(error) => error_response(error),
    }
}

pub async fn info(State(state): State<Arc<AppState>>) -> Response {
    Json(info_payload(&state.config.filters)).into_response()
}

pub async fn info_head() -> Response {
    let mut response = StatusCode::OK.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    response
}

pub async fn stats(State(state): State<Arc<AppState>>) -> Response {
    Json(stats_payload(&state)).into_response()
}

pub async fn routeplanner_status() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

pub async fn routeplanner_free_all() -> Response {
    error_response(ApiError::disabled_route_planner(
        "/v4/routeplanner/free/all",
    ))
}

pub async fn routeplanner_free_address(
    payload: Result<Json<serde_json::Value>, JsonRejection>,
) -> Response {
    let path = "/v4/routeplanner/free/address";
    if payload.is_err() {
        return error_response(ApiError::malformed_body(path));
    }
    error_response(ApiError::disabled_route_planner(path))
}

pub async fn loadtracks(
    State(state): State<Arc<AppState>>,
    Query(query): Query<LoadTracksQuery>,
) -> Response {
    let path = "/v4/loadtracks";
    if query.identifier.is_none() {
        return error_response(ApiError::missing_identifier(path));
    }

    if state.config.all_sources_disabled {
        (
            StatusCode::OK,
            Json(LoadResult {
                load_type: "empty".to_owned(),
                data: None,
            }),
        )
            .into_response()
    } else {
        error_response(ApiError::deferred(
            "Load sources are not implemented in this slice",
            path,
        ))
    }
}

pub async fn decodetrack(Query(query): Query<DecodeTrackQuery>) -> Response {
    let path = "/v4/decodetrack";
    let Some(encoded) = query.encoded_track.or(query.track) else {
        return error_response(ApiError::missing_track(path));
    };

    if STANDARD.decode(encoded.as_bytes()).is_err() {
        return error_response(ApiError::invalid_base64(path));
    }

    error_response(ApiError::deferred(
        "Encoded-track decoding is not implemented; codec parity is blocked",
        path,
    ))
}

pub async fn decodetracks(payload: Result<Json<serde_json::Value>, JsonRejection>) -> Response {
    let path = "/v4/decodetracks";
    let body = match payload {
        Ok(Json(body)) => body,
        Err(_) => return error_response(ApiError::malformed_body(path)),
    };

    let tracks = match body {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Object(map) => match map.get("tracks") {
            Some(serde_json::Value::Array(items)) => items.clone(),
            _ => return error_response(ApiError::malformed_body(path)),
        },
        _ => return error_response(ApiError::malformed_body(path)),
    };

    if tracks.is_empty() {
        return error_response(ApiError::empty_tracks(path));
    }

    if let Some(first) = tracks.first().and_then(|value| value.as_str()) {
        if STANDARD.decode(first.as_bytes()).is_err() {
            return error_response(ApiError::invalid_base64(path));
        }
    }

    error_response(ApiError::deferred(
        "Encoded-track decoding is not implemented; codec parity is blocked",
        path,
    ))
}

pub async fn root_stub() -> Response {
    StatusCode::OK.into_response()
}

pub async fn method_not_allowed(request: Request) -> Response {
    let path = request.uri().path();
    let allow = allowed_methods(path).unwrap_or("GET");
    error_response(ApiError::method_not_allowed(
        request.method().as_str(),
        path,
        allow,
    ))
}

pub async fn fallback(request: Request) -> Response {
    error_response(ApiError::unknown_route(
        request.method().as_str(),
        request.uri().path(),
    ))
}

fn allowed_methods(path: &str) -> Option<&'static str> {
    match path {
        "/version"
        | "/v4/info"
        | "/v4/stats"
        | "/v4/routeplanner/status"
        | "/"
        | "/v3/websocket"
        | "/v4/websocket" => Some("GET"),
        "/v4/routeplanner/free/all" | "/v4/routeplanner/free/address" | "/v4/decodetracks" => {
            Some("POST")
        }
        "/v4/loadtracks" | "/v4/decodetrack" => Some("GET"),
        _ => {
            if let Some(rest) = path.strip_prefix("/v4/sessions/") {
                if !rest.contains('/') {
                    Some("PATCH")
                } else if rest.strip_suffix("/players").is_some() {
                    Some("GET")
                } else if rest.contains("/players/") {
                    Some("GET,PATCH,DELETE")
                } else {
                    None
                }
            } else {
                None
            }
        }
    }
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}
