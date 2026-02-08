//! Pacemaker Data - Data acquisition layer for cluster monitoring
//!
//! This crate provides implementations of the `ClusterDataSource` trait
//! for fetching cluster state from various sources:
//!
//! - `CrmMonDataSource`: Parses XML output from the `crm_mon` command
//! - `MockDataSource`: Provides predefined states for testing

pub mod crm_mon;
pub mod mock;
mod parser;

pub use crm_mon::CrmMonDataSource;
pub use mock::MockDataSource;
pub use pacemaker_core::traits::DataSourceConfig;