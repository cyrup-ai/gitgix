//! Git worktree operations with comprehensive options.
//!
//! This module provides worktree management functionality including creation,
//! listing, locking, and removal of worktrees using the gix (Gitoxide) library.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use gix::bstr::ByteSlice;
use gix::hash::ObjectId;

use crate::runtime::AsyncTask;
use crate::{GitError, GitResult, RepoHandle};

/// Comprehensive metadata about a worktree.
///
/// Contains all relevant information about a git worktree including its location,
/// status, and current HEAD information.
#[derive(Debug, Clone)]
pub struct WorktreeInfo {
    /// Worktree checkout path
    pub path: PathBuf,
    /// Git directory (.git/worktrees/<name> or .git for main)
    pub git_dir: PathBuf,
    /// True if this is the main worktree
    pub is_main: bool,
    /// True if the repository is bare
    pub is_bare: bool,
    /// Current HEAD commit ID
    pub head_commit: Option<ObjectId>,
    /// Current branch name (None if detached)
    pub head_branch: Option<String>,
    /// True if the worktree is locked
    pub is_locked: bool,
    /// Lock reason if the worktree is locked
    pub lock_reason: Option<String>,
    /// True if HEAD is detached
    pub is_detached: bool,
}

/// Options for `worktree add` operation with builder pattern.
///
/// # Examples
///
/// ```ignore
/// let opts = WorktreeAddOpts::new("/path/to/worktree")
///     .committish("feature-branch")
///     .force(true);
/// ```
#[derive(Debug, Clone)]
pub struct WorktreeAddOpts {
    /// Path where the worktree will be created
    pub path: PathBuf,
    /// Branch or commit to checkout (defaults to HEAD)
    pub committish: Option<String>,
    /// Force creation even if path exists
    pub force: bool,
    /// Create with detached HEAD
    pub detach: bool,
}

impl WorktreeAddOpts {
    /// Create new worktree add options with the given path.
    #[inline]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            committish: None,
            force: false,
            detach: false,
        }
    }

    /// Set the branch or commit to checkout in the new worktree.
    #[inline]
    pub fn committish(mut self, committish: impl Into<String>) -> Self {
        self.committish = Some(committish.into());
        self
    }

    /// Enable force mode (overwrite existing path).
    #[inline]
    pub fn force(mut self, enabled: bool) -> Self {
        self.force = enabled;
        self
    }

    /// Create worktree with detached HEAD.
    #[inline]
    pub fn detach(mut self, enabled: bool) -> Self {
        self.detach = enabled;
        self
    }
}

/// Options for `worktree lock` operation with builder pattern.
///
/// # Examples
///
/// ```ignore
/// let opts = WorktreeLockOpts::new("/path/to/worktree")
///     .reason("Worktree on external drive");
/// ```
#[derive(Debug, Clone)]
pub struct WorktreeLockOpts {
    /// Path to the worktree to lock
    pub path: PathBuf,
    /// Optional reason for locking
    pub reason: Option<String>,
}

impl WorktreeLockOpts {
    /// Create new worktree lock options with the given path.
    #[inline]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            reason: None,
        }
    }

    /// Set the reason for locking the worktree.
    #[inline]
    pub fn reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }
}

/// Options for `worktree remove` operation with builder pattern.
///
/// # Examples
///
/// ```ignore
/// let opts = WorktreeRemoveOpts::new("/path/to/worktree")
///     .force(true);
/// ```
#[derive(Debug, Clone)]
pub struct WorktreeRemoveOpts {
    /// Path to the worktree to remove
    pub path: PathBuf,
    /// Force removal even if locked
    pub force: bool,
}

impl WorktreeRemoveOpts {
    /// Create new worktree remove options with the given path.
    #[inline]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            force: false,
        }
    }

    /// Enable force mode (remove even if locked).
    #[inline]
    pub fn force(mut self, enabled: bool) -> Self {
        self.force = enabled;
        self
    }
}

