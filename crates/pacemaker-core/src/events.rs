//! Cluster event types for tracking state changes over time.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::models::{NodeStatus, ResourceStatus};

/// A cluster event representing a state change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterEvent {
    /// Unique event identifier.
    pub id: u64,

    /// Timestamp when the event occurred.
    pub timestamp: DateTime<Utc>,

    /// Severity level of the event.
    pub severity: EventSeverity,

    /// Category of the event.
    pub category: EventCategory,

    /// Human-readable event message.
    pub message: String,

    /// Node associated with the event (if applicable).
    pub node: Option<String>,

    /// Resource associated with the event (if applicable).
    pub resource: Option<String>,

    /// Additional details or context.
    pub details: Option<String>,
}

impl ClusterEvent {
    /// Create a new event with the given parameters.
    pub fn new(
        id: u64,
        severity: EventSeverity,
        category: EventCategory,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id,
            timestamp: Utc::now(),
            severity,
            category,
            message: message.into(),
            node: None,
            resource: None,
            details: None,
        }
    }

    /// Set the node associated with this event.
    pub fn with_node(mut self, node: impl Into<String>) -> Self {
        self.node = Some(node.into());
        self
    }

    /// Set the resource associated with this event.
    pub fn with_resource(mut self, resource: impl Into<String>) -> Self {
        self.resource = Some(resource.into());
        self
    }

    /// Set additional details for this event.
    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// Create an info-level event.
    pub fn info(id: u64, category: EventCategory, message: impl Into<String>) -> Self {
        Self::new(id, EventSeverity::Info, category, message)
    }

    /// Create a warning-level event.
    pub fn warning(id: u64, category: EventCategory, message: impl Into<String>) -> Self {
        Self::new(id, EventSeverity::Warning, category, message)
    }

    /// Create an error-level event.
    pub fn error(id: u64, category: EventCategory, message: impl Into<String>) -> Self {
        Self::new(id, EventSeverity::Error, category, message)
    }

    /// Create a critical-level event.
    pub fn critical(id: u64, category: EventCategory, message: impl Into<String>) -> Self {
        Self::new(id, EventSeverity::Critical, category, message)
    }
}

/// Event severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum EventSeverity {
    /// Informational event.
    Info,
    /// Warning that may require attention.
    Warning,
    /// Error that affects functionality.
    Error,
    /// Critical issue requiring immediate attention.
    Critical,
}

impl EventSeverity {
    /// Get a display string for the severity.
    pub fn as_str(&self) -> &'static str {
        match self {
            EventSeverity::Info => "INFO",
            EventSeverity::Warning => "WARN",
            EventSeverity::Error => "ERROR",
            EventSeverity::Critical => "CRITICAL",
        }
    }

    /// Get the color hint for TUI display.
    pub fn color_hint(&self) -> (u8, u8, u8) {
        match self {
            EventSeverity::Info => (100, 150, 200),   // Light blue
            EventSeverity::Warning => (200, 200, 0),  // Yellow
            EventSeverity::Error => (200, 50, 50),    // Red
            EventSeverity::Critical => (255, 0, 0),   // Bright red
        }
    }
}

impl std::fmt::Display for EventSeverity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Categories of cluster events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventCategory {
    /// Node-related events (online, offline, fencing).
    Node,
    /// Resource-related events (start, stop, fail, migrate).
    Resource,
    /// Quorum-related events.
    Quorum,
    /// DC (leader) election events.
    DcElection,
    /// Fencing/STONITH events.
    Fencing,
    /// Configuration changes.
    Configuration,
    /// Cluster membership changes.
    Membership,
    /// General cluster events.
    Cluster,
}

impl EventCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventCategory::Node => "Node",
            EventCategory::Resource => "Resource",
            EventCategory::Quorum => "Quorum",
            EventCategory::DcElection => "DC Election",
            EventCategory::Fencing => "Fencing",
            EventCategory::Configuration => "Config",
            EventCategory::Membership => "Membership",
            EventCategory::Cluster => "Cluster",
        }
    }
}

impl std::fmt::Display for EventCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Detects events by comparing two cluster states.
pub struct EventDetector {
    next_event_id: u64,
}

impl EventDetector {
    /// Create a new event detector.
    pub fn new() -> Self {
        Self { next_event_id: 1 }
    }

    /// Create a new event detector starting at a specific ID.
    pub fn with_starting_id(id: u64) -> Self {
        Self { next_event_id: id }
    }

