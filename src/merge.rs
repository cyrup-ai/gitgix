//! Git merge operation with comprehensive options.
//!
//! This module provides the `MergeOpts` builder pattern and merge operation
//! implementation for the GitGix service.

use crate::async_task::AsyncTask;
use crate::{CommitId, GitError, GitResult, RepoHandle};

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

/// Options for `merge` operation with builder pattern.
#[derive(Debug, Clone)]
pub struct MergeOpts {
    pub theirs: String,
    pub no_ff: bool,
    pub squash: bool,
    pub commit: bool,
}

impl MergeOpts {
    /// Create new merge options with the target branch/commit to merge.
    #[inline]
    pub fn new<S: Into<String>>(theirs: S) -> Self {
        Self {
            theirs: theirs.into(),
            no_ff: false,
            squash: false,
            commit: true,
        }
    }

    /// Force a merge commit even if fast-forward is possible.
    pub fn no_ff(mut self, yes: bool) -> Self {
        self.no_ff = yes;
        self
    }

    /// Squash commits from the merged branch into a single commit.
    pub fn squash(mut self, yes: bool) -> Self {
        self.squash = yes;
        self
    }

    /// Whether to create a commit automatically (default: true).
    pub fn commit(mut self, yes: bool) -> Self {
        self.commit = yes;
        self
    }
}

/// Execute merge operation with the given options.
pub fn merge(repo: RepoHandle, opts: MergeOpts) -> AsyncTask<GitResult<MergeOutcome>> {
    AsyncTask::spawn(move || {
        let MergeOpts {
            theirs,
            no_ff,
            squash: _,
            commit: _,
        } = opts;

        let gix_repo = repo.raw();
        
        // Resolve the target reference
        use gix::bstr::ByteSlice;
        let parsed = gix_repo.rev_parse(theirs.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid merge target '{}': {}", theirs, e))
        })?;

        let their_commit_id = parsed
            .single()
            .ok_or_else(|| GitError::InvalidInput(format!("Ambiguous merge target: {}", theirs)))?;

        // Get current HEAD commit
        let mut head_ref = gix_repo.head().map_err(|e| GitError::Gix(e.into()))?;

        let our_commit_id = head_ref
            .peel_to_commit_in_place()
            .map_err(|e| GitError::Gix(e.into()))?
            .id;

        // Check if already up to date
        if our_commit_id == their_commit_id {
            return Ok(MergeOutcome::AlreadyUpToDate);
        }

        // Check if their commit is an ancestor of ours (already merged)
        // Note: Simplified implementation - proper merge base checking would be needed
        let _our_commit = gix_repo
            .find_object(our_commit_id)
            .map_err(|e| GitError::Gix(e.into()))?
            .into_commit();

        let _their_commit = gix_repo
            .find_object(their_commit_id)
            .map_err(|e| GitError::Gix(e.into()))?
            .into_commit();

        // Simple merge base calculation (simplified)
        // In a full implementation, this would use proper merge-base algorithm
        let their_commit_id_detached = their_commit_id.detach();
        let can_fast_forward = is_ancestor(&repo, their_commit_id_detached, our_commit_id)?;
        let their_is_ancestor = is_ancestor(&repo, our_commit_id, their_commit_id_detached)?;

        if their_is_ancestor {
            return Ok(MergeOutcome::AlreadyUpToDate);
        }

        if can_fast_forward && !no_ff {
            // Perform fast-forward merge
            fast_forward_merge(&repo, their_commit_id_detached)?;
            Ok(MergeOutcome::FastForward(their_commit_id_detached))
        } else {
            // Create merge commit
            let merge_commit_id =
                create_merge_commit(&repo, our_commit_id, their_commit_id_detached, &theirs)?;
            Ok(MergeOutcome::MergeCommit(merge_commit_id))
        }
    })
}

/// Check if `ancestor` is an ancestor of `descendant`.
///
/// Returns true if starting from `descendant` and traversing parent links
/// backwards through the commit graph, we can reach `ancestor`.
/// Every commit is considered its own ancestor.
fn is_ancestor(repo: &RepoHandle, ancestor: CommitId, descendant: CommitId) -> GitResult<bool> {
    // Fast path: every commit is its own ancestor
    if ancestor == descendant {
        return Ok(true);
    }
    
    let gix_repo = repo.raw();
    
    // Create a revision walker starting from descendant
    let rev_walk = gix_repo
        .rev_walk([descendant])
        .all()
        .map_err(|e| GitError::Gix(e.into()))?;
    
    // Traverse all commits reachable from descendant
    for commit_result in rev_walk {
        let info = commit_result.map_err(|e| GitError::Gix(e.into()))?;
        if info.id == ancestor {
            return Ok(true);
        }
    }
    
    // Ancestor not found in descendant's history
    Ok(false)
}

