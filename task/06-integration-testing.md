# Task 06: Integration Testing & Documentation

## Objective
Create comprehensive integration tests and documentation for the complete worktree functionality.

## Integration Test Scenarios

### Test File: `tests/worktree_integration.rs`

### 1. Complete Worktree Lifecycle
```rust
#[tokio::test]
async fn test_complete_worktree_lifecycle() {
    // Setup
    let temp_dir = tempfile::tempdir().unwrap();
    let repo = init_test_repo(temp_dir.path()).await;

    // 1. List initial (only main worktree)
    let worktrees = list_worktrees(repo.clone()).await.unwrap();
    assert_eq!(worktrees.len(), 1);
    assert!(worktrees[0].is_main);

    // 2. Add worktree
    let wt1_path = temp_dir.path().join("worktree1");
    let opts = WorktreeAddOpts::new(wt1_path.clone())
        .committish("main");
    worktree_add(repo.clone(), opts).await.unwrap();

    // 3. Verify added
    let worktrees = list_worktrees(repo.clone()).await.unwrap();
    assert_eq!(worktrees.len(), 2);

    // 4. Lock worktree
    let lock_opts = WorktreeLockOpts::new(wt1_path.clone())
        .reason("Testing");
    worktree_lock(repo.clone(), lock_opts).await.unwrap();

    // 5. Verify locked
    let worktrees = list_worktrees(repo.clone()).await.unwrap();
    let wt1 = worktrees.iter().find(|w| w.path == wt1_path).unwrap();
    assert!(wt1.is_locked);

    // 6. Cannot remove locked without force
    let remove_opts = WorktreeRemoveOpts::new(wt1_path.clone());
    let result = worktree_remove(repo.clone(), remove_opts).await;
    assert!(matches!(result, Err(GitError::WorktreeLocked(_))));

    // 7. Unlock and remove
    worktree_unlock(repo.clone(), wt1_path.clone()).await.unwrap();
    let remove_opts = WorktreeRemoveOpts::new(wt1_path.clone());
    worktree_remove(repo.clone(), remove_opts).await.unwrap();

    // 8. Verify removed
    let worktrees = list_worktrees(repo).await.unwrap();
    assert_eq!(worktrees.len(), 1);
}
```

### 2. Multiple Worktrees
```rust
#[tokio::test]
async fn test_multiple_worktrees() {
    let temp_dir = tempfile::tempdir().unwrap();
    let repo = init_test_repo(temp_dir.path()).await;

    // Create multiple branches
    create_branch(&repo, "feature1").await;
    create_branch(&repo, "feature2").await;
    create_branch(&repo, "feature3").await;

    // Add multiple worktrees
    for i in 1..=3 {
        let path = temp_dir.path().join(format!("worktree{}", i));
        let opts = WorktreeAddOpts::new(path)
            .committish(format!("feature{}", i));
        worktree_add(repo.clone(), opts).await.unwrap();
    }

    // Verify all listed
    let worktrees = list_worktrees(repo).await.unwrap();
    assert_eq!(worktrees.len(), 4); // main + 3 linked
}
```

### 3. Branch Conflict Detection
```rust
#[tokio::test]
async fn test_branch_already_checked_out() {
    let temp_dir = tempfile::tempdir().unwrap();
    let repo = init_test_repo(temp_dir.path()).await;

    // Add first worktree on main
    let wt1_path = temp_dir.path().join("worktree1");
    let opts1 = WorktreeAddOpts::new(wt1_path).committish("main");
    worktree_add(repo.clone(), opts1).await.unwrap();

    // Try to add second worktree on same branch
    let wt2_path = temp_dir.path().join("worktree2");
    let opts2 = WorktreeAddOpts::new(wt2_path).committish("main");
    let result = worktree_add(repo, opts2).await;

    assert!(matches!(result, Err(GitError::BranchInUse(_))));
}
```

### 4. Detached HEAD Worktrees
```rust
#[tokio::test]
async fn test_detached_head_worktrees() {
    let temp_dir = tempfile::tempdir().unwrap();
    let repo = init_test_repo(temp_dir.path()).await;

    // Get current HEAD commit
    let head_commit = repo.head_commit().await.unwrap();

    // Add worktree in detached HEAD mode
    let wt_path = temp_dir.path().join("detached");
    let opts = WorktreeAddOpts::new(wt_path.clone())
        .committish(head_commit.to_string())
        .detach(true);

    worktree_add(repo.clone(), opts).await.unwrap();

    // Verify detached
    let worktrees = list_worktrees(repo).await.unwrap();
    let wt = worktrees.iter().find(|w| w.path == wt_path).unwrap();
    assert!(wt.is_detached);
    assert_eq!(wt.head_branch, None);
}
```

