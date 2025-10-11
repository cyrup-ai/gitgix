//! Git-Gix Async Service – core trait & foundational types.
//!
//! This module is **batch C-1** of the refactor plan. It is 100 % self-
#![allow(clippy::module_inception)]
#![allow(clippy::needless_pass_by_value)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use derive_more::{Display, From};
use gix::hash::ObjectId;
use gix::refs::transaction::PreviousValue;
use thiserror::Error;

use crate::async_task::{AsyncStream, AsyncTask};

/// Strong-typed repository wrapper used throughout the service.
#[derive(Debug, Clone)]
pub struct RepoHandle {
    inner: Arc<gix::Repository>,
}

impl RepoHandle {
    /// Create from an existing `gix::Repository`.
    #[inline]
    pub fn new(inner: gix::Repository) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    /// Access the underlying `gix::Repository`.
    #[inline]
    pub fn raw(&self) -> &gix::Repository {
        &self.inner
    }
}

/// A unique commit identifier.
pub type CommitId = ObjectId;

/// Outcome of a merge operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    /// Fast-forward with resulting commit ID.
    FastForward(CommitId),
    /// New merge commit created, returning its ID.
    MergeCommit(CommitId),
    /// Already up to date – no changes required.
    AlreadyUpToDate,
}

/// Unified error type for all Git service calls.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum GitError {
    #[error("Gitoxide error: {0}")]
    Git(#[from] gix::Error),
    #[error("Reference transaction error: {0}")]
    RefTx(#[from] gix::refs::transaction::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Channel closed prematurely")]
    ChannelClosed,
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Operation aborted by user")]
    Aborted,
}

/// Convenience result alias.
pub type GitResult<T> = Result<T, GitError>;

// ==============================================================================================
// Options – each CLI-style verb gets an ergonomic builder struct.
// ==============================================================================================

/// Options for `clone`.
#[derive(Debug, Clone)]
pub struct CloneOpts {
    pub url: String,
    pub destination: PathBuf,
    pub shallow: Option<u32>,
    pub branch: Option<String>,
    pub bare: bool,
}

impl CloneOpts {
    #[inline]
    pub fn new<U: Into<String>, P: Into<PathBuf>>(url: U, destination: P) -> Self {
        Self {
            url: url.into(),
            destination: destination.into(),
            shallow: None,
            branch: None,
            bare: false,
        }
    }

    pub fn shallow(mut self, depth: u32) -> Self {
        self.shallow = Some(depth);
        self
    }
    pub fn branch<S: Into<String>>(mut self, branch: S) -> Self {
        self.branch = Some(branch.into());
        self
    }
    pub fn bare(mut self, yes: bool) -> Self {
        self.bare = yes;
        self
    }
}

/// Options for `fetch`.
#[derive(Debug, Clone)]
pub struct FetchOpts {
    pub remote: String,
    pub refspecs: Vec<String>,
    pub prune: bool,
}

impl FetchOpts {
    #[inline]
    pub fn from_remote<R: Into<String>>(remote: R) -> Self {
        Self {
            remote: remote.into(),
            refspecs: Vec::new(),
            prune: false,
        }
    }

    pub fn add_refspec<S: Into<String>>(mut self, spec: S) -> Self {
        self.refspecs.push(spec.into());
        self
    }

    pub fn prune(mut self, yes: bool) -> Self {
        self.prune = yes;
        self
    }
}

/// Options for `checkout`.
#[derive(Debug, Clone)]
pub struct CheckoutOpts {
    pub reference: String,
    pub force: bool,
}

impl CheckoutOpts {
    #[inline]
    pub fn new<S: Into<String>>(reference: S) -> Self {
        Self {
            reference: reference.into(),
            force: false,
        }
    }

    pub fn force(mut self, yes: bool) -> Self {
        self.force = yes;
        self
    }
}

/// Options for `add`.
#[derive(Debug, Clone)]
pub struct AddOpts {
    pub paths: Vec<PathBuf>,
    pub update_only: bool,
}

impl AddOpts {
    #[inline]
    pub fn new<I, P>(paths: I) -> Self
    where
        I: IntoIterator<Item = P>,
        P: Into<PathBuf>,
    {
        Self {
            paths: paths.into_iter().map(Into::into).collect(),
            update_only: false,
        }
    }

    pub fn update_only(mut self, yes: bool) -> Self {
        self.update_only = yes;
        self
    }
}

/// Options for `commit`.
#[derive(Debug, Clone)]
pub struct CommitOpts {
    pub message: String,
    pub amend: bool,
    pub all: bool,
    pub author: Option<Signature>,
    pub committer: Option<Signature>,
}

impl CommitOpts {
    #[inline]
    pub fn message<S: Into<String>>(message: S) -> Self {
        Self {
            message: message.into(),
            amend: false,
            all: false,
            author: None,
            committer: None,
        }
    }

    pub fn amend(mut self, yes: bool) -> Self {
        self.amend = yes;
        self
    }

    pub fn all(mut self, yes: bool) -> Self {
        self.all = yes;
        self
    }

    pub fn author(mut self, sig: Signature) -> Self {
        self.author = Some(sig);
        self
    }

    pub fn committer(mut self, sig: Signature) -> Self {
        self.committer = Some(sig);
        self
    }
}

/// Options for `branch`.
#[derive(Debug, Clone)]
pub struct BranchOpts {
    pub name: String,
    pub start_point: Option<String>,
    pub force: bool,
    pub checkout: bool,
    pub track: bool,
}

impl BranchOpts {
    #[inline]
    pub fn new<S: Into<String>>(name: S) -> Self {
        Self {
            name: name.into(),
            start_point: None,
            force: false,
            checkout: false,
            track: false,
        }
    }

    pub fn start_point<S: Into<String>>(mut self, sp: S) -> Self {
        self.start_point = Some(sp.into());
        self
    }

    pub fn force(mut self, yes: bool) -> Self {
        self.force = yes;
        self
    }

    pub fn checkout(mut self, yes: bool) -> Self {
        self.checkout = yes;
        self
    }

    pub fn track(mut self, yes: bool) -> Self {
        self.track = yes;
        self
    }
}

/// Options for `merge`.
#[derive(Debug, Clone)]
pub struct MergeOpts {
    pub theirs: String,
    pub no_ff: bool,
    pub squash: bool,
    pub commit: bool,
}

impl MergeOpts {
    #[inline]
    pub fn new<S: Into<String>>(theirs: S) -> Self {
        Self {
            theirs: theirs.into(),
            no_ff: false,
            squash: false,
            commit: true,
        }
    }

    pub fn no_ff(mut self, yes: bool) -> Self {
        self.no_ff = yes;
        self
    }
    pub fn squash(mut self, yes: bool) -> Self {
        self.squash = yes;
        self
    }
    pub fn commit(mut self, yes: bool) -> Self {
        self.commit = yes;
        self
    }
}

/// Options for `log`.
#[derive(Debug, Clone)]
pub struct LogOpts {
    pub max_count: Option<usize>,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    pub path: Option<PathBuf>,
}

/// Lightweight commit metadata for streaming logs.
#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub id: CommitId,
    pub author: Signature,
    pub summary: String,
    pub time: DateTime<Utc>,
}

