//! Traits defining abstractions for cluster data sources.
//!
//! These traits allow different implementations (crm_mon, CIB direct, mock)
//! to be used interchangeably, facilitating testing and flexibility.

use crate::{ClusterState, Result};

/// Trait for fetching cluster state from various sources.
///
/// Implementations can include:
/// - `CrmMonDataSource`: Parses output from `crm_mon --output-as=xml`
/// - `CibDataSource`: Directly parses the CIB XML file
/// - `MockDataSource`: Returns predefined states for testing
pub trait ClusterDataSource: Send + Sync {
    /// Fetch the current cluster state.
    ///
    /// This method should be safe to call repeatedly and should
    /// return a consistent snapshot of the cluster state.
    fn fetch(&self) -> impl std::future::Future<Output = Result<ClusterState>> + Send;

    /// Get the name of this data source for logging/debugging.
    fn name(&self) -> &str;

    /// Check if this data source is available and operational.
    fn is_available(&self) -> impl std::future::Future<Output = bool> + Send;
}

/// Configuration options for data sources.
#[derive(Debug, Clone)]
pub struct DataSourceConfig {
    /// Path to crm_mon binary (default: "crm_mon").
    pub crm_mon_path: String,

    /// Arguments to pass to crm_mon.
    pub crm_mon_args: Vec<String>,

    /// Path to CIB file (default: /var/lib/pacemaker/cib/cib.xml).
    pub cib_path: String,

    /// Timeout for data source operations in milliseconds.
    pub timeout_ms: u64,

    /// Whether to use sudo for privileged operations.
    pub use_sudo: bool,
}

impl Default for DataSourceConfig {
    fn default() -> Self {
        Self {
            crm_mon_path: "crm_mon".to_string(),
            crm_mon_args: vec![
                "--output-as=xml".to_string(),
                "--inactive".to_string(),
                "--one-shot".to_string(),
            ],
            cib_path: "/var/lib/pacemaker/cib/cib.xml".to_string(),
            timeout_ms: 5000,
            use_sudo: false,
        }
    }
}

impl DataSourceConfig {
    /// Create a new config with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the crm_mon binary path.
    pub fn with_crm_mon_path(mut self, path: impl Into<String>) -> Self {
        self.crm_mon_path = path.into();
        self
    }

    /// Set whether to use sudo.
    pub fn with_sudo(mut self, use_sudo: bool) -> Self {
        self.use_sudo = use_sudo;
        self
    }

    /// Set the operation timeout.
    pub fn with_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms;
        self
    }

    /// Set the CIB file path.
    pub fn with_cib_path(mut self, path: impl Into<String>) -> Self {
        self.cib_path = path.into();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = DataSourceConfig::default();
        assert_eq!(config.crm_mon_path, "crm_mon");
        assert!(!config.use_sudo);
        assert_eq!(config.timeout_ms, 5000);
    }

    #[test]
    fn test_config_builder() {
        let config = DataSourceConfig::new()
            .with_crm_mon_path("/usr/sbin/crm_mon")
            .with_sudo(true)
            .with_timeout_ms(10000);

        assert_eq!(config.crm_mon_path, "/usr/sbin/crm_mon");
        assert!(config.use_sudo);
        assert_eq!(config.timeout_ms, 10000);
    }
}