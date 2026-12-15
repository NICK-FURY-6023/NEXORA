use std::sync::Arc;

use axum::{
    body::Body,
    extract::{rejection::JsonRejection, Query, Request, State},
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

fn stats_payload(state: &AppState) -> Stats {
    let mut system = sysinfo::System::new();
    system.refresh_all();
    let total = system.total_memory();
    let free = system.free_memory();
    let used = total.saturating_sub(free);
    let cores = system.cpus().len().max(1) as u32;

    Stats {
        frame_stats: None,
        players: 0,
        playing_players: 0,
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
        | "/v3/websocket" => Some("GET"),
        "/v4/routeplanner/free/all" | "/v4/routeplanner/free/address" | "/v4/decodetracks" => {
            Some("POST")
        }
        "/v4/loadtracks" | "/v4/decodetrack" => Some("GET"),
        _ => None,
    }
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}
