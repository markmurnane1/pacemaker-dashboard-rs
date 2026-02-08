//! Core domain models representing Pacemaker cluster state.
//!
//! These types are designed to be:
//! - Serialization-friendly (via serde)
//! - Comparable for efficient diffing
//! - Comprehensive enough to represent all relevant cluster state

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

/// Complete state of a Pacemaker cluster at a point in time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterState {
    /// Cluster name (from configuration).
    pub name: String,

    /// Name of the Designated Coordinator (DC/leader) node.
    pub dc_node: Option<String>,

    /// Whether the cluster has quorum.
    pub quorum: bool,

    /// Number of configured nodes expected in the cluster.
    pub expected_nodes: u32,

    /// Cluster stack in use (e.g., "corosync").
    pub stack: String,

    /// Pacemaker version string.
    pub version: String,

    /// All nodes in the cluster.
    pub nodes: Vec<Node>,

    /// All resources configured in the cluster.
    pub resources: Vec<Resource>,

    /// Resource constraints (location, colocation, ordering).
    pub constraints: Vec<Constraint>,

    /// Summary statistics for quick overview.
    pub summary: ClusterSummary,

    /// Timestamp when this state was captured.
    pub last_updated: DateTime<Utc>,
}

impl ClusterState {
    /// Create a new empty cluster state.
    pub fn empty() -> Self {
        Self {
            name: String::new(),
            dc_node: None,
            quorum: false,
            expected_nodes: 0,
            stack: String::new(),
            version: String::new(),
            nodes: Vec::new(),
            resources: Vec::new(),
            constraints: Vec::new(),
            summary: ClusterSummary::default(),
            last_updated: Utc::now(),
        }
    }

    /// Get a node by its name.
    pub fn get_node(&self, name: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.name == name)
    }

    /// Get a resource by its ID.
    pub fn get_resource(&self, id: &str) -> Option<&Resource> {
        self.resources.iter().find(|r| r.id == id)
    }

    /// Get the DC (leader) node if one exists.
    pub fn get_dc_node(&self) -> Option<&Node> {
        self.dc_node.as_ref().and_then(|dc| self.get_node(dc))
    }

    /// Count nodes by status.
    pub fn count_nodes_by_status(&self, status: NodeStatus) -> usize {
        self.nodes.iter().filter(|n| n.status == status).count()
    }

    /// Get all resources running on a specific node.
    pub fn resources_on_node(&self, node_name: &str) -> Vec<&Resource> {
        self.resources
            .iter()
            .filter(|r| r.running_on.as_deref() == Some(node_name))
            .collect()
    }

    /// Check if the cluster is healthy (has quorum and DC).
    pub fn is_healthy(&self) -> bool {
        self.quorum && self.dc_node.is_some() && self.summary.nodes_offline == 0
    }
}

/// Summary statistics for quick cluster overview.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ClusterSummary {
    /// Total number of nodes.
    pub nodes_total: u32,
    /// Number of online nodes.
    pub nodes_online: u32,
    /// Number of offline nodes.
    pub nodes_offline: u32,
    /// Number of nodes in standby.
    pub nodes_standby: u32,
    /// Number of nodes in maintenance mode.
    pub nodes_maintenance: u32,

    /// Total number of resources.
    pub resources_total: u32,
    /// Number of running resources.
    pub resources_running: u32,
    /// Number of stopped resources.
    pub resources_stopped: u32,
    /// Number of failed resources.
    pub resources_failed: u32,
    /// Number of disabled resources.
    pub resources_disabled: u32,
}

