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
use tokio::sync::{mpsc, watch};

use crate::{
    session_store::{ConnId, SessionStore},
    ws::{enqueue, player_update_frame, CLOSE_POLICY},
};

const MAX_AUTH_FAILURE_ENTRIES: usize = 1024;

pub struct AppState {
    pub config: Arc<Config>,
    pub started_at: Instant,
    pub sessions: Arc<SessionStore>,
    next_connection_id: AtomicU64,
    active_connections: AtomicUsize,
    auth_failures: Mutex<HashMap<IpAddr, (Instant, u32)>>,
    pub events: EventRegistry,
    shutdown_tx: watch::Sender<bool>,
}

struct SessionEvents {
    conn: ConnId,
    tx: mpsc::Sender<String>,
    queued_bytes: Arc<AtomicUsize>,
    limit_bytes: usize,
    close_tx: watch::Sender<Option<u16>>,
}

/// Sender registry for live sessions only. Stale connections cannot remove or
/// receive events for a newer owner because entries are keyed by connection id.
pub struct EventRegistry {
    entries: Mutex<HashMap<String, SessionEvents>>,
}

impl Default for EventRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl EventRegistry {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn register(
        &self,
        session_id: &str,
        conn: ConnId,
        tx: mpsc::Sender<String>,
        queued_bytes: Arc<AtomicUsize>,
        limit_bytes: usize,
        close_tx: watch::Sender<Option<u16>>,
    ) {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(
                session_id.to_owned(),
                SessionEvents {
                    conn,
                    tx,
                    queued_bytes,
                    limit_bytes,
                    close_tx,
                },
            );
    }

    pub fn unregister(&self, session_id: &str, conn: ConnId) -> bool {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if entries
            .get(session_id)
            .is_some_and(|entry| entry.conn == conn)
        {
            entries.remove(session_id);
            return true;
        }
        false
    }

    pub fn dispatch_player_update(
        &self,
        sessions: &SessionStore,
        session_id: &str,
        guild_id: u64,
        position: u64,
    ) {
        let sender = {
            let entries = self
                .entries
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            entries.get(session_id).map(|entry| {
                (
                    entry.conn,
                    entry.tx.clone(),
                    entry.queued_bytes.clone(),
                    entry.limit_bytes,
                    entry.close_tx.clone(),
                )
            })
        };
        let Some((conn, tx, queued_bytes, limit_bytes, close_tx)) = sender else {
            return;
        };
        if !sessions.is_live_owned_by(session_id, conn) {
            return;
        }
        let Some(frame) = player_update_frame(guild_id, position) else {
            return;
        };
        if !enqueue(&tx, &queued_bytes, limit_bytes, frame) {
            let _ = close_tx.send(Some(CLOSE_POLICY));
        }
    }
}

/// Decrements the active-connection count when the connection ends or its
/// upgrade callback is dropped without running.
pub struct ConnectionSlot(Arc<AppState>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.active_connections.fetch_sub(1, Ordering::Relaxed);
    }
}

fn prune_auth_failures(
    failures: &mut HashMap<IpAddr, (Instant, u32)>,
    window: Duration,
    now: Instant,
) {
    failures.retain(|_, (since, _)| now.saturating_duration_since(*since) < window);
}

