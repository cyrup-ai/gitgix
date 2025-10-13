//! Git branch operation with comprehensive options.
//!
//! This module provides the `BranchOpts` builder pattern and branch operation
//! implementation for the GitGix service.

use crate::runtime::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};
use gix::bstr::ByteSlice;
use gix::refs::transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog};
use gix::refs::{FullName, Target};
use std::borrow::Cow;
use std::sync::atomic::AtomicBool;

const REFS_HEADS_PREFIX: &str = "refs/heads/";
const REFS_REMOTES_PREFIX: &str = "refs/remotes/";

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
    #[inline]
    pub fn start_point<S: Into<String>>(mut self, start_point: S) -> Self {
        self.start_point = Some(start_point.into());
        self
    }

    /// Enable force mode (overwrite existing branch).
    #[inline]
    pub fn force(mut self, enabled: bool) -> Self {
        self.force = enabled;
        self
    }

    /// Checkout the branch after creation.
    #[inline]
    pub fn checkout(mut self, enabled: bool) -> Self {
        self.checkout = enabled;
        self
    }

    /// Set up tracking relationship with upstream branch.
    #[inline]
    pub fn track(mut self, enabled: bool) -> Self {
        self.track = enabled;
        self
    }
}

/// Validate branch name according to git ref naming rules.
///
/// Returns true if the name is valid for a git branch.
/// Zero allocation validation using byte slice operations.
#[inline]
fn is_valid_branch_name(name: &str) -> bool {
    let bytes = name.as_bytes();

    // Must not be empty
    if bytes.is_empty() {
        return false;
    }

    // Must not start with '.' or '/'
    if bytes[0] == b'.' || bytes[0] == b'/' {
        return false;
    }

    // Must not end with '/' or '.lock'
    if bytes[bytes.len() - 1] == b'/' {
        return false;
    }
    if name.ends_with(".lock") {
        return false;
    }

    // Check for forbidden patterns and characters
    let mut prev_byte = 0u8;
    for (i, &byte) in bytes.iter().enumerate() {
        // ASCII control characters (0x00-0x1F, 0x7F)
        if byte <= 0x1F || byte == 0x7F {
            return false;
        }

        // Space
        if byte == b' ' {
            return false;
        }

        // Forbidden characters: ~^:?*[\
        match byte {
            b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\' => return false,
            _ => {}
        }

        // Consecutive slashes
        if byte == b'/' && prev_byte == b'/' {
            return false;
        }

        // Pattern /.
        if byte == b'.' && prev_byte == b'/' {
            return false;
        }

        // Check for .. pattern
        if i > 0 && byte == b'.' && prev_byte == b'.' {
            return false;
        }

        // Check for @{ pattern
        if i > 0 && byte == b'{' && prev_byte == b'@' {
            return false;
        }

        prev_byte = byte;
    }

    // Reserved names
    !matches!(
        name,
        "HEAD" | "FETCH_HEAD" | "ORIG_HEAD" | "MERGE_HEAD" | "-"
    )
}

/// Parse remote branch specification into (remote_name, branch_name).
///
/// Handles formats:
/// - "refs/remotes/origin/main" -> Some(("origin", "main"))
/// - "origin/feature/sub" -> Some(("origin", "feature/sub"))
/// - "main" -> None (local branch)
///
/// Returns borrowed string slices to avoid allocation.
#[inline]
fn parse_remote_branch(spec: &str) -> Option<(&str, &str)> {
    // Handle full remote ref: refs/remotes/<remote>/<branch>
    if let Some(stripped) = spec.strip_prefix(REFS_REMOTES_PREFIX) {
        return stripped
            .split_once('/')
            .filter(|(remote, branch)| !remote.is_empty() && !branch.is_empty());
    }

    // Handle short form: <remote>/<branch>
    // Exclude refs/* to avoid matching local refs
    if !spec.starts_with("refs/") {
        return spec
            .split_once('/')
            .filter(|(remote, branch)| !remote.is_empty() && !branch.is_empty());
    }

    None
}

