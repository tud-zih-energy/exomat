//! Custom Error and Result type definition

use thiserror::Error;

/// The return type used by the exomat library.
pub type Result<T> = core::result::Result<T, Error>;

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    IoError(#[from] std::io::Error),

    #[error(transparent)]
    RegexError(#[from] regex::Error),

    /// Occurs when the harness command failed to create files/directories.
    #[error("Cannot create {entry:?}: {reason:?}")]
    HarnessCreateError { entry: String, reason: String },

    /// Occurs when the harness command could not run an experiment.
    #[error("Encountered error while trying to run {experiment}: {err}")]
    HarnessRunError { experiment: String, err: String },

    #[error("Unable to summarize {experiment}: {err}")]
    SummaryError { experiment: String, err: String },

    #[error("Something went wrong in .env generation: {reason:?}")]
    EnvError { reason: String },

    /// Occurs when the make-table command could not generate CSV output.
    #[error("CSV conversion failed: {reason}")]
    CsvError { reason: String },

    #[error("Cannot generate autocompletion file: {err}")]
    CompletionError { err: String },

    /// Occurs when any Reader produces an error
    #[error("Cannot read {dir}: {reason:?}")]
    ReaderError { dir: String, reason: String },

    /// Occurs when any Writer produces an error
    #[error("Cannot write {dir}: {reason:?}")]
    WriterError { dir: String, reason: String },

    /// error from whitin dotenvy
    #[error("Error during environment file handling: {0}")]
    DotenvyError(#[from] dotenvy::Error),

    #[error("Error trying to determine exomat-related dir: {0}")]
    FindMarkerError(String),

    /// Something was empty that shouldn't be empty
    #[error("Value missing/empty, but must be given: {0}")]
    Empty(String),

    /// Index out of range
    #[error("Index out of range: index is {index} but limit is {limit}")]
    IndexOutOfRange { index: usize, limit: usize },

    /// tracing had a hiccup
    #[error("logging infrastructure failure: {0}")]
    LoggingError(String),

    #[error("Error in async runtime (tokio): {0:?}")]
    TokioError(std::io::Error),

    /// Error while joining a sub-task
    #[error("failure to join async task: {0}")]
    TokioJoinError(#[from] tokio::task::JoinError),

    /// error while loading something
    #[error("failed during loading: {0}")]
    LoadingError(String),
}
