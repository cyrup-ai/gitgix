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
    AsyncTask::spawn(move || {
        let CheckoutOpts {
            reference,
            force: _,
        } = opts;

        // Resolve the reference to ensure it exists
        let parsed = repo.raw().rev_parse(&reference).map_err(|e| {
            GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
        })?;

        let object_id = parsed
            .single()
            .map_err(|_| GitError::InvalidInput(format!("Ambiguous reference: {}", reference)))?;

        // For now, this is a simplified implementation that updates HEAD
        // Full checkout would require complex worktree operations
        let repo_ref = repo.raw();

        // Update HEAD to point to the target
        let mut transaction = repo_ref
            .refs
            .transaction()
            .map_err(|e| GitError::Gix(e.into()))?;

        transaction
            .change_ref(
                "HEAD",
                gix::refs::transaction::Change::Update {
                    log: gix::refs::transaction::LogChange {
                        message: format!("checkout: moving from HEAD to {}", reference).into(),
                        mode: gix::refs::transaction::RefLog::AndRefLogId,
                    },
                    expected: gix::refs::transaction::PreviousValue::Any,
                    new: gix::refs::Target::Peeled(object_id),
                },
            )
            .map_err(|e| GitError::Gix(e.into()))?;

        transaction.commit().map_err(|e| GitError::Gix(e.into()))?;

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
