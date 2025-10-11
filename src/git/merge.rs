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
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let MergeOpts {
            theirs,
            no_ff,
            squash,
            commit,
        } = opts;

        // Resolve the target reference
        use gix::bstr::ByteSlice;
        let parsed = repo.rev_parse(theirs.as_bytes().as_bstr()).map_err(|e| {
            GitError::InvalidInput(format!("Invalid merge target '{}': {}", theirs, e))
        })?;

        let their_commit_id = parsed
            .single()
            .ok_or_else(|| GitError::InvalidInput(format!("Ambiguous merge target: {}", theirs)))?;

        // Get current HEAD commit
        let mut head_ref = repo.head().map_err(|e| GitError::Gix(e.into()))?;

        let our_commit_id = head_ref
            .peel_to_commit_in_place()
            .map_err(|e| GitError::Gix(e.into()))?
            .id;

        // Check if already up to date
        if our_commit_id == their_commit_id {
            return Ok(MergeOutcome::AlreadyUpToDate);
        }

        let their_commit_id_detached = their_commit_id.detach();

        // Use merge_base to determine commit relationships
        let merge_base = repo
            .merge_base(our_commit_id, their_commit_id_detached)
            .map_err(|e| GitError::Gix(e.into()))?;

        // Case 1: Their commit is the merge base (they're already in our history)
        if merge_base.detach() == their_commit_id_detached {
            return Ok(MergeOutcome::AlreadyUpToDate);
        }

        // Check if we could fast-forward
        let could_fast_forward = merge_base.detach() == our_commit_id;

        // Case 2: Our commit is the merge base (we can fast-forward to them)
        if could_fast_forward && !no_ff {
            fast_forward_merge(&repo, their_commit_id_detached)?;
            return Ok(MergeOutcome::FastForward(their_commit_id_detached));
        }

        // Case 3: Diverged history or forced merge commit - create merge commit
        let merge_commit_id = create_merge_commit(
            &repo,
            our_commit_id,
            their_commit_id_detached,
            &theirs,
            squash,
            commit,
            no_ff,
            could_fast_forward,
        )?;
        Ok(MergeOutcome::MergeCommit(merge_commit_id))
    })
}

/// Perform a fast-forward merge by updating HEAD to the target commit.
fn fast_forward_merge(repo: &gix::Repository, target_commit: CommitId) -> GitResult<()> {
    repo.reference(
        "HEAD",
        target_commit,
        gix::refs::transaction::PreviousValue::Any,
        "merge: Fast-forward",
    ).map_err(|e| GitError::Gix(e.into()))?;

    Ok(())
}

/// Create a merge commit combining two parent commits.
fn create_merge_commit(
    repo: &gix::Repository,
    our_commit: CommitId,
    their_commit: CommitId,
    their_name: &str,
    squash: bool,
    commit: bool,
    no_ff: bool,
    could_fast_forward: bool,
) -> GitResult<CommitId> {
    // Step 1: Get merge options from repository config
    let tree_merge_opts = repo
        .tree_merge_options()
        .map_err(|e| GitError::Gix(e.into()))?;

    let commit_merge_opts: gix::merge::commit::Options = tree_merge_opts.into();

    // Step 2: Set up labels for conflict markers
    use gix::merge::blob::builtin_driver::text::Labels;
    let labels = Labels {
        ancestor: None,
        current: Some("HEAD".into()),
        other: Some(their_name.into()),
    };

    // Step 3: Perform the merge using gix
    let mut merge_outcome = repo
        .merge_commits(our_commit, their_commit, labels, commit_merge_opts)
        .map_err(|e| GitError::Gix(e.into()))?;

    // Step 4: Check for unresolved conflicts
    use gix::merge::tree::TreatAsUnresolved;
    if merge_outcome
        .tree_merge
        .has_unresolved_conflicts(TreatAsUnresolved::default())
    {
        return Err(GitError::MergeConflict(
            "Merge has conflicts that must be resolved manually".to_string(),
        ));
    }

    // Step 5: Write the merged tree to ODB
    let merged_tree_id = merge_outcome
        .tree_merge
        .tree
        .write()
        .map_err(|e| GitError::Gix(e.into()))?;

    // Step 6: Handle commit option
    if !commit {
        // Prepare merge without committing
        // This updates the index and worktree but doesn't create a commit
        
        // 6a. Create index from merged tree using gix's public API
        let mut index = repo
            .index_from_tree(&merged_tree_id)
            .map_err(|e| GitError::Gix(e.into()))?;

        // 6b. Get checkout options
        let opts = repo
            .checkout_options(gix::worktree::stack::state::attributes::Source::IdMapping)
            .map_err(|e| GitError::Gix(e.into()))?;

        // 6c. Checkout merged tree to worktree
        let workdir = repo.workdir().ok_or_else(|| {
            GitError::InvalidInput("Cannot merge in bare repository".to_string())
        })?;

        gix::worktree::state::checkout(
            &mut index,
            workdir,
            repo.objects
                .clone()
                .into_arc()
                .map_err(|e| GitError::Gix(e.into()))?,
            &gix::progress::Discard,
            &gix::progress::Discard,
            &std::sync::atomic::AtomicBool::new(false),
            opts,
        )
        .map_err(|e| GitError::Gix(e.into()))?;

        // 6d. Write MERGE_HEAD to mark merge in progress
        let merge_head_path = repo.path().join("MERGE_HEAD");
        std::fs::write(&merge_head_path, format!("{}\n", their_commit))
            .map_err(|e| GitError::Gix(e.into()))?;

        // 6e. Write MERGE_MSG with the merge message
        let merge_msg_path = repo.path().join("MERGE_MSG");
        let message = format!("Merge '{}'\n", their_name);
        std::fs::write(&merge_msg_path, message)
            .map_err(|e| GitError::Gix(e.into()))?;

        // 6f. Write MERGE_MODE if this is a forced merge commit (--no-ff on fast-forwardable)
        if no_ff && could_fast_forward {
            let merge_mode_path = repo.path().join("MERGE_MODE");
            std::fs::write(&merge_mode_path, "no-ff\n")
                .map_err(|e| GitError::Gix(e.into()))?;
        }

        // 6g. Write index to disk
        index
            .write(Default::default())
            .map_err(|e| GitError::Gix(e.into()))?;

        // Return our_commit since HEAD doesn't move (merge prepared but not committed)
        return Ok(our_commit);
    }

    // Step 7: Create commit with appropriate parents
    let message = format!("Merge '{}'", their_name);
    let parents = if squash {
        vec![our_commit]
    } else {
        vec![our_commit, their_commit]
    };

    let merge_commit_id = repo
        .commit("HEAD", &message, merged_tree_id, parents)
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
