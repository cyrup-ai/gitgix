//! GitGix - A Git facade over the gix (Gitoxide) library
//!
//! This library provides an async-first Git service layer with comprehensive
//! operation support using the modern gix crate. Each Git operation is
//! implemented in its own module with builder patterns for ergonomic usage.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use gix::hash::ObjectId;
use thiserror::Error;

// Module declarations
pub mod git;
pub mod github;
pub mod runtime;

// Re-export runtime types
pub use runtime::{AsyncStream, AsyncTask, EmitterBuilder};

// Re-export Git operations
pub use git::{
    add, branch, checkout, clone_repo, commit, fetch, log, merge,
    discover_repo, init_bare_repo, init_repo, is_repository, open_repo, probe_repository,
    AddOpts, BranchOpts, CheckoutOpts, CloneOpts, CommitOpts, FetchOpts, LogOpts,
    MergeOpts, MergeOutcome, RepositoryInfo, Signature,
};

// Re-export GitHub error types
pub use github::{GitHubError, GitHubResult};

// Re-export GitHub operations (with aliases to avoid conflicts)
pub use github::{
    // Issues
    add_issue_comment, create_issue, get_issue, get_issue_comments, list_issues,
    search_issues, update_issue,
    // Pull Requests
    add_pull_request_review_comment, create_pull_request, create_pull_request_review,
    get_pull_request_comments, get_pull_request_files, get_pull_request_reviews,
    get_pull_request_status, request_copilot_review, update_pull_request,
    // Repositories (with aliases)
    create_branch as create_github_branch,
    create_or_update_file, create_repository, fork_repository, get_file_contents,
    push_files as github_push_files,
    search_repositories,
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

/// Strong-typed repository wrapper with cheap cloning.
///
/// Wraps a single `gix::Repository` instance. Cloning this handle creates
/// a new repository instance that shares underlying data structures (refs, objects)
/// but has independent thread-local buffers, making it Send-safe.
///
/// # Performance
///
/// Cloning this handle is cheap - it shares the underlying ODB and refs database
/// but clears thread-local buffers. This is the design of gix::Repository itself.
///
/// # Thread Safety
///
/// The wrapped `gix::Repository` is `Send` but not `Sync`.
/// Each clone can be safely moved to a different thread.
#[derive(Debug, Clone)]
pub struct RepoHandle {
    inner: gix::Repository,
}

impl RepoHandle {
    /// Create from an existing `gix::Repository`.
    ///
    /// # Example
    ///
    /// ```rust
    /// let repo = gix::open("/path/to/repo")?;
    /// let handle = RepoHandle::new(repo);
    /// let handle2 = handle.clone(); // Cheap clone with shared data!
    /// ```
    #[inline]
    pub fn new(inner: gix::Repository) -> Self {
        Self { inner }
    }

    /// Access the underlying `gix::Repository` with zero cost.
    ///
    /// Returns a reference to the repository. No Result needed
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
    /// This is equivalent to cloning the RepoHandle itself, provided for
    /// API compatibility.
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
        self.inner.clone()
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
