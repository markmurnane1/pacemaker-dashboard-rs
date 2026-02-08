//! Mock data source for testing and development.
//!
//! This module provides a `ClusterDataSource` implementation that returns
//! predefined cluster states, useful for testing and UI development without
//! requiring a live Pacemaker cluster.

use chrono::Utc;
use pacemaker_core::{
    ClusterDataSource, ClusterState, Node, NodeStatus, Resource, ResourceClass,
    ResourceStatus, Result,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

/// A mock data source that returns predefined cluster states.
pub struct MockDataSource {
    /// The current state to return.
    state: Arc<RwLock<ClusterState>>,
    /// Counter for simulating state changes.
    fetch_count: AtomicU64,
    /// Whether to simulate changes on each fetch.
    simulate_changes: bool,
    /// Simulated delay for fetch operations.
    fetch_delay: Option<Duration>,
}

impl MockDataSource {
    /// Create a new mock data source with the given initial state.
    pub fn new(state: ClusterState) -> Self {
        Self {
            state: Arc::new(RwLock::new(state)),
            fetch_count: AtomicU64::new(0),
            simulate_changes: false,
            fetch_delay: None,
        }
    }

    /// Create a mock data source with a sample 3-node cluster.
    pub fn sample_cluster() -> Self {
        Self::new(create_sample_cluster())
    }

    /// Create a mock data source with an empty cluster.
    pub fn empty_cluster() -> Self {
        Self::new(ClusterState::empty())
    }

    /// Enable simulation of state changes on each fetch.
    pub fn with_simulated_changes(mut self) -> Self {
        self.simulate_changes = true;
        self
    }

    /// Add a simulated delay to fetch operations.
    pub fn with_fetch_delay(mut self, delay: Duration) -> Self {
        self.fetch_delay = Some(delay);
        self
    }

    /// Update the mock state directly.
    pub fn set_state(&self, state: ClusterState) {
        let mut current = self.state.write().unwrap();
        *current = state;
    }

    /// Get a reference to the current state.
    pub fn get_state(&self) -> ClusterState {
        self.state.read().unwrap().clone()
    }

    /// Simulate a node going offline.
    pub fn simulate_node_offline(&self, node_name: &str) {
        let mut state = self.state.write().unwrap();
        if let Some(node) = state.nodes.iter_mut().find(|n| n.name == node_name) {
            node.status = NodeStatus::Offline;
            node.online = false;
            node.resources_running = 0;
        }
        recalculate_summary(&mut state);
    }

    /// Simulate a node coming online.
    pub fn simulate_node_online(&self, node_name: &str) {
        let mut state = self.state.write().unwrap();
        if let Some(node) = state.nodes.iter_mut().find(|n| n.name == node_name) {
            node.status = NodeStatus::Online;
            node.online = true;
        }
        recalculate_summary(&mut state);
    }

    /// Simulate a resource failure.
    pub fn simulate_resource_failure(&self, resource_id: &str) {
        let mut state = self.state.write().unwrap();
        if let Some(resource) = state.resources.iter_mut().find(|r| r.id == resource_id) {
            resource.failed = true;
            resource.status = ResourceStatus::Failed;
            resource.failure_count += 1;
            resource.last_failure = Some(Utc::now());
        }
        recalculate_summary(&mut state);
    }

    /// Simulate a DC (leader) change.
    pub fn simulate_dc_change(&self, new_dc: &str) {
        let mut state = self.state.write().unwrap();
        // Clear old DC flag
        for node in &mut state.nodes {
            node.is_dc = false;
        }
        // Set new DC
        if let Some(node) = state.nodes.iter_mut().find(|n| n.name == new_dc) {
            node.is_dc = true;
        }
        state.dc_node = Some(new_dc.to_string());
    }

    /// Simulate quorum loss.
    pub fn simulate_quorum_loss(&self) {
        let mut state = self.state.write().unwrap();
        state.quorum = false;
    }

    fn apply_simulated_changes(&self) {
        let count = self.fetch_count.load(Ordering::Relaxed);
        let mut state = self.state.write().unwrap();

        // Simulate various changes based on fetch count
        match count % 10 {
            3 => {
                // Simulate a resource starting
                // Get node name first to avoid borrow conflict
                let first_node_name = state.nodes.first().map(|n| n.name.clone());
                if let Some(resource) = state.resources.iter_mut().find(|r| !r.active) {
                    resource.active = true;
                    resource.status = ResourceStatus::Started;
                    resource.running_on = first_node_name;
                }
            }
            5 => {
                // Simulate a node going into standby
                if let Some(node) = state.nodes.iter_mut().find(|n| {
                    n.status == NodeStatus::Online && !n.is_dc && n.resources_running == 0
                }) {
                    node.status = NodeStatus::Standby;
                    node.standby = true;
                }
            }
            7 => {
                // Simulate node recovery
                if let Some(node) = state.nodes.iter_mut().find(|n| n.status == NodeStatus::Standby)
                {
                    node.status = NodeStatus::Online;
                    node.standby = false;
                }
            }
            _ => {}
        }

        state.last_updated = Utc::now();
        recalculate_summary(&mut state);
    }
}

impl ClusterDataSource for MockDataSource {
    async fn fetch(&self) -> Result<ClusterState> {
        // Apply optional delay
        if let Some(delay) = self.fetch_delay {
            tokio::time::sleep(delay).await;
        }

        self.fetch_count.fetch_add(1, Ordering::Relaxed);

        if self.simulate_changes {
            self.apply_simulated_changes();
        }

        let mut state = self.state.read().unwrap().clone();
        state.last_updated = Utc::now();
        Ok(state)
    }

    fn name(&self) -> &str {
        "mock"
    }

    async fn is_available(&self) -> bool {
        true
    }
}

/// Create a sample 3-node cluster for testing.
pub fn create_sample_cluster() -> ClusterState {
    let mut state = ClusterState::empty();

    state.name = "sample-cluster".to_string();
    state.stack = "corosync".to_string();
    state.version = "2.1.5".to_string();
    state.quorum = true;
    state.expected_nodes = 3;
    state.dc_node = Some("node1".to_string());

    // Create nodes
    state.nodes = vec![
        create_node("1", "node1", NodeStatus::Online, true, 3),
        create_node("2", "node2", NodeStatus::Online, false, 2),
        create_node("3", "node3", NodeStatus::Online, false, 1),
    ];

    // Create resources
    state.resources = vec![
        create_resource("virtual-ip", ResourceClass::Ocf, ResourceStatus::Started, Some("node1")),
        create_resource("webserver", ResourceClass::Systemd, ResourceStatus::Started, Some("node1")),
        create_resource("database", ResourceClass::Ocf, ResourceStatus::Started, Some("node2")),
        create_resource("cache", ResourceClass::Ocf, ResourceStatus::Started, Some("node2")),
        create_resource("monitoring", ResourceClass::Systemd, ResourceStatus::Started, Some("node3")),
        create_resource("backup", ResourceClass::Ocf, ResourceStatus::Stopped, None),
    ];

    recalculate_summary(&mut state);
    state.last_updated = Utc::now();

    state
}

/// Create a sample node.
fn create_node(id: &str, name: &str, status: NodeStatus, is_dc: bool, resources: u32) -> Node {
    let mut node = Node::new(id, name);
    node.status = status;
    node.is_dc = is_dc;
    node.online = status == NodeStatus::Online;
    node.resources_running = resources;
    node.uptime = Some(Duration::from_secs(86400 * 7 + 3600 * 5 + 60 * 30)); // 7d 5h 30m
    node
}

/// Create a sample resource.
fn create_resource(
    id: &str,
    class: ResourceClass,
    status: ResourceStatus,
    running_on: Option<&str>,
) -> Resource {
    let mut resource = Resource::new(id);
    resource.resource_class = class;
    resource.status = status;
    resource.active = status == ResourceStatus::Started;
    resource.running_on = running_on.map(String::from);
    resource.managed = true;
    resource.nodes_running_on = if running_on.is_some() { 1 } else { 0 };
    resource.role = status.as_str().to_string();
    resource
}

/// Recalculate the cluster summary statistics.
fn recalculate_summary(state: &mut ClusterState) {
    let summary = &mut state.summary;

    summary.nodes_total = state.nodes.len() as u32;
    summary.nodes_online = state
        .nodes
        .iter()
        .filter(|n| n.status == NodeStatus::Online)
        .count() as u32;
    summary.nodes_offline = state
        .nodes
        .iter()
        .filter(|n| n.status == NodeStatus::Offline)
        .count() as u32;
    summary.nodes_standby = state
        .nodes
        .iter()
        .filter(|n| n.status == NodeStatus::Standby)
        .count() as u32;
    summary.nodes_maintenance = state
        .nodes
        .iter()
        .filter(|n| n.status == NodeStatus::Maintenance)
        .count() as u32;

    summary.resources_total = state.resources.len() as u32;
    summary.resources_running = state
        .resources
        .iter()
        .filter(|r| r.status == ResourceStatus::Started || r.status == ResourceStatus::Master)
        .count() as u32;
    summary.resources_stopped = state
        .resources
        .iter()
        .filter(|r| r.status == ResourceStatus::Stopped)
        .count() as u32;
    summary.resources_failed = state.resources.iter().filter(|r| r.failed).count() as u32;
    summary.resources_disabled = state.resources.iter().filter(|r| !r.managed).count() as u32;
}

/// Create a cluster in a degraded state (for testing alerts).
pub fn create_degraded_cluster() -> ClusterState {
    let mut state = create_sample_cluster();
    state.name = "degraded-cluster".to_string();

    // Make one node offline
    if let Some(node) = state.nodes.iter_mut().find(|n| n.name == "node3") {
        node.status = NodeStatus::Offline;
        node.online = false;
        node.resources_running = 0;
    }

    // Make one resource failed
    if let Some(resource) = state.resources.iter_mut().find(|r| r.id == "database") {
        resource.failed = true;
        resource.status = ResourceStatus::Failed;
        resource.failure_count = 3;
        resource.last_failure = Some(Utc::now());
    }

    recalculate_summary(&mut state);
    state
}

/// Create a cluster without quorum (for testing critical states).
pub fn create_no_quorum_cluster() -> ClusterState {
    let mut state = ClusterState::empty();
    state.name = "no-quorum-cluster".to_string();
    state.quorum = false;
    state.stack = "corosync".to_string();
    state.expected_nodes = 3;

    // Only one node online
    state.nodes = vec![
        create_node("1", "node1", NodeStatus::Online, true, 0),
        create_node("2", "node2", NodeStatus::Offline, false, 0),
        create_node("3", "node3", NodeStatus::Offline, false, 0),
    ];

    state.dc_node = Some("node1".to_string());
    recalculate_summary(&mut state);
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_data_source_fetch() {
        let source = MockDataSource::sample_cluster();
        let state = source.fetch().await.unwrap();

        assert_eq!(state.name, "sample-cluster");
        assert!(state.quorum);
        assert_eq!(state.nodes.len(), 3);
        assert_eq!(state.resources.len(), 6);
    }

    #[tokio::test]
    async fn test_mock_data_source_is_available() {
        let source = MockDataSource::sample_cluster();
        assert!(source.is_available().await);
    }

    #[tokio::test]
    async fn test_simulate_node_offline() {
        let source = MockDataSource::sample_cluster();

        source.simulate_node_offline("node2");

        let state = source.fetch().await.unwrap();
        let node = state.get_node("node2").unwrap();
        assert_eq!(node.status, NodeStatus::Offline);
    }

    #[tokio::test]
    async fn test_simulate_resource_failure() {
        let source = MockDataSource::sample_cluster();

        source.simulate_resource_failure("database");

        let state = source.fetch().await.unwrap();
        let resource = state.get_resource("database").unwrap();
        assert!(resource.failed);
        assert_eq!(resource.status, ResourceStatus::Failed);
    }

    #[tokio::test]
    async fn test_simulate_dc_change() {
        let source = MockDataSource::sample_cluster();

        source.simulate_dc_change("node2");

        let state = source.fetch().await.unwrap();
        assert_eq!(state.dc_node, Some("node2".to_string()));

        let old_dc = state.get_node("node1").unwrap();
        assert!(!old_dc.is_dc);

        let new_dc = state.get_node("node2").unwrap();
        assert!(new_dc.is_dc);
    }

    #[test]
    fn test_create_degraded_cluster() {
        let state = create_degraded_cluster();

        assert_eq!(state.summary.nodes_offline, 1);
        assert_eq!(state.summary.resources_failed, 1);
    }

    #[test]
    fn test_create_no_quorum_cluster() {
        let state = create_no_quorum_cluster();

        assert!(!state.quorum);
        assert_eq!(state.summary.nodes_offline, 2);
    }

    #[tokio::test]
    async fn test_simulated_changes() {
        let source = MockDataSource::sample_cluster().with_simulated_changes();

        // Fetch multiple times to trigger changes
        for _ in 0..10 {
            let _ = source.fetch().await.unwrap();
        }

        // State should have been modified
        // (specific changes depend on implementation)
    }

    #[test]
    fn test_sample_cluster_summary() {
        let state = create_sample_cluster();

        assert_eq!(state.summary.nodes_total, 3);
        assert_eq!(state.summary.nodes_online, 3);
        assert_eq!(state.summary.resources_total, 6);
        assert_eq!(state.summary.resources_running, 5);
        assert_eq!(state.summary.resources_stopped, 1);
    }
}