/// Read HEAD information from a git directory.
///
/// Returns (head_commit, head_branch, is_detached).
fn read_head_info(
    git_dir: &Path,
    repo: &gix::Repository,
) -> GitResult<(Option<ObjectId>, Option<String>, bool)> {
    let head_file = git_dir.join("HEAD");

    // Read HEAD file
    let head_content = std::fs::read_to_string(&head_file).map_err(|e| {
        GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to read HEAD file at {}: {}", head_file.display(), e),
        ))
    })?;

    let head_content = head_content.trim();

    // Parse HEAD content
    if let Some(ref_path) = head_content.strip_prefix("ref: ") {
        // Symbolic ref (attached HEAD)
        let branch_name = ref_path
            .strip_prefix("refs/heads/")
            .map(|s| s.to_string());

        // Resolve the reference to get commit ID
        let commit_id = match repo.find_reference(ref_path) {
            Ok(reference) => {
                // Try to peel to commit
                match reference.into_fully_peeled_id() {
                    Ok(id) => Some(id.detach()),
                    Err(_) => None,
                }
            }
            Err(_) => None,
        };

        Ok((commit_id, branch_name, false))
    } else {
        // Direct commit ID (detached HEAD)
        // Parse the object ID
        let commit_id = gix::hash::ObjectId::from_hex(head_content.as_bytes()).ok();

        Ok((commit_id, None, true))
    }
}

/// Extract branch name from committish string.
///
/// Returns Some(branch) for local branches, None for other refs or commits.
fn extract_branch_name(committish: &str) -> Option<&str> {
    // Handle "refs/heads/branch" format
    if let Some(branch) = committish.strip_prefix("refs/heads/") {
        return Some(branch);
    }

    // Skip remote branches
    if committish.starts_with("origin/") || committish.starts_with("refs/remotes/") {
        return None;
    }

    // Skip tags
    if committish.starts_with("refs/tags/") {
        return None;
    }

    // Check if it looks like a commit SHA (40 hex chars or starts with hex)
    if committish.len() >= 7 && committish.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }

    // Otherwise assume it's a local branch name
    Some(committish)
}

/// Check if a branch is already checked out in any worktree.
fn check_branch_not_in_use(repo: &gix::Repository, branch: &str) -> GitResult<()> {
    let branch_ref = format!("refs/heads/{}", branch);

    // Check linked worktrees
    let worktrees = repo.worktrees().map_err(GitError::Io)?;
    for proxy in worktrees {
        let head_path = proxy.git_dir().join("HEAD");
        if let Ok(head_content) = std::fs::read_to_string(&head_path) {
            // Check for exact match to avoid false positives (e.g., "main-dev" matching "main")
            let head_trimmed = head_content.trim();
            let symbolic_ref = format!("ref: {}", branch_ref);
            if head_trimmed == symbolic_ref {
                return Err(GitError::BranchInUse(branch.to_string()));
            }
        }
    }

    // Check main worktree
    let main_head = repo.git_dir().join("HEAD");
    if let Ok(head_content) = std::fs::read_to_string(&main_head) {
        // Check for exact match to avoid false positives (e.g., "main-dev" matching "main")
        let head_trimmed = head_content.trim();
        let symbolic_ref = format!("ref: {}", branch_ref);
        if head_trimmed == symbolic_ref {
            return Err(GitError::BranchInUse(branch.to_string()));
        }
    }

    Ok(())
}

/// Clean up partially created worktree on failure (best effort).
fn cleanup_failed_worktree(worktree_path: &Path, worktree_git_dir: &Path) {
    // Best effort cleanup - ignore errors
    let _ = std::fs::remove_dir_all(worktree_path);
    let _ = std::fs::remove_dir_all(worktree_git_dir);
}

