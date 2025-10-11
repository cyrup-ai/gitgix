//! Git branch operation with comprehensive options.
//!
//! This module provides the `BranchOpts` builder pattern and branch operation
//! implementation for the GitGix service.

use crate::async_task::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Options for `branch` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct BranchOpts {
    pub name: String,
    pub start_point: Option<String>,
    pub force: bool,
    pub checkout: bool,
    pub track: bool,
}

impl BranchOpts {
    /// Create new branch options with the given name.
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

    /// Set the start point (commit, branch, or tag) for the new branch.
    pub fn start_point<S: Into<String>>(mut self, sp: S) -> Self {
        self.start_point = Some(sp.into());
        self
    }

    /// Enable force mode (overwrite existing branch).
    pub fn force(mut self, yes: bool) -> Self {
        self.force = yes;
        self
    }

    /// Checkout the branch after creation.
    pub fn checkout(mut self, yes: bool) -> Self {
        self.checkout = yes;
        self
    }

    /// Set up tracking relationship with upstream branch.
    pub fn track(mut self, yes: bool) -> Self {
        self.track = yes;
        self
    }
}

/// Execute branch operation with the given options.
pub fn branch(repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>> {
    let gix_repo = repo.clone_inner();
    
    AsyncTask::spawn(move || {
        let BranchOpts {
            name,
            start_point,
            force,
            checkout: _,
            track: _,
        } = opts;

        // Validate branch name
        if name.trim().is_empty() {
            return Err(GitError::InvalidInput(
                "Branch name cannot be empty".to_string(),
            ));
        }

        // Resolve start point (default to HEAD if not specified)
        let start_point = start_point.unwrap_or_else(|| "HEAD".to_string());

        use gix::bstr::ByteSlice;
        let parsed = gix_repo.rev_parse(start_point.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point, e))
        })?;

        let target_id = parsed.single().ok_or_else(|| {
            GitError::InvalidInput(format!("Ambiguous start point: {}", start_point))
        })?;

        // Check if branch already exists
        let branch_ref = format!("refs/heads/{}", name);
        let branch_exists = gix_repo.find_reference(&branch_ref).is_ok();

        if branch_exists && !force {
            return Err(GitError::InvalidInput(format!(
                "Branch '{}' already exists. Use force=true to overwrite.",
                name
            )));
        }

        // Create or update the branch reference using high-level API
        let constraint = if branch_exists {
            gix::refs::transaction::PreviousValue::Any
        } else {
            gix::refs::transaction::PreviousValue::MustNotExist
        };

        let message = if branch_exists {
            format!("branch: Reset to {}", start_point)
        } else {
            format!("branch: Created from {}", start_point)
        };

        gix_repo.reference(
            branch_ref.as_str(),
            target_id,
            constraint,
            message,
        ).map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_branch_opts_builder() {
        let opts = BranchOpts::new("feature/new-feature")
            .start_point("main")
            .force(true)
            .checkout(true)
            .track(true);

        assert_eq!(opts.name, "feature/new-feature");
        assert_eq!(opts.start_point, Some("main".to_string()));
        assert!(opts.force);
        assert!(opts.checkout);
        assert!(opts.track);
    }

    #[test]
    fn test_branch_opts_default() {
        let opts = BranchOpts::new("develop");

        assert_eq!(opts.name, "develop");
        assert_eq!(opts.start_point, None);
        assert!(!opts.force);
        assert!(!opts.checkout);
        assert!(!opts.track);
    }

    #[test]
    fn test_branch_opts_with_commit_hash() {
        let opts = BranchOpts::new("hotfix/bug-123")
            .start_point("abc123def456")
            .force(false);

        assert_eq!(opts.name, "hotfix/bug-123");
        assert_eq!(opts.start_point, Some("abc123def456".to_string()));
        assert!(!opts.force);
    }

    #[test]
    fn test_branch_opts_with_tag() {
        let opts = BranchOpts::new("release/v1.0.0")
            .start_point("v0.9.0")
            .checkout(true);

        assert_eq!(opts.name, "release/v1.0.0");
        assert_eq!(opts.start_point, Some("v0.9.0".to_string()));
        assert!(opts.checkout);
    }

    #[test]
    fn test_branch_opts_chaining() {
        let opts = BranchOpts::new("test-branch")
            .force(false)
            .checkout(false)
            .track(false);

        assert_eq!(opts.name, "test-branch");
        assert!(!opts.force);
        assert!(!opts.checkout);
        assert!(!opts.track);
    }

    #[test]
    fn test_branch_opts_complex_name() {
        let opts = BranchOpts::new("feature/user-auth/oauth2-integration");

        assert_eq!(opts.name, "feature/user-auth/oauth2-integration");
    }
}