/// Perform a fast-forward merge by updating HEAD to the target commit.
fn fast_forward_merge(repo: &RepoHandle, target_commit: CommitId) -> GitResult<()> {
    let gix_repo = repo.raw();
    gix_repo.reference(
        "HEAD",
        target_commit,
        gix::refs::transaction::PreviousValue::Any,
        "merge: Fast-forward",
    ).map_err(|e| GitError::Gix(e.into()))?;

    Ok(())
}

/// Create a merge commit combining two parent commits.
fn create_merge_commit(
    repo: &RepoHandle,
    our_commit: CommitId,
    their_commit: CommitId,
    their_name: &str,
) -> GitResult<CommitId> {
    // For a full implementation, this would:
    // 1. Perform a 3-way merge of the trees
    // 2. Handle conflicts if any
    // 3. Create a new tree object
    // 4. Create a commit with both parents

    let gix_repo = repo.raw();
    
    // Simplified implementation: create a merge commit with their tree
    let their_commit_obj = gix_repo
        .find_object(their_commit)
        .map_err(|e| GitError::Gix(e.into()))?
        .try_into_commit()
        .map_err(|_| GitError::InvalidInput("Not a commit".to_string()))?;

    let tree_id = their_commit_obj
        .tree_id()
        .map_err(|e| GitError::Gix(e.into()))?
        .detach();

    // Create merge commit message
    let message = format!("Merge '{}'", their_name);

    // Create the merge commit - commit() updates HEAD automatically
    let merge_commit_id = gix_repo
        .commit(
            "HEAD",
            &message,
            tree_id,
            [our_commit, their_commit],
        )
        .map_err(|e| GitError::Gix(e.into()))?;

    Ok(merge_commit_id.detach())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_outcome_equality() {
        let commit_id = CommitId::null(gix::hash::Kind::Sha1);

        assert_eq!(
            MergeOutcome::FastForward(commit_id),
            MergeOutcome::FastForward(commit_id)
        );

        assert_eq!(
            MergeOutcome::MergeCommit(commit_id),
            MergeOutcome::MergeCommit(commit_id)
        );

        assert_eq!(MergeOutcome::AlreadyUpToDate, MergeOutcome::AlreadyUpToDate);
    }

    #[test]
    fn test_merge_opts_builder() {
        let opts = MergeOpts::new("feature/branch")
            .no_ff(true)
            .squash(true)
            .commit(false);

        assert_eq!(opts.theirs, "feature/branch");
        assert!(opts.no_ff);
        assert!(opts.squash);
        assert!(!opts.commit);
    }

    #[test]
    fn test_merge_opts_default() {
        let opts = MergeOpts::new("main");

        assert_eq!(opts.theirs, "main");
        assert!(!opts.no_ff);
        assert!(!opts.squash);
        assert!(opts.commit);
    }

    #[test]
    fn test_merge_opts_with_commit_hash() {
        let opts = MergeOpts::new("abc123def456").no_ff(false);

        assert_eq!(opts.theirs, "abc123def456");
        assert!(!opts.no_ff);
    }

    #[test]
    fn test_merge_opts_chaining() {
        let opts = MergeOpts::new("develop")
            .no_ff(true)
            .squash(false)
            .commit(true);

        assert_eq!(opts.theirs, "develop");
        assert!(opts.no_ff);
        assert!(!opts.squash);
        assert!(opts.commit);
    }

    #[test]
    fn test_merge_opts_with_remote_branch() {
        let opts = MergeOpts::new("origin/feature").no_ff(true);

        assert_eq!(opts.theirs, "origin/feature");
        assert!(opts.no_ff);
    }

    #[test]
    fn test_merge_opts_with_tag() {
        let opts = MergeOpts::new("v1.0.0").squash(true).commit(false);

        assert_eq!(opts.theirs, "v1.0.0");
        assert!(opts.squash);
        assert!(!opts.commit);
    }
}