### 5. Prune Stale Worktrees
```rust
#[tokio::test]
async fn test_prune_workflow() {
    let temp_dir = tempfile::tempdir().unwrap();
    let repo = init_test_repo(temp_dir.path()).await;

    // Add worktree
    let wt_path = temp_dir.path().join("worktree1");
    let opts = WorktreeAddOpts::new(wt_path.clone());
    worktree_add(repo.clone(), opts).await.unwrap();

    // Manually delete worktree directory (simulate external deletion)
    std::fs::remove_dir_all(&wt_path).unwrap();

    // List shows stale worktree
    let worktrees = list_worktrees(repo.clone()).await.unwrap();
    assert_eq!(worktrees.len(), 2);

    // Prune removes stale entry
    let pruned = worktree_prune(repo.clone()).await.unwrap();
    assert_eq!(pruned.len(), 1);

    // List now clean
    let worktrees = list_worktrees(repo).await.unwrap();
    assert_eq!(worktrees.len(), 1);
}
```

### 6. Worktree Files Are Checked Out
```rust
#[tokio::test]
async fn test_worktree_files_checked_out() {
    let temp_dir = tempfile::tempdir().unwrap();
    let repo = init_test_repo(temp_dir.path()).await;

    // Create a file in main worktree
    let test_file = repo.workdir().unwrap().join("test.txt");
    std::fs::write(&test_file, "Hello World").unwrap();

    // Commit it
    add_and_commit(&repo, "Add test file").await;

    // Add worktree
    let wt_path = temp_dir.path().join("worktree1");
    let opts = WorktreeAddOpts::new(wt_path.clone());
    worktree_add(repo, opts).await.unwrap();

    // Verify file exists in worktree
    let wt_test_file = wt_path.join("test.txt");
    assert!(wt_test_file.exists());
    let content = std::fs::read_to_string(wt_test_file).unwrap();
    assert_eq!(content, "Hello World");
}
```

## Test Helpers

### Setup Functions
```rust
async fn init_test_repo(path: &Path) -> RepoHandle {
    init_repo(path).await.unwrap()
}

async fn create_branch(repo: &RepoHandle, name: &str) {
    let opts = BranchOpts::new(name);
    branch(repo.clone(), opts).await.unwrap();
}

async fn add_and_commit(repo: &RepoHandle, message: &str) {
    // Add all files
    let add_opts = AddOpts::new().add_all(true);
    add(repo.clone(), add_opts).await.unwrap();

    // Commit
    let commit_opts = CommitOpts::new(message);
    commit(repo.clone(), commit_opts).await.unwrap();
}
```

## Documentation

### Module-Level Documentation