/// List all worktrees in the repository.
///
/// Returns comprehensive information about all worktrees including the main
/// worktree and any linked worktrees.
///
/// # Examples
///
/// ```ignore
/// let worktrees = list_worktrees(repo).await?;
/// for wt in worktrees {
///     println!("{}: {}", wt.path.display(),
///              wt.head_branch.as_deref().unwrap_or("<detached>"));
/// }
/// ```
pub fn list_worktrees(repo: RepoHandle) -> AsyncTask<GitResult<Vec<WorktreeInfo>>> {
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || {
        let mut all_worktrees = Vec::new();

        // Check if bare repository
        let is_bare = repo.is_bare();

        // Get main worktree (if not bare)
        if !is_bare {
            if let Some(main_worktree) = repo.worktree() {
                let git_dir = repo.git_dir().to_path_buf();
                let path = main_worktree.base().to_path_buf();

                // Read HEAD information for main worktree
                let (head_commit, head_branch, is_detached) = read_head_info(&git_dir, &repo)?;

                let main_info = WorktreeInfo {
                    path,
                    git_dir,
                    is_main: true,
                    is_bare: false,
                    head_commit,
                    head_branch,
                    is_locked: false, // Main worktree cannot be locked
                    lock_reason: None,
                    is_detached,
                };

                all_worktrees.push(main_info);
            }
        }

        // Get linked worktrees
        let linked_worktrees = repo
            .worktrees()
            .map_err(GitError::Io)?;

        for proxy in linked_worktrees {
            // Get worktree path
            let path = proxy.base().map_err(GitError::Io)?;
            let git_dir = proxy.git_dir().to_path_buf();

            // Read HEAD information for this worktree
            let (head_commit, head_branch, is_detached) = read_head_info(&git_dir, &repo)?;

            // Get lock status
            let is_locked = proxy.is_locked();
            let lock_reason = if is_locked {
                proxy.lock_reason().and_then(|bstr| {
                    bstr.to_str().ok().map(|s| s.to_string())
                })
            } else {
                None
            };

            let worktree_info = WorktreeInfo {
                path,
                git_dir,
                is_main: false,
                is_bare: false,
                head_commit,
                head_branch,
                is_locked,
                lock_reason,
                is_detached,
            };

            all_worktrees.push(worktree_info);
        }

        Ok(all_worktrees)
    })
}

/// Create a new linked worktree.
///
/// # Examples
///
/// ```ignore
/// let opts = WorktreeAddOpts::new("/path/to/worktree")
///     .committish("feature-branch");
/// let path = worktree_add(repo, opts).await?;
/// ```
pub fn worktree_add(repo: RepoHandle, opts: WorktreeAddOpts) -> AsyncTask<GitResult<PathBuf>> {
    let repo = repo.clone_inner();
    AsyncTask::spawn(move || worktree_add_impl(repo, opts))
}

