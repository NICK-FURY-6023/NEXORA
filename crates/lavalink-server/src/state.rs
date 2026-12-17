use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use lavalink_config::Config;
use tokio::sync::watch;

use crate::session_store::{ConnId, SessionStore};

pub struct AppState {
    pub config: Arc<Config>,
    pub started_at: Instant,
    pub sessions: Arc<SessionStore>,
    next_connection_id: AtomicU64,
    active_connections: AtomicUsize,
    auth_failures: Mutex<HashMap<IpAddr, (Instant, u32)>>,
    shutdown_tx: watch::Sender<bool>,
}

/// Decrements the active-connection count when the connection ends or its
/// upgrade callback is dropped without running.
pub struct ConnectionSlot(Arc<AppState>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.active_connections.fetch_sub(1, Ordering::Relaxed);
    }
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let sessions = Arc::new(SessionStore::new_with_claim_lapse(
            config.filters.clone(),
            config.ws.claim_lapse_ms,
        ));
        let (shutdown_tx, _) = watch::channel(false);
        Self {
            config: Arc::new(config),
            started_at: Instant::now(),
            sessions,
            next_connection_id: AtomicU64::new(1),
            active_connections: AtomicUsize::new(0),
            auth_failures: Mutex::new(HashMap::new()),
            shutdown_tx,
        }
    }

    pub fn next_connection_id(&self) -> ConnId {
        self.next_connection_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn try_acquire_connection(self: &Arc<Self>) -> Option<ConnectionSlot> {
        let max = self.config.ws.max_connections;
        loop {
            let current = self.active_connections.load(Ordering::Relaxed);
            if current >= max {
                return None;
            }
            if self
                .active_connections
                .compare_exchange(current, current + 1, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                return Some(ConnectionSlot(self.clone()));
            }
        }
    }

    /// False when the IP has reached the approved failure limit in the window.
    pub fn auth_allowed(&self, ip: IpAddr) -> bool {
        let failures = self
            .auth_failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match failures.get(&ip) {
            Some((since, count)) => {
                *count < self.config.ws.auth_max_failures
                    || since.elapsed() >= Duration::from_secs(self.config.ws.auth_window_secs)
            }
            None => true,
        }
    }

    pub fn record_auth_failure(&self, ip: IpAddr) {
        let mut failures = self
            .auth_failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let window = Duration::from_secs(self.config.ws.auth_window_secs);
        let entry = failures.entry(ip).or_insert((Instant::now(), 0));
        if entry.0.elapsed() >= window {
            *entry = (Instant::now(), 0);
        }
        entry.1 = entry.1.saturating_add(1);
    }

    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
        self.sessions.shutdown();
    }
}
