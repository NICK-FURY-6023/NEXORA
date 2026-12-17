use std::sync::Arc;

use axum::Router;

pub mod auth;
pub mod handlers;
pub mod headers;
pub mod router;
pub mod session_store;
pub mod state;
pub mod ws;

pub fn app(state: Arc<state::AppState>) -> Router {
    router::router(state.clone()).with_state(state)
}
