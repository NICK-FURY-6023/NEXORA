//! Event broadcasting and lifecycle dispatch.

use std::{fmt, sync::Arc};

use parking_lot::RwLock;
use tokio::sync::broadcast;

use super::{
    handler::EventHandler,
    types::{EventPayload, OutboundEvent, EVENT_CHANNEL_CAPACITY},
};

/// Broadcasts events to connected clients and registered lifecycle handlers.
#[derive(Clone)]
pub struct EventDispatcher {
    sender: broadcast::Sender<Arc<OutboundEvent>>,
    handlers: Arc<RwLock<Vec<Arc<dyn EventHandler>>>>,
}

impl EventDispatcher {
    /// Create a dispatcher.
    #[must_use]
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        Self {
            sender,
            handlers: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Publish an event to every subscriber and lifecycle handler.
    pub fn publish(&self, payload: EventPayload) {
        self.publish_event(None, payload);
    }

    /// Publish a session-scoped event to subscribers and lifecycle handlers.
    pub fn publish_for(&self, session_id: impl Into<String>, payload: EventPayload) {
        self.publish_event(Some(session_id.into()), payload);
    }

    fn publish_event(&self, session_id: Option<String>, payload: EventPayload) {
        let event = Arc::new(match session_id {
            Some(session_id) => OutboundEvent::for_session(session_id, payload),
            None => OutboundEvent::new(payload),
        });
        let _ = self.sender.send(Arc::clone(&event));
        self.dispatch_handlers(event);
    }

    /// Subscribe to events.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<OutboundEvent>> {
        self.sender.subscribe()
    }

    /// Number of connected event receivers.
    #[must_use]
    pub fn receiver_count(&self) -> usize {
        self.sender.receiver_count()
    }

    /// Register a lifecycle handler.
    pub fn register_handler(&self, handler: Arc<dyn EventHandler>) {
        self.handlers.write().push(handler);
    }

    /// Number of registered lifecycle handlers.
    #[must_use]
    pub fn handler_count(&self) -> usize {
        self.handlers.read().len()
    }

    /// Notify handlers that the node started.
    pub async fn notify_server_started(&self) {
        let handlers = self.handlers.read().clone();
        for handler in handlers {
            if let Err(error) = handler.on_server_started().await {
                tracing::warn!(%error, "event handler failed");
            }
        }
    }

    /// Notify handlers that the node is stopping.
    pub async fn notify_server_stopped(&self) {
        let handlers = self.handlers.read().clone();
        for handler in handlers {
            if let Err(error) = handler.on_server_stopped().await {
                tracing::warn!(%error, "event handler failed");
            }
        }
    }

    fn dispatch_handlers(&self, event: Arc<OutboundEvent>) {
        let handlers = self.handlers.read().clone();
        if handlers.is_empty() {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            tracing::warn!("dropping lifecycle event: no tokio runtime available");
            return;
        };
        runtime.spawn(async move {
            for handler in handlers {
                if let Err(error) = handler.handle(&event).await {
                    tracing::warn!(%error, "event handler failed");
                }
            }
        });
    }
}

impl fmt::Debug for EventDispatcher {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EventDispatcher")
            .field("receivers", &self.receiver_count())
            .field("handlers", &self.handler_count())
            .finish()
    }
}

impl Default for EventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}
