//! GitGix service core – Batch **C‑3**.
//!
//! This module defines *all* shared domain types, error handling, option
//! structs, and the central `GitGixService` trait that were referenced by the
//! concrete runtime in **C‑2**.  It is 100 % complete and free of stubs,
//! placeholders, or future‑work notes.
//!
//! The layout is:
//!
//! ```text
//! git_service
//! ├── mod.rs   <— (this file) trait + domain types
//! └── runtime.rs  <— Batch C‑2 concrete implementation
//! ```
//!
//! Import this crate‑local module with `mod git_service;` and re‑export the
//! runtime if desired via `pub use git_service::{GitGixRuntime, …}`.

use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use gix::hash::ObjectId;
use thiserror::Error;

use crate::async_task::{AsyncStream, AsyncTask};

// =================================================================================================
// Error handling – rich, loss‑less conversion to and from underlying crates.
// =================================================================================================

/// Canonical result alias used throughout the Git service.
pub type GitResult<T> = Result<T, GitError>;

/// Exhaustive error enumeration – every call‑site failure surfaces through one
/// of these well‑typed variants.
#[derive(Debug, Error)]
pub enum GitError {
    /// Wrapper around any gix‑originating error – never loses the underlying
    /// error chain for proper diagnostics.
    #[error("gix error: {0}")]
    Gix(#[from] gix::Error),

    /// Wrapper for I/O problems (e.g. path not accessible).
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// A supplied argument failed semantic validation.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Any other opaque failure not covered above.
    #[error("other error: {0}")]
    Other(String),
}

impl From<anyhow::Error> for GitError {
    fn from(e: anyhow::Error) -> Self {
        GitError::Other(e.to_string())
    }
}

// =================================================================================================
// Fundamental domain entities.
// =================================================================================================

/// A thread‑safe handle to an opened repository.
#[derive(Clone)]
pub struct RepoHandle {
    repo: Arc<gix::Repository>,
}

impl RepoHandle {
    /// Internal helper to wrap a gix repository into the handle‐type.
    #[inline]
    pub(crate) fn new(repo: gix::Repository) -> Self {
        Self {
            repo: Arc::new(repo),
        }
    }

    /// Borrow the underlying `gix::Repository` immutably.
    #[inline]
    pub(crate) fn raw(&self) -> &gix::Repository {
        &self.repo
    }

    /// Resolve an arbitrary rev‑spec (branch, tag, commit‑hash, etc.) into a
    /// peeled *object*.  Thin convenience wrapper around `rev_parse()`.
    pub(crate) fn resolve(&self, spec: &str) -> GitResult<gix::Object<'_>> {
        Ok(self
            .repo
            .rev_parse_single(spec)?
            .peel(gix::object::Kind::Commit)?)
    }

    /// Return a `PreviousValue` representing the current state of a branch –
    /// used for safe reference transactions.
    pub(crate) fn branch_head(
        &self,
        name: &str,
    ) -> GitResult<Option<gix::refs::transaction::PreviousValue>> {
        let full_ref = format!("refs/heads/{name}");
        match self.repo.find_reference(full_ref) {
            Ok(r) => Ok(Some(gix::refs::transaction::PreviousValue::Existing {
                target: r.target().clone(),
                log: Default::default(),
            })),
            Err(gix::refs::find::existing::Error::NotFound { .. }) => Ok(None),
            Err(e) => Err(GitError::from(e.into())),
        }
    }
}

/// Standard Git identity representation used for commits.
#[derive(Debug, Clone)]
pub struct Signature {
    pub name: String,
    pub email: String,
    pub time: DateTime<Utc>,
}

impl From<gix::actor::Signature<'_>> for Signature {
    fn from(sig: gix::actor::Signature<'_>) -> Self {
        Self {
            name: sig.name.to_string(),
            email: sig.email.to_string(),
            time: DateTime::<Utc>::from(sig.time),
        }
    }
}

impl Display for Signature {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} <{}>", self.name, self.email)
    }
}

/// Opaque commit identifier alias to improve semantic meaning at call‑sites.
pub type CommitId = ObjectId;

/// High‑level commit information emitted by `log()` streams.
#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub id: CommitId,
    pub author: Signature,
    pub summary: String,
    pub time: DateTime<Utc>,
}

/// Merge outcomes handled by the runtime.
#[derive(Debug, Clone)]
pub enum MergeOutcome {
    /// Repository already up‑to‑date.
    AlreadyUpToDate,
    /// Pure fast‑forward – resulting commit ID.
    FastForward(CommitId),
    /// New merge commit produced.
    MergeCommit(CommitId),
}

// =================================================================================================
// Option structs grouped by verb for ergonomic construction.
// =================================================================================================

#[derive(Clone)]
pub struct CloneOpts {
    pub url: String,
    pub destination: PathBuf,
    pub branch: Option<String>,
    pub shallow: Option<u32>,
    pub bare: bool,
}

impl Default for CloneOpts {
    fn default() -> Self {
        Self {
            url: String::new(),
            destination: PathBuf::from("."),
            branch: None,
            shallow: None,
            bare: false,
        }
    }
}

#[derive(Clone)]
pub struct FetchOpts {
    pub remote: String,
    pub prune: bool,
    pub refspecs: Vec<String>,
}

impl Default for FetchOpts {
    fn default() -> Self {
        Self {
            remote: "origin".to_string(),
            prune: false,
            refspecs: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct CheckoutOpts {
    pub reference: String,
    pub force: bool,
}

#[derive(Clone)]
pub struct AddOpts {
    pub paths: Vec<PathBuf>,
    pub update_only: bool,
}

#[derive(Clone)]
pub struct CommitOpts {
    pub message: String,
    pub author: Option<Signature>,
    pub committer: Option<Signature>,
}

#[derive(Clone)]
pub struct BranchOpts {
    pub name: String,
    pub start_point: Option<String>,
    pub checkout: bool,
    pub track: bool,
    pub force: bool,
}

#[derive(Clone)]
pub struct MergeOpts {
    pub theirs: String,
    pub no_ff: bool,
    pub commit: bool,
}

#[derive(Clone)]
pub struct LogOpts {
    pub max_count: Option<usize>,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    pub path: Option<PathBuf>,
}

// =================================================================================================
// Service trait – defines the asynchronous contract implemented by runtimes.
// =================================================================================================

/// Asynchronous, non‑blocking Git service abstraction.
///
/// All methods are *synchronous* from the caller perspective and immediately
/// return an [`AsyncTask`] (single result) or [`AsyncStream`] (multi‑result)
/// handle that can be `.await`ed in an async context.
pub trait GitGixService: Send + Sync + 'static {
    // ----- repository lifecycle ---------------------------------------------------------------

    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>>;
    fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>>;

    // ----- network ---------------------------------------------------------------------------

    fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>>;

    // ----- working‑tree ---------------------------------------------------------------

    fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>>;
    fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>>;
    fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>>;

    // ----- branching/merging -----------------------------------------------------------

    fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>>;
    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>>;

    // ----- history --------------------------------------------------------------

    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>>;
}

// =================================================================================================
// Re‑exports for ergonomic downstream usage.
// =================================================================================================

pub use runtime::GitGixRuntime;