/// Setup tracking configuration for a branch.
///
/// Writes branch.<name>.remote and branch.<name>.merge to repository config.
#[inline]
fn setup_tracking(
    repo: &mut gix::Repository,
    branch_name: &str,
    remote_name: &str,
    remote_branch: &str,
) -> GitResult<()> {
    use gix::config::parse::section::ValueName;

    // Get mutable config snapshot
    let mut config = repo.config_snapshot_mut();

    // Create branch section with branch name as subsection
    let mut section = config
        .new_section("branch", Some(Cow::Owned(branch_name.to_string().into())))
        .map_err(|e| GitError::Gix(Box::new(e)))?;

    // Set branch.<name>.remote = <remote_name>
    let remote_key = ValueName::try_from("remote").map_err(|e| GitError::Gix(Box::new(e)))?;
    section.push(remote_key, Some(remote_name.as_bytes().as_bstr()));

    // Set branch.<name>.merge = refs/heads/<remote_branch>
    let merge_key = ValueName::try_from("merge").map_err(|e| GitError::Gix(Box::new(e)))?;
    let merge_ref = format!("{}{}", REFS_HEADS_PREFIX, remote_branch);
    section.push(merge_key, Some(merge_ref.as_bytes().as_bstr()));

    // Commit configuration changes to persist to .git/config
    drop(section);
    config.commit().map_err(|e| GitError::Gix(Box::new(e)))?;

    Ok(())
}

/// Checkout working tree to match the given tree, then update HEAD symbolically.
///
/// This performs a complete checkout operation:
/// 1. Create index from target tree
/// 2. Checkout files to working directory
/// 3. Write updated index
/// 4. Update HEAD to point symbolically to the branch
#[inline]
fn checkout_branch(
    repo: &gix::Repository,
    branch_ref: &str,
    target_id: gix::hash::ObjectId,
    force: bool,
) -> GitResult<()> {
    // Validate not a bare repository
    let worktree = repo.worktree().ok_or_else(|| {
        GitError::InvalidInput("Cannot checkout branch in bare repository".into())
    })?;

    // Get target commit and its tree
    let commit = repo
        .find_object(target_id)
        .map_err(|e| GitError::Gix(e.into()))?
        .try_into_commit()
        .map_err(|_| GitError::InvalidInput("Target does not point to a commit".into()))?;

    let tree_id = commit.tree_id().map_err(|e| GitError::Gix(e.into()))?;

    // Create index from target tree
    let mut index = repo
        .index_from_tree(&tree_id)
        .map_err(|e| GitError::Gix(e.into()))?;

    // Configure checkout options
    let mut checkout_opts = repo
        .checkout_options(gix::worktree::stack::state::attributes::Source::WorktreeThenIdMapping)
        .map_err(|e| GitError::Gix(e.into()))?;
    checkout_opts.overwrite_existing = force;
    checkout_opts.destination_is_initially_empty = false;

    // Perform the actual file checkout
    let outcome = gix::worktree::state::checkout(
        &mut index,
        worktree.base(),
        repo.objects
            .clone()
            .into_arc()
            .map_err(|e| GitError::Gix(e.into()))?,
        &gix::progress::Discard,
        &gix::progress::Discard,
        &AtomicBool::new(false),
        checkout_opts,
    )
    .map_err(|e| GitError::Gix(e.into()))?;

    // Handle checkout errors
    if !outcome.errors.is_empty() {
        return Err(GitError::InvalidInput(format!(
            "Checkout encountered {} error(s)",
            outcome.errors.len()
        )));
    }

    // Handle collisions (unless forced)
    if !outcome.collisions.is_empty() && !force {
        return Err(GitError::InvalidInput(format!(
            "Checkout encountered {} collision(s). Use force=true to override.",
            outcome.collisions.len()
        )));
    }

    // Write updated index to disk
    let index_path = repo.index_path();
    let mut index_file = std::fs::File::create(&index_path).map_err(GitError::Io)?;

    index
        .write_to(&mut index_file, gix::index::write::Options::default())
        .map_err(|e| GitError::Gix(e.into()))?;

    // Update HEAD to point symbolically to the branch
    let head_name: FullName = "HEAD".try_into().map_err(|e| GitError::Gix(Box::new(e)))?;

    let branch_full_name: FullName = branch_ref
        .try_into()
        .map_err(|e| GitError::Gix(Box::new(e)))?;

    let branch_name = branch_ref
        .strip_prefix(REFS_HEADS_PREFIX)
        .unwrap_or(branch_ref);

    repo.edit_reference(RefEdit {
        change: Change::Update {
            log: LogChange {
                mode: RefLog::AndReference,
                force_create_reflog: false,
                message: format!("checkout: moving from HEAD to {}", branch_name).into(),
            },
            expected: PreviousValue::Any,
            new: Target::Symbolic(branch_full_name),
        },
        name: head_name,
        deref: false,
    })
    .map_err(|e| GitError::Gix(e.into()))?;

    Ok(())
}

