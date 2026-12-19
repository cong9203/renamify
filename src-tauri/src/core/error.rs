//! Shared error types for Renamify core operations.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Validation failures for Windows filenames and prefixes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ValidationError {
    #[error("Filename or prefix cannot be empty or whitespace-only")]
    EmptyOrWhitespace,

    #[error("Contains forbidden Windows character: '{0}'")]
    ForbiddenCharacter(char),

    #[error("Contains ASCII control character: U+{0:04X}")]
    ControlCharacter(u32),

    #[error("Cannot end with a dot or space on Windows")]
    TrailingDotOrSpace,

    #[error("Uses reserved Windows device name: '{0}'")]
    ReservedDeviceName(String),

    #[error("Filename exceeds Windows component limit of {max} UTF-16 code units (got {actual})")]
    TooLong { max: usize, actual: usize },
}

/// Serializable IPC error payload returned by Tauri commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

/// Top-level errors produced by core scanning, validation, planning, execution, and persistence.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Path does not exist: {0}")]
    PathNotFound(String),

    #[error("Path is not a directory: {0}")]
    NotADirectory(String),

    #[error("Invalid path '{path}': {reason}")]
    InvalidPath { path: String, reason: String },

    #[error("Invalid prefix: {0}")]
    InvalidPrefix(#[from] ValidationError),

    #[error("Invalid strategy parameter: {0}")]
    InvalidStrategyParam(String),

    #[error("Another rename, undo, or recovery operation is already in progress")]
    OperationInProgress,

    #[error("There is no completed batch available to undo")]
    NothingToUndo,

    #[error("Unable to resolve application data directory: {0}")]
    DataDirUnavailable(String),

    #[error("Serialization error for '{path}': {message}")]
    Serialization { path: String, message: String },

    #[error("Background task failed: {0}")]
    TaskJoin(String),

    #[error("I/O error at '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

impl CoreError {
    /// Stable machine-readable error code for IPC consumers.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::PathNotFound(_) => "PATH_NOT_FOUND",
            Self::NotADirectory(_) => "NOT_A_DIRECTORY",
            Self::InvalidPath { .. } => "INVALID_PATH",
            Self::InvalidPrefix(_) => "INVALID_PREFIX",
            Self::InvalidStrategyParam(_) => "INVALID_STRATEGY_PARAM",
            Self::OperationInProgress => "OPERATION_IN_PROGRESS",
            Self::NothingToUndo => "NOTHING_TO_UNDO",
            Self::DataDirUnavailable(_) => "DATA_DIR_UNAVAILABLE",
            Self::Serialization { .. } => "SERIALIZATION_ERROR",
            Self::TaskJoin(_) => "TASK_JOIN_ERROR",
            Self::Io { .. } => "IO_ERROR",
        }
    }
}

impl Serialize for CoreError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        ErrorPayload {
            code: self.error_code().to_string(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}
