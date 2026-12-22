//! Application errors for `agent-configs`.

/// Application-specific errors.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
  /// A config file could not be parsed by its format handler.
  #[error("{path}: parse error: {message}")]
  Parse {
    /// The file that failed to parse.
    path: String,
    /// What the format handler choked on.
    message: String,
  },

  /// A required path could not be resolved.
  #[error("Path error at {path}: {source}")]
  Path {
    /// The path that failed to resolve.
    path: String,
    /// Underlying I/O error.
    source: std::io::Error,
  },

  /// Input does not exist in the required form.
  #[error("{0}")]
  NotFound(String),

  /// `--against` was given but no matching backup file exists.
  #[error("{0}")]
  NoBackup(String),
}
