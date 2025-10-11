//! Git clone operation with comprehensive options.
//!
//! This module provides the `CloneOpts` builder pattern and clone operation
//! implementation for the GitGix service.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use gix::progress::Discard;
use gix::remote;

use crate::async_task::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Options for `clone` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct CloneOpts {
    pub url: String,
    pub destination: PathBuf,
    pub shallow: Option<u32>,
    pub branch: Option<String>,
    pub bare: bool,
}

impl CloneOpts {
    /// Create new clone options with URL and destination.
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

    /// Set shallow clone depth.
    pub fn shallow(mut self, depth: u32) -> Self {
        self.shallow = Some(depth);
        self
    }

    /// Set specific branch to clone.
    pub fn branch<S: Into<String>>(mut self, branch: S) -> Self {
        self.branch = Some(branch.into());
        self
    }

    /// Set bare repository flag.
    pub fn bare(mut self, yes: bool) -> Self {
        self.bare = yes;
        self
    }
}

/// Execute clone operation with the given options.
pub fn clone_repo(opts: CloneOpts) -> AsyncTask<GitResult<RepoHandle>> {
    AsyncTask::spawn(move || {
        let CloneOpts {
            url,
            destination,
            shallow,
            branch,
            bare,
        } = opts;

        // Validate shallow depth if provided
        if let Some(depth) = shallow {
            if depth == 0 {
                return Err(GitError::InvalidInput(
                    "Shallow clone depth must be greater than 0".to_string()
                ));
            }
        }

        // Check if destination exists
        if destination.exists() {
            return Err(GitError::InvalidInput(format!(
                "Destination path already exists: {}",
                destination.display()
            )));
        }

        // Parse URL
        let parsed_url = gix::url::parse(url.as_str().into())
            .map_err(|e| GitError::InvalidInput(format!("Invalid URL '{}': {}", url, e)))?;

        // Prepare clone operation
        let mut prepare = gix::prepare_clone(parsed_url, &destination).map_err(GitError::from)?;

        // Configure shallow clone if requested
        if let Some(depth) = shallow {
            let depth_value = NonZeroU32::new(depth)
                .ok_or_else(|| GitError::InvalidInput("Shallow depth must be greater than 0".to_string()))?;
            prepare = prepare.with_shallow(remote::fetch::Shallow::DepthAtRemote(depth_value));
        }

        // Configure specific branch if requested
        if let Some(ref branch_name) = branch {
            prepare = prepare
                .with_ref_name(Some(branch_name.as_str()))
                .map_err(|e| GitError::Gix(Box::new(e)))?;
        }

        // Execute fetch with appropriate method based on bare flag
        let repo = if bare {
            // Bare clone: fetch only, no working tree
            let (repo, _outcome) = prepare
                .fetch_only(Discard, &AtomicBool::new(false))
                .map_err(|e| GitError::Gix(Box::new(e)))?;
            repo
        } else {
            // Full clone: fetch and checkout working tree
            let (mut prepare_checkout, _outcome) = prepare
                .fetch_then_checkout(Discard, &AtomicBool::new(false))
                .map_err(|e| GitError::Gix(Box::new(e)))?;

            let (repo, _outcome) = prepare_checkout
                .main_worktree(Discard, &AtomicBool::new(false))
                .map_err(|e| GitError::Gix(Box::new(e)))?;
            repo
        };

        Ok(RepoHandle::new(repo))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clone_opts_builder() {
        let opts = CloneOpts::new("https://github.com/user/repo.git", "/tmp/repo")
            .branch("main")
            .shallow(1)
            .bare(true);

        assert_eq!(opts.url, "https://github.com/user/repo.git");
        assert_eq!(opts.destination, PathBuf::from("/tmp/repo"));
        assert_eq!(opts.branch, Some("main".to_string()));
        assert_eq!(opts.shallow, Some(1));
        assert!(opts.bare);
    }

    #[test]
    fn test_clone_opts_defaults() {
        let opts = CloneOpts::new("https://github.com/user/repo.git", "/tmp/repo");

        assert_eq!(opts.url, "https://github.com/user/repo.git");
        assert_eq!(opts.destination, PathBuf::from("/tmp/repo"));
        assert_eq!(opts.branch, None);
        assert_eq!(opts.shallow, None);
        assert!(!opts.bare);
    }
}