    /// Detect events by comparing old and new cluster states.
    pub fn detect_changes(
        &mut self,
        old_state: &crate::ClusterState,
        new_state: &crate::ClusterState,
    ) -> Vec<ClusterEvent> {
        let mut events = Vec::new();

        // Detect quorum changes
        if old_state.quorum != new_state.quorum {
            let event = if new_state.quorum {
                ClusterEvent::info(
                    self.next_id(),
                    EventCategory::Quorum,
                    "Cluster gained quorum",
                )
            } else {
                ClusterEvent::critical(
                    self.next_id(),
                    EventCategory::Quorum,
                    "Cluster lost quorum",
                )
            };
            events.push(event);
        }

        // Detect DC changes
        if old_state.dc_node != new_state.dc_node {
            let message = match (&old_state.dc_node, &new_state.dc_node) {
                (None, Some(new_dc)) => format!("New DC elected: {}", new_dc),
                (Some(old_dc), Some(new_dc)) => {
                    format!("DC changed from {} to {}", old_dc, new_dc)
                }
                (Some(old_dc), None) => format!("DC {} lost", old_dc),
                (None, None) => unreachable!(),
            };

            let event = ClusterEvent::warning(self.next_id(), EventCategory::DcElection, message);
            events.push(event);
        }

        // Detect node status changes
        for new_node in &new_state.nodes {
            if let Some(old_node) = old_state.get_node(&new_node.name) {
                if old_node.status != new_node.status {
                    let event = self.create_node_status_event(old_node, new_node);
                    events.push(event);
                }
            } else {
                // New node added
                let event = ClusterEvent::info(
                    self.next_id(),
                    EventCategory::Node,
                    format!("Node {} joined the cluster", new_node.name),
                )
                .with_node(&new_node.name);
                events.push(event);
            }
        }

        // Detect removed nodes
        for old_node in &old_state.nodes {
            if new_state.get_node(&old_node.name).is_none() {
                let event = ClusterEvent::warning(
                    self.next_id(),
                    EventCategory::Node,
                    format!("Node {} left the cluster", old_node.name),
                )
                .with_node(&old_node.name);
                events.push(event);
            }
        }

        // Detect resource status changes
        for new_resource in &new_state.resources {
            if let Some(old_resource) = old_state.get_resource(&new_resource.id) {
                if old_resource.status != new_resource.status
                    || old_resource.running_on != new_resource.running_on
                    || old_resource.failed != new_resource.failed
                {
                    let event = self.create_resource_status_event(old_resource, new_resource);
                    events.push(event);
                }
            } else {
                // New resource added
                let event = ClusterEvent::info(
                    self.next_id(),
                    EventCategory::Resource,
                    format!("Resource {} added to configuration", new_resource.id),
                )
                .with_resource(&new_resource.id);
                events.push(event);
            }
        }

        events
    }

    fn next_id(&mut self) -> u64 {
        let id = self.next_event_id;
        self.next_event_id += 1;
        id
    }

    fn create_node_status_event(
        &mut self,
        old_node: &crate::Node,
        new_node: &crate::Node,
    ) -> ClusterEvent {
        let (severity, message) = match (old_node.status, new_node.status) {
            (_, NodeStatus::Online) => (
                EventSeverity::Info,
                format!("Node {} is now online", new_node.name),
            ),
            (_, NodeStatus::Offline) => (
                EventSeverity::Error,
                format!("Node {} went offline", new_node.name),
            ),
            (_, NodeStatus::Unclean) => (
                EventSeverity::Critical,
                format!("Node {} is unclean (may need fencing)", new_node.name),
            ),
            (_, NodeStatus::Standby) => (
                EventSeverity::Info,
                format!("Node {} entered standby mode", new_node.name),
            ),
            (_, NodeStatus::Maintenance) => (
                EventSeverity::Info,
                format!("Node {} entered maintenance mode", new_node.name),
            ),
            (old, new) => (
                EventSeverity::Warning,
                format!("Node {} status changed: {} -> {}", new_node.name, old, new),
            ),
        };

        ClusterEvent::new(self.next_id(), severity, EventCategory::Node, message)
            .with_node(&new_node.name)
    }

