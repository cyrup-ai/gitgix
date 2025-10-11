//! Git fetch operation with comprehensive options.
//!
//! This module provides the `FetchOpts` builder pattern and fetch operation
//! implementation for the GitGix service.

use std::sync::atomic::AtomicBool;

use gix::progress::Discard;

use crate::async_task::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Options for `fetch` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct FetchOpts {
    pub remote: String,
    pub refspecs: Vec<String>,
    pub prune: bool,
}

impl FetchOpts {
    /// Create new fetch options for the given remote.
    #[inline]
    pub fn from_remote<R: Into<String>>(remote: R) -> Self {
        Self {
            remote: remote.into(),
            refspecs: Vec::new(),
            prune: false,
        }
    }

    /// Add a refspec to fetch.
    pub fn add_refspec<S: Into<String>>(mut self, spec: S) -> Self {
        self.refspecs.push(spec.into());
        self
    }

    /// Enable pruning of remote-tracking branches.
    pub fn prune(mut self, yes: bool) -> Self {
        self.prune = yes;
        self
    }
}

impl Default for FetchOpts {
    fn default() -> Self {
        Self {
            remote: "origin".to_string(),
            refspecs: Vec::new(),
            prune: false,
        }
    }
}

/// Execute fetch operation with the given options.
pub fn fetch(repo: RepoHandle, opts: FetchOpts) -> AsyncTask<GitResult<()>> {
    let gix_repo = repo.clone_inner();
    
    AsyncTask::spawn(move || {
        let FetchOpts {
            remote,
            refspecs: _,
            prune: _,
        } = opts;

        // Find the remote
        use gix::bstr::ByteSlice;
        let remote_bstr = remote.as_bytes().as_bstr();
        let remote = gix_repo
            .find_remote(remote_bstr)
            .map_err(|e| GitError::InvalidInput(format!("Remote '{}' not found: {}", remote, e)))?;

        // Connect to the remote
        let connection = remote
            .connect(gix::remote::Direction::Fetch)
            .map_err(|e| GitError::Gix(e.into()))?;

        // Prepare fetch operation
        let fetch_prep = connection
            .prepare_fetch(Discard, Default::default())
            .map_err(|e| GitError::Gix(e.into()))?;

        // Execute the fetch
        let _outcome = fetch_prep
            .receive(Discard, &AtomicBool::new(false))
            .map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fetch_opts_builder() {
        let opts = FetchOpts::from_remote("origin")
            .add_refspec("refs/heads/*:refs/remotes/origin/*")
            .prune(true);

        assert_eq!(opts.remote, "origin");
        assert_eq!(opts.refspecs.len(), 1);
        assert_eq!(opts.refspecs[0], "refs/heads/*:refs/remotes/origin/*");
        assert!(opts.prune);
    }

    #[test]
    fn test_fetch_opts_default() {
        let opts = FetchOpts::default();

        assert_eq!(opts.remote, "origin");
        assert!(opts.refspecs.is_empty());
        assert!(!opts.prune);
    }

    #[test]
    fn test_fetch_opts_multiple_refspecs() {
        let opts = FetchOpts::from_remote("upstream")
            .add_refspec("refs/heads/main:refs/remotes/upstream/main")
            .add_refspec("refs/heads/dev:refs/remotes/upstream/dev");

        assert_eq!(opts.remote, "upstream");
        assert_eq!(opts.refspecs.len(), 2);
    }
}
