use std::path::PathBuf;
use thiserror::Error;

/// Unified error type for all `rustflix-core` operations.
#[derive(Debug, Error)]
pub enum FerrumError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Required tool not found: {0}")]
    ToolNotFound(String),

    #[error("Required tool '{tool_name}' is not installed. {hint}")]
    MissingTool { tool_name: String, hint: String },

    #[error("Failed to spawn process '{program}': {message}")]
    ProcessSpawn { program: String, message: String },

    #[error("Process '{program}' failed (exit code {code:?}): {stderr}")]
    ProcessFailed {
        program: String,
        code: Option<i32>,
        stderr: String,
    },

    #[error("FFprobe failed for '{path}': {message}")]
    ProbeFailed { path: PathBuf, message: String },

    #[error("Invalid video: {0}")]
    InvalidVideo(String),

    #[error("Invalid time value '{0}'")]
    InvalidTime(String),

    #[error("Invalid arguments: {0}")]
    InvalidArguments(String),

    #[error("Invalid settings: {0}")]
    InvalidSettings(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Queue lock error: {0}")]
    QueueLock(String),

    #[error("Operation cancelled")]
    Cancelled,

    #[error("Operation timed out after {0}s")]
    Timeout(u64),
}

pub type Result<T> = std::result::Result<T, FerrumError>;

impl From<serde_json::Error> for FerrumError {
    fn from(err: serde_json::Error) -> Self {
        Self::Serialization(err.to_string())
    }
}

impl From<serde_yaml::Error> for FerrumError {
    fn from(err: serde_yaml::Error) -> Self {
        Self::Serialization(err.to_string())
    }
}
