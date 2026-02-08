//! crm_mon data source implementation.
//!
//! This module provides a `ClusterDataSource` implementation that executes
//! `crm_mon --output-as=xml` and parses the output.

use pacemaker_core::{ClusterDataSource, ClusterState, DataSourceConfig, Error, Result};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;
use tracing::{debug, error, info, instrument, warn};

use crate::parser::parse_crm_mon_xml;

/// Data source that fetches cluster state by executing crm_mon.
pub struct CrmMonDataSource {
    config: DataSourceConfig,
}

impl CrmMonDataSource {
    /// Create a new CrmMonDataSource with the given configuration.
    pub fn new(config: DataSourceConfig) -> Self {
        Self { config }
    }

    /// Create a new CrmMonDataSource with default configuration.
    pub fn with_defaults() -> Self {
        Self::new(DataSourceConfig::default())
    }

    /// Build the command to execute.
    fn build_command(&self) -> Command {
        let mut cmd = if self.config.use_sudo {
            let mut cmd = Command::new("sudo");
            cmd.arg(&self.config.crm_mon_path);
            cmd
        } else {
            Command::new(&self.config.crm_mon_path)
        };

        for arg in &self.config.crm_mon_args {
            cmd.arg(arg);
        }

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        cmd
    }

    /// Execute crm_mon and return its XML output.
    #[instrument(skip(self), fields(source = %self.name()))]
    async fn execute_crm_mon(&self) -> Result<String> {
        let mut cmd = self.build_command();
        let timeout_duration = Duration::from_millis(self.config.timeout_ms);

        debug!("Executing crm_mon with timeout {:?}", timeout_duration);

        let output = match timeout(timeout_duration, cmd.output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(e)) => {
                error!("Failed to execute crm_mon: {}", e);
                return Err(Error::CommandExecution(format!(
                    "Failed to execute crm_mon: {}",
                    e
                )));
            }
            Err(_) => {
                error!("crm_mon execution timed out");
                return Err(Error::Timeout(format!(
                    "crm_mon execution timed out after {}ms",
                    self.config.timeout_ms
                )));
            }
        };

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            error!("crm_mon exited with error: {}", stderr);
            return Err(Error::CommandExecution(format!(
                "crm_mon exited with status {}: {}",
                output.status, stderr
            )));
        }

        let stdout = String::from_utf8(output.stdout).map_err(|e| {
            Error::InvalidFormat(format!("crm_mon output is not valid UTF-8: {}", e))
        })?;

        if stdout.is_empty() {
            warn!("crm_mon returned empty output");
            return Err(Error::InvalidFormat("crm_mon returned empty output".into()));
        }

        debug!("crm_mon returned {} bytes of XML", stdout.len());
        Ok(stdout)
    }
}

impl ClusterDataSource for CrmMonDataSource {
    #[instrument(skip(self), fields(source = %self.name()))]
    async fn fetch(&self) -> Result<ClusterState> {
        let xml = self.execute_crm_mon().await?;
        let state = parse_crm_mon_xml(&xml)?;
        
        info!(
            "Fetched cluster state: {} nodes, {} resources, quorum={}",
            state.nodes.len(),
            state.resources.len(),
            state.quorum
        );
        
        Ok(state)
    }

    fn name(&self) -> &str {
        "crm_mon"
    }

    #[instrument(skip(self))]
    async fn is_available(&self) -> bool {
        // Check if crm_mon is executable
        let cmd = if self.config.use_sudo {
            "sudo"
        } else {
            &self.config.crm_mon_path
        };

        match Command::new("which").arg(cmd).output().await {
            Ok(output) => {
                let available = output.status.success();
                debug!("crm_mon availability check: {}", available);
                available
            }
            Err(e) => {
                warn!("Failed to check crm_mon availability: {}", e);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let source = CrmMonDataSource::with_defaults();
        assert_eq!(source.config.crm_mon_path, "crm_mon");
        assert!(!source.config.use_sudo);
    }

    #[test]
    fn test_custom_config() {
        let config = DataSourceConfig::new()
            .with_crm_mon_path("/usr/sbin/crm_mon")
            .with_sudo(true)
            .with_timeout_ms(10000);

        let source = CrmMonDataSource::new(config);
        assert_eq!(source.config.crm_mon_path, "/usr/sbin/crm_mon");
        assert!(source.config.use_sudo);
        assert_eq!(source.config.timeout_ms, 10000);
    }

    #[test]
    fn test_name() {
        let source = CrmMonDataSource::with_defaults();
        assert_eq!(source.name(), "crm_mon");
    }

    // Integration tests would require a real Pacemaker cluster
    // See tests/integration for those tests
}