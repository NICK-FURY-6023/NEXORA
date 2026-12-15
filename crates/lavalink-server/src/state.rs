use std::{sync::Arc, time::Instant};

use lavalink_config::Config;

use crate::session_store::SessionStore;

pub struct AppState {
    pub config: Arc<Config>,
    pub started_at: Instant,
    pub sessions: Arc<SessionStore>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let sessions = Arc::new(SessionStore::new(config.filters.clone()));
        Self {
            config: Arc::new(config),
            started_at: Instant::now(),
            sessions,
        }
    }

    pub fn shutdown(&self) {
        self.sessions.shutdown();
    }
}
