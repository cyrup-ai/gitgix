//! Git checkout operation with comprehensive options.
//!
//! This module provides the `CheckoutOpts` builder pattern and checkout operation
//! implementation for the GitGix service.

use std::sync::atomic::AtomicBool;

use gix::bstr::ByteSlice;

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
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let CheckoutOpts { reference, force } = opts;

        // Step 1: Resolve reference to object ID
        let parsed = repo.rev_parse(reference.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid reference '{}': {}", reference, e))
        })?;

        let object_id = parsed
            .single()
            .ok_or_else(|| GitError::InvalidInput(format!("Ambiguous reference: {}", reference)))?;

        // Step 2: Get commit object
        let commit = repo
            .find_object(object_id)
            .map_err(|e| GitError::Gix(e.into()))?
            .try_into_commit()
            .map_err(|_| GitError::InvalidInput(
                format!("Reference '{}' does not point to a commit", reference)
            ))?;

        // Step 3: Extract tree ID from commit
        let tree_id = commit.tree_id()
            .map_err(|e| GitError::Gix(e.into()))?;

        // Step 4: Create index from tree
        let mut index = repo
            .index_from_tree(&tree_id)
            .map_err(|e| GitError::Gix(e.into()))?;

        // Step 5: Get worktree path (fail if bare repository)
        let worktree = repo
            .worktree()
            .ok_or_else(|| GitError::InvalidInput(
                "Cannot checkout files in bare repository (no working directory)".to_string()
            ))?;
        let worktree_path = worktree.base().to_owned();

        // Step 6: Configure checkout options
        let mut checkout_opts = repo
            .checkout_options(gix::worktree::stack::state::attributes::Source::WorktreeThenIdMapping)
            .map_err(|e| GitError::Gix(e.into()))?;
        checkout_opts.overwrite_existing = force;
        checkout_opts.destination_is_initially_empty = false;

        // Step 7: Perform the actual file checkout
        let outcome = gix::worktree::state::checkout(
            &mut index,
            worktree_path,
            repo.objects.clone().into_arc()
                .map_err(|e| GitError::Gix(e.into()))?,
            &gix::progress::Discard,
            &gix::progress::Discard,
            &AtomicBool::new(false),
            checkout_opts,
        ).map_err(|e| GitError::Gix(e.into()))?;

        // Step 8: Handle errors and collisions
        if !outcome.errors.is_empty() {
            return Err(GitError::Gix(
                format!("Checkout encountered {} error(s)", outcome.errors.len()).into()
            ));
        }
        if !outcome.collisions.is_empty() && !force {
            return Err(GitError::Gix(
                format!(
                    "Checkout encountered {} collision(s) - use force to override",
                    outcome.collisions.len()
                ).into()
            ));
        }

        // Write updated index to disk
        let index_path = repo.index_path();
        let mut file = std::fs::File::create(&index_path)
            .map_err(|e| GitError::Io(e))?;

        use gix::index::write::Options;
        index.write_to(&mut file, Options::default())
            .map_err(|e| GitError::Gix(e.into()))?;

        // Step 9: Update HEAD (ONLY after successful checkout)
        repo.reference(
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
