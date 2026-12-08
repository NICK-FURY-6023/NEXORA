//! Multi-node routing interface.

use std::sync::Arc;

use crate::manager::stats::NodeStats;

/// A node in a logical cluster.
#[derive(Debug, Clone)]
pub struct NodeDescriptor {
    /// Stable node identifier.
    pub id: String,
    /// Public base URL.
    pub base_url: String,
    /// Whether the node is accepting new players.
    pub available: bool,
    /// Current player count.
    pub player_count: usize,
}

/// Cluster-facing node manager.
#[derive(Debug)]
pub struct NodeManager {
    local_id: String,
    stats: Arc<NodeStats>,
    nodes: parking_lot::RwLock<Vec<NodeDescriptor>>,
}

impl NodeManager {
    /// Create a node manager.
    #[must_use]
    pub fn new(local_id: impl Into<String>, stats: Arc<NodeStats>) -> Self {
        Self {
            local_id: local_id.into(),
            stats,
            nodes: parking_lot::RwLock::new(Vec::new()),
        }
    }

    /// Local node identifier.
    #[must_use]
    pub fn local_id(&self) -> &str {
        &self.local_id
    }

    /// Local node statistics.
    #[must_use]
    pub fn stats(&self) -> &Arc<NodeStats> {
        &self.stats
    }

    /// Register or update a node.
    pub fn upsert(&self, node: NodeDescriptor) {
        let mut nodes = self.nodes.write();
        if let Some(existing) = nodes
            .iter_mut()
            .find(|existing| existing.id == node.id)
        {
            *existing = node;
        } else {
            nodes.push(node);
        }
    }

    /// Remove a node.
    pub fn remove(&self, id: &str) {
        self.nodes.write().retain(|node| node.id != id);
    }

    /// Select the available node with the fewest players.
    #[must_use]
    pub fn select(&self) -> Option<NodeDescriptor> {
        self.nodes
            .read()
            .iter()
            .filter(|node| node.available)
            .min_by_key(|node| node.player_count)
            .cloned()
    }

    /// List known nodes.
    #[must_use]
    pub fn nodes(&self) -> Vec<NodeDescriptor> {
        self.nodes.read().clone()
    }
}