fn worktree_add_impl(repo: gix::Repository, opts: WorktreeAddOpts) -> GitResult<PathBuf> {
    // Phase 1: Validation
    
    // 1. Check worktree path doesn't exist (unless force)
    if opts.path.exists() && !opts.force {
        return Err(GitError::WorktreeAlreadyExists(opts.path.clone()));
    }

    // 2. Resolve committish to commit ID
    let committish_ref = opts.committish.as_deref().unwrap_or("HEAD");
    let parsed = repo
        .rev_parse(committish_ref.as_bytes().as_bstr())
        .map_err(|e| {
            GitError::InvalidInput(format!(
                "Failed to resolve committish '{}': {}",
                committish_ref, e
            ))
        })?;
    
    let commit_id = parsed.single().ok_or_else(|| {
        GitError::InvalidInput(format!(
            "Committish '{}' does not resolve to a single commit",
            committish_ref
        ))
    })?;

    // 3. Check if branch is already checked out
    let branch_name = extract_branch_name(committish_ref);
    if let Some(branch) = branch_name {
        check_branch_not_in_use(&repo, branch)?;
    }

    // 4. Generate worktree name
    let worktree_name = opts
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| {
            GitError::InvalidWorktreeName(format!(
                "Invalid worktree path: {}",
                opts.path.display()
            ))
        })?;

    // Phase 2: Create worktree git directory structure
    
    let worktree_git_dir = repo.common_dir().join("worktrees").join(worktree_name);

    // Ensure parent worktrees directory exists (idempotent, safe to call multiple times)
    let worktrees_parent = repo.common_dir().join("worktrees");
    if let Err(e) = std::fs::create_dir_all(&worktrees_parent) {
        return Err(GitError::Io(std::io::Error::new(
            e.kind(),
            format!(
                "Failed to create worktrees parent directory at {}: {}",
                worktrees_parent.display(),
                e
            ),
        )));
    }

    // Helper closure for cleanup on error
    let cleanup = || cleanup_failed_worktree(&opts.path, &worktree_git_dir);

    // If force mode and path exists, remove it to start clean
    if opts.force && opts.path.exists() {
        if let Err(e) = std::fs::remove_dir_all(&opts.path) {
            return Err(GitError::Io(std::io::Error::new(
                e.kind(),
                format!(
                    "Failed to remove existing directory at {} (force mode): {}",
                    opts.path.display(),
                    e
                ),
            )));
        }
    }

    // Create worktree directory first (needed for canonicalize)
    if let Err(e) = std::fs::create_dir_all(&opts.path) {
        return Err(GitError::Io(std::io::Error::new(
            e.kind(),
            format!(
                "Failed to create worktree directory at {}: {}",
                opts.path.display(),
                e
            ),
        )));
    }

    // Atomically create worktree git directory (prevents TOCTOU race condition)
    // Using create_dir (not create_dir_all) ensures atomic check-and-create
    match std::fs::create_dir(&worktree_git_dir) {
        Ok(_) => {}, // Successfully created
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            cleanup();
            return Err(GitError::InvalidInput(format!(
                "Worktree with name '{}' already exists at {}. Use a different path name.",
                worktree_name,
                worktree_git_dir.display()
            )));
        }
        Err(e) => {
            cleanup();
            return Err(GitError::Io(std::io::Error::new(
                e.kind(),
                format!(
                    "Failed to create worktree git directory at {}: {}",
                    worktree_git_dir.display(),
                    e
                ),
            )));
        }
    }

    // Write gitdir file (absolute path to <worktree>/.git)
    let gitdir_file = worktree_git_dir.join("gitdir");
    let worktree_dotgit = match opts.path.canonicalize() {
        Ok(canonical) => canonical.join(".git"),
        Err(e) => {
            cleanup();
            return Err(GitError::Io(std::io::Error::new(
                e.kind(),
                format!(
                    "Failed to canonicalize worktree path {}: {}",
                    opts.path.display(),
                    e
                ),
            )));
        }
    };

    if let Err(e) = std::fs::write(&gitdir_file, format!("{}\n", worktree_dotgit.display())) {
        cleanup();
        return Err(GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to write gitdir file at {}: {}", gitdir_file.display(), e),
        )));
    }

    // Write commondir file (relative path to main .git)
    if let Err(e) = std::fs::write(worktree_git_dir.join("commondir"), "../..\n") {
        cleanup();
        return Err(GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to write commondir file: {}", e),
        )));
    }

    // Write HEAD file
    let head_content = if opts.detach {
        format!("{}\n", commit_id)
    } else if let Some(branch) = branch_name {
        format!("ref: refs/heads/{}\n", branch)
    } else {
        format!("{}\n", commit_id)
    };

    if let Err(e) = std::fs::write(worktree_git_dir.join("HEAD"), &head_content) {
        cleanup();
        return Err(GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to write HEAD file: {}", e),
        )));
    }

    // Phase 3: Write .git file (gitdir pointer)
    let dotgit_content = format!("gitdir: {}\n", worktree_git_dir.display());
    if let Err(e) = std::fs::write(opts.path.join(".git"), &dotgit_content) {
        cleanup();
        return Err(GitError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to write .git file: {}", e),
        )));
    }

    // Phase 4: Open worktree repository
    
    let worktree_repo = match gix::open(&opts.path) {
        Ok(r) => r,
        Err(e) => {
            cleanup();
            return Err(GitError::Gix(Box::new(e)));
        }
    };

    // Phase 5: Checkout files
    
    // Get commit and tree
    let commit = match worktree_repo.find_object(commit_id) {
        Ok(obj) => match obj.try_into_commit() {
            Ok(c) => c,
            Err(e) => {
                cleanup();
                return Err(GitError::Gix(Box::new(e)));
            }
        },
        Err(e) => {
            cleanup();
            return Err(GitError::Gix(Box::new(e)));
        }
    };

    let tree_id = match commit.tree_id() {
        Ok(id) => id,
        Err(e) => {
            cleanup();
            return Err(GitError::Gix(Box::new(e)));
        }
    };

    // Create index from tree
    let mut index = match worktree_repo.index_from_tree(&tree_id) {
        Ok(idx) => idx,
        Err(e) => {
            cleanup();
            return Err(GitError::Gix(format!("Failed to create index from tree: {}", e).into()));
        }
    };

    // Configure checkout options
    let mut checkout_opts = match worktree_repo.checkout_options(
        gix::worktree::stack::state::attributes::Source::WorktreeThenIdMapping,
    ) {
        Ok(opts) => opts,
        Err(e) => {
            cleanup();
            return Err(GitError::Gix(format!("Failed to create checkout options: {}", e).into()));
        }
    };

    checkout_opts.overwrite_existing = opts.force;
    checkout_opts.destination_is_initially_empty = true;

    // Perform checkout
    let objects = match worktree_repo.objects.clone().into_arc() {
        Ok(odb) => odb,
        Err(e) => {
            cleanup();
            return Err(GitError::Gix(format!("Failed to access object database: {}", e).into()));
        }
    };

    let outcome = match gix::worktree::state::checkout(
        &mut index,
        opts.path.clone(),
        objects,
        &gix::progress::Discard,
        &gix::progress::Discard,
        &AtomicBool::new(false),
        checkout_opts,
    ) {
        Ok(o) => o,
        Err(e) => {
            cleanup();
            return Err(GitError::Gix(format!("Checkout operation failed: {}", e).into()));
        }
    };

    // Handle errors
    if !outcome.errors.is_empty() {
        cleanup();
        return Err(GitError::Gix(
            format!(
                "Checkout failed with {} error(s): {}",
                outcome.errors.len(),
                outcome.errors[0].error
            )
            .into(),
        ));
    }

    // Write index to disk
    let index_path = worktree_git_dir.join("index");
    let mut file = match std::fs::File::create(&index_path) {
        Ok(f) => f,
        Err(e) => {
            cleanup();
            return Err(GitError::Io(std::io::Error::new(
                e.kind(),
                format!("Failed to create index file at {}: {}", index_path.display(), e),
            )));
        }
    };

    if let Err(e) = index.write_to(&mut file, gix::index::write::Options::default()) {
        cleanup();
        return Err(GitError::Gix(
            format!("Failed to write index to {}: {}", index_path.display(), e).into(),
        ));
    }

    // Phase 6: Return result
    Ok(opts.path)
}