/// A node in the Pacemaker cluster.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Unique node identifier.
    pub id: String,

    /// Human-readable node name.
    pub name: String,

    /// Current node status.
    pub status: NodeStatus,

    /// Whether this node is the Designated Coordinator (leader).
    pub is_dc: bool,

    /// Whether the node is in maintenance mode.
    pub maintenance: bool,

    /// Whether the node is in standby mode.
    pub standby: bool,

    /// Whether the node is marked as unclean (requires fencing).
    pub unclean: bool,

    /// Whether the node is currently being shut down.
    pub shutdown: bool,

    /// Number of resources currently running on this node.
    pub resources_running: u32,

    /// Node type (member, ping, remote).
    pub node_type: String,

    /// Expected state (member, down).
    pub expected: String,

    /// Whether the node is online according to cluster membership.
    pub online: bool,

    /// Custom node attributes.
    pub attributes: HashMap<String, String>,

    /// Node uptime if available (tracked externally).
    #[serde(with = "option_duration_serde")]
    pub uptime: Option<Duration>,

    /// Timestamp of last status change.
    pub last_status_change: Option<DateTime<Utc>>,
}

impl Node {
    /// Create a new node with the given ID and name.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            status: NodeStatus::Offline,
            is_dc: false,
            maintenance: false,
            standby: false,
            unclean: false,
            shutdown: false,
            resources_running: 0,
            node_type: "member".to_string(),
            expected: "member".to_string(),
            online: false,
            attributes: HashMap::new(),
            uptime: None,
            last_status_change: None,
        }
    }

    /// Check if the node is available to run resources.
    pub fn is_available(&self) -> bool {
        self.status == NodeStatus::Online && !self.maintenance && !self.standby
    }
}

/// Node status in the cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeStatus {
    /// Node is online and participating in the cluster.
    Online,
    /// Node is offline (not reachable).
    Offline,
    /// Node is in standby mode (not running resources).
    Standby,
    /// Node is in maintenance mode.
    Maintenance,
    /// Node state is unclean (may need fencing).
    Unclean,
    /// Node is in the process of joining or pending.
    Pending,
    /// Node is shutting down.
    Shutdown,
}

impl NodeStatus {
    /// Get a human-readable display string for the status.
    pub fn as_str(&self) -> &'static str {
        match self {
            NodeStatus::Online => "Online",
            NodeStatus::Offline => "Offline",
            NodeStatus::Standby => "Standby",
            NodeStatus::Maintenance => "Maintenance",
            NodeStatus::Unclean => "Unclean",
            NodeStatus::Pending => "Pending",
            NodeStatus::Shutdown => "Shutdown",
        }
    }

    /// Get the status color for TUI display (as an RGB tuple hint).
    pub fn color_hint(&self) -> (u8, u8, u8) {
        match self {
            NodeStatus::Online => (0, 200, 0),       // Green
            NodeStatus::Offline => (200, 0, 0),     // Red
            NodeStatus::Standby => (200, 200, 0),   // Yellow
            NodeStatus::Maintenance => (100, 100, 200), // Blue
            NodeStatus::Unclean => (255, 100, 0),   // Orange
            NodeStatus::Pending => (150, 150, 150), // Gray
            NodeStatus::Shutdown => (150, 100, 100), // Muted red
        }
    }
}

impl std::fmt::Display for NodeStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// A resource managed by Pacemaker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resource {
    /// Unique resource identifier.
    pub id: String,

    /// Resource agent class (ocf, systemd, lsb, etc.).
    pub resource_class: ResourceClass,

    /// Resource type/agent name.
    pub resource_type: ResourceType,

    /// Current resource status.
    pub status: ResourceStatus,

    /// Node the resource is running on (if any).
    pub running_on: Option<String>,

    /// Target role (Started, Stopped, Master, Slave).
    pub target_role: Option<String>,

    /// Current role (Started, Stopped, Master, Slave).
    pub role: String,

    /// Whether the resource has failed.
    pub failed: bool,

    /// Whether the resource is active.
    pub active: bool,

    /// Whether the resource is orphaned (not in config).
    pub orphaned: bool,

    /// Whether the resource is managed by the cluster.
    pub managed: bool,

    /// Whether the resource is blocked from operations.
    pub blocked: bool,

    /// Number of times this resource has failed.
    pub failure_count: u32,

    /// Timestamp of last failure (if any).
    pub last_failure: Option<DateTime<Utc>>,

    /// Number of nodes this resource is running on (for clones).
    pub nodes_running_on: u32,

    /// Resource group membership (if part of a group).
    pub group: Option<String>,
}

