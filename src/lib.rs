//! GitGix - A Git facade over the gix (Gitoxide) library
//!
//! This library provides an async-first Git service layer with comprehensive
//! operation support using the modern gix crate. Each Git operation is
//! implemented in its own module with builder patterns for ergonomic usage.

use std::path::PathBuf;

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

/// Strong-typed repository wrapper used throughout the service.
#[derive(Debug, Clone)]
pub struct RepoHandle {
    path: PathBuf,
}

impl RepoHandle {
    /// Create from an existing `gix::Repository`.
    #[inline]
    pub fn new(inner: gix::Repository) -> Self {
        Self {
            path: inner.git_dir().to_path_buf(),
        }
    }

    /// Create from a repository path.
    #[inline]
    pub fn from_path<P: Into<PathBuf>>(path: P) -> Self {
        Self { path: path.into() }
    }

    /// Access the underlying `gix::Repository`.
    #[inline]
    pub fn raw(&self) -> Result<gix::Repository, GitError> {
        gix::open(&self.path).map_err(GitError::from)
    }

    /// Get the repository path
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Check if this is a valid Git repository
    pub fn is_repository(&self) -> bool {
        gix::open(&self.path).is_ok()
    }

    /// Check if this is a bare repository
    pub fn is_bare(&self) -> bool {
        if let Ok(repo) = gix::open(&self.path) {
            repo.workdir().is_none()
        } else {
            false
        }
    }

    /// Get HEAD commit ID
    pub fn head_id(&self) -> GitResult<String> {
        let repo = self.raw()?;
        let head = repo.head().map_err(|e| GitError::Gix(Box::new(e)))?;

        Ok(head
            .id()
            .map(|id| id.to_string())
            .unwrap_or_else(|| "unknown".to_string()))
    }

    /// List all remote names
    pub fn remote_names(&self) -> GitResult<Vec<String>> {
        let repo = self.raw()?;
        let remotes: Vec<String> = repo
            .remote_names()
            .into_iter()
            .map(|name| name.to_string())
            .collect();

        Ok(remotes)
    }

    /// Parse a revision specification using rev_parse_single
    pub fn parse_revision(&self, spec: &str) -> GitResult<gix::ObjectId> {
        let repo = self.raw()?;
        use gix::bstr::ByteSlice;
        let object = repo
            .rev_parse_single(spec.as_bytes().as_bstr())
            .map_err(|e| GitError::Parse(format!("Invalid revision spec '{}': {}", spec, e)))?;

        Ok(object.detach())
    }

    /// Get repository information
    pub fn info(&self) -> GitResult<RepositoryInfo> {
        let gix_repo = self.raw()?;
        
        Ok(RepositoryInfo {
            path: self.path().to_path_buf(),
            is_bare: gix_repo.is_bare(),
            git_dir: gix_repo.git_dir().to_path_buf(),
            work_dir: gix_repo.workdir().map(|p| p.to_path_buf()),
        })
    }

    /// Get configuration snapshot
    pub fn config(&self) -> GitResult<String> {
        let repo = self.raw()?;
        let config = repo.config_snapshot();

        // Get some basic config info
        let user_name = config
            .string("user.name")
            .map(|s| s.to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let user_email = config
            .string("user.email")
            .map(|s| s.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        Ok(format!("User: {} <{}>", user_name, user_email))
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
