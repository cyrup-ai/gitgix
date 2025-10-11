//! GitGix - A Git facade over the gix (Gitoxide) library
//!
//! This library provides an async-first Git service layer with comprehensive
//! operation support using the modern gix crate. Each Git operation is
//! implemented in its own module with builder patterns for ergonomic usage.

use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use gix::hash::ObjectId;
use thiserror::Error;

// Async task module
pub mod async_task;

// Re-export async task types
pub use crate::async_task::{AsyncStream, AsyncTask};

// Import all operation modules
pub mod add;
pub mod branch;
pub mod checkout;
pub mod clone;
pub mod commit;
pub mod fetch;
pub mod log;
pub mod merge;
pub mod open;

// Re-export all operation functions
pub use add::{add, AddOpts};
pub use branch::{branch, BranchOpts};
pub use checkout::{checkout, CheckoutOpts};
pub use clone::{clone_repo, CloneOpts};
pub use commit::{commit, CommitOpts, Signature};
pub use fetch::{fetch, FetchOpts};
pub use log::{log, LogOpts};
pub use merge::{merge, MergeOpts, MergeOutcome};
pub use open::{
    discover_repo, init_bare_repo, init_repo, is_repository, open_repo, probe_repository,
    RepositoryInfo,
};

/// Error types for GitGix operations
#[derive(Debug, Error)]
pub enum GitError {
    #[error("Gix error: {0}")]
    Gix(#[from] Box<dyn std::error::Error + Send + Sync>),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Repository not found at path: {0}")]
    RepoNotFound(PathBuf),

    #[error("Remote `{0}` not found")]
    RemoteNotFound(String),

    #[error("Branch `{0}` not found")]
    BranchNotFound(String),

    #[error("Reference `{0}` not found")]
    ReferenceNotFound(String),

    #[error("Merge conflict: {0}")]
    MergeConflict(String),

    #[error("Unsupported operation: {0}")]
    Unsupported(&'static str),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Channel closed prematurely")]
    ChannelClosed,

    #[error("Operation aborted by user")]
    Aborted,
}

impl From<gix::open::Error> for GitError {
    fn from(e: gix::open::Error) -> Self {
        GitError::Gix(Box::new(e))
    }
}

impl From<gix::discover::Error> for GitError {
    fn from(e: gix::discover::Error) -> Self {
        GitError::Gix(Box::new(e))
    }
}

impl From<gix::init::Error> for GitError {
    fn from(e: gix::init::Error) -> Self {
        GitError::Gix(Box::new(e))
    }
}

impl From<gix::clone::Error> for GitError {
    fn from(e: gix::clone::Error) -> Self {
        GitError::Gix(Box::new(e))
    }
}

/// Convenience result alias.
pub type GitResult<T> = Result<T, GitError>;

/// Strong-typed repository wrapper with Arc-based sharing.
///
/// Wraps a single `gix::Repository` instance in `Arc` for zero-cost cloning.
/// The underlying gix::Repository is opened once and reused for all operations.
///
/// # Performance
///
/// Cloning this handle is cheap (atomic reference count increment).
/// Accessing the repository via `raw()` is zero-cost (direct reference).
///
/// # Thread Safety
///
/// The wrapped `gix::Repository` is `Send` but not `Sync`.
/// For multi-threaded access, convert to `ThreadSafeRepository` first.
#[derive(Debug, Clone)]
pub struct RepoHandle {
    inner: Arc<gix::Repository>,
}

impl RepoHandle {
    /// Create from an existing `gix::Repository`.
    ///
    /// The repository is wrapped in Arc for shared ownership.
    /// Cloning this RepoHandle is cheap (atomic reference count increment).
    ///
    /// # Example
    ///
    /// ```rust
    /// let repo = gix::open("/path/to/repo")?;
    /// let handle = RepoHandle::new(repo);
    /// let handle2 = handle.clone(); // Cheap!
    /// ```
    #[inline]
    pub fn new(inner: gix::Repository) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    /// Access the underlying `gix::Repository` with zero cost.
    ///
    /// Returns a reference to the Arc'd repository. No Result needed
    /// because the repository is already open and validated.
    ///
    /// # Example
    ///
    /// ```rust
    /// let head = handle.raw().head()?;
    /// let config = handle.raw().config_snapshot();
    /// ```
    #[inline]
    pub fn raw(&self) -> &gix::Repository {
        &self.inner
    }

    /// Clone the underlying repository for use in async tasks.
    ///
    /// Creates a cheap clone of the repository with shared refs and objects
    /// but with thread-local buffers cleared. This makes the cloned repository
    /// Send-safe for use in spawn_blocking.
    ///
    /// # Example
    ///
    /// ```rust
    /// let repo_clone = handle.clone_inner();
    /// tokio::task::spawn_blocking(move || {
    ///     // Use repo_clone safely in blocking task
    /// });
    /// ```
    #[inline]
    pub fn clone_inner(&self) -> gix::Repository {
        (*self.inner).clone()
    }
}

/// A unique commit identifier.
pub type CommitId = ObjectId;

/// Lightweight commit metadata for streaming logs.
#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub id: CommitId,
    pub author: Signature,
    pub summary: String,
    pub time: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_types() {
        let _error = GitError::Unsupported("test operation");
        let _error = GitError::Parse("test parse error".to_string());
        let _error = GitError::BranchNotFound("main".to_string());
    }

    #[test]
    fn test_repository_info() {
        let info = RepositoryInfo {
            path: PathBuf::from("/test"),
            is_bare: false,
            git_dir: PathBuf::from("/test/.git"),
            work_dir: Some(PathBuf::from("/test")),
        };

        assert_eq!(info.path, PathBuf::from("/test"));
        assert!(!info.is_bare);
        assert_eq!(info.git_dir, PathBuf::from("/test/.git"));
        assert_eq!(info.work_dir, Some(PathBuf::from("/test")));
    }

    #[test]
    fn test_log_opts_builder() {
        let opts = LogOpts::new().max_count(100).path("src/main.rs");

        assert_eq!(opts.max_count, Some(100));
        assert_eq!(opts.path, Some(PathBuf::from("src/main.rs")));
    }
}