impl Resource {
    /// Create a new resource with the given ID.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            resource_class: ResourceClass::Ocf,
            resource_type: ResourceType::Primitive,
            status: ResourceStatus::Stopped,
            running_on: None,
            target_role: None,
            role: "Stopped".to_string(),
            failed: false,
            active: false,
            orphaned: false,
            managed: true,
            blocked: false,
            failure_count: 0,
            last_failure: None,
            nodes_running_on: 0,
            group: None,
        }
    }

    /// Check if the resource is in a healthy state.
    pub fn is_healthy(&self) -> bool {
        !self.failed && self.managed && !self.blocked
    }
}

/// Resource agent class.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceClass {
    /// Open Cluster Framework resource agent.
    Ocf,
    /// Systemd unit.
    Systemd,
    /// LSB init script.
    Lsb,
    /// Pacemaker internal service.
    Service,
    /// Stonith/fencing device.
    Stonith,
    /// Unknown class.
    Unknown(String),
}

impl ResourceClass {
    pub fn as_str(&self) -> &str {
        match self {
            ResourceClass::Ocf => "ocf",
            ResourceClass::Systemd => "systemd",
            ResourceClass::Lsb => "lsb",
            ResourceClass::Service => "service",
            ResourceClass::Stonith => "stonith",
            ResourceClass::Unknown(s) => s,
        }
    }
}

impl From<&str> for ResourceClass {
    fn from(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "ocf" => ResourceClass::Ocf,
            "systemd" => ResourceClass::Systemd,
            "lsb" => ResourceClass::Lsb,
            "service" => ResourceClass::Service,
            "stonith" => ResourceClass::Stonith,
            other => ResourceClass::Unknown(other.to_string()),
        }
    }
}

/// Resource type (primitive, clone, group, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceType {
    /// Single-instance primitive resource.
    Primitive,
    /// Cloned resource (runs on multiple nodes).
    Clone,
    /// Resource group.
    Group,
    /// Promotable clone (master/slave).
    Promotable,
    /// Bundle (container-based resource).
    Bundle,
}

impl ResourceType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ResourceType::Primitive => "primitive",
            ResourceType::Clone => "clone",
            ResourceType::Group => "group",
            ResourceType::Promotable => "promotable",
            ResourceType::Bundle => "bundle",
        }
    }
}

impl std::fmt::Display for ResourceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Resource operational status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceStatus {
    /// Resource is started and running.
    Started,
    /// Resource is stopped.
    Stopped,
    /// Resource is in master/primary role.
    Master,
    /// Resource is in slave/secondary role.
    Slave,
    /// Resource has failed.
    Failed,
    /// Resource is starting.
    Starting,
    /// Resource is stopping.
    Stopping,
    /// Resource is migrating to another node.
    Migrating,
    /// Resource status is unknown.
    Unknown,
}

impl ResourceStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ResourceStatus::Started => "Started",
            ResourceStatus::Stopped => "Stopped",
            ResourceStatus::Master => "Master",
            ResourceStatus::Slave => "Slave",
            ResourceStatus::Failed => "Failed",
            ResourceStatus::Starting => "Starting",
            ResourceStatus::Stopping => "Stopping",
            ResourceStatus::Migrating => "Migrating",
            ResourceStatus::Unknown => "Unknown",
        }
    }

    /// Get the status color for TUI display.
    pub fn color_hint(&self) -> (u8, u8, u8) {
        match self {
            ResourceStatus::Started => (0, 200, 0),     // Green
            ResourceStatus::Stopped => (150, 150, 150), // Gray
            ResourceStatus::Master => (0, 150, 200),    // Cyan
            ResourceStatus::Slave => (100, 150, 200),   // Light blue
            ResourceStatus::Failed => (200, 0, 0),      // Red
            ResourceStatus::Starting => (200, 200, 0),  // Yellow
            ResourceStatus::Stopping => (200, 150, 0),  // Orange
            ResourceStatus::Migrating => (150, 100, 200), // Purple
            ResourceStatus::Unknown => (100, 100, 100), // Dark gray
        }
    }
}