/// A Git signature (author/committer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub email: String,
    pub time: DateTime<Utc>,
}

impl From<gix::actor::Signature<'_>> for Signature {
    fn from(sig: gix::actor::Signature<'_>) -> Self {
        Self {
            name: sig.name.as_bstr().to_string(),
            email: sig.email.as_bstr().to_string(),
            time: DateTime::<Utc>::from(sig.time),
        }
    }
}

// ==============================================================================================
// GitGixService Trait – the public contract all concrete implementations must satisfy.
// ==============================================================================================

/// **Async, channel-based** service mirroring common Git CLI verbs without any
/// blocking thread-pools. Each operation *returns immediately* with an
/// [`AsyncTask`] or [`AsyncStream`] that can be awaited in Tokio contexts.
///
/// All methods are **infallible at call-time** – any runtime failure is carried
/// in the task’s `Result`.
pub trait GitGixService: Send + Sync + 'static {
    // Repository lifecycle ---------------------------------------------------------------------

    /// Clone a remote repository into `CloneOpts::destination`.
    fn clone_repo(&self, opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>>;

    /// Open an existing repository. Implementations *must* refuse to create
    /// repositories implicitly – callers should use `clone_repo`.
    fn open_repo(&self, path: PathBuf) -> AsyncTask<GitResult<RepoHandle>>;

    // Fetch / pull ------------------------------------------------------------------------------

    /// Fetch updates from the given remote.
    fn fetch(&self, repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>>;

    // Working tree ------------------------------------------------------------------------------

    /// Checkout a commit/branch/tag.
    fn checkout(&self, repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>>;

    /// Stage paths (`git add`). When `AddOpts::update_only` is set, only paths
    /// already in the index are updated.
    fn add(&self, repo: RepoHandle, opts: AddOpts) -> AsyncTask<GitResult<()>>;

    /// Commit staged changes.
    fn commit(&self, repo: RepoHandle, opts: CommitOpts) -> AsyncTask<GitResult<CommitId>>;

    // Branching --------------------------------------------------------------------------------

    /// Create/update/list branches, depending on `BranchOpts`.
    fn branch(&self, repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>>;

    // Merging ----------------------------------------------------------------------------------

    /// Merge `opts.theirs` into the current branch.
    fn merge(&self, repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>>;

    // Log / history ----------------------------------------------------------------------------

    /// Stream commit history respecting `LogOpts` filters. The stream ends when
    /// history is exhausted.
    fn log(&self, repo: RepoHandle, opts: LogOpts) -> AsyncStream<GitResult<CommitInfo>>;
}

// ==============================================================================================
// Internal helpers (kept private to this module) – small pure functions
// ==============================================================================================

impl RepoHandle {
    /// Convert a user-facing reference (branch name, tag, rev-spec, etc.) into
    /// a concrete object ID, ensuring it exists.
    ///
    /// Error is propagated as [`GitError::InvalidInput`] if the ref cannot be
    /// resolved.
    pub(crate) fn resolve<'repo>(&'repo self, spec: &str) -> GitResult<gix::Object<'repo>> {
        self.inner
            .rev_parse_single(spec)
            .map_err(|e| GitError::InvalidInput(format!("invalid ref `{spec}`: {e}")))
            .and_then(|spec| self.inner.find_object(spec.id).map_err(GitError::from))
    }

    /// Attempt to find a branch by `name`, returning its `PreviousValue`
    /// variant for reference transactions.
    pub(crate) fn branch_head(
        &self,
        name: &str,
    ) -> GitResult<Option<PreviousValue<gix::refs::Target>>> {
        match self.inner.find_reference(&format!("refs/heads/{name}")) {
            Ok(r) => Ok(Some(PreviousValue::Existing {
                target: r.target().to_owned(),
                log: r.log_id().ok().map(Into::into),
            })),
            Err(gix::refs::find::existing::Error::NotFound) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

// ===============================================================
// Unit tests (compile-time only – executed with `cargo test`).
// ===============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_opts_builder() {
        let opts = CloneOpts::new("url", "/tmp")
            .branch("main")
            .shallow(1)
            .bare(true);
        assert!(opts.bare);
        assert_eq!(opts.branch.unwrap(), "main");
        assert_eq!(opts.shallow.unwrap(), 1);
    }

    #[test]
    fn branch_opts_builder() {
        let opts = BranchOpts::new("dev")
            .force(true)
            .checkout(true)
            .track(true);
        assert!(opts.force && opts.checkout && opts.track);
    }
}
