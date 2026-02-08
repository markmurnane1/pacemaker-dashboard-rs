//! Error types for the pacemaker-core crate.

use thiserror::Error;

/// Result type alias using the crate's Error type.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can occur when working with Pacemaker cluster data.
#[derive(Debug, Error)]
pub enum Error {
    /// Failed to parse XML data from crm_mon or CIB.
    #[error("XML parsing error: {0}")]
    XmlParse(String),

    /// Failed to execute crm_mon command.
    #[error("Command execution failed: {0}")]
    CommandExecution(String),

    /// Invalid or unexpected data format.
    #[error("Invalid data format: {0}")]
    InvalidFormat(String),

    /// Missing required field in parsed data.
    #[error("Missing required field: {0}")]
    MissingField(String),

    /// I/O error occurred.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Data source is unavailable.
    #[error("Data source unavailable: {0}")]
    Unavailable(String),

    /// Timeout waiting for data.
    #[error("Timeout: {0}")]
    Timeout(String),
}