impl std::fmt::Display for ResourceStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Resource constraint types.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Constraint {
    /// Unique constraint identifier.
    pub id: String,
    /// Type of constraint.
    pub constraint_type: ConstraintType,
    /// Resource(s) affected by this constraint.
    pub resources: Vec<String>,
    /// Constraint score (for location constraints).
    pub score: Option<i32>,
    /// Target node (for location constraints).
    pub node: Option<String>,
}

/// Types of resource constraints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConstraintType {
    /// Location constraint (resource-to-node preference).
    Location,
    /// Colocation constraint (resources must/must-not be together).
    Colocation,
    /// Ordering constraint (resource start/stop order).
    Order,
    /// Ticket constraint (for multi-site clusters).
    Ticket,
}

// Custom serde for Option<Duration> since Duration doesn't implement Serialize
mod option_duration_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::Duration;

    #[derive(Serialize, Deserialize)]
    struct DurationHelper {
        secs: u64,
        nanos: u32,
    }

    pub fn serialize<S>(duration: &Option<Duration>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match duration {
            Some(d) => {
                let helper = DurationHelper {
                    secs: d.as_secs(),
                    nanos: d.subsec_nanos(),
                };
                Some(helper).serialize(serializer)
            }
            None => None::<DurationHelper>.serialize(serializer),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Duration>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let helper: Option<DurationHelper> = Option::deserialize(deserializer)?;
        Ok(helper.map(|h| Duration::new(h.secs, h.nanos)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cluster_state_empty() {
        let state = ClusterState::empty();
        assert!(!state.is_healthy());
        assert!(state.dc_node.is_none());
        assert!(state.nodes.is_empty());
    }

    #[test]
    fn test_node_availability() {
        let mut node = Node::new("1", "node1");
        node.status = NodeStatus::Online;
        assert!(node.is_available());

        node.maintenance = true;
        assert!(!node.is_available());

        node.maintenance = false;
        node.standby = true;
        assert!(!node.is_available());
    }

    #[test]
    fn test_resource_health() {
        let mut resource = Resource::new("test-rsc");
        assert!(resource.is_healthy());

        resource.failed = true;
        assert!(!resource.is_healthy());

        resource.failed = false;
        resource.managed = false;
        assert!(!resource.is_healthy());
    }

    #[test]
    fn test_node_status_display() {
        assert_eq!(NodeStatus::Online.to_string(), "Online");
        assert_eq!(NodeStatus::Offline.to_string(), "Offline");
        assert_eq!(NodeStatus::Maintenance.to_string(), "Maintenance");
    }

    #[test]
    fn test_cluster_state_get_node() {
        let mut state = ClusterState::empty();
        state.nodes.push(Node::new("1", "node1"));
        state.nodes.push(Node::new("2", "node2"));

        assert!(state.get_node("node1").is_some());
        assert!(state.get_node("node3").is_none());
    }

    #[test]
    fn test_resources_on_node() {
        let mut state = ClusterState::empty();
        
        let mut r1 = Resource::new("rsc1");
        r1.running_on = Some("node1".to_string());
        
        let mut r2 = Resource::new("rsc2");
        r2.running_on = Some("node1".to_string());
        
        let mut r3 = Resource::new("rsc3");
        r3.running_on = Some("node2".to_string());

        state.resources = vec![r1, r2, r3];

        let node1_resources = state.resources_on_node("node1");
        assert_eq!(node1_resources.len(), 2);
    }

    #[test]
    fn test_resource_class_from_str() {
        assert_eq!(ResourceClass::from("ocf"), ResourceClass::Ocf);
        assert_eq!(ResourceClass::from("OCF"), ResourceClass::Ocf);
        assert_eq!(ResourceClass::from("systemd"), ResourceClass::Systemd);
        assert_eq!(
            ResourceClass::from("custom"),
            ResourceClass::Unknown("custom".to_string())
        );
    }
}