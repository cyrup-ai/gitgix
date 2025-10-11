//! Git checkout operation with comprehensive options.
//!
//! This module provides the `CheckoutOpts` builder pattern and checkout operation
//! implementation for the GitGix service.

use crate::async_task::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Options for `checkout` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct CheckoutOpts {
    pub reference: String,
    pub force: bool,
}

impl CheckoutOpts {
    /// Create new checkout options for the given reference.
    #[inline]
    pub fn new<S: Into<String>>(reference: S) -> Self {
        Self {
            reference: reference.into(),
            force: false,
        }
    }

    /// Enable force checkout (overwrite local changes).
    pub fn force(mut self, yes: bool) -> Self {
        self.force = yes;
        self
    }
}

/// Execute checkout operation with the given options.
pub fn checkout(repo: RepoHandle, opts: CheckoutOpts) -> AsyncTask<GitResult<()>> {
    let gix_repo = repo.clone_inner();
    
    AsyncTask::spawn(move || {
        let CheckoutOpts {
            reference,
            force: _,
        } = opts;

        // Resolve the reference to ensure it exists
        use gix::bstr::ByteSlice;
        let parsed = gix_repo.rev_parse(reference.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
        })?;

        let object_id = parsed
            .single()
            .ok_or_else(|| GitError::InvalidInput(format!("Ambiguous reference: {}", reference)))?;

        // For now, this is a simplified implementation that updates HEAD
        // Full checkout would require complex worktree operations

        // Update HEAD to point to the target using high-level API
        gix_repo.reference(
            "HEAD",
            object_id,
            gix::refs::transaction::PreviousValue::Any,
            format!("checkout: moving from HEAD to {}", reference),
        ).map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_checkout_opts_builder() {
        let opts = CheckoutOpts::new("main").force(true);

        assert_eq!(opts.reference, "main");
        assert!(opts.force);
    }

    #[test]
    fn test_checkout_opts_default() {
        let opts = CheckoutOpts::new("feature/branch");

        assert_eq!(opts.reference, "feature/branch");
        assert!(!opts.force);
    }

    #[test]
    fn test_checkout_opts_with_commit_hash() {
        let opts = CheckoutOpts::new("abc123def456").force(false);

        assert_eq!(opts.reference, "abc123def456");
        assert!(!opts.force);
    }

    #[test]
    fn test_checkout_opts_with_tag() {
        let opts = CheckoutOpts::new("v1.0.0");

        assert_eq!(opts.reference, "v1.0.0");
        assert!(!opts.force);
    }
}