/// Execute branch operation with the given options.
pub fn branch(repo: RepoHandle, opts: BranchOpts) -> AsyncTask<GitResult<()>> {
    let mut repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let BranchOpts {
            name,
            start_point,
            force,
            checkout,
            track,
        } = opts;

        // Validate branch name
        if !is_valid_branch_name(&name) {
            return Err(GitError::InvalidInput(format!(
                "Invalid branch name: '{}'",
                name
            )));
        }

        // Resolve start point (default to HEAD)
        let start_point_ref = start_point.as_deref().unwrap_or("HEAD");

        let parsed = repo
            .rev_parse(start_point_ref.as_bytes().as_bstr())
            .map_err(|e| {
                GitError::InvalidInput(format!("Invalid start point '{}': {}", start_point_ref, e))
            })?;

        let target_id = parsed.single().ok_or_else(|| {
            GitError::InvalidInput(format!("Ambiguous start point: {}", start_point_ref))
        })?;

        // Detach the object ID for use in reference operations
        let target_oid = target_id.detach();

        // Check if branch already exists
        let branch_ref = format!("{}{}", REFS_HEADS_PREFIX, name);
        let branch_exists = repo.find_reference(&branch_ref).is_ok();

        if branch_exists && !force {
            return Err(GitError::InvalidInput(format!(
                "A branch named '{}' already exists. Use force=true to overwrite.",
                name
            )));
        }

        // Determine constraint for reference update
        let constraint = if branch_exists {
            PreviousValue::Any
        } else {
            PreviousValue::MustNotExist
        };

        // Create reflog message
        let reflog_message = if branch_exists {
            format!("branch: Reset to {}", start_point_ref)
        } else {
            format!("branch: Created from {}", start_point_ref)
        };

        // Create or update the branch reference
        repo.reference(branch_ref.as_str(), target_oid, constraint, reflog_message)
            .map_err(|e| GitError::Gix(e.into()))?;

        // Handle tracking configuration
        if track {
            match start_point.as_deref().and_then(parse_remote_branch) {
                Some((remote_name, remote_branch)) => {
                    setup_tracking(&mut repo, &name, remote_name, remote_branch)?;
                }
                None => {
                    return Err(GitError::InvalidInput(format!(
                        "Cannot set up tracking: '{}' is not a remote branch",
                        start_point_ref
                    )));
                }
            }
        }

        // Handle checkout operation
        if checkout {
            checkout_branch(&repo, &branch_ref, target_oid, force)?;
        }

        Ok(())
    })
}

/// List all local branches in the repository.
///
/// Returns a vector of branch names without the "refs/heads/" prefix.
/// Only local branches are included (refs/heads/*), not remote-tracking branches.
///
/// # Returns
///
/// - `Ok(Vec<String>)` - List of local branch names
/// - `Err(GitError)` - If reference iteration fails
///
/// # Example
///
/// ```rust,ignore
/// let branches = list_branches(repo).await?;
/// for branch in branches {
///     println!("Branch: {}", branch);
/// }
/// ```
pub fn list_branches(repo: RepoHandle) -> AsyncTask<GitResult<Vec<String>>> {
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let mut branches = Vec::new();

        // Get reference platform and local branches iterator
        let refs = repo.references()
            .map_err(|e| GitError::Gix(e.into()))?;

        let iter = refs.local_branches()
            .map_err(|e| GitError::Gix(e.into()))?;

        // Iterate over all local branches
        for reference_result in iter {
            let reference = reference_result
                .map_err(|e| GitError::Gix(e.into()))?;

            // Get reference name as BStr
            let name_bytes = reference.name().as_bstr();

            // Convert to str and strip prefix
            if let Ok(name) = name_bytes.to_str() {
                if let Some(branch_name) = name.strip_prefix(REFS_HEADS_PREFIX) {
                    branches.push(branch_name.to_string());
                }
            }
            // Silently skip non-UTF-8 branch names
        }

        Ok(branches)
    })
}

/// Delete a local branch.
///
/// Deletes the specified branch reference. Prevents deletion of the currently
/// checked-out branch as a safety measure.
///
/// # Parameters
///
/// - `name` - Branch name without "refs/heads/" prefix
/// - `force` - Reserved for future merge status checks (currently unused)
///
/// # Returns
///
/// - `Ok(())` - Branch successfully deleted
/// - `Err(GitError::InvalidInput)` - Tried to delete current branch
/// - `Err(GitError::BranchNotFound)` - Branch doesn't exist
/// - `Err(GitError::Gix)` - Other git operation errors
///
/// # Safety
///
/// This function will NOT delete the branch HEAD currently points to.
///
/// # Example
///
/// ```rust,ignore
/// delete_branch(repo, "feature-branch".to_string(), false).await?;
/// ```
pub fn delete_branch(repo: RepoHandle, name: String, _force: bool) -> AsyncTask<GitResult<()>> {
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let branch_ref = format!("{}{}", REFS_HEADS_PREFIX, name);

        // CRITICAL SAFETY CHECK: Prevent deleting current branch
        if let Ok(head) = repo.head() {
            if let Some(head_name) = head.referent_name() {
                if let Ok(current_branch) = head_name.as_bstr().to_str() {
                    if current_branch == branch_ref {
                        return Err(GitError::InvalidInput(
                            format!("Cannot delete current branch '{}'", name)
                        ));
                    }
                }
            }
        }

        // Find the branch reference
        let branch = repo.find_reference(&branch_ref)
            .map_err(|_| GitError::BranchNotFound(name.clone()))?;

        // Delete the reference (creates reflog entry automatically)
        branch.delete()
            .map_err(|e| GitError::Gix(e.into()))?;

        Ok(())
    })
}