/// Lock a worktree to prevent deletion.
///
/// # Examples
///
/// ```ignore
/// let opts = WorktreeLockOpts::new("/path/to/worktree")
///     .reason("Worktree on external drive");
/// worktree_lock(repo, opts).await?;
/// ```
pub fn worktree_lock(repo: RepoHandle, opts: WorktreeLockOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        // Implementation in Task 04
        let _ = (repo, opts);
        unimplemented!("worktree_lock will be implemented in Task 04")
    })
}

/// Unlock a worktree.
///
/// # Examples
///
/// ```ignore
/// worktree_unlock(repo, PathBuf::from("/path/to/worktree")).await?;
/// ```
pub fn worktree_unlock(repo: RepoHandle, path: PathBuf) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        // Implementation in Task 04
        let _ = (repo, path);
        unimplemented!("worktree_unlock will be implemented in Task 04")
    })
}

/// Remove a worktree.
///
/// # Examples
///
/// ```ignore
/// let opts = WorktreeRemoveOpts::new("/path/to/worktree")
///     .force(true);
/// worktree_remove(repo, opts).await?;
/// ```
pub fn worktree_remove(repo: RepoHandle, opts: WorktreeRemoveOpts) -> AsyncTask<GitResult<()>> {
    AsyncTask::spawn(move || {
        // Implementation in Task 05
        let _ = (repo, opts);
        unimplemented!("worktree_remove will be implemented in Task 05")
    })
}

/// Prune stale worktree administrative files.
///
/// Returns a list of pruned worktree names.
///
/// # Examples
///
/// ```ignore
/// let pruned = worktree_prune(repo).await?;
/// println!("Pruned {} stale worktrees", pruned.len());
/// ```
pub fn worktree_prune(repo: RepoHandle) -> AsyncTask<GitResult<Vec<String>>> {
    AsyncTask::spawn(move || {
        // Implementation in Task 05
        let _ = repo;
        unimplemented!("worktree_prune will be implemented in Task 05")
    })
}