    fn create_resource_status_event(
        &mut self,
        old_resource: &crate::Resource,
        new_resource: &crate::Resource,
    ) -> ClusterEvent {
        // Handle failure first
        if !old_resource.failed && new_resource.failed {
            return ClusterEvent::error(
                self.next_id(),
                EventCategory::Resource,
                format!("Resource {} failed", new_resource.id),
            )
            .with_resource(&new_resource.id)
            .with_details(format!(
                "Node: {}",
                new_resource.running_on.as_deref().unwrap_or("unknown")
            ));
        }

        // Handle migration
        if old_resource.running_on != new_resource.running_on {
            let message = match (&old_resource.running_on, &new_resource.running_on) {
                (Some(old), Some(new)) => {
                    format!("Resource {} migrated from {} to {}", new_resource.id, old, new)
                }
                (None, Some(new)) => {
                    format!("Resource {} started on {}", new_resource.id, new)
                }
                (Some(old), None) => {
                    format!("Resource {} stopped on {}", new_resource.id, old)
                }
                (None, None) => format!("Resource {} status changed", new_resource.id),
            };

            return ClusterEvent::info(self.next_id(), EventCategory::Resource, message)
                .with_resource(&new_resource.id);
        }

        // Handle other status changes
        let message = format!(
            "Resource {} status: {} -> {}",
            new_resource.id, old_resource.status, new_resource.status
        );

        let severity = match new_resource.status {
            ResourceStatus::Failed => EventSeverity::Error,
            ResourceStatus::Stopped => EventSeverity::Warning,
            ResourceStatus::Started => EventSeverity::Info,
            _ => EventSeverity::Info,
        };

        ClusterEvent::new(self.next_id(), severity, EventCategory::Resource, message)
            .with_resource(&new_resource.id)
    }
}

impl Default for EventDetector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClusterState, Node, Resource};

    #[test]
    fn test_event_creation() {
        let event = ClusterEvent::info(1, EventCategory::Node, "Test message")
            .with_node("node1")
            .with_resource("rsc1")
            .with_details("Extra info");

        assert_eq!(event.id, 1);
        assert_eq!(event.severity, EventSeverity::Info);
        assert_eq!(event.node, Some("node1".to_string()));
        assert_eq!(event.resource, Some("rsc1".to_string()));
    }

    #[test]
    fn test_severity_ordering() {
        assert!(EventSeverity::Info < EventSeverity::Warning);
        assert!(EventSeverity::Warning < EventSeverity::Error);
        assert!(EventSeverity::Error < EventSeverity::Critical);
    }

    #[test]
    fn test_detect_quorum_change() {
        let mut detector = EventDetector::new();

        let mut old_state = ClusterState::empty();
        old_state.quorum = true;

        let mut new_state = ClusterState::empty();
        new_state.quorum = false;

        let events = detector.detect_changes(&old_state, &new_state);

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].category, EventCategory::Quorum);
        assert_eq!(events[0].severity, EventSeverity::Critical);
    }

    #[test]
    fn test_detect_dc_change() {
        let mut detector = EventDetector::new();

        let mut old_state = ClusterState::empty();
        old_state.dc_node = Some("node1".to_string());

        let mut new_state = ClusterState::empty();
        new_state.dc_node = Some("node2".to_string());

        let events = detector.detect_changes(&old_state, &new_state);

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].category, EventCategory::DcElection);
        assert!(events[0].message.contains("node1"));
        assert!(events[0].message.contains("node2"));
    }

    #[test]
    fn test_detect_node_offline() {
        let mut detector = EventDetector::new();

        let mut old_state = ClusterState::empty();
        let mut old_node = Node::new("1", "node1");
        old_node.status = NodeStatus::Online;
        old_state.nodes.push(old_node);

        let mut new_state = ClusterState::empty();
        let mut new_node = Node::new("1", "node1");
        new_node.status = NodeStatus::Offline;
        new_state.nodes.push(new_node);

        let events = detector.detect_changes(&old_state, &new_state);

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].category, EventCategory::Node);
        assert_eq!(events[0].severity, EventSeverity::Error);
    }

    #[test]
    fn test_detect_resource_failure() {
        let mut detector = EventDetector::new();

        let mut old_state = ClusterState::empty();
        let old_resource = Resource::new("rsc1");
        old_state.resources.push(old_resource);

        let mut new_state = ClusterState::empty();
        let mut new_resource = Resource::new("rsc1");
        new_resource.failed = true;
        new_state.resources.push(new_resource);

        let events = detector.detect_changes(&old_state, &new_state);

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].category, EventCategory::Resource);
        assert_eq!(events[0].severity, EventSeverity::Error);
    }
}