impl AppState {
    pub fn new(config: Config) -> Self {
        let sessions = Arc::new(SessionStore::new_with_claim_lapse_and_limits(
            config.filters.clone(),
            config.ws.claim_lapse_ms,
            crate::session_store::SessionLimits {
                max_sessions: config.ws.max_sessions,
                max_resumable_sessions: config.ws.max_resumable_sessions,
                max_players: config.ws.max_players,
                max_players_per_session: config.ws.max_players_per_session,
            },
        ));
        let (shutdown_tx, _) = watch::channel(false);
        Self {
            config: Arc::new(config),
            started_at: Instant::now(),
            sessions,
            next_connection_id: AtomicU64::new(1),
            active_connections: AtomicUsize::new(0),
            auth_failures: Mutex::new(HashMap::new()),
            events: EventRegistry::new(),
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

    fn auth_window(&self) -> Duration {
        Duration::from_secs(self.config.ws.auth_window_secs)
    }

    /// False when the IP has reached the approved failure limit in the window.
    /// Expired entries are pruned; when the map is full, unseen IPs fail closed.
    pub fn auth_allowed(&self, ip: IpAddr) -> bool {
        let mut failures = self
            .auth_failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        prune_auth_failures(&mut failures, self.auth_window(), Instant::now());
        match failures.get(&ip) {
            Some((_, count)) => *count < self.config.ws.auth_max_failures,
            None => failures.len() < MAX_AUTH_FAILURE_ENTRIES,
        }
    }

    pub fn record_auth_failure(&self, ip: IpAddr) {
        let mut failures = self
            .auth_failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Instant::now();
        prune_auth_failures(&mut failures, self.auth_window(), now);
        if let Some((since, count)) = failures.get_mut(&ip) {
            if now.saturating_duration_since(*since) >= self.auth_window() {
                *since = now;
                *count = 0;
            }
            *count = count.saturating_add(1);
        } else if failures.len() < MAX_AUTH_FAILURE_ENTRIES {
            failures.insert(ip, (now, 1));
        }
    }

    pub fn dispatch_player_update(&self, session_id: &str, guild_id: u64, position: u64) {
        self.events
            .dispatch_player_update(&self.sessions, session_id, guild_id, position);
    }

    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
        self.sessions.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lavalink_config::{WsConfig, DEFAULT_FILTERS};
    use std::net::Ipv4Addr;

    fn test_state() -> AppState {
        AppState::new(Config {
            bind_addr: "127.0.0.1:0".parse().expect("addr"),
            password: "p".to_owned(),
            all_sources_disabled: true,
            player_update_interval_secs: 5,
            connect_timeout_ms: 3000,
            filters: DEFAULT_FILTERS.iter().map(|v| (*v).to_owned()).collect(),
            ws: WsConfig::default(),
        })
    }

    #[test]
    fn auth_failures_prune_expired_and_bound_cardinality() {
        let state = test_state();
        let ip: IpAddr = "10.0.0.1".parse().expect("ip");
        // Expired entry is pruned and does not block.
        state
            .auth_failures
            .lock()
            .unwrap()
            .insert(ip, (Instant::now() - Duration::from_secs(301), 10));
        assert!(state.auth_allowed(ip));
        assert!(state.auth_failures.lock().unwrap().is_empty());

        for _ in 0..10 {
            state.record_auth_failure(ip);
        }
        assert!(!state.auth_allowed(ip));
        // Once the window has elapsed, recording starts a fresh count.
        state
            .auth_failures
            .lock()
            .unwrap()
            .insert(ip, (Instant::now() - Duration::from_secs(301), 10));
        state.record_auth_failure(ip);
        assert_eq!(
            state.auth_failures.lock().unwrap().get(&ip).map(|e| e.1),
            Some(1)
        );
        assert!(state.auth_allowed(ip));

        // Fill to the cardinality bound; unseen IPs fail closed and do not grow the map.
        {
            let mut failures = state.auth_failures.lock().unwrap();
            failures.clear();
            for index in 0..MAX_AUTH_FAILURE_ENTRIES {
                let v4 = Ipv4Addr::from((index as u32) + 1);
                failures.insert(IpAddr::V4(v4), (Instant::now(), 1));
            }
        }
        let unseen: IpAddr = "10.9.9.9".parse().expect("ip");
        assert!(!state.auth_allowed(unseen));
        state.record_auth_failure(unseen);
        assert!(state.auth_failures.lock().unwrap().get(&unseen).is_none());
        assert_eq!(
            state.auth_failures.lock().unwrap().len(),
            MAX_AUTH_FAILURE_ENTRIES
        );
        // Expiry frees capacity.
        for entry in state.auth_failures.lock().unwrap().values_mut() {
            *entry = (Instant::now() - Duration::from_secs(301), 1);
        }
        assert!(state.auth_allowed(unseen));
    }

    fn register(
        state: &AppState,
        session_id: &str,
        conn: ConnId,
    ) -> (
        mpsc::Receiver<String>,
        Arc<AtomicUsize>,
        watch::Receiver<Option<u16>>,
    ) {
        let (tx, rx) = mpsc::channel(8);
        let bytes = Arc::new(AtomicUsize::new(0));
        let (close_tx, close_rx) = watch::channel(None);
        state
            .events
            .register(session_id, conn, tx, bytes.clone(), 1024 * 1024, close_tx);
        (rx, bytes, close_rx)
    }

    #[test]
    fn event_registry_rejects_stale_sender_and_keeps_new_owner() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        let _guard = rt.enter();
        let state = test_state();
        assert!(state.sessions.create_with_id("s", 1, None, true, 60));
        let (mut rx_old, _bytes_old, _close_old) = register(&state, "s", 0);
        state.dispatch_player_update("s", 42, 7);
        let frame = rx_old.try_recv().expect("live owner receives update");
        let value: serde_json::Value = serde_json::from_str(&frame).expect("json");
        assert_eq!(value["op"], "playerUpdate");
        assert_eq!(value["guildId"], "42");
        assert_eq!(value["state"]["position"], 7);

        // Detach and resume under a newer connection id.
        assert!(state.sessions.detach("s", 0));
        assert!(state.sessions.reserve_resume("s", 7));
        assert!(state.sessions.commit_resume("s", 7).is_some());
        let (mut rx_new, _bytes_new, _close_new) = register(&state, "s", 7);
        // Stale cleanup for conn 0 must not remove conn 7's entry.
        assert!(!state.events.unregister("s", 0));
        state.dispatch_player_update("s", 42, 9);
        let frame = rx_new.try_recv().expect("new owner receives update");
        assert!(frame.contains("playerUpdate"));
        assert!(rx_old.try_recv().is_err());

        // Even if a stale sender is registered, dispatch checks live ownership.
        let (mut rx_stale, _bytes_stale, _close_stale) = register(&state, "s", 0);
        state.dispatch_player_update("s", 42, 10);
        assert!(rx_stale.try_recv().is_err());
        assert!(rx_new.try_recv().is_err());
    }

    #[test]
    fn dispatch_absent_for_resumable_and_claimed() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        let _guard = rt.enter();
        let state = test_state();
        assert!(state.sessions.create_with_id("s", 1, None, true, 60));
        let (mut rx, _b, _c) = register(&state, "s", 0);
        assert!(state.sessions.detach("s", 0));
        state.dispatch_player_update("s", 1, 1);
        assert!(rx.try_recv().is_err());
        assert!(state.sessions.reserve_resume("s", 5));
        state.dispatch_player_update("s", 1, 1);
        assert!(rx.try_recv().is_err());
    }
}
