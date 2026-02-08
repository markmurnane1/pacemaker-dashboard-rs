//! Pacemaker Core - Domain types and traits for Pacemaker cluster monitoring
//!
//! This crate provides the foundational types and abstractions for representing
//! Pacemaker cluster state, including nodes, resources, and cluster-wide properties.

pub mod error;
pub mod events;
pub mod models;
pub mod traits;

pub use error::{Error, Result};
pub use events::{ClusterEvent, EventDetector, EventSeverity};
pub use models::{
    ClusterState, ClusterSummary, Constraint, ConstraintType, Node, NodeStatus, Resource,
    ResourceClass, ResourceStatus, ResourceType,
};
pub use traits::{ClusterDataSource, DataSourceConfig};