/// Rename a local branch.
///
/// Creates a new branch with the new name pointing to the same commit as the old branch,
/// then deletes the old branch. If renaming the currently checked-out branch, also updates
/// HEAD to point to the new branch name.
///
/// # Parameters
///
/// - `old_name` - Current branch name (without "refs/heads/" prefix)
/// - `new_name` - New branch name (without "refs/heads/" prefix)
/// - `force` - If true, overwrite existing branch with new name
///
/// # Returns
///
/// - `Ok(())` - Branch successfully renamed
/// - `Err(GitError::InvalidInput)` - Invalid new name or new name exists without force
/// - `Err(GitError::BranchNotFound)` - Old branch doesn't exist
/// - `Err(GitError::Gix)` - Other git operation errors
///
/// # Example
///
/// ```rust,ignore
/// // Rename feature-old to feature-new
/// rename_branch(repo, "feature-old".to_string(), "feature-new".to_string(), false).await?;
///
/// // Rename with force (overwrites existing)
/// rename_branch(repo, "old".to_string(), "new".to_string(), true).await?;
/// ```
pub fn rename_branch(repo: RepoHandle, old_name: String, new_name: String, force: bool) -> AsyncTask<GitResult<()>> {
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        // Validate new branch name
        if !is_valid_branch_name(&new_name) {
            return Err(GitError::InvalidInput(
                format!("Invalid branch name: '{}'", new_name)
            ));
        }

        let old_ref = format!("{}{}", REFS_HEADS_PREFIX, old_name);
        let new_ref = format!("{}{}", REFS_HEADS_PREFIX, new_name);

        // Get old branch and its target OID
        let old_branch = repo.find_reference(&old_ref)
            .map_err(|_| GitError::BranchNotFound(old_name.clone()))?;

        // IMPORTANT: into_fully_peeled_id() CONSUMES the reference!
        let target_oid = old_branch.into_fully_peeled_id()
            .map_err(|e| GitError::Gix(e.into()))?;

        // Check if renaming current branch
        let is_current_branch = if let Ok(head) = repo.head() {
            if let Some(head_name) = head.referent_name() {
                head_name.as_bstr().to_str().ok() == Some(&old_ref)
            } else {
                false
            }
        } else {
            false
        };

        // Check if new branch already exists
        if repo.find_reference(&new_ref).is_ok() && !force {
            return Err(GitError::InvalidInput(
                format!("Branch '{}' already exists. Use force=true to overwrite.", new_name)
            ));
        }

        // Create new reference pointing to same commit
        repo.reference(
            new_ref.as_str(),
            target_oid,
            gix::refs::transaction::PreviousValue::Any,
            format!("branch: renamed {} to {}", old_name, new_name)
        ).map_err(|e| GitError::Gix(e.into()))?;

        // Find old reference again (consumed by into_fully_peeled_id)
        let old_branch = repo.find_reference(&old_ref)
            .map_err(|e| GitError::Gix(e.into()))?;

        // Delete old reference
        old_branch.delete()
            .map_err(|e| GitError::Gix(e.into()))?;

        // Update HEAD if renaming current branch
        if is_current_branch {
            use gix::refs::{Target, FullName, transaction::{Change, LogChange, RefLog, PreviousValue, RefEdit}};

            let head_name: FullName = "HEAD".try_into()
                .map_err(|e| GitError::Gix(Box::new(e)))?;
            let new_full: FullName = new_ref.as_str().try_into()
                .map_err(|e| GitError::Gix(Box::new(e)))?;

            repo.edit_reference(RefEdit {
                change: Change::Update {
                    log: LogChange {
                        mode: RefLog::AndReference,
                        force_create_reflog: false,
                        message: format!("branch: renamed {} to {}", old_name, new_name).into(),
                    },
                    expected: PreviousValue::Any,
                    new: Target::Symbolic(new_full),
                },
                name: head_name,
                deref: false,
            }).map_err(|e| GitError::Gix(e.into()))?;
        }

        Ok(())
    })
}
