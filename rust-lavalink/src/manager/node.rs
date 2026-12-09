//! Node manager for multi-node setups: load balancing, failover.

use crate::error::Result;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Node information for cluster.
#[derive(Debug, Clone)]
pub struct NodeInfo {
    pub id: String,
    pub address: String,
    pub port: u16,
    pub active_players: u32,
    pub max_players: u32,
    pub healthy: bool,
}

/// Node manager for multi-node setups.
pub struct NodeManager {
    nodes: Arc<RwLock<Vec<NodeInfo>>>,
    local_id: String,
}

impl NodeManager {
    /// Create a new node manager.
    pub fn new(local_id: String) -> Self {
        Self {
            nodes: Arc::new(RwLock::new(Vec::new())),
            local_id,
        }
    }

    /// Add a node to the cluster.
    pub async fn add_node(&self, node: NodeInfo) {
        self.nodes.write().await.push(node);
    }

    /// Remove a node from the cluster.
    pub async fn remove_node(&self, node_id: &str) {
        self.nodes.write().await.retain(|n| n.id != node_id);
    }

    /// Get the best node for load balancing (least players).
    pub async fn get_best_node(&self) -> Option<NodeInfo> {
        let nodes = self.nodes.read().await;
        nodes
            .iter()
            .filter(|n| n.healthy && n.active_players < n.max_players)
            .min_by_key(|n| n.active_players)
            .cloned()
    }

    /// Get all nodes.
    pub async fn get_nodes(&self) -> Vec<NodeInfo> {
        self.nodes.read().await.clone()
    }

    /// Update node stats.
    pub async fn update_node_stats(&self, node_id: &str, active_players: u32) {
        let mut nodes = self.nodes.write().await;
        for node in nodes.iter_mut() {
            if node.id == node_id {
                node.active_players = active_players;
            }
        }
    }

    /// Get local node ID.
    pub fn local_id(&self) -> &str {
        &self.local_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_node_manager_add_and_get() {
        let manager = NodeManager::new("node1".to_string());

        manager
            .add_node(NodeInfo {
                id: "node2".to_string(),
                address: "10.0.0.2".to_string(),
                port: 2333,
                active_players: 50,
                max_players: 1000,
                healthy: true,
            })
            .await;

        let best = manager.get_best_node().await;
        assert!(best.is_some());
        assert_eq!(best.unwrap().id, "node2");
    }

    #[tokio::test]
    async fn test_node_manager_remove() {
        let manager = NodeManager::new("node1".to_string());

        manager
            .add_node(NodeInfo {
                id: "node2".to_string(),
                address: "10.0.0.2".to_string(),
                port: 2333,
                active_players: 50,
                max_players: 1000,
                healthy: true,
            })
            .await;

        manager.remove_node("node2").await;
        let nodes = manager.get_nodes().await;
        assert!(nodes.is_empty());
    }

    #[tokio::test]
    async fn test_node_manager_unhealthy_skip() {
        let manager = NodeManager::new("node1".to_string());

        manager
            .add_node(NodeInfo {
                id: "node2".to_string(),
                address: "10.0.0.2".to_string(),
                port: 2333,
                active_players: 10,
                max_players: 100,
                healthy: false,
            })
            .await;

        let best = manager.get_best_node().await;
        assert!(best.is_none()); // Unhealthy node should be skipped
    }
}