Add to `src/git/worktree.rs`:
```rust
//! Git worktree operations for managing multiple working trees.
//!
//! Git worktrees allow you to have multiple working directories associated with
//! a single repository. This is useful for:
//! - Working on multiple branches simultaneously
//! - Running tests on one branch while developing on another
//! - Reviewing code without switching contexts
//!
//! # Examples
//!
//! ## Creating a Worktree
//!
//! ```no_run
//! use gitgix::{open_repo, worktree_add, WorktreeAddOpts};
//!
//! # async fn example() -> gitgix::GitResult<()> {
//! let repo = open_repo(".").await?;
//! let path = std::path::PathBuf::from("../feature-work");
//!
//! let opts = WorktreeAddOpts::new(path)
//!     .committish("feature-branch");
//!
//! worktree_add(repo, opts).await?;
//! # Ok(())
//! # }
//! ```
//!
//! ## Listing Worktrees
//!
//! ```no_run
//! use gitgix::{open_repo, list_worktrees};
//!
//! # async fn example() -> gitgix::GitResult<()> {
//! let repo = open_repo(".").await?;
//! let worktrees = list_worktrees(repo).await?;
//!
//! for wt in worktrees {
//!     println!("{}: {}", wt.path.display(),
//!              wt.head_branch.as_deref().unwrap_or("<detached>"));
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## Locking a Worktree
//!
//! ```no_run
//! use gitgix::{open_repo, worktree_lock, WorktreeLockOpts};
//!
//! # async fn example() -> gitgix::GitResult<()> {
//! let repo = open_repo(".").await?;
//! let path = std::path::PathBuf::from("../feature-work");
//!
//! let opts = WorktreeLockOpts::new(path)
//!     .reason("Worktree on external drive");
//!
//! worktree_lock(repo, opts).await?;
//! # Ok(())
//! # }
//! ```
//!
//! # See Also
//!
//! - [`list_worktrees`] - List all worktrees
//! - [`worktree_add`] - Create a new worktree
//! - [`worktree_remove`] - Remove a worktree
//! - [`worktree_lock`] - Lock a worktree
//! - [`worktree_unlock`] - Unlock a worktree
//! - [`worktree_prune`] - Remove stale worktree metadata
```

### Function Documentation

Each function should have:
1. **Description**: What it does
2. **Parameters**: Builder opts explanation
3. **Returns**: Success/error conditions
4. **Examples**: Working code example
5. **Errors**: Common error cases
6. **See Also**: Related functions

Example for `worktree_add`:
```rust
/// Create a new linked worktree.
///
/// This creates a new working directory associated with the repository,
/// allowing you to work on different branches simultaneously.
///
/// # Parameters
///
/// - `repo`: Repository handle
/// - `opts`: Worktree creation options (path, branch, force, detach)
///
/// # Returns
///
/// Returns the path to the created worktree on success.
///
/// # Errors
///
/// This function will return an error if:
/// - The worktree path already exists (unless `force` is true)
/// - The specified branch is already checked out in another worktree
/// - The committish cannot be resolved
/// - File I/O errors occur during creation
///
/// # Examples
///
/// ```no_run
/// # use gitgix::*;
/// # async fn example() -> GitResult<()> {
/// let repo = open_repo(".").await?;
///
/// // Create worktree for feature branch
/// let opts = WorktreeAddOpts::new("/path/to/worktree")
///     .committish("feature-branch");
///
/// let path = worktree_add(repo, opts).await?;
/// println!("Created worktree at: {}", path.display());
/// # Ok(())
/// # }
/// ```
///
/// # See Also
///
/// - [`list_worktrees`] - List all worktrees
/// - [`worktree_remove`] - Remove a worktree
pub fn worktree_add(repo: RepoHandle, opts: WorktreeAddOpts) -> AsyncTask<GitResult<PathBuf>>
```

## README Updates

Add section to main README.md:
```markdown
## Worktree Support

GitGix provides full support for git worktrees, allowing you to maintain
multiple working directories for the same repository.

### Key Features

- **Create worktrees**: Add new working directories for different branches
- **List worktrees**: Get comprehensive information about all worktrees
- **Lock/Unlock**: Protect worktrees from accidental deletion
- **Remove worktrees**: Clean up worktrees safely
- **Prune stale**: Remove metadata for deleted worktrees

### Example

\```rust
use gitgix::*;

#[tokio::main]
async fn main() -> GitResult<()> {
    let repo = open_repo(".").await?;

    // Create a worktree for feature work
    let opts = WorktreeAddOpts::new("../feature-worktree")
        .committish("feature-branch");
    worktree_add(repo.clone(), opts).await?;

    // List all worktrees
    let worktrees = list_worktrees(repo).await?;
    for wt in worktrees {
        println!("{}: {} ({})",
            wt.path.display(),
            wt.head_branch.as_deref().unwrap_or("<detached>"),
            if wt.is_locked { "locked" } else { "unlocked" }
        );
    }

    Ok(())
}
\```
```

## Acceptance Criteria

- [ ] All integration tests pass
- [ ] Test coverage >80%
- [ ] Module documentation complete
- [ ] Function documentation complete
- [ ] README updated with examples
- [ ] All edge cases tested
- [ ] Error messages are clear
- [ ] Examples compile and run

## Estimated Effort
4-6 hours

## Dependencies
- Tasks 01-05: All worktree functionality complete

## Deliverables
- Complete test suite in `tests/worktree_integration.rs`
- Comprehensive documentation in `src/git/worktree.rs`
- Updated README.md with worktree section
- All